use crate::{config::Config, projects::atomic, router::Router};
use anyhow::{ensure, Result};
use std::fs;

pub async fn activate(key: &str) -> Result<Router> {
    ensure!(
        crate::router::paid_inference_allowed(),
        "Gemini no se puede verificar con la política de coste activa."
    );
    let key = key.trim().trim_matches(['"', '\'']);
    ensure!(
        key.len() >= 16 && key.len() < 512 && !key.chars().any(char::is_whitespace),
        "Clave no válida"
    );
    ensure!(
        std::env::var("GEMINI_API_KEY")
            .unwrap_or_default()
            .is_empty(),
        "GEMINI_API_KEY ya está definida y tiene prioridad. Actualízala en Termux."
    );
    let path = Config::get_config_path();
    let mut doc: toml::Value = toml::from_str(&fs::read_to_string(&path)?)
        .map_err(|_| anyhow::anyhow!("Configuración inválida"))?;
    let providers = doc
        .as_table_mut()
        .unwrap()
        .entry("providers")
        .or_insert(toml::Value::Table(Default::default()));
    let g = providers
        .as_table_mut()
        .ok_or_else(|| anyhow::anyhow!("Revisa [providers]"))?
        .entry("gemini")
        .or_insert(toml::Value::Table(Default::default()));
    let g = g
        .as_table_mut()
        .ok_or_else(|| anyhow::anyhow!("Revisa [providers.gemini]"))?;
    g.insert("enabled".into(), true.into());
    g.insert("api_key".into(), key.into());
    let data = toml::to_string_pretty(&doc)?;
    let conf: Config = toml::from_str(&data).map_err(|_| anyhow::anyhow!("Revisa config.toml"))?;
    let router = Router::new(&conf)?;
    router.diagnose_gemini().await?;
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(&path, fs::Permissions::from_mode(0o600))?;
    atomic(&path, data.as_bytes())?;
    Ok(router)
}
