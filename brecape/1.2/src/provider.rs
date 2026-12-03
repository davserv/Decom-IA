use crate::config::{ApiFlavor, Provider};
use anyhow::{anyhow, Context, Result};
use futures_util::StreamExt;
use serde_json::{json, Value};
use std::time::Duration;
use tokio::sync::mpsc::UnboundedSender;
use tokio::task::JoinHandle;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    User,
    Assistant,
}

impl Role {
    pub fn as_str(self) -> &'static str {
        match self {
            Role::User => "user",
            Role::Assistant => "assistant",
        }
    }
}

#[derive(Debug, Clone)]
pub struct ChatMessage {
    pub role: Role,
    pub content: String,
}

#[derive(Debug, Clone)]
pub enum StreamEvent {
    Delta(String),
    Error(String),
    Done,
    /// Resultado da listagem de modelos (também usada para validar a chave).
    Models(std::result::Result<Vec<String>, String>),
}

#[derive(Debug, Clone)]
pub struct ChatRequest {
    pub provider: Provider,
    pub model: String,
    pub messages: Vec<ChatMessage>,
    pub system: String,
}

pub fn spawn_chat(request: ChatRequest, tx: UnboundedSender<StreamEvent>) -> JoinHandle<()> {
    tokio::spawn(async move {
        match run(request, &tx).await {
            Ok(()) => {
                let _ = tx.send(StreamEvent::Done);
            }
            Err(err) => {
                let _ = tx.send(StreamEvent::Error(format!("{err:#}")));
            }
        }
    })
}

async fn run(request: ChatRequest, tx: &UnboundedSender<StreamEvent>) -> Result<()> {
    let provider = &request.provider;
    if provider.base_url.trim().is_empty() {
        return Err(anyhow!(
            "o provedor '{}' não tem base_url definida",
            provider.name
        ));
    }
    let key = provider.resolve_key();
    if provider.requires_key && key.is_none() {
        return Err(anyhow!(
            "chave de API ausente para '{}': {}",
            provider.name,
            provider.missing_key_hint()
        ));
    }
    if request.model.trim().is_empty() {
        return Err(anyhow!(
            "nenhum modelo selecionado para '{}' (use Ctrl+M)",
            provider.name
        ));
    }

    let client = reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(20))
        .timeout(Duration::from_secs(600))
        .build()
        .context("falha ao criar cliente HTTP")?;

    let url = endpoint(provider, &request.model);
    let mut builder = client
        .post(&url)
        .header("accept", "text/event-stream")
        .json(&build_body(&request));

    builder = match provider.flavor {
        ApiFlavor::Openai => {
            if let Some(key) = &key {
                builder.bearer_auth(key)
            } else {
                builder
            }
        }
        ApiFlavor::Anthropic => {
            let key = key
                .as_ref()
                .ok_or_else(|| anyhow!("chave de API ausente para Anthropic"))?;
            builder
                .header("x-api-key", key.as_str())
                .header("anthropic-version", "2023-06-01")
        }
        ApiFlavor::Gemini => builder.query(&[("alt", "sse")]),
    };
    if provider.flavor == ApiFlavor::Gemini {
        if let Some(key) = &key {
            builder = builder.query(&[("key", key)]);
        }
    }

    let response = builder
        .send()
        .await
        .with_context(|| format!("falha de rede ao chamar {}", provider.name))?;

    let status = response.status();
    if !status.is_success() {
        let body = response.text().await.unwrap_or_default();
        let detail = extract_http_error(&body);
        return Err(anyhow!(
            "{} respondeu HTTP {}: {}",
            provider.name,
            status,
            detail
        ));
    }

    let mut stream = response.bytes_stream();
    let mut buffer: Vec<u8> = Vec::new();

    while let Some(chunk) = stream.next().await {
        let chunk = chunk.context("erro ao receber dados da API")?;
        buffer.extend_from_slice(&chunk);

        while let Some(newline) = buffer.iter().position(|b| *b == b'\n') {
            let raw: Vec<u8> = buffer.drain(..=newline).collect();
            let line = String::from_utf8_lossy(&raw);
            let line = line.trim_end_matches(['\r', '\n']);
            let Some(payload) = line.strip_prefix("data:") else {
                continue;
            };
            let payload = payload.trim();
            if payload.is_empty() {
                continue;
            }
            if payload == "[DONE]" {
                return Ok(());
            }
            let Ok(value) = serde_json::from_str::<Value>(payload) else {
                continue;
            };
            if let Some(message) = extract_error(&value) {
                return Err(anyhow!("{}: {}", provider.name, message));
            }
            if let Some(text) = extract_text(provider.flavor, &value) {
                if !text.is_empty() && tx.send(StreamEvent::Delta(text)).is_err() {
                    return Ok(());
                }
            }
        }
    }

    Ok(())
}

