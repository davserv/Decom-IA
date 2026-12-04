use crate::clipboard;
use crate::codes::{self, CodeBlock};
use crate::config::{ApiFlavor, Config, Provider, Tier};
use crate::provider::{self, ChatMessage, Role as ProviderRole, StreamEvent};
use crate::ui;
use anyhow::{Context, Result};
use crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::backend::Backend;
use ratatui::Terminal;
use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tokio::sync::mpsc::{unbounded_channel, UnboundedReceiver, UnboundedSender};
use tokio::task::JoinHandle;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    User,
    Assistant,
    Note,
}

#[derive(Debug, Clone)]
pub struct ChatEntry {
    pub role: Role,
    pub content: String,
    /// "provedor · modelo" para respostas da IA.
    pub meta: String,
}

const FIELD_COUNT: usize = 9;
const FIELD_LABELS: [&str; FIELD_COUNT] = [
    "Nome",
    "Formato de API",
    "Base URL",
    "Variável da chave (env)",
    "Chave de API (literal)",
    "Modelos (separados por vírgula)",
    "Categoria",
    "Exige chave",
    "Habilitado",
];

#[derive(Debug, Clone)]
pub struct ProviderDraft {
    pub original: Option<String>,
    pub name: String,
    pub flavor: ApiFlavor,
    pub base_url: String,
    pub api_key_env: String,
    pub api_key: String,
    pub models: String,
    pub tier: Tier,
    pub requires_key: bool,
    pub enabled: bool,
    pub focus: usize,
}

impl ProviderDraft {
    pub fn blank() -> Self {
        Self {
            original: None,
            name: String::new(),
            flavor: ApiFlavor::Openai,
            base_url: "https://".to_string(),
            api_key_env: String::new(),
            api_key: String::new(),
            models: String::new(),
            tier: Tier::Paid,
            requires_key: true,
            enabled: true,
            focus: 0,
        }
    }

    pub fn from_provider(provider: &Provider) -> Self {
        Self {
            original: Some(provider.name.clone()),
            name: provider.name.clone(),
            flavor: provider.flavor,
            base_url: provider.base_url.clone(),
            api_key_env: provider.api_key_env.clone().unwrap_or_default(),
            api_key: provider.api_key.clone().unwrap_or_default(),
            models: provider.models.join(", "),
            tier: provider.tier,
            requires_key: provider.requires_key,
            enabled: provider.enabled,
            focus: 0,
        }
    }

    pub fn to_provider(&self) -> Provider {
        let api_key = self.api_key.trim();
        let api_key_env = self.api_key_env.trim();
        Provider {
            name: self.name.trim().to_string(),
            flavor: self.flavor,
            base_url: self.base_url.trim().trim_end_matches('/').to_string(),
            api_key: (!api_key.is_empty()).then(|| api_key.to_string()),
            api_key_env: (!api_key_env.is_empty()).then(|| api_key_env.to_string()),
            models: self
                .models
                .split(',')
                .map(str::trim)
                .filter(|m| !m.is_empty())
                .map(str::to_string)
                .collect(),
            tier: self.tier,
            requires_key: self.requires_key,
            enabled: self.enabled,
            notes: None,
        }
    }

    pub fn is_toggle(field: usize) -> bool {
        matches!(field, 1 | 6 | 7 | 8)
    }

    pub fn label(field: usize) -> &'static str {
        FIELD_LABELS[field.min(FIELD_COUNT - 1)]
    }

    pub fn count() -> usize {
        FIELD_COUNT
    }

    fn text_mut(&mut self) -> Option<&mut String> {
        match self.focus {
            0 => Some(&mut self.name),
            2 => Some(&mut self.base_url),
            3 => Some(&mut self.api_key_env),
            4 => Some(&mut self.api_key),
            5 => Some(&mut self.models),
            _ => None,
        }
    }

    pub fn push_char(&mut self, c: char) {
        if let Some(text) = self.text_mut() {
            text.push(c);
        } else if Self::is_toggle(self.focus) {
            self.adjust(true);
        }
    }

    pub fn push_str(&mut self, value: &str) {
        if let Some(text) = self.text_mut() {
            text.extend(value.chars().filter(|c| *c != '\n' && *c != '\r'));
        }
    }

    pub fn backspace(&mut self) {
        if let Some(text) = self.text_mut() {
            text.pop();
        }
    }

    pub fn adjust(&mut self, forward: bool) {
        match self.focus {
            1 => self.flavor = self.flavor.cycle(forward),
            6 => self.tier = self.tier.toggle(),
            7 => self.requires_key = !self.requires_key,
            8 => self.enabled = !self.enabled,
            _ => {}
        }
    }

    pub fn display_value(&self, field: usize) -> String {
        match field {
            0 => self.name.clone(),
            1 => self.flavor.label().to_string(),
            2 => self.base_url.clone(),
            3 => self.api_key_env.clone(),
            4 => {
                if self.api_key.is_empty() {
                    String::new()
                } else {
                    let len = self.api_key.chars().count().min(28);
                    "•".repeat(len)
                }
            }
            5 => self.models.clone(),
            6 => self.tier.label().to_string(),
            7 => {
                if self.requires_key {
                    "sim".to_string()
                } else {
                    "não (local)".to_string()
                }
            }
            8 => {
                if self.enabled {
                    "sim".to_string()
                } else {
                    "não".to_string()
                }
            }
            _ => String::new(),
        }
    }
}

#[derive(Debug, Clone)]
pub enum Modal {
    None,
    Help,
    Onboarding {
        cursor: usize,
    },
    KeyInput {
        provider: String,
        input: String,
        reveal: bool,
        error: Option<String>,
    },
    /// Modelos obtidos diretamente da API via `/models`.
    ModelBrowser {
        cursor: usize,
    },
    ProviderPicker {
        cursor: usize,
    },
    ModelPicker {
        cursor: usize,
    },
    CustomModel {
        input: String,
    },
    Manager {
        cursor: usize,
    },
    Form(ProviderDraft),
    ConfirmDelete {
        name: String,
    },
    /// Lista os blocos de código da conversa para copiar ou salvar.
    CodePicker {
        cursor: usize,
    },
    /// Digitar o nome do arquivo ao salvar um bloco de código.
    CodeSave {
        index: usize,
        input: String,
    },
}

pub struct App {
    pub config: Config,
    pub config_path: PathBuf,
    pub messages: Vec<ChatEntry>,
    pub input: Vec<char>,
    pub cursor: usize,
    pub modal: Modal,
    pub should_quit: bool,
    pub streaming: bool,
    pub streaming_text: String,
    pub active: Option<usize>,
    pub model: String,
    pub scroll: usize,
    pub follow: bool,
    pub chat_len: usize,
    pub chat_view: usize,
    pub status: String,
    pub status_at: Option<Instant>,
    pub spinner: usize,
    pub fetched_models: Vec<String>,
    pub models_loading: bool,
    pub validating: bool,
    pending_key: Option<(String, String)>,
    tx: UnboundedSender<StreamEvent>,
    task: Option<JoinHandle<()>>,
}

