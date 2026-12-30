//! Offline-only policy preview. No inference, no project context, no live authorization.
//! A preference is not proof that a provider is free or eligible.
use anyhow::{ensure, Context, Result};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, BTreeSet},
    io::Read,
    path::Path,
};

pub const HF_ENDPOINT: &str = "https://router.huggingface.co/v1";
pub const PREFERRED_MODEL: &str = "deepseek-ai/DeepSeek-V4.1-Flash";
pub(crate) fn huggingface_billing_allowed() -> bool {
    std::env::var("DEM_ALLOW_PAID_HF").as_deref() == Ok("1")
        && crate::router::paid_inference_allowed()
}
pub(crate) fn huggingface_candidate(
    mut cfg: crate::config::ProviderConfig,
    billing_allowed: bool,
) -> Result<Option<crate::config::ProviderConfig>> {
    if !cfg.enabled || !billing_allowed {
        return Ok(None);
    }
    if cfg.endpoint.trim().is_empty() {
        cfg.endpoint = HF_ENDPOINT.into();
    }
    if cfg.model.trim().is_empty() {
        cfg.model = PREFERRED_MODEL.into();
    }
    ensure!(
        cfg.endpoint.trim_end_matches('/') == HF_ENDPOINT && cfg.model == PREFERRED_MODEL,
        "Hugging Face: endpoint/modelo fijados; no se envía la clave a otro destino"
    );
    Ok(Some(cfg))
}
const MAX_CATALOG_ROWS: usize = 4096;
const MAX_MODELS: usize = 32;
const MAX_FILE: u64 = 8 * 1024 * 1024;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Preview {
    catalog: Value,
    #[serde(default)]
    required_parameters: Vec<String>,
    minimum_context: u64,
    #[serde(default)]
    offline: bool,
}

fn eligible(p: &Preview) -> Result<(Vec<String>, usize)> {
    eligible_catalog(&p.catalog, p.minimum_context, &p.required_parameters)
}

pub(crate) fn eligible_catalog(
    catalog: &Value,
    minimum_context: u64,
    required_parameters: &[String],
) -> Result<(Vec<String>, usize)> {
    ensure!(
        (1..=1_000_000).contains(&minimum_context),
        "Contexto inválido"
    );
    let mut requirements = BTreeSet::from(["max_tokens"]);
    for name in required_parameters {
        // Text-only; deliberately no executable tools, plugins or multimodal billing.
        ensure!(
            matches!(
                name.as_str(),
                "max_tokens" | "response_format" | "structured_outputs"
            ),
            "Parámetro fuera de la vista previa"
        );
        requirements.insert(name.as_str());
    }
    let rows = catalog
        .get("data")
        .and_then(Value::as_array)
        .context("Catálogo inválido")?;
    ensure!(rows.len() <= MAX_CATALOG_ROWS, "Catálogo demasiado grande");
    let mut entries = BTreeMap::<&str, Option<&Value>>::new();
    for row in rows {
        if let Some(id) = row["id"].as_str() {
            if crate::gateway::valid_free_id(id) {
                entries
                    .entry(id)
                    .and_modify(|v| *v = None)
                    .or_insert(Some(row));
            }
        }
    }
    let mut ids = Vec::new();
    for (id, entry) in entries {
        let Some(entry) = entry else { continue };
        // Reuse the diagnostic's conservative exact-ID and price validator.
        if crate::gateway::free_text_model(entry) != Some(id) {
            continue;
        }
        if !entry["context_length"]
            .as_u64()
            .is_some_and(|n| n >= minimum_context)
        {
            continue;
        }
        let Some(parameters) = entry["supported_parameters"].as_array() else {
            continue;
        };
        if !requirements
            .iter()
            .all(|name| parameters.iter().any(|v| v.as_str() == Some(name)))
        {
            continue;
        }
        ids.push(id.to_owned());
    }
    // The stable list is NOT a quality ranking.
    let count = ids.len();
    ids.truncate(MAX_MODELS);
    Ok((ids, count))
}

fn preview(p: Preview, local_only: bool) -> Result<Value> {
    let local = local_only || p.offline;
    let (candidates, total) = if local {
        (Vec::new(), 0)
    } else {
        eligible(&p)?
    };
    Ok(json!({
        "scope": "offline advisory candidate discovery only",
        "preferred": {"provider":"Hugging Face", "model": PREFERRED_MODEL,
            "dispatch": false,
            "reason": if local {"local_only"} else {"zero_cost_not_proven"}},
        "openrouter": {"eligible_catalog_ids": candidates, "eligible_count": total,
            "truncated":total>MAX_MODELS,"dispatch":false,
            "reason": if local {"local_only"} else {"live_catalog_and_quota_recheck_required"}},
        "local": {"candidate":"configured local model","readiness":"not_measured"},
        "selected_model":null, "external_requests":0, "automatic_selection":false
    }))
}