/// Busca os modelos disponíveis na API do provedor em segundo plano.
pub fn spawn_models(provider: Provider, tx: UnboundedSender<StreamEvent>) -> JoinHandle<()> {
    tokio::spawn(async move {
        let result = fetch_models(&provider)
            .await
            .map_err(|err| format!("{err:#}"));
        let _ = tx.send(StreamEvent::Models(result));
    })
}

/// Lista modelos usando a chave já resolvida do provedor. Serve como teste de conexão.
async fn fetch_models(provider: &Provider) -> Result<Vec<String>> {
    if provider.base_url.trim().is_empty() {
        return Err(anyhow!(
            "o provedor '{}' não tem base_url definida",
            provider.name
        ));
    }
    let key = provider.resolve_key();
    if provider.requires_key && key.is_none() {
        return Err(anyhow!(
            "chave de API ausente para '{}': {}",
            provider.name,
            provider.missing_key_hint()
        ));
    }

    let client = reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(20))
        .timeout(Duration::from_secs(30))
        .build()
        .context("falha ao criar cliente HTTP")?;

    let mut builder = client
        .get(models_endpoint(provider))
        .header("accept", "application/json");
    builder = match provider.flavor {
        ApiFlavor::Openai => match &key {
            Some(key) => builder.bearer_auth(key),
            None => builder,
        },
        ApiFlavor::Anthropic => {
            let key = key
                .as_ref()
                .ok_or_else(|| anyhow!("chave de API ausente para Anthropic"))?;
            builder
                .header("x-api-key", key.as_str())
                .header("anthropic-version", "2023-06-01")
        }
        ApiFlavor::Gemini => {
            let key = key
                .as_ref()
                .ok_or_else(|| anyhow!("chave de API ausente para Gemini"))?;
            builder.query(&[("key", key.as_str())])
        }
    };

    let response = builder
        .send()
        .await
        .with_context(|| format!("falha de rede ao chamar {}", provider.name))?;
    let status = response.status();
    if !status.is_success() {
        let body = response.text().await.unwrap_or_default();
        return Err(anyhow!(
            "{} respondeu HTTP {}: {}",
            provider.name,
            status,
            extract_http_error(&body)
        ));
    }

    let value: Value = response
        .json()
        .await
        .context("resposta inválida da API ao listar modelos")?;
    let models = parse_models(provider.flavor, &value);
    if models.is_empty() {
        return Err(anyhow!(
            "{} não retornou nenhum modelo disponível",
            provider.name
        ));
    }
    Ok(models)
}

fn models_endpoint(provider: &Provider) -> String {
    let base = provider.base_url.trim_end_matches('/');
    format!("{base}/models")
}