impl App {
    pub fn new(config: Config, config_path: PathBuf) -> (Self, UnboundedReceiver<StreamEvent>) {
        let (tx, rx) = unbounded_channel();
        let mut app = Self {
            config,
            config_path,
            messages: Vec::new(),
            input: Vec::new(),
            cursor: 0,
            modal: Modal::None,
            should_quit: false,
            streaming: false,
            streaming_text: String::new(),
            active: None,
            model: String::new(),
            scroll: 0,
            follow: true,
            chat_len: 0,
            chat_view: 0,
            status: String::new(),
            status_at: None,
            spinner: 0,
            fetched_models: Vec::new(),
            models_loading: false,
            validating: false,
            pending_key: None,
            tx,
            task: None,
        };
        app.refresh_selection();
        if !app.config.onboarded {
            app.modal = Modal::Onboarding { cursor: 0 };
        }
        (app, rx)
    }

    pub fn active_provider(&self) -> Option<&Provider> {
        self.active
            .and_then(|index| self.config.providers.get(index))
    }

    pub fn enabled_providers(&self) -> Vec<usize> {
        self.config
            .providers
            .iter()
            .enumerate()
            .filter(|(_, p)| p.enabled)
            .map(|(i, _)| i)
            .collect()
    }

    fn refresh_selection(&mut self) {
        self.active = self
            .config
            .active
            .as_deref()
            .and_then(|name| self.config.providers.iter().position(|p| p.name == name));
        if let Some(provider) = self.active_provider() {
            self.model = self.config.model_for(provider).unwrap_or_default();
        } else {
            self.model.clear();
        }
    }

    pub fn set_status(&mut self, message: impl Into<String>) {
        self.status = message.into();
        self.status_at = Some(Instant::now());
    }

    fn note(&mut self, message: impl Into<String>) {
        self.messages.push(ChatEntry {
            role: Role::Note,
            content: message.into(),
            meta: String::new(),
        });
        self.follow = true;
    }

    fn persist(&mut self) {
        if let Err(error) = self.config.save(&self.config_path) {
            self.set_status(format!("erro ao salvar config: {error}"));
        }
    }

    pub fn visible_status(&self) -> Option<&str> {
        match self.status_at {
            Some(at) if at.elapsed() < Duration::from_secs(5) && !self.status.is_empty() => {
                Some(&self.status)
            }
            _ => None,
        }
    }

    fn request_quit(&mut self) {
        if let Some(task) = self.task.take() {
            task.abort();
        }
        self.config.save(&self.config_path).ok();
        self.should_quit = true;
    }

    pub fn on_tick(&mut self) {
        self.spinner = self.spinner.wrapping_add(1);
        if let Some(at) = self.status_at {
            if at.elapsed() >= Duration::from_secs(5) {
                self.status.clear();
                self.status_at = None;
            }
        }
    }

    pub fn on_stream(&mut self, event: StreamEvent) {
        if let StreamEvent::Models(result) = event {
            self.on_models(result);
            return;
        }
        // Eventos enfileirados de uma geração já finalizada/cancelada são ignorados.
        if !self.streaming {
            return;
        }
        match event {
            StreamEvent::Delta(text) => {
                self.streaming_text.push_str(&text);
                self.follow = true;
            }
            StreamEvent::Done => {
                self.finalize_assistant();
                self.streaming = false;
                self.task = None;
            }
            StreamEvent::Error(message) => {
                self.finalize_assistant();
                self.streaming = false;
                self.task = None;
                self.note(format!("erro: {message}"));
            }
            StreamEvent::Models(_) => {}
        }
    }

    fn finalize_assistant(&mut self) {
        let text = std::mem::take(&mut self.streaming_text);
        if text.trim().is_empty() {
            return;
        }
        let (provider, model) = match self.active_provider() {
            Some(provider) => (provider.name.clone(), self.model.clone()),
            None => (String::new(), String::new()),
        };
        let meta = if provider.is_empty() {
            String::new()
        } else {
            format!("{provider} · {model}")
        };
        self.messages.push(ChatEntry {
            role: Role::Assistant,
            content: text,
            meta,
        });
        self.follow = true;
    }

    fn cancel_stream(&mut self) {
        if !self.streaming {
            return;
        }
        if let Some(task) = self.task.take() {
            task.abort();
        }
        self.streaming = false;
        let text = std::mem::take(&mut self.streaming_text);
        if !text.trim().is_empty() {
            self.messages.push(ChatEntry {
                role: Role::Assistant,
                content: text,
                meta: "resposta interrompida".to_string(),
            });
        }
        self.note("geração cancelada (Esc)");
    }

    fn insert_char(&mut self, c: char) {
        self.input.insert(self.cursor, c);
        self.cursor += 1;
    }

    fn insert_str(&mut self, text: &str) {
        for c in text.chars() {
            let c = if c == '\n' || c == '\r' { ' ' } else { c };
            self.input.insert(self.cursor, c);
            self.cursor += 1;
        }
    }

    fn delete_word(&mut self) {
        while self.cursor > 0 && self.input[self.cursor - 1].is_whitespace() {
            self.input.remove(self.cursor - 1);
            self.cursor -= 1;
        }
        while self.cursor > 0 && !self.input[self.cursor - 1].is_whitespace() {
            self.input.remove(self.cursor - 1);
            self.cursor -= 1;
        }
    }

    fn set_active_index(&mut self, index: usize) {
        let Some(provider) = self.config.providers.get(index).cloned() else {
            return;
        };
        if !provider.enabled {
            self.set_status("provedor desabilitado (F2 para habilitar)");
            return;
        }
        let name = provider.name.clone();
        self.config.set_active(&name);
        self.active = Some(index);
        self.model = self.config.model_for(&provider).unwrap_or_default();
        if !provider.has_credentials() {
            self.set_status(format!(
                "{}: {}",
                provider.name,
                provider.missing_key_hint()
            ));
        } else {
            self.set_status(format!("provedor: {name}"));
        }
        self.persist();
    }

    fn set_model(&mut self, model: &str) {
        let model = model.trim();
        if model.is_empty() {
            self.set_status("modelo vazio");
            return;
        }
        let Some(provider) = self.active_provider() else {
            self.set_status("selecione um provedor primeiro");
            return;
        };
        let provider_name = provider.name.clone();
        self.config.set_model(&provider_name, model);
        self.model = model.to_string();
        self.persist();
        self.set_status(format!("modelo: {model}"));
    }

    fn finish_onboarding(&mut self) {
        self.config.onboarded = true;
        self.persist();
        self.modal = Modal::None;
    }

    fn open_key_input(&mut self, provider: &str) {
        self.modal = Modal::KeyInput {
            provider: provider.to_string(),
            input: String::new(),
            reveal: false,
            error: None,
        };
    }