pub fn preview_file(path: &Path, local_only: bool) -> Result<Value> {
    let mut f = std::fs::File::open(path)?;
    ensure!(f.metadata()?.is_file(), "Se necesita archivo regular");
    let mut b = Vec::new();
    (&mut f).take(MAX_FILE + 1).read_to_end(&mut b)?;
    ensure!(b.len() as u64 <= MAX_FILE, "Archivo demasiado grande");
    preview(serde_json::from_slice(&b)?, local_only)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn model(id: &str) -> Value {
        json!({"id":id,"architecture":{"input_modalities":["text"],"output_modalities":["text"]},
               "supported_parameters":["max_tokens","response_format"],"context_length":8192,
               "pricing":{"prompt":"0","completion":"0","request":"0"}})
    }
    fn fixture() -> Preview {
        Preview {
            catalog: json!({"data":[model("test/b:free"),model("test/a:free")]}),
            minimum_context: 8192,
            required_parameters: vec!["response_format".into()],
            offline: false,
        }
    }
    #[test]
    fn huggingface_preference_requires_explicit_billing_permission_and_fixed_destination() {
        let cfg = crate::config::Config::default().get_huggingface().unwrap();
        assert!(huggingface_candidate(cfg.clone(), false).unwrap().is_none());
        assert!(huggingface_candidate(cfg.clone(), true).unwrap().is_none());
        let mut enabled = cfg;
        enabled.enabled = true;
        assert!(huggingface_candidate(enabled.clone(), false)
            .unwrap()
            .is_none());
        assert_eq!(
            huggingface_candidate(enabled.clone(), true)
                .unwrap()
                .unwrap()
                .model,
            PREFERRED_MODEL
        );
        enabled.endpoint = "https://router.huggingface.co.evil.test/v1".into();
        assert!(huggingface_candidate(enabled, true).is_err());
    }
    #[test]
    fn preferred_is_not_a_billing_authority() {
        let v = preview(fixture(), false).unwrap();
        assert_eq!(v["preferred"]["model"], PREFERRED_MODEL);
        assert_eq!(v["preferred"]["dispatch"], false);
        assert_eq!(v["selected_model"], Value::Null);
        assert_eq!(v["external_requests"], 0);
    }
    #[test]
    fn dynamic_free_catalog_sorted_only() {
        let mut f = fixture();
        let rows = f.catalog["data"].as_array_mut().unwrap();
        let mut paid = model("test/paid:free");
        paid["pricing"]["completion"] = json!("0.01");
        rows.extend([
            paid,
            model("test/not-free"),
            model("test/duplicate:free"),
            model("test/duplicate:free"),
        ]);
        let mut no_param = model("test/noformat:free");
        no_param["supported_parameters"] = json!(["max_tokens"]);
        let mut short = model("test/short:free");
        short["context_length"] = json!(8191);
        rows.extend([no_param, short]);
        let v = preview(f, false).unwrap();
        assert_eq!(
            v["openrouter"]["eligible_catalog_ids"],
            json!(["test/a:free", "test/b:free"])
        );
        assert_eq!(v["openrouter"]["dispatch"], false);
    }
    #[test]
    fn local_only_preempts_catalog() {
        let mut p = fixture();
        p.catalog = Value::Null;
        let v = preview(p, true).unwrap();
        assert_eq!(v["openrouter"]["eligible_count"], 0);
        assert_eq!(v["preferred"]["reason"], "local_only");
        let mut f = fixture();
        f.offline = true;
        assert_eq!(
            preview(f, false).unwrap()["openrouter"]["eligible_count"],
            0
        )
    }
    #[test]
    fn strict_shape_and_no_tools() {
        let mut f = fixture();
        f.required_parameters.push("tools".into());
        assert!(preview(f, false).is_err());
        assert!(serde_json::from_value::<Preview>(
            json!({"catalog":{},"minimum_context":1,"project_context":"not allowed"})
        )
        .is_err());
    }
    #[test]
    fn stale_or_malformed_prices_do_not_pass() {
        let mut f = fixture();
        f.catalog["data"][0]["pricing"]["request"] = Value::Null;
        f.catalog["data"][1]["pricing"]["image"] = json!("0.1");
        assert_eq!(
            preview(f, false).unwrap()["openrouter"]["eligible_count"],
            0
        )
    }
    #[test]
    fn bounded_catalog() {
        let mut f = fixture();
        f.catalog = json!({"data":(0..40).map(|i|model(&format!("test/id{i:02}:free"))).collect::<Vec<_>>()});
        let v = preview(f, false).unwrap();
        assert_eq!(v["openrouter"]["eligible_count"], 40);
        assert_eq!(
            v["openrouter"]["eligible_catalog_ids"]
                .as_array()
                .unwrap()
                .len(),
            32
        );
        assert_eq!(v["openrouter"]["truncated"], true)
    }
}
