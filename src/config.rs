use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Classificação comercial do provedor, exibida na interface.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Tier {
    Free,
    Paid,
}

impl Tier {
    pub fn label(self) -> &'static str {
        match self {
            Tier::Free => "GRÁTIS",
            Tier::Paid => "PAGO",
        }
    }

    pub fn toggle(self) -> Self {
        match self {
            Tier::Free => Tier::Paid,
            Tier::Paid => Tier::Free,
        }
    }
}

/// Formato da API usado pelo provedor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ApiFlavor {
    /// /chat/completions (OpenAI, Groq, OpenRouter, Mistral, DeepSeek, Ollama, llamafile, fireworks...)
    Openai,
    /// /messages (Anthropic)
    Anthropic,
    /// :streamGenerateContent (Google Gemini)
    Gemini,
}

impl ApiFlavor {
    pub fn label(self) -> &'static str {
        match self {
            ApiFlavor::Openai => "openai",
            ApiFlavor::Anthropic => "anthropic",
            ApiFlavor::Gemini => "gemini",
        }
    }

    pub fn cycle(self, forward: bool) -> Self {
        const ORDER: [ApiFlavor; 3] = [ApiFlavor::Openai, ApiFlavor::Anthropic, ApiFlavor::Gemini];
        let idx = ORDER.iter().position(|f| *f == self).unwrap_or(0);
        let next = if forward {
            (idx + 1) % ORDER.len()
        } else {
            (idx + ORDER.len() - 1) % ORDER.len()
        };
        ORDER[next]
    }
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Provider {
    pub name: String,
    pub flavor: ApiFlavor,
    pub base_url: String,
    /// Chave literal (evite; prefira `api_key_env`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub api_key: Option<String>,
    /// Nome da variável de ambiente que contém a chave.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub api_key_env: Option<String>,
    #[serde(default)]
    pub models: Vec<String>,
    pub tier: Tier,
    /// Alguns provedores locais (ex.: Ollama) não exigem chave.
    /// Alguns provedores locais (ex.: llamafile) não exigem chave.
    #[serde(default = "default_true")]
    pub requires_key: bool,
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
}

impl Provider {
    /// A chave digitada no app tem prioridade; `api_key_env` serve de fallback.
    pub fn resolve_key(&self) -> Option<String> {
        if let Some(key) = self
            .api_key
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
        {
            return Some(key.to_string());
        }
        let env_name = self.api_key_env.as_deref().map(str::trim)?;
        if env_name.is_empty() {
            return None;
        }
        std::env::var(env_name)
            .ok()
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty())
    }

    pub fn has_credentials(&self) -> bool {
        !self.requires_key || self.resolve_key().is_some()
    }

    pub fn missing_key_hint(&self) -> String {
        if let Some(env_name) = self.api_key_env.as_deref().filter(|s| !s.trim().is_empty()) {
            format!(
                "defina a variável {} ou edite a chave (F2)",
                env_name.trim()
            )
        } else {
            "configure a chave em F2 (ou api_key_env)".to_string()
        }
    }
}

fn provider(
    name: &str,
    flavor: ApiFlavor,
    base_url: &str,
    tier: Tier,
    api_key_env: Option<&str>,
    models: &[&str],
) -> Provider {
    Provider {
        name: name.to_string(),
        flavor,
        base_url: base_url.to_string(),
        api_key: None,
        api_key_env: api_key_env.map(str::to_string),
        models: models.iter().map(|m| m.to_string()).collect(),
        tier,
        requires_key: api_key_env.is_some(),
        enabled: true,
        notes: None,
    }
}