    fn on_models(&mut self, result: std::result::Result<Vec<String>, String>) {
        if self.validating {
            self.validating = false;
            let pending = self.pending_key.take();
            match result {
                Ok(models) => {
                    if let Some((provider, key)) = pending {
                        self.apply_key(&provider, &key, Some(models.len()));
                    }
                }
                Err(message) => {
                    let (provider, input) = pending.unwrap_or_default();
                    self.modal = Modal::KeyInput {
                        provider,
                        input,
                        reveal: true,
                        error: Some(message),
                    };
                }
            }
            return;
        }
        if self.models_loading {
            self.models_loading = false;
            match result {
                Ok(models) => {
                    let cursor = models.iter().position(|m| m == &self.model).unwrap_or(0);
                    self.fetched_models = models;
                    self.modal = Modal::ModelBrowser { cursor };
                }
                Err(message) => self.note(format!("erro ao listar modelos: {message}")),
            }
        }
    }

    /// `/models`: lista os modelos da API do provedor ativo.
    fn start_models_fetch(&mut self) {
        if self.validating || self.models_loading {
            self.set_status("já existe uma busca em andamento");
            return;
        }
        let Some(provider) = self.active_provider().cloned() else {
            self.set_status("selecione um provedor primeiro");
            return;
        };
        if !provider.enabled {
            self.set_status("o provedor ativo está desabilitado (F2)");
            return;
        }
        if !provider.has_credentials() {
            self.set_status(format!(
                "{}: {}",
                provider.name,
                provider.missing_key_hint()
            ));
            let name = provider.name.clone();
            self.open_key_input(&name);
            return;
        }
        self.models_loading = true;
        self.set_status(format!("buscando modelos de {}…", provider.name));
        provider::spawn_models(provider, self.tx.clone());
    }

    /// Ctrl+K / `/connect`: se o provedor ativo está sem chave, vai direto ao campo;
    /// caso contrário, abre a lista para conectar outro provedor.
    fn open_connect_flow(&mut self) {
        if let Some(provider) = self.active_provider() {
            if !provider.has_credentials() {
                let name = provider.name.clone();
                self.open_key_input(&name);
                return;
            }
        }
        self.open_provider_picker();
    }

    /// Enter na tela de chave: testa a conexão antes de salvar.
    fn submit_key(&mut self, provider_name: &str, raw: &str, reveal: bool) {
        let key = normalize_key(raw);
        let Some(index) = self
            .config
            .providers
            .iter()
            .position(|p| p.name == provider_name)
        else {
            self.set_status("provedor não encontrado");
            self.modal = Modal::None;
            return;
        };
        if key.is_empty() {
            self.modal = Modal::KeyInput {
                provider: provider_name.to_string(),
                input: raw.to_string(),
                reveal,
                error: Some("a chave está vazia — cole ou digite novamente".to_string()),
            };
            return;
        }

        // Provedores locais sem exigência de chave não precisam de teste de conexão.
        if !self.config.providers[index].requires_key {
            self.apply_key(provider_name, &key, None);
            return;
        }

        let mut probe = self.config.providers[index].clone();
        probe.api_key = Some(key.to_string());
        probe.requires_key = true;
        self.validating = true;
        self.pending_key = Some((provider_name.to_string(), key.to_string()));
        self.modal = Modal::KeyInput {
            provider: provider_name.to_string(),
            input: raw.to_string(),
            reveal,
            error: None,
        };
        self.set_status(format!("testando conexão com {provider_name}…"));
        provider::spawn_models(probe, self.tx.clone());
    }

    /// Salva a chave (chamado após validação bem-sucedida ou quando não é exigida).
    fn apply_key(&mut self, provider_name: &str, raw: &str, model_count: Option<usize>) {
        let key = raw.trim();
        let Some(index) = self
            .config
            .providers
            .iter()
            .position(|p| p.name == provider_name)
        else {
            self.set_status("provedor não encontrado");
            self.modal = Modal::None;
            return;
        };

        let name = self.config.providers[index].name.clone();
        let provider = &mut self.config.providers[index];
        provider.api_key = Some(key.to_string());
        provider.requires_key = true;
        provider.enabled = true;

        let model = self
            .config
            .model_for(&self.config.providers[index])
            .unwrap_or_default();
        self.config.set_active(&name);
        self.active = Some(index);
        self.model = model;
        self.config.onboarded = true;
        self.persist();
        self.modal = Modal::None;
        let suffix = match model_count {
            Some(count) => format!(" — conexão ok, {count} modelos disponíveis"),
            None => " — envie uma mensagem para testar".to_string(),
        };
        self.set_status(format!("chave válida para {name}{suffix}"));
    }

    fn open_manager(&mut self) {
        let cursor = self
            .active
            .unwrap_or(0)
            .min(self.config.providers.len().saturating_sub(1));
        self.modal = Modal::Manager { cursor };
    }

    fn open_model_picker(&mut self) {
        let Some(provider) = self.active_provider() else {
            self.set_status("selecione um provedor primeiro");
            return;
        };
        if provider.models.is_empty() {
            self.modal = Modal::CustomModel {
                input: self.model.clone(),
            };
            return;
        }
        let cursor = provider
            .models
            .iter()
            .position(|m| m == &self.model)
            .unwrap_or(0);
        self.modal = Modal::ModelPicker { cursor };
    }

    fn open_provider_picker(&mut self) {
        let enabled = self.enabled_providers();
        if enabled.is_empty() {
            self.set_status("nenhum provedor habilitado (F2 para gerenciar)");
            return;
        }
        let cursor = self
            .active
            .and_then(|active| enabled.iter().position(|i| *i == active))
            .unwrap_or(0);
        self.modal = Modal::ProviderPicker { cursor };
    }

    /// Todos os blocos de código da conversa (usuário + IA + streaming),
    /// recalculados na hora — as mensagens mudam a cada resposta.
    pub fn code_blocks(&self) -> Vec<CodeBlock> {
        codes::from_conversation(&self.messages, &self.streaming_text)
    }

    /// Ctrl+Y: copia o bloco de código mais recente.
    pub(crate) fn copy_last_code(&mut self) {
        let blocks = self.code_blocks();
        if blocks.is_empty() {
            self.set_status("nenhum bloco de código na conversa — peça um código à IA");
            return;
        }
        let index = blocks.len() - 1;
        self.copy_code(index, &blocks);
    }

    /// Copia o bloco `index` para o clipboard, informando a rota usada.
    fn copy_code(&mut self, index: usize, blocks: &[CodeBlock]) {
        let Some(block) = blocks.get(index) else {
            self.set_status("esse código não existe mais");
            return;
        };
        let partial = if block.complete {
            ""
        } else {
            " (parcial — a resposta ainda está sendo gerada)"
        };
        let size = if block.line_count() == 1 {
            "1 linha".to_string()
        } else {
            format!("{} linhas", block.line_count())
        };
        match clipboard::copy_text(&block.code) {
            Ok(clipboard::CopiedVia::Clipboard) => {
                self.set_status(format!("código copiado · {size}{partial} — cole com Ctrl+V"))
            }
            Ok(clipboard::CopiedVia::Osc52) => self.set_status(format!(
                "código copiado (OSC 52) · {size}{partial} — se Ctrl+V não colar, use /salvar"
            )),
            Err(message) => self.set_status(format!("não consegui copiar: {message}")),
        }
    }

