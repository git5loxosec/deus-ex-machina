use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct AgentConfig {
    pub mode: String,
    pub active_profile: String,
    pub web_port: u16,
}

impl Default for AgentConfig {
    fn default() -> Self {
        Self {
            mode: "fallback".to_string(),
            active_profile: "terminal".to_string(),
            web_port: 8080,
        }
    }
}

#[derive(Debug, Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct ProviderConfig {
    pub enabled: bool,
    pub api_key: String,
    pub model: String,
    pub endpoint: String,
}

#[derive(Debug, Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct ProvidersConfig {
    pub huggingface: Option<ProviderConfig>,
    pub openrouter: Option<ProviderConfig>,
    pub nvidia: Option<ProviderConfig>,
    pub gemini: Option<ProviderConfig>,
    pub deepseek: Option<ProviderConfig>,
    pub mimo: Option<ProviderConfig>,
    pub openai: Option<ProviderConfig>,
    pub local: Option<ProviderConfig>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct Config {
    pub agent: AgentConfig,
    pub providers: Option<ProvidersConfig>,
    pub gemini: Option<ProviderConfig>,
    pub deepseek: Option<ProviderConfig>,
    pub mimo: Option<ProviderConfig>,
    pub openai: Option<ProviderConfig>,
    pub local: Option<ProviderConfig>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            agent: AgentConfig::default(),
            providers: Some(ProvidersConfig {
                huggingface: Some(ProviderConfig {
                    enabled: false,
                    api_key: String::new(),
                    model: crate::gateway_policy::PREFERRED_MODEL.to_string(),
                    endpoint: crate::gateway_policy::HF_ENDPOINT.to_string(),
                }),
                openrouter: Some(ProviderConfig {
                    enabled: false,
                    api_key: String::new(),
                    model: "auto".into(),
                    endpoint: crate::gateway::API.into(),
                }),
                nvidia: Some(ProviderConfig {
                    enabled: false,
                    api_key: String::new(),
                    model: String::new(),
                    endpoint: "https://integrate.api.nvidia.com/v1".into(),
                }),
                gemini: Some(ProviderConfig {
                    enabled: true,
                    api_key: "".to_string(),
                    model: "gemini-3.5-flash-lite".to_string(),
                    endpoint: "https://generativelanguage.googleapis.com/v1beta/models".to_string(),
                }),
                deepseek: Some(ProviderConfig {
                    enabled: false,
                    api_key: "".to_string(),
                    model: "deepseek-reasoner".to_string(),
                    endpoint: "https://api.deepseek.com/v1".to_string(),
                }),
                mimo: Some(ProviderConfig {
                    enabled: false,
                    api_key: "".to_string(),
                    model: "mimo-v2.6-pro".to_string(),
                    endpoint: "https://api.xiaomimimo.com/v1".to_string(),
                }),
                openai: Some(ProviderConfig {
                    enabled: false,
                    api_key: "".to_string(),
                    model: "gpt-4o-mini".to_string(),
                    endpoint: "https://api.openai.com/v1".to_string(),
                }),
                local: Some(ProviderConfig {
                    enabled: false,
                    api_key: "".to_string(),
                    model: "qwen2.5-coder:1.5b".to_string(),
                    endpoint: "http://localhost:11434".to_string(),
                }),
            }),
            gemini: None,
            deepseek: None,
            mimo: None,
            openai: None,
            local: None,
        }
    }
}

impl Config {
    pub fn load() -> Result<Self> {
        let config_path = Self::get_config_path();

        if !config_path.exists() {
            Self::create_default_config(&config_path)?;
        }

        let content = fs::read_to_string(&config_path)?;
        let mut config: Config = toml::from_str(&content)
            .map_err(|_| anyhow::anyhow!("Corrige el TOML en {}", config_path.display()))?;
        Self::resolve_env_keys(&mut config);
        Ok(config)
    }

    pub fn get_huggingface(&self) -> Option<ProviderConfig> {
        self.providers.as_ref().and_then(|p| p.huggingface.clone())
    }