/// Provedores pré-configurados. O usuário pode editar, desabilitar ou adicionar outros.
pub fn default_providers() -> Vec<Provider> {
    vec![

        provider(
            "Ollama (local)",
            ApiFlavor::Openai,
            "http://localhost:11434/v1",
            Tier::Free,
            None,
            &["llama3.2", "qwen2.5", "mistral"],
        )
        .with_note("Roda na sua máquina, sem custo e sem chave. Inicie com `ollama serve`."),

        provider(
            "llamafile (local)",
            ApiFlavor::Openai,
            "http://localhost:8080/v1",
            Tier::Free,
            None,
            &["Qwen3.gguf", "LFM2.5.gguf", "Qwen2.gguf"],
        )
        .with_note("Roda na sua máquina, sem custo e sem chave. Inicie com `llamafile serve`."),

        provider(
            "OpenRouter",
            ApiFlavor::Openai,
            "https://openrouter.ai/api/v1",
            Tier::Free,
            Some("OPENROUTER_API_KEY"),
            &[
                "nvidia/nemotron-3-ultra-550b-a55b:free",
                "google/gemma-4-31b-it:free",
            ],
        )
        .with_note("Modelos ':free' não custam nada; também dá acesso a modelos pagos."),

        provider(
            "Google Gemini",
            ApiFlavor::Gemini,
            "https://generativelanguage.googleapis.com/v1beta",
            Tier::Free,
            Some("GEMINI_API_KEY"),
            &["gemini-4-hydrogen", "gemini-1.5-flash", "gemini-1.5-pro"],
        )
        .with_note("Camada gratuita disponível no Google AI Studio."),

        provider(
            "Fireworks",
            ApiFlavor::Openai,
            "https://api.fireworks.ai/inference/v1",
            Tier::Free,
            Some("FIREWORKS_API_KEY"),
            &["accounts/fireworks/models/qwen4-max", "accounts/fireworks/models/codegemma-2b"],
        )
        .with_note("Inferência extremamente rápida, com camada gratuita."),

        provider(
            "Cline",
            ApiFlavor::Openai,
            "https://api.cline.bot/api/v1",
            Tier::Free,
            Some("CLINE_API_KEY"),
            &[
                "minimax/minimax-m2.5",
                "anthropic/claude-sonnet-4-6",
                "deepseek/deepseek-chat",
            ],
        )
        .with_note("Plano gratuito generoso e respostas muito rápidas."),

        provider(
            "Groq",
            ApiFlavor::Openai,
            "https://api.groq.com/openai/v1",
            Tier::Free,
            Some("GROQ_API_KEY"),
            &[
                "llama-3.3-70b-versatile",
                "llama-3.1-8b-instant",
                "gemma2-9b-it",
            ],
        )
        .with_note("Plano gratuito generoso e respostas muito rápidas."),

        provider(
            "Mistral",
            ApiFlavor::Openai,
            "https://api.mistral.ai/v1",
            Tier::Free,
            Some("MISTRAL_API_KEY"),
            &["mistral-small-latest", "open-mistral-nemo"],
        )
        .with_note("Camada gratuita para testes."),

        provider(
            "OpenAI",
            ApiFlavor::Openai,
            "https://api.openai.com/v1",
            Tier::Paid,
            Some("OPENAI_API_KEY"),
            &["gpt-4o-mini", "gpt-4o", "o3-mini"],
        ),

        provider(
            "Anthropic",
            ApiFlavor::Anthropic,
            "https://api.anthropic.com/v1",
            Tier::Paid,
            Some("ANTHROPIC_API_KEY"),
            &["claude-sonnet-4-5", "claude-haiku-4-5"],
        ),

        provider(
            "DeepSeek",
            ApiFlavor::Openai,
            "https://api.deepseek.com/v1",
            Tier::Paid,
            Some("DEEPSEEK_API_KEY"),
            &["deepseek-chat", "deepseek-reasoner"],
        ),

        provider(
            "Z.ai GLM-5",
            ApiFlavor::Openai,
            "https://api.z.ai/api/paas/v4",
            Tier::Paid,
            Some("GLM_API_KEY"),
            &["glm-5.4", "glm-5.3-flash"],
        ),
    ]
}

impl Provider {
    fn with_note(mut self, note: &str) -> Self {
        self.notes = Some(note.to_string());
        self
    }
}

fn default_system_prompt() -> String {
    "Você é um assistente útil, direto e preciso. Responda em português do Brasil, \
     a menos que o usuário peça outro idioma."
        .to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    #[serde(default = "default_system_prompt")]
    pub system_prompt: String,
    /// Se o usuário já viu a tela inicial de configuração.
    #[serde(default)]
    pub onboarded: bool,
    /// Nome do provedor ativo.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active: Option<String>,
    /// Modelo escolhido por provedor (nome -> modelo).
    #[serde(default)]
    pub model_overrides: BTreeMap<String, String>,
    #[serde(default)]
    pub providers: Vec<Provider>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            system_prompt: default_system_prompt(),
            onboarded: false,
            active: None,
            model_overrides: BTreeMap::new(),
            providers: default_providers(),
        }
    }
}

pub fn config_path() -> PathBuf {
    if let Some(path) = std::env::var_os("DECOMIA_CONFIG") {
        if !path.is_empty() {
            return PathBuf::from(path);
        }
    }
    dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("decom-ia")
        .join("config.toml")
}