/// Normaliza a resposta de listagem de modelos dos três formatos de API.
pub fn parse_models(flavor: ApiFlavor, value: &Value) -> Vec<String> {
    let mut models: Vec<String> = match flavor {
        ApiFlavor::Openai | ApiFlavor::Anthropic => value
            .get("data")
            .and_then(Value::as_array)
            .map(|items| {
                items
                    .iter()
                    .filter_map(|item| item.get("id").and_then(Value::as_str))
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default(),
        ApiFlavor::Gemini => value
            .get("models")
            .and_then(Value::as_array)
            .map(|items| {
                items
                    .iter()
                    .filter_map(|item| item.get("name").and_then(Value::as_str))
                    .map(|name| {
                        name.trim()
                            .strip_prefix("models/")
                            .unwrap_or(name.trim())
                            .to_string()
                    })
                    .filter(|name| {
                        // Modelos de embedding não servem para chat.
                        item_is_chat_capable(name)
                    })
                    .collect()
            })
            .unwrap_or_default(),
    };
    models.retain(|m| !m.trim().is_empty());
    models.sort();
    models.dedup();
    models
}

fn item_is_chat_capable(name: &str) -> bool {
    !name.contains("embedding") && !name.starts_with("text-")
}

fn endpoint(provider: &Provider, model: &str) -> String {
    let base = provider.base_url.trim_end_matches('/');
    match provider.flavor {
        ApiFlavor::Openai => format!("{base}/chat/completions"),
        ApiFlavor::Anthropic => format!("{base}/messages"),
        ApiFlavor::Gemini => {
            let model = model.trim().strip_prefix("models/").unwrap_or(model.trim());
            format!("{base}/models/{model}:streamGenerateContent")
        }
    }
}

fn build_body(request: &ChatRequest) -> Value {
    let system = request.system.trim();
    match request.provider.flavor {
        ApiFlavor::Openai => {
            let mut messages = Vec::new();
            if !system.is_empty() {
                messages.push(json!({"role": "system", "content": system}));
            }
            for message in &request.messages {
                messages.push(json!({
                    "role": message.role.as_str(),
                    "content": message.content,
                }));
            }
            json!({
                "model": request.model,
                "messages": messages,
                "stream": true,
            })
        }
        ApiFlavor::Anthropic => {
            let messages: Vec<Value> = request
                .messages
                .iter()
                .map(|m| json!({"role": m.role.as_str(), "content": m.content}))
                .collect();
            let mut body = json!({
                "model": request.model,
                "messages": messages,
                "max_tokens": 4096,
                "stream": true,
            });
            if !system.is_empty() {
                body["system"] = json!(system);
            }
            body
        }
        ApiFlavor::Gemini => {
            let contents: Vec<Value> = request
                .messages
                .iter()
                .map(|m| {
                    json!({
                        "role": if m.role == Role::Assistant { "model" } else { "user" },
                        "parts": [{"text": m.content}],
                    })
                })
                .collect();
            let mut body = json!({ "contents": contents });
            if !system.is_empty() {
                body["systemInstruction"] = json!({"parts": [{"text": system}]});
            }
            body
        }
    }
}

/// Extrai o texto incremental de um evento SSE já decodificado.
pub fn extract_text(flavor: ApiFlavor, value: &Value) -> Option<String> {
    match flavor {
        ApiFlavor::Openai => value
            .pointer("/choices/0/delta/content")
            .and_then(Value::as_str)
            .map(str::to_string),
        ApiFlavor::Anthropic => match value.get("type").and_then(Value::as_str) {
            Some("content_block_delta") => value
                .pointer("/delta/text")
                .and_then(Value::as_str)
                .map(str::to_string),
            Some("content_block_start") => value
                .pointer("/content_block/text")
                .and_then(Value::as_str)
                .map(str::to_string),
            _ => None,
        },
        ApiFlavor::Gemini => value
            .pointer("/candidates/0/content/parts")
            .and_then(Value::as_array)
            .map(|parts| {
                parts
                    .iter()
                    .filter_map(|part| part.get("text").and_then(Value::as_str))
                    .collect::<String>()
            })
            .filter(|text| !text.is_empty()),
    }
}

fn extract_error(value: &Value) -> Option<String> {
    if let Some(error) = value.get("error") {
        if let Some(message) = error.get("message").and_then(Value::as_str) {
            return Some(message.to_string());
        }
        if let Some(message) = error.as_str() {
            return Some(message.to_string());
        }
        if !error.is_null() {
            return Some(error.to_string());
        }
    }
    if let Some(reason) = value
        .pointer("/promptFeedback/blockReason")
        .and_then(Value::as_str)
    {
        return Some(format!("conteúdo bloqueado pela API ({reason})"));
    }
    None
}

fn extract_http_error(body: &str) -> String {
    let trimmed = body.trim();
    if trimmed.is_empty() {
        return "corpo de resposta vazio".to_string();
    }
    if let Ok(value) = serde_json::from_str::<Value>(trimmed) {
        if let Some(message) = extract_error(&value) {
            return message;
        }
    }
    let mut short: String = trimmed.chars().take(400).collect();
    if trimmed.chars().count() > 400 {
        short.push('…');
    }
    short
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn openai_delta() {
        let value = json!({"choices": [{"delta": {"content": "olá"}}]});
        assert_eq!(
            extract_text(ApiFlavor::Openai, &value).as_deref(),
            Some("olá")
        );
        let usage = json!({"choices": [{"delta": {}}], "usage": {"total_tokens": 10}});
        assert_eq!(extract_text(ApiFlavor::Openai, &usage), None);
    }

    #[test]
    fn anthropic_delta() {
        let value =
            json!({"type": "content_block_delta", "delta": {"type": "text_delta", "text": "oi"}});
        assert_eq!(
            extract_text(ApiFlavor::Anthropic, &value).as_deref(),
            Some("oi")
        );
        let other = json!({"type": "message_stop"});
        assert_eq!(extract_text(ApiFlavor::Anthropic, &other), None);
    }

    #[test]
    fn gemini_chunks() {
        let value = json!({"candidates": [{"content": {"parts": [{"text": "a"}, {"text": "b"}]}}]});
        assert_eq!(
            extract_text(ApiFlavor::Gemini, &value).as_deref(),
            Some("ab")
        );
    }

    #[test]
    fn parses_model_lists() {
        let openai = json!({"data": [{"id": "gpt-4o-mini"}, {"id": "gpt-4o"}]});
        assert_eq!(
            parse_models(ApiFlavor::Openai, &openai),
            vec!["gpt-4o".to_string(), "gpt-4o-mini".to_string()]
        );
        let anthropic = json!({"data": [{"id": "claude-haiku-4-5"}]});
        assert_eq!(
            parse_models(ApiFlavor::Anthropic, &anthropic),
            vec!["claude-haiku-4-5".to_string()]
        );
        let gemini = json!({"models": [
            {"name": "models/gemini-2.0-flash"},
            {"name": "models/text-embedding-004"},
            {"name": "models/gemini-1.5-pro"}
        ]});
        assert_eq!(
            parse_models(ApiFlavor::Gemini, &gemini),
            vec!["gemini-1.5-pro".to_string(), "gemini-2.0-flash".to_string()]
        );
        assert!(parse_models(ApiFlavor::Openai, &json!({})).is_empty());
    }

    #[test]
    fn models_endpoint_follows_base_url() {
        let mut provider = crate::config::default_providers().remove(0);
        provider.base_url = "https://api.example.com/v1/".into();
        assert_eq!(
            models_endpoint(&provider),
            "https://api.example.com/v1/models"
        );
    }

    #[test]
    fn detects_api_errors() {
        let error = json!({"error": {"message": "invalid api key"}});
        assert_eq!(extract_error(&error).as_deref(), Some("invalid api key"));
        let blocked = json!({"promptFeedback": {"blockReason": "SAFETY"}});
        assert!(extract_error(&blocked).unwrap().contains("SAFETY"));
        assert_eq!(extract_error(&json!({"ok": true})), None);
    }

    #[test]
    fn endpoints_follow_flavor() {
        let mut provider = crate::config::default_providers().remove(0);
        provider.flavor = ApiFlavor::Anthropic;
        provider.base_url = "https://api.example.com/v1/".into();
        assert_eq!(
            endpoint(&provider, "claude"),
            "https://api.example.com/v1/messages"
        );
        provider.flavor = ApiFlavor::Gemini;
        assert_eq!(
            endpoint(&provider, "models/gemini-2.0-flash"),
            "https://api.example.com/v1/models/gemini-2.0-flash:streamGenerateContent"
        );
        provider.flavor = ApiFlavor::Openai;
        assert_eq!(
            endpoint(&provider, "x"),
            "https://api.example.com/v1/chat/completions"
        );
    }

    #[test]
    fn bodies_include_system_prompt() {
        let request = ChatRequest {
            provider: crate::config::default_providers().remove(0),
            model: "llama3.2".into(),
            messages: vec![ChatMessage {
                role: Role::User,
                content: "oi".into(),
            }],
            system: "seja breve".into(),
        };
        let body = build_body(&request);
        assert_eq!(body["messages"][0]["role"], "system");
        assert_eq!(body["stream"], true);
    }
}