    pub(crate) fn open_code_picker(&mut self) {
        let blocks = self.code_blocks();
        if blocks.is_empty() {
            self.set_status("nenhum bloco de código na conversa — peça um código à IA");
            return;
        }
        // Começa no último: o caso mais comum é copiar o código que a IA
        // acabou de responder.
        let cursor = blocks.len().saturating_sub(1);
        self.modal = Modal::CodePicker { cursor };
    }

    pub(crate) fn open_code_save(&mut self, index: usize) {
        let blocks = self.code_blocks();
        let Some(block) = blocks.get(index) else {
            self.modal = Modal::None;
            return;
        };
        let input = block.default_filename(index + 1);
        self.modal = Modal::CodeSave { index, input };
    }

    /// Grava o bloco `index` em um arquivo — o código sai do chat e vira um
    /// arquivo normal, editável em qualquer editor na máquina do usuário.
    /// Devolve `true` quando o arquivo foi escrito.
    pub(crate) fn save_code(&mut self, index: usize, raw_path: &str) -> bool {
        let blocks = self.code_blocks();
        let Some(block) = blocks.get(index) else {
            self.set_status("esse código não existe mais");
            return false;
        };
        let path = PathBuf::from(raw_path.trim().trim_matches('"').trim());
        if path.as_os_str().is_empty() {
            self.set_status("informe o nome do arquivo — ex.: /salvar 2 pagina.html");
            return false;
        }
        match std::fs::write(&path, block.code.as_str()) {
            Ok(()) => {
                let shown = if path.is_absolute() {
                    path.clone()
                } else {
                    std::env::current_dir()
                        .map(|dir| dir.join(&path))
                        .unwrap_or_else(|_| path.clone())
                };
                let size = if block.line_count() == 1 {
                    "1 linha".to_string()
                } else {
                    format!("{} linhas", block.line_count())
                };
                self.set_status(format!(
                    "código salvo em {} · {size} — abra no seu editor",
                    shown.display()
                ));
                true
            }
            Err(error) => {
                self.set_status(format!("falha ao salvar {}: {error}", path.display()));
                false
            }
        }
    }