impl Config {
    /// Carrega o arquivo ou cria um novo com os presets.
    pub fn load(path: &Path) -> Result<Self> {
        if !path.exists() {
            let mut config = Config::default();
            config.normalize();
            config.save(path)?;
            return Ok(config);
        }
        let raw = std::fs::read_to_string(path)
            .with_context(|| format!("não foi possível ler {}", path.display()))?;
        let mut config: Config = toml::from_str(&raw)
            .with_context(|| format!("configuração inválida em {}", path.display()))?;
        config.normalize();
        Ok(config)
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)
                    .with_context(|| format!("não foi possível criar {}", parent.display()))?;
            }
        }
        let body = toml::to_string_pretty(self).context("falha ao serializar config")?;
        let header = "# decom-ia — configuração\n\
                      # Dica: use api_key_env = \"MINHA_CHAVE\" em vez de colar a chave aqui.\n\
                      # Edite este arquivo ou use a tela de gerenciamento (F2) dentro do app.\n\n";
        std::fs::write(path, format!("{header}{body}"))
            .with_context(|| format!("não foi possível escrever {}", path.display()))?;
        // O arquivo pode conter chaves literais: restringe o acesso no Unix.
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600));
        }
        Ok(())
    }

    /// Corrige inconsistências após edição manual do arquivo.
    pub fn normalize(&mut self) {
        if self.providers.is_empty() {
            self.providers = default_providers();
        }
        self.providers.retain(|p| !p.name.trim().is_empty());
        for provider in &mut self.providers {
            provider.name = provider.name.trim().to_string();
            provider.base_url = provider.base_url.trim().trim_end_matches('/').to_string();
            provider.models.retain(|m| !m.trim().is_empty());
            for model in &mut provider.models {
                *model = model.trim().to_string();
            }
        }
        if self.system_prompt.trim().is_empty() {
            self.system_prompt = default_system_prompt();
        }
        let active_ok = self
            .active
            .as_deref()
            .map(|name| self.providers.iter().any(|p| p.name == name && p.enabled))
            .unwrap_or(false);
        if !active_ok {
            self.active = self
                .providers
                .iter()
                .find(|p| p.enabled && p.has_credentials())
                .or_else(|| self.providers.iter().find(|p| p.enabled))
                .map(|p| p.name.clone());
        }
        self.model_overrides
            .retain(|name, _| self.providers.iter().any(|p| &p.name == name));
    }

    #[cfg(test)]
    pub fn active_provider(&self) -> Option<&Provider> {
        let name = self.active.as_deref()?;
        self.providers.iter().find(|p| p.name == name)
    }

    pub fn model_for(&self, provider: &Provider) -> Option<String> {
        if let Some(model) = self.model_overrides.get(&provider.name) {
            if !model.trim().is_empty() {
                return Some(model.clone());
            }
        }
        provider.models.first().cloned()
    }

    pub fn set_active(&mut self, name: &str) {
        self.active = Some(name.to_string());
    }

    pub fn set_model(&mut self, provider_name: &str, model: &str) {
        self.model_overrides
            .insert(provider_name.to_string(), model.trim().to_string());
    }

    pub fn unique_provider_name(&self, desired: &str) -> String {
        let desired = desired.trim();
        let base = if desired.is_empty() {
            "novo provedor"
        } else {
            desired
        };
        if !self.providers.iter().any(|p| p.name == base) {
            return base.to_string();
        }
        for n in 2.. {
            let candidate = format!("{base} ({n})");
            if !self.providers.iter().any(|p| p.name == candidate) {
                return candidate;
            }
        }
        unreachable!()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preset_names_and_urls_are_unique() {
        let providers = default_providers();
        let mut names: Vec<_> = providers.iter().map(|p| p.name.clone()).collect();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), providers.len());

        for provider in &providers {
            assert!(provider.base_url.starts_with("http"), "{}", provider.name);
            assert!(!provider.models.is_empty(), "{}", provider.name);
        }
        assert!(providers.iter().any(|p| p.tier == Tier::Free));
        assert!(providers.iter().any(|p| p.tier == Tier::Paid));
    }

    #[test]
    fn normalize_selects_a_valid_active_provider() {
        let mut config = Config {
            active: Some("não existe".into()),
            ..Default::default()
        };
        config.providers[0].enabled = false;
        config.normalize();
        let active = config.active_provider().expect("active provider");
        assert!(active.enabled);
    }

    #[test]
    fn literal_key_takes_precedence_over_env() {
        let mut provider = default_providers().remove(1);
        provider.api_key = Some("chave-literal".to_string());
        provider.api_key_env = Some("DECOMIA_TEST_KEY_PRECEDENCE".to_string());
        std::env::set_var("DECOMIA_TEST_KEY_PRECEDENCE", "chave-env");
        assert_eq!(provider.resolve_key().as_deref(), Some("chave-literal"));
        std::env::remove_var("DECOMIA_TEST_KEY_PRECEDENCE");
    }

    #[test]
    fn unique_name_suffixes_duplicates() {
        let config = Config::default();
        assert_eq!(config.unique_provider_name("OpenAI"), "OpenAI (2)");
        assert_eq!(config.unique_provider_name("Inédito"), "Inédito");
    }

    #[test]
    fn round_trip_toml() {
        let config = Config::default();
        let text = toml::to_string_pretty(&config).unwrap();
        let parsed: Config = toml::from_str(&text).unwrap();
        assert_eq!(parsed.providers.len(), config.providers.len());
        assert_eq!(parsed.system_prompt, config.system_prompt);
    }
}