    pub fn get_openrouter(&self) -> Option<ProviderConfig> {
        self.providers.as_ref().and_then(|p| p.openrouter.clone())
    }

    pub fn get_nvidia(&self) -> Option<ProviderConfig> {
        self.providers.as_ref().and_then(|p| p.nvidia.clone())
    }

    pub fn get_gemini(&self) -> Option<ProviderConfig> {
        self.providers
            .as_ref()
            .and_then(|p| p.gemini.clone())
            .or_else(|| self.gemini.clone())
    }

    pub fn get_deepseek(&self) -> Option<ProviderConfig> {
        self.providers
            .as_ref()
            .and_then(|p| p.deepseek.clone())
            .or_else(|| self.deepseek.clone())
    }

    pub fn get_mimo(&self) -> Option<ProviderConfig> {
        self.providers
            .as_ref()
            .and_then(|p| p.mimo.clone())
            .or_else(|| self.mimo.clone())
    }

    pub fn get_openai(&self) -> Option<ProviderConfig> {
        self.providers
            .as_ref()
            .and_then(|p| p.openai.clone())
            .or_else(|| self.openai.clone())
    }

    pub fn get_local(&self) -> Option<ProviderConfig> {
        // Managed HCE is an ephemeral override; never persists credentials or config.
        if std::env::var("DEM_HCE_MANAGED_LOCAL").as_deref() == Ok("1") {
            return Some(ProviderConfig {
                enabled: true,
                api_key: String::new(),
                model: match std::env::var("DEM_HCE_MANAGED_MODEL").as_deref() {
                    Ok("qwen3-1.7b") => "qwen3-1.7b",
                    Ok("qwen3-4b") => "qwen3-4b",
                    _ => "qwen2.5-coder-1.5b",
                }
                .into(),
                endpoint: "http://127.0.0.1:8081/v1".into(),
            });
        }
        self.providers
            .as_ref()
            .and_then(|p| p.local.clone())
            .or_else(|| self.local.clone())
    }

    fn resolve_env_keys(config: &mut Config) {
        let check_and_resolve = |opt_p: &mut Option<ProviderConfig>, env_name: &str| {
            if let Some(ref mut p) = opt_p {
                if let Ok(val) = std::env::var(env_name) {
                    if !val.trim().is_empty() {
                        p.api_key.clone_from(&val);
                    }
                }
            }
        };

        if let Some(ref mut provs) = config.providers {
            if crate::gateway_policy::huggingface_billing_allowed() {
                check_and_resolve(&mut provs.huggingface, "HF_TOKEN");
            }
            if crate::gateway::project_routing_allowed() {
                check_and_resolve(&mut provs.openrouter, "OPENROUTER_API_KEY");
            }
            if crate::router::paid_inference_allowed() {
                check_and_resolve(&mut provs.nvidia, "NVIDIA_API_KEY");
            }
            check_and_resolve(&mut provs.gemini, "GEMINI_API_KEY");
            check_and_resolve(&mut provs.deepseek, "DEEPSEEK_API_KEY");
            check_and_resolve(&mut provs.mimo, "MIMO_API_KEY");
            check_and_resolve(&mut provs.openai, "OPENAI_API_KEY");
        }

        check_and_resolve(&mut config.gemini, "GEMINI_API_KEY");
        check_and_resolve(&mut config.deepseek, "DEEPSEEK_API_KEY");
        check_and_resolve(&mut config.mimo, "MIMO_API_KEY");
        check_and_resolve(&mut config.openai, "OPENAI_API_KEY");
    }

    pub fn get_config_path() -> PathBuf {
        let mut path = std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| home().join(".config"));
        path.push("dem");
        path.push("config.toml");
        path
    }

    fn create_default_config(path: &Path) -> Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let default_toml = include_str!("../config.toml.example");
        crate::projects::atomic(path, default_toml.as_bytes())?;
        Ok(())
    }
}

pub fn home() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .or_else(dirs::home_dir)
        .unwrap_or_else(|| PathBuf::from("."))
}
pub fn workspace() -> PathBuf {
    std::env::var_os("DEM_WORKSPACE")
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| home().join("dem-workspace"))
}