    fn export_chat(&mut self, path: Option<&str>) {
        if self.messages.is_empty() {
            self.set_status("nada para exportar ainda");
            return;
        }
        let default_name = {
            let secs = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0);
            format!("decom-ia-{secs}.md")
        };
        let path = path
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(default_name));
        let mut output = String::from("# Conversa decom-ia\n\n");
        for entry in &self.messages {
            let heading = match entry.role {
                Role::User => "## Você".to_string(),
                Role::Assistant => {
                    if entry.meta.is_empty() {
                        "## decom-ia".to_string()
                    } else {
                        format!("## decom-ia ({})", entry.meta)
                    }
                }
                Role::Note => "## Aviso".to_string(),
            };
            output.push_str(&heading);
            output.push_str("\n\n");
            output.push_str(entry.content.trim());
            output.push_str("\n\n");
        }
        match std::fs::write(&path, output)
            .with_context(|| format!("falha ao escrever {}", path.display()))
        {
            Ok(()) => self.set_status(format!("exportado para {}", path.display())),
            Err(error) => self.note(format!("{error:#}")),
        }
    }

    fn run_command(&mut self, input: &str) {
        let mut parts = input.splitn(2, char::is_whitespace);
        let command = parts.next().unwrap_or("").to_ascii_lowercase();
        let argument = parts.next().map(str::trim).unwrap_or("");
        match command.as_str() {
            "/help" | "/ajuda" | "/?" => self.modal = Modal::Help,
            "/new" | "/nova" | "/clear" | "/limpar" => {
                self.messages.clear();
                self.streaming_text.clear();
                self.scroll = 0;
                self.follow = true;
                self.set_status("nova conversa");
            }
            "/quit" | "/sair" => self.request_quit(),
            "/manage" | "/gerenciar" | "/providers"
                if argument.is_empty() && command != "/providers" =>
            {
                self.open_manager()
            }
            "/providers" | "/provedores" => {
                let lines: Vec<String> = self
                    .config
                    .providers
                    .iter()
                    .map(|p| {
                        let key = if p.has_credentials() {
                            "chave ok"
                        } else {
                            "sem chave"
                        };
                        let state = if p.enabled { "" } else { " [desabilitado]" };
                        format!(
                            "• {} — {} · {} · {}{}",
                            p.name,
                            p.flavor.label(),
                            p.tier.label(),
                            key,
                            state
                        )
                    })
                    .collect();
                self.note(format!("Provedores configurados:\n{}", lines.join("\n")));
            }
            "/provider" | "/provedor" => {
                if argument.is_empty() {
                    self.open_provider_picker();
                } else {
                    let wanted = argument.to_lowercase();
                    let found = self
                        .config
                        .providers
                        .iter()
                        .position(|p| p.name.to_lowercase() == wanted)
                        .or_else(|| {
                            self.config
                                .providers
                                .iter()
                                .position(|p| p.name.to_lowercase().contains(&wanted))
                        });
                    match found {
                        Some(index) => self.set_active_index(index),
                        None => self.set_status(format!("provedor não encontrado: {argument}")),
                    }
                }
            }
            "/connect" | "/conectar" | "/auth" | "/login" | "/key" | "/chave" => {
                if argument.is_empty() {
                    self.open_connect_flow();
                } else {
                    let wanted = argument.to_lowercase();
                    let found = self
                        .config
                        .providers
                        .iter()
                        .position(|p| p.name.to_lowercase() == wanted)
                        .or_else(|| {
                            self.config
                                .providers
                                .iter()
                                .position(|p| p.name.to_lowercase().contains(&wanted))
                        });
                    match found {
                        Some(index) => {
                            let name = self.config.providers[index].name.clone();
                            self.set_active_index(index);
                            self.open_key_input(&name);
                        }
                        None => self.set_status(format!("provedor não encontrado: {argument}")),
                    }
                }
            }
            "/model" | "/modelo" => {
                if argument.is_empty() {
                    self.open_model_picker();
                } else {
                    self.set_model(argument);
                }
            }
            "/models" | "/modelos" => self.start_models_fetch(),
            "/export" | "/exportar" => {
                let path = (!argument.is_empty()).then_some(argument);
                self.export_chat(path);
            }
            "/codigo" | "/codigos" | "/code" => self.open_code_picker(),
            "/copiar" | "/copy" => {
                let blocks = self.code_blocks();
                if blocks.is_empty() {
                    self.set_status("nenhum bloco de código na conversa — peça um código à IA");
                    return;
                }
                let index = match argument.parse::<usize>() {
                    Ok(n) if n >= 1 && n <= blocks.len() => n - 1,
                    Ok(_) => {
                        self.set_status(format!(
                            "não existe código nº {argument} — há {} na conversa",
                            blocks.len()
                        ));
                        return;
                    }
                    Err(_) => blocks.len() - 1,
                };
                self.copy_code(index, &blocks);
            }
            "/salvar" | "/save" => {
                let blocks = self.code_blocks();
                if blocks.is_empty() {
                    self.set_status("nenhum bloco de código na conversa — peça um código à IA");
                    return;
                }
                if argument.is_empty() {
                    // Sem argumento: salva o último bloco com nome sugerido.
                    let index = blocks.len() - 1;
                    let name = blocks[index].default_filename(index + 1);
                    self.save_code(index, &name);
                    return;
                }
                let mut parts = argument.splitn(2, char::is_whitespace);
                let first = parts.next().unwrap_or("").trim();
                let rest = parts.next().map(str::trim).unwrap_or("");
                match first.parse::<usize>() {
                    Ok(n) if n >= 1 && n <= blocks.len() => {
                        let name = if rest.is_empty() {
                            blocks[n - 1].default_filename(n)
                        } else {
                            rest.to_string()
                        };
                        self.save_code(n - 1, &name);
                    }
                    Ok(_) => {
                        self.set_status(format!(
                            "não existe código nº {first} — há {} na conversa",
                            blocks.len()
                        ));
                    }
                    // O primeiro argumento não é número: é o nome do arquivo
                    // para o bloco mais recente.
                    Err(_) => {
                        let index = blocks.len() - 1;
                        self.save_code(index, argument);
                    }
                }
            }
            "" => {}
            _ => self.set_status(format!("comando desconhecido: {command} (use /help)")),
        }
    }

    fn submit(&mut self) {
        if self.streaming {
            self.set_status("aguarde a resposta atual (Esc cancela)");
            return;
        }
        let text: String = self.input.iter().collect();
        let text = text.trim().to_string();
        if text.is_empty() {
            return;
        }
        self.input.clear();
        self.cursor = 0;

        if text.starts_with('/') {
            self.run_command(&text);
            return;
        }

        let Some(provider) = self.active_provider() else {
            self.note("nenhum provedor ativo — use Tab ou F2 para configurar");
            return;
        };
        if !provider.enabled {
            self.note("o provedor ativo está desabilitado (F2)");
            return;
        }
        if !provider.has_credentials() {
            self.note(format!(
                "chave de API ausente para '{}': {}",
                provider.name,
                provider.missing_key_hint()
            ));
            return;
        }
        if self.model.trim().is_empty() {
            self.note("nenhum modelo selecionado — use F3 para escolher");
            return;
        }

        let provider = provider.clone();
        let model = self.model.clone();
        let mut history = Vec::new();
        for entry in &self.messages {
            match entry.role {
                Role::User => history.push(ChatMessage {
                    role: ProviderRole::User,
                    content: entry.content.clone(),
                }),
                Role::Assistant => history.push(ChatMessage {
                    role: ProviderRole::Assistant,
                    content: entry.content.clone(),
                }),
                Role::Note => {}
            }
        }
        history.push(ChatMessage {
            role: ProviderRole::User,
            content: text.clone(),
        });

        self.messages.push(ChatEntry {
            role: Role::User,
            content: text,
            meta: String::new(),
        });
        self.streaming_text.clear();
        self.streaming = true;
        self.follow = true;
        self.scroll = 0;

        let request = provider::ChatRequest {
            provider,
            model,
            messages: history,
            system: self.config.system_prompt.clone(),
        };
        self.task = Some(provider::spawn_chat(request, self.tx.clone()));
    }

    fn apply_form(&mut self, draft: &ProviderDraft) -> std::result::Result<(), String> {
        let mut provider = draft.to_provider();
        if provider.name.is_empty() {
            return Err("o nome não pode ficar vazio".to_string());
        }
        if !provider.base_url.starts_with("http://") && !provider.base_url.starts_with("https://") {
            return Err("a Base URL deve começar com http:// ou https://".to_string());
        }

        match &draft.original {
            Some(original) => {
                if let Some(conflict) = self
                    .config
                    .providers
                    .iter()
                    .find(|p| &p.name != original && p.name == provider.name)
                {
                    return Err(format!("já existe um provedor chamado '{}'", conflict.name));
                }
                let Some(index) = self
                    .config
                    .providers
                    .iter()
                    .position(|p| &p.name == original)
                else {
                    return Err("provedor original não encontrado".to_string());
                };
                let was_active = self.config.active.as_deref() == Some(original.as_str());
                let saved_model = self.config.model_overrides.remove(original);
                if let Some(note) = self.config.providers[index].notes.clone() {
                    provider.notes = Some(note);
                }
                let renamed = provider.name != *original;
                self.config.providers[index] = provider.clone();
                if let Some(model) = saved_model {
                    self.config
                        .model_overrides
                        .insert(provider.name.clone(), model);
                }
                if was_active {
                    self.config.set_active(&provider.name);
                }
                if renamed && self.active == Some(index) {
                    self.set_status(format!("renomeado para {}", provider.name));
                }
            }
            None => {
                provider.name = self.config.unique_provider_name(&provider.name);
                self.config.providers.push(provider.clone());
                if self.config.active.is_none() && provider.enabled {
                    self.config.set_active(&provider.name);
                }
            }
        }
        self.config.normalize();
        self.refresh_selection();
        self.persist();
        Ok(())
    }

    fn delete_provider(&mut self, name: &str) {
        let Some(index) = self.config.providers.iter().position(|p| p.name == name) else {
            return;
        };
        if self.active == Some(index) && self.streaming {
            self.cancel_stream();
        }
        self.config.providers.remove(index);
        self.config.model_overrides.remove(name);
        if self.config.active.as_deref() == Some(name) {
            self.config.active = None;
        }
        self.config.normalize();
        self.refresh_selection();
        self.persist();
        self.set_status(format!("provedor '{name}' removido"));
    }

    fn toggle_provider(&mut self, index: usize) {
        let Some(provider) = self.config.providers.get_mut(index) else {
            return;
        };
        provider.enabled = !provider.enabled;
        let name = provider.name.clone();
        let enabled = provider.enabled;
        if !enabled && self.config.active.as_deref() == Some(name.as_str()) {
            self.config.active = None;
        }
        self.config.normalize();
        self.refresh_selection();
        self.persist();
        self.set_status(format!(
            "{} {}",
            name,
            if enabled {
                "habilitado"
            } else {
                "desabilitado"
            }
        ));
    }

    pub fn on_event(&mut self, event: Event) {
        match event {
            Event::Key(key) => {
                if key.kind == KeyEventKind::Release {
                    return;
                }
                self.on_key(key);
            }
            Event::Paste(text) => self.handle_paste(&text),
            Event::Resize(_, _) => {}
            _ => {}
        }
    }

    /// Insere texto colado no campo apropriado.
    fn handle_paste(&mut self, text: &str) {
        if matches!(self.modal, Modal::None) {
            self.insert_str(text);
            return;
        }
        match &mut self.modal {
            Modal::Form(draft) => draft.push_str(text),
            Modal::CustomModel { input } => {
                let clean: String = text.chars().filter(|c| !c.is_control()).collect();
                input.push_str(&clean);
            }
            Modal::KeyInput { input, .. } => {
                input.push_str(&normalize_key(text));
            }
            _ => {}
        }
    }

    /// Ctrl+V (e Shift+Insert quando o terminal não cola por conta própria).
    #[cfg(windows)]
    fn is_paste_shortcut(key: &KeyEvent) -> bool {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        let shift = key.modifiers.contains(KeyModifiers::SHIFT);
        match key.code {
            KeyCode::Char('v') | KeyCode::Char('V') => ctrl,
            KeyCode::Insert => shift,
            _ => false,
        }
    }

    fn on_key(&mut self, key: KeyEvent) {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);

        if key.code == KeyCode::Esc {
            if self.validating {
                self.validating = false;
                if let Some((provider, input)) = self.pending_key.take() {
                    self.modal = Modal::KeyInput {
                        provider,
                        input,
                        reveal: true,
                        error: None,
                    };
                }
                self.set_status("validação cancelada");
                return;
            }
            if self.streaming {
                self.cancel_stream();
                return;
            }
            if matches!(self.modal, Modal::Onboarding { .. }) {
                self.finish_onboarding();
                return;
            }
            if !matches!(self.modal, Modal::None) {
                self.modal = Modal::None;
                return;
            }
            if !self.input.is_empty() {
                self.input.clear();
                self.cursor = 0;
            }
            return;
        }

        if ctrl && matches!(key.code, KeyCode::Char('c') | KeyCode::Char('q')) {
            self.request_quit();
            return;
        }

        if self.validating {
            return;
        }

        // No Windows o crossterm não emite Event::Paste: a colagem chega como
        // teclas soltas, uma por vez. Lendo o clipboard direto, Ctrl+V e
        // Shift+Insert colam o texto inteiro de uma vez.
        #[cfg(windows)]
        if Self::is_paste_shortcut(&key) {
            match read_clipboard() {
                Some(text) => self.handle_paste(&text),
                None => self.set_status(
                    "não consegui ler o clipboard — use o menu Colar do terminal",
                ),
            }
            return;
        }

        if matches!(self.modal, Modal::None | Modal::Help) {
            match key.code {
                KeyCode::F(1) => {
                    self.modal = Modal::Help;
                    return;
                }
                KeyCode::F(2) => {
                    self.open_manager();
                    return;
                }
                KeyCode::F(3) => {
                    self.open_model_picker();
                    return;
                }
                _ => {}
            }
        }

        match std::mem::replace(&mut self.modal, Modal::None) {
            Modal::None => self.handle_chat_key(key),
            Modal::Help => {
                // Qualquer tecla fecha a ajuda (Esc também, tratado acima).
            }
            Modal::Onboarding { mut cursor } => match key.code {
                KeyCode::Up | KeyCode::Char('k') => {
                    cursor = cursor.saturating_sub(1);
                    self.modal = Modal::Onboarding { cursor };
                }
                KeyCode::Down | KeyCode::Char('j') => {
                    cursor = (cursor + 1).min(2);
                    self.modal = Modal::Onboarding { cursor };
                }
                KeyCode::Enter => {
                    self.config.onboarded = true;
                    self.persist();
                    match cursor {
                        0 => self.open_provider_picker(),
                        1 => {
                            let local = self
                                .config
                                .providers
                                .iter()
                                .position(|p| p.enabled && !p.requires_key);
                            match local {
                                Some(index) => {
                                    self.set_active_index(index);
                                    self.modal = Modal::None;
                                }
                                None => self.open_provider_picker(),
                            }
                        }
                        _ => self.modal = Modal::None,
                    }
                }
                KeyCode::Esc => self.finish_onboarding(),
                _ => self.modal = Modal::Onboarding { cursor },
            },
            Modal::KeyInput {
                provider,
                mut input,
                reveal,
                error,
            } => match key.code {
                KeyCode::Enter => self.submit_key(&provider, &input, reveal),
                KeyCode::Backspace => {
                    input.pop();
                    self.modal = Modal::KeyInput {
                        provider,
                        input,
                        reveal,
                        error,
                    };
                }
                KeyCode::Char('r') if ctrl => {
                    self.modal = Modal::KeyInput {
                        provider,
                        input,
                        reveal: !reveal,
                        error,
                    };
                }
                KeyCode::Char('u') if ctrl => {
                    self.modal = Modal::KeyInput {
                        provider,
                        input: String::new(),
                        reveal,
                        error,
                    };
                }
                KeyCode::Char(c) if !ctrl && !c.is_control() => {
                    input.push(c);
                    self.modal = Modal::KeyInput {
                        provider,
                        input,
                        reveal,
                        error: None,
                    };
                }
                _ => {
                    self.modal = Modal::KeyInput {
                        provider,
                        input,
                        reveal,
                        error,
                    };
                }
            },
            Modal::ModelBrowser { mut cursor } => {
                let total = self.fetched_models.len();
                match key.code {
                    KeyCode::Up | KeyCode::Char('k') => {
                        cursor = cursor.saturating_sub(1);
                        self.modal = Modal::ModelBrowser { cursor };
                    }
                    KeyCode::Down | KeyCode::Char('j') => {
                        cursor = (cursor + 1).min(total.saturating_sub(1));
                        self.modal = Modal::ModelBrowser { cursor };
                    }
                    KeyCode::Home => self.modal = Modal::ModelBrowser { cursor: 0 },
                    KeyCode::End => {
                        self.modal = Modal::ModelBrowser {
                            cursor: total.saturating_sub(1),
                        }
                    }
                    KeyCode::Enter => {
                        if let Some(model) = self.fetched_models.get(cursor).cloned() {
                            self.set_model(&model);
                        }
                    }
                    KeyCode::Char('c') => {
                        self.modal = Modal::CustomModel {
                            input: self.model.clone(),
                        };
                    }
                    KeyCode::Char('r') => {
                        self.modal = Modal::None;
                        self.start_models_fetch();
                    }
                    _ => self.modal = Modal::ModelBrowser { cursor },
                }
            }
            Modal::ProviderPicker { mut cursor } => {
                let enabled = self.enabled_providers();
                match key.code {
                    KeyCode::Up | KeyCode::Char('k') => {
                        cursor = cursor.saturating_sub(1);
                        self.modal = Modal::ProviderPicker { cursor };
                    }
                    KeyCode::Down | KeyCode::Char('j') => {
                        cursor = (cursor + 1).min(enabled.len().saturating_sub(1));
                        self.modal = Modal::ProviderPicker { cursor };
                    }
                    KeyCode::Home => {
                        self.modal = Modal::ProviderPicker { cursor: 0 };
                    }
                    KeyCode::End => {
                        self.modal = Modal::ProviderPicker {
                            cursor: enabled.len().saturating_sub(1),
                        };
                    }
                    KeyCode::Enter => {
                        if let Some(index) = enabled.get(cursor) {
                            let index = *index;
                            self.set_active_index(index);
                            let missing_key = self
                                .config
                                .providers
                                .get(index)
                                .map(|p| !p.has_credentials())
                                .unwrap_or(false);
                            if missing_key {
                                let name = self.config.providers[index].name.clone();
                                self.open_key_input(&name);
                            }
                        }
                    }
                    _ => {
                        self.modal = Modal::ProviderPicker { cursor };
                    }
                }
            }
            Modal::ModelPicker { mut cursor } => {
                let models = self
                    .active_provider()
                    .map(|p| p.models.clone())
                    .unwrap_or_default();
                match key.code {
                    KeyCode::Up | KeyCode::Char('k') => {
                        cursor = cursor.saturating_sub(1);
                        self.modal = Modal::ModelPicker { cursor };
                    }
                    KeyCode::Down | KeyCode::Char('j') => {
                        cursor = (cursor + 1).min(models.len().saturating_sub(1));
                        self.modal = Modal::ModelPicker { cursor };
                    }
                    KeyCode::Enter => {
                        if let Some(model) = models.get(cursor) {
                            self.set_model(model);
                        }
                    }
                    KeyCode::Char('c') => {
                        self.modal = Modal::CustomModel {
                            input: self.model.clone(),
                        };
                    }
                    _ => {
                        self.modal = Modal::ModelPicker { cursor };
                    }
                }
            }
            Modal::CustomModel { mut input } => match key.code {
                KeyCode::Enter => {
                    if !input.trim().is_empty() {
                        self.set_model(&input);
                    }
                }
                KeyCode::Backspace => {
                    input.pop();
                    self.modal = Modal::CustomModel { input };
                }
                KeyCode::Char(c) if !ctrl => {
                    input.push(c);
                    self.modal = Modal::CustomModel { input };
                }
                _ => {
                    self.modal = Modal::CustomModel { input };
                }
            },
            Modal::Manager { mut cursor } => {
                let total = self.config.providers.len();
                match key.code {
                    KeyCode::Up | KeyCode::Char('k') => {
                        cursor = cursor.saturating_sub(1);
                        self.modal = Modal::Manager { cursor };
                    }
                    KeyCode::Down | KeyCode::Char('j') => {
                        cursor = (cursor + 1).min(total.saturating_sub(1));
                        self.modal = Modal::Manager { cursor };
                    }
                    KeyCode::Char('a') => {
                        self.modal = Modal::Form(ProviderDraft::blank());
                    }
                    KeyCode::Char('e') => {
                        if let Some(provider) = self.config.providers.get(cursor) {
                            self.modal = Modal::Form(ProviderDraft::from_provider(provider));
                        } else {
                            self.modal = Modal::Manager { cursor };
                        }
                    }
                    KeyCode::Char('d') => {
                        if let Some(provider) = self.config.providers.get(cursor) {
                            self.modal = Modal::ConfirmDelete {
                                name: provider.name.clone(),
                            };
                        } else {
                            self.modal = Modal::Manager { cursor };
                        }
                    }
                    KeyCode::Char('c') => {
                        if let Some(provider) = self.config.providers.get(cursor) {
                            let name = provider.name.clone();
                            self.open_key_input(&name);
                        } else {
                            self.modal = Modal::Manager { cursor };
                        }
                    }
                    KeyCode::Char(' ') => {
                        self.toggle_provider(cursor);
                        self.modal = Modal::Manager { cursor };
                    }
                    KeyCode::Enter => {
                        self.set_active_index(cursor);
                        self.modal = Modal::Manager { cursor };
                    }
                    KeyCode::Char('q') => {}
                    _ => {
                        self.modal = Modal::Manager { cursor };
                    }
                }
            }
            Modal::CodePicker { mut cursor } => {
                let total = self.code_blocks().len();
                match key.code {
                    KeyCode::Up | KeyCode::Char('k') => {
                        cursor = cursor.saturating_sub(1);
                        self.modal = Modal::CodePicker { cursor };
                    }
                    KeyCode::Down | KeyCode::Char('j') => {
                        cursor = (cursor + 1).min(total.saturating_sub(1));
                        self.modal = Modal::CodePicker { cursor };
                    }
                    KeyCode::Home => self.modal = Modal::CodePicker { cursor: 0 },
                    KeyCode::End => {
                        self.modal = Modal::CodePicker {
                            cursor: total.saturating_sub(1),
                        }
                    }
                    KeyCode::Enter | KeyCode::Char('c') => {
                        let blocks = self.code_blocks();
                        self.copy_code(cursor, &blocks);
                        self.modal = Modal::CodePicker { cursor };
                    }
                    KeyCode::Char('s') => self.open_code_save(cursor),
                    _ => self.modal = Modal::CodePicker { cursor },
                }
            }
            Modal::CodeSave { index, mut input } => match key.code {
                KeyCode::Enter => {
                    let path = input.trim().to_string();
                    if self.save_code(index, &path) {
                        self.modal = Modal::None;
                    } else {
                        self.modal = Modal::CodeSave { index, input };
                    }
                }
                KeyCode::Backspace => {
                    input.pop();
                    self.modal = Modal::CodeSave { index, input };
                }
                KeyCode::Char(c) if !ctrl && !c.is_control() => {
                    input.push(c);
                    self.modal = Modal::CodeSave { index, input };
                }
                _ => self.modal = Modal::CodeSave { index, input },
            },
            Modal::Form(draft) => self.handle_form_key(draft, key),
            Modal::ConfirmDelete { name } => match key.code {
                KeyCode::Char('y')
                | KeyCode::Char('Y')
                | KeyCode::Char('s')
                | KeyCode::Char('S')
                | KeyCode::Enter => self.delete_provider(&name),
                KeyCode::Char('n') | KeyCode::Char('N') => {
                    self.modal = Modal::Manager { cursor: 0 };
                }
                _ => {
                    self.modal = Modal::ConfirmDelete { name };
                }
            },
        }
    }

    fn handle_form_key(&mut self, mut draft: ProviderDraft, key: KeyEvent) {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        match key.code {
            KeyCode::Esc => {
                self.modal = Modal::Manager {
                    cursor: self.active.unwrap_or(0),
                };
                self.set_status("edição cancelada");
            }
            KeyCode::Enter => match self.apply_form(&draft) {
                Ok(()) => {
                    self.set_status("provedor salvo");
                    self.modal = Modal::Manager {
                        cursor: self.active.unwrap_or(0),
                    };
                }
                Err(message) => {
                    self.set_status(message);
                    self.modal = Modal::Form(draft);
                }
            },
            KeyCode::Tab => {
                draft.focus = (draft.focus + 1) % ProviderDraft::count();
                self.modal = Modal::Form(draft);
            }
            KeyCode::BackTab => {
                draft.focus = (draft.focus + ProviderDraft::count() - 1) % ProviderDraft::count();
                self.modal = Modal::Form(draft);
            }
            KeyCode::Left => {
                if ProviderDraft::is_toggle(draft.focus) {
                    draft.adjust(false);
                }
                self.modal = Modal::Form(draft);
            }
            KeyCode::Right => {
                if ProviderDraft::is_toggle(draft.focus) {
                    draft.adjust(true);
                }
                self.modal = Modal::Form(draft);
            }
            KeyCode::Backspace => {
                draft.backspace();
                self.modal = Modal::Form(draft);
            }
            KeyCode::Char(c) if !ctrl => {
                if ProviderDraft::is_toggle(draft.focus) {
                    if c == ' ' {
                        draft.adjust(true);
                    }
                } else {
                    draft.push_char(c);
                }
                self.modal = Modal::Form(draft);
            }
            _ => self.modal = Modal::Form(draft),
        }
    }

    fn handle_chat_key(&mut self, key: KeyEvent) {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        match key.code {
            KeyCode::Enter => self.submit(),
            KeyCode::Tab => self.open_provider_picker(),
            KeyCode::Backspace => {
                if self.cursor > 0 {
                    self.input.remove(self.cursor - 1);
                    self.cursor -= 1;
                }
            }
            KeyCode::Delete => {
                if self.cursor < self.input.len() {
                    self.input.remove(self.cursor);
                }
            }
            KeyCode::Left => self.cursor = self.cursor.saturating_sub(1),
            KeyCode::Right => self.cursor = (self.cursor + 1).min(self.input.len()),
            KeyCode::Home => self.cursor = 0,
            KeyCode::End => self.cursor = self.input.len(),
            KeyCode::Up => {
                self.follow = false;
                self.scroll = self.scroll.saturating_sub(3);
            }
            KeyCode::Down => {
                self.scroll = self.scroll.saturating_add(3);
                self.clamp_scroll();
            }
            KeyCode::PageUp => {
                self.follow = false;
                let step = self.chat_view.max(1);
                self.scroll = self.scroll.saturating_sub(step);
            }
            KeyCode::PageDown => {
                let step = self.chat_view.max(1);
                self.scroll = self.scroll.saturating_add(step);
                self.clamp_scroll();
            }
            KeyCode::Char('n') if ctrl => {
                self.run_command("/new");
            }
            KeyCode::Char('e') if ctrl => {
                self.export_chat(None);
            }
            KeyCode::Char('y') if ctrl => {
                self.copy_last_code();
            }
            KeyCode::Char('g') if ctrl => {
                self.open_code_picker();
            }
            KeyCode::Char('p') if ctrl => {
                self.open_provider_picker();
            }
            KeyCode::Char('k') if ctrl => {
                self.open_connect_flow();
            }
            KeyCode::Char('w') if ctrl => {
                self.delete_word();
            }
            KeyCode::Char('u') if ctrl => {
                self.input.clear();
                self.cursor = 0;
            }
            KeyCode::Char('l') if ctrl => {
                self.follow = true;
                self.scroll = 0;
            }
            KeyCode::Char(c) if !ctrl => self.insert_char(c),
            _ => {}
        }
    }

    fn clamp_scroll(&mut self) {
        let max = self.chat_len.saturating_sub(self.chat_view);
        if self.scroll >= max {
            self.scroll = max;
            self.follow = true;
        }
    }
}

/// Lê eventos do terminal numa thread própria.
///
/// O console do Windows entrega cada caractere colado como um evento de tecla
/// separado e a leitura custa uma chamada por registro. Lendo tudo que está na
/// fila de uma vez, antes de redesenhar, colagens longas chegam inteiras.
fn spawn_input_events() -> UnboundedReceiver<Event> {
    let (tx, rx) = unbounded_channel();
    std::thread::spawn(move || loop {
        if !event::poll(Duration::from_millis(100)).unwrap_or(false) {
            continue;
        }
        loop {
            match event::read() {
                Ok(event) => {
                    if tx.send(event).is_err() {
                        return;
                    }
                }
                Err(_) => return,
            }
            if !event::poll(Duration::ZERO).unwrap_or(false) {
                break;
            }
        }
    });
    rx
}

/// Lê o texto do clipboard do Windows.
///
/// O clipboard é um recurso compartilhado: se outro programa o mantiver
/// aberto por um instante (o próprio terminal, gerenciadores de área de
/// transferência, RDP), a tentativa de abrir falha. Repetir por até ~1,5 s
/// elimina quase todos esses falsos negativos ao colar a chave com Ctrl+V.
#[cfg(windows)]
fn read_clipboard() -> Option<String> {
    let mut clipboard = None;
    for attempt in 0..12 {
        match arboard::Clipboard::new() {
            Ok(clip) => {
                clipboard = Some(clip);
                break;
            }
            Err(_) if attempt + 1 < 12 => std::thread::sleep(Duration::from_millis(125)),
            Err(_) => break,
        }
    }
    let text = clipboard?.get_text().ok()?;
    let text = text.trim();
    if text.is_empty() {
        None
    } else {
        Some(text.to_string())
    }
}

/// Limpa o texto de uma chave de API: remove espaços, caracteres de controle,
/// espaços não separáveis e caracteres invisíveis que sobrevivem a cópias de
/// páginas web, além de aspas que vêm junto quando a cópia inclui a formatação.
fn normalize_key(raw: &str) -> String {
    let clean: String = raw
        .chars()
        .filter(|c| {
            !c.is_control()
                && !c.is_whitespace()
                && !matches!(*c, '\u{a0}' | '\u{200b}'..='\u{200f}' | '\u{feff}')
        })
        .collect();
    clean
        .trim_matches(|c| c == '"' || c == '\'')
        .to_string()
}

pub async fn run<B: Backend>(
    terminal: &mut Terminal<B>,
    app: &mut App,
    mut rx: UnboundedReceiver<StreamEvent>,
) -> Result<()> {
    let mut events = spawn_input_events();
    let mut tick = tokio::time::interval(Duration::from_millis(90));
    tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);

    while !app.should_quit {
        // PTY degenerado (0 colunas ou 0 linhas — o caso de um `script` sem
        // tamanho definido) faz o ratatui entrar em pânico ao desenhar num
        // buffer 0x0. Terminal de verdade nunca tem tamanho zero: enquanto
        // isso ocorrer, apenas não desenha (o laço continua vivo).
        let size_ok = terminal
            .size()
            .map(|size| size.width > 0 && size.height > 0)
            .unwrap_or(false);
        if size_ok {
            terminal.draw(|frame| ui::draw(frame, app))?;
        }

        tokio::select! {
            _ = tick.tick() => app.on_tick(),
            maybe_event = events.recv() => {
                if let Some(event) = maybe_event {
                    app.on_event(event);
                    // Aplica o resto da fila sem redesenhar entre os eventos.
                    for _ in 0..2048 {
                        match events.try_recv() {
                            Ok(event) => app.on_event(event),
                            Err(_) => break,
                        }
                    }
                }
            }
            maybe_message = rx.recv() => {
                if let Some(message) = maybe_message {
                    app.on_stream(message);
                }
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod normalize_key_tests {
    use super::*;

    #[test]
    fn normalize_key_strips_noise() {
        assert_eq!(normalize_key(" gsk_ABC123 "), "gsk_ABC123");
        assert_eq!(normalize_key("gsk_ABC\u{200b}123"), "gsk_ABC123");
        assert_eq!(normalize_key("\u{a0}AIzaSy ABC\u{feff}"), "AIzaSyABC");
        assert_eq!(normalize_key("\"sk-proj-A1B2\""), "sk-proj-A1B2");
        assert_eq!(normalize_key("'sk-A1B2'\r\n"), "sk-A1B2");
        // Chaves legítimas não contêm aspas no meio: elas são preservadas.
        assert_eq!(normalize_key("ab\"cd"), "ab\"cd");
        assert_eq!(normalize_key(""), "");
    }
}
