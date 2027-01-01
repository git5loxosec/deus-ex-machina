//! Isolated HCE diagnostic; never routes project context or executes plans.
use anyhow::{ensure, Context, Result};
use rusqlite::{params, Connection, TransactionBehavior};
use serde_json::{json, Value};
use std::{collections::BTreeSet, time::Duration};
const SYSTEM: &str = "Responde solamente con un objeto JSON: {\"ok\":true}.";
const INPUT: &str = "Prueba sintética de conectividad.";
pub(crate) const API: &str = "https://openrouter.ai/api/v1";
const SCOPE: &str = "openrouter-free-diagnostic";
const MAX_RESPONSE: usize = 2 * 1024 * 1024;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Outcome {
    Completed,
    ProviderFailure,
    Incomplete,
    Invalid,
    QuotaDenied,
    LocalOnly,
    PriceDenied,
    Disabled,
    RemoteQuotaDenied,
}
fn zero(v: &Value) -> bool {
    if v.is_number() {
        return v.as_i64() == Some(0) || v.as_u64() == Some(0);
    }
    v.as_str().is_some_and(|s| {
        let mut p = s.split('.');
        let n = p.next().unwrap_or("");
        !n.is_empty()
            && n.bytes().all(|b| b == b'0')
            && p.next()
                .is_none_or(|x| !x.is_empty() && x.bytes().all(|b| b == b'0'))
            && p.next().is_none()
    })
}
pub(crate) fn valid_free_id(id: &str) -> bool {
    let Some((a, s)) = id.split_once('/') else {
        return false;
    };
    let Some(n) = s.strip_suffix(":free") else {
        return false;
    };
    !a.is_empty()
        && !n.is_empty()
        && id.len() <= 200
        && [a, n].iter().all(|s| {
            s.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
        })
}
pub(crate) fn free_text_model(m: &Value) -> Option<&str> {
    let id = m.get("id")?.as_str()?;
    if !valid_free_id(id) {
        return None;
    }
    let a = m.get("architecture")?;
    let i = a.get("input_modalities")?.as_array()?;
    let o = a.get("output_modalities")?.as_array()?;
    if !i.iter().any(|v| v == "text")
        || o.len() != 1
        || o[0] != "text"
        || !m
            .get("supported_parameters")?
            .as_array()?
            .iter()
            .any(|p| p == "max_tokens")
    {
        return None;
    }
    // OpenRouter documents prompt and completion as mandatory; no request
    // field means no flat fee. Any actual conditional override is rejected.
    let p = m.get("pricing")?.as_object()?;
    if !["prompt", "completion"]
        .iter()
        .all(|k| p.get(*k).is_some_and(zero))
        || !p.iter().all(|(k, v)| {
            if k == "overrides" {
                v.as_array().is_some_and(Vec::is_empty)
            } else {
                zero(v)
            }
        })
    {
        return None;
    }
    Some(id)
}
pub(crate) fn catalog_model<'a>(v: &'a Value, id: &str) -> Option<&'a Value> {
    let mut rows = v.get("data")?.as_array()?.iter().filter(|m| m["id"] == id);
    let r = rows.next()?;
    if rows.next().is_some() || free_text_model(r) != Some(id) {
        return None;
    }
    Some(r)
}
fn request(model: &str) -> Value {
    json!({"model":model,"messages":[{"role":"system","content":SYSTEM},{"role":"user","content":INPUT}],"stream":false,"max_tokens":32,"provider":{"allow_fallbacks":false,"require_parameters":true,"data_collection":"deny","max_price":{"prompt":0,"completion":0,"request":0}}})
}
fn outcome(status: u16, bytes: &[u8]) -> Outcome {
    if !(200..300).contains(&status) {
        return Outcome::ProviderFailure;
    }
    if bytes.len() > MAX_RESPONSE {
        return Outcome::Invalid;
    }
    let Ok(v) = serde_json::from_slice::<Value>(bytes) else {
        return Outcome::Invalid;
    };
    if !v["error"].is_null() {
        return Outcome::ProviderFailure;
    }
    let Some(c) = v["choices"].as_array() else {
        return Outcome::Invalid;
    };
    if c.len() != 1 {
        return Outcome::Invalid;
    }
    let c = &c[0];
    if !c["error"].is_null() || c["finish_reason"] == "error" {
        return Outcome::ProviderFailure;
    }
    if c["finish_reason"] != "stop" {
        return Outcome::Incomplete;
    }
    let Some(t) = c["message"]["content"].as_str() else {
        return Outcome::Invalid;
    };
    if serde_json::from_str::<Value>(t).ok() == Some(json!({"ok":true})) {
        Outcome::Completed
    } else {
        Outcome::Invalid
    }
}
struct Quota {
    db: Connection,
    minute: i64,
    day: i64,
}
impl Quota {
    fn new(db: Connection, minute: i64, day: i64) -> Result<Self> {
        ensure!(minute > 0 && day > 0, "Límites de cuota inválidos");
        db.busy_timeout(Duration::from_secs(2))?;
        db.execute_batch("CREATE TABLE IF NOT EXISTS gateway_dispatch(scope TEXT NOT NULL,at INTEGER NOT NULL); CREATE INDEX IF NOT EXISTS gateway_dispatch_scope_at ON gateway_dispatch(scope,at);")?;
        Ok(Self { db, minute, day })
    }
    fn check(&mut self, scope: &str, now: i64, charge: bool) -> Result<bool> {
        ensure!(!scope.is_empty() && now >= 0, "Ámbito o reloj inválido");
        let t = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let count = |s: &str, n: i64| -> Result<i64> {
            Ok(t.query_row(s, params![scope, n], |r| r.get(0))?)
        };
        let future = count(
            "SELECT COUNT(*) FROM gateway_dispatch WHERE scope=?1 AND at>?2",
            now,
        )?;
        let minute = count(
            "SELECT COUNT(*) FROM gateway_dispatch WHERE scope=?1 AND at>?2",
            now.saturating_sub(60),
        )?;
        let day = count(
            "SELECT COUNT(*) FROM gateway_dispatch WHERE scope=?1 AND at>=?2",
            now / 86400 * 86400,
        )?;
        if future != 0 || minute >= self.minute || day >= self.day {
            return Ok(false);
        }
        if charge {
            t.execute(
                "INSERT INTO gateway_dispatch(scope,at) VALUES(?1,?2)",
                params![scope, now],
            )?;
        }
        t.commit()?;
        Ok(true)
    }
}
fn client() -> Result<reqwest::Client> {
    Ok(reqwest::Client::builder()
        .https_only(true)
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .retry(reqwest::retry::never())
        .timeout(Duration::from_secs(30))
        .connect_timeout(Duration::from_secs(8))
        .build()?)
}
fn build(
    c: &reqwest::Client,
    method: reqwest::Method,
    path: &str,
    key: &str,
    body: Option<&Value>,
) -> Result<reqwest::Request> {
    ensure!(
        matches!(
            (method.as_str(), path),
            ("GET", "/key" | "/models") | ("POST", "/chat/completions")
        ),
        "Destino inválido"
    );
    ensure!(
        !key.trim().is_empty(),
        "Falta clave para diagnóstico explícito"
    );
    let mut auth = reqwest::header::HeaderValue::from_str(&format!("Bearer {key}"))
        .map_err(|_| anyhow::anyhow!("Clave inválida"))?;
    auth.set_sensitive(true);
    let mut r = c
        .request(method, format!("{API}{path}"))
        .header(reqwest::header::AUTHORIZATION, auth);
    if let Some(b) = body {
        r = r.json(b)
    }
    r.build()
        .map_err(|_| anyhow::anyhow!("No se pudo preparar diagnóstico"))
}
async fn transport(c: &reqwest::Client, req: reqwest::Request) -> Option<(u16, Vec<u8>)> {
    let mut r = c.execute(req).await.ok()?;
    let status = r.status().as_u16();
    let limit = if r.url().path().ends_with("/models") {
        8 * 1024 * 1024
    } else {
        MAX_RESPONSE
    };
    if !(200..300).contains(&status) {
        return Some((status, vec![]));
    }
    let mut b = vec![];
    while let Some(c) = r.chunk().await.ok()? {
        if c.len() > limit - b.len() {
            return None;
        }
        b.extend_from_slice(&c)
    }
    Some((status, b))
}
fn remote_quota(v: &Value) -> Option<bool> {
    let q = v.get("data")?.get("free_model_daily_requests")?;
    let used = q.get("used")?.as_u64()?;
    let limit = q.get("limit")?.as_u64()?;
    let rem = q.get("remaining")?.as_u64()?;
    if rem != limit.saturating_sub(used) {
        return None;
    }
    Some(rem > 0)
}
struct Probe<'a> {
    enabled: bool,
    local: bool,
    c: &'a reqwest::Client,
    key: &'a str,
    model: &'a str,
}
enum FreePayload<'a> {
    Diagnostic,
    Project {
        system: &'a str,
        input: &'a str,
        candidates: &'a [String],
    },
}

impl FreePayload<'_> {
    fn select(&self, config: &str, catalog: &Value) -> Result<Option<String>> {
        match self {
            Self::Diagnostic if config == "auto" => {
                let (ids, _) = crate::gateway_policy::eligible_catalog(catalog, 1024, &[])?;
                Ok(ids.into_iter().next())
            }
            Self::Diagnostic => Ok(catalog_model(catalog, config).map(|_| config.to_owned())),
            Self::Project {
                system,
                input,
                candidates,
            } => {
                let minimum = system
                    .len()
                    .saturating_add(input.len())
                    .saturating_add(3072);
                ensure!(minimum <= 262144, "Contexto excede el presupuesto gratuito");
                // A configured list is an explicit priority list, not benchmark qualification.
                let (ids, _) =
                    crate::gateway_policy::eligible_catalog(catalog, minimum as u64, &[])?;
                Ok(candidates.iter().find(|id| ids.contains(id)).cloned())
            }
        }
    }
    fn request(&self, model: &str, catalog: &Value) -> Value {
        match self {
            Self::Diagnostic => request(model),
            Self::Project { system, input, .. } => {
                let mut body = request(model);
                body["messages"] =
                    json!([{"role":"system","content":system},{"role":"user","content":input}]);
                body["max_tokens"] = json!(2048);
                if catalog_model(catalog, model).is_some_and(|row| {
                    row["supported_parameters"]
                        .as_array()
                        .is_some_and(|parameters| parameters.iter().any(|p| p == "response_format"))
                }) {
                    body["response_format"] = json!({"type":"json_object"});
                }
                body
            }
        }
    }
}

enum Dispatch {
    Denied(Outcome),
    Response {
        model: String,
        status: u16,
        bytes: Vec<u8>,
    },
}

async fn dispatch_free<F, Fut, N, G>(
    p: Probe<'_>,
    payload: FreePayload<'_>,
    q: &mut Quota,
    mut now: N,
    mut guard: G,
    mut send: F,
) -> Result<Dispatch>
where
    F: FnMut(reqwest::Request) -> Fut,
    Fut: std::future::Future<Output = Option<(u16, Vec<u8>)>>,
    N: FnMut() -> Result<i64>,
    G: FnMut() -> Result<()>,
{
    if p.local {
        return Ok(Dispatch::Denied(Outcome::LocalOnly));
    }
    if !p.enabled {
        return Ok(Dispatch::Denied(Outcome::Disabled));
    }
    if p.model != "auto" && !valid_free_id(p.model) {
        return Ok(Dispatch::Denied(Outcome::PriceDenied));
    }
    guard()?;
    if !q.check(SCOPE, now()?, false)? {
        return Ok(Dispatch::Denied(Outcome::QuotaDenied));
    }
    let Some((200, b)) = send(build(p.c, reqwest::Method::GET, "/key", p.key, None)?).await else {
        return Ok(Dispatch::Denied(Outcome::ProviderFailure));
    };
    let Some(a) = serde_json::from_slice::<Value>(&b)
        .ok()
        .and_then(|v| remote_quota(&v))
    else {
        return Ok(Dispatch::Denied(Outcome::Invalid));
    };
    if !a {
        return Ok(Dispatch::Denied(Outcome::RemoteQuotaDenied));
    }
    guard()?;
    let Some((200, b)) = send(build(p.c, reqwest::Method::GET, "/models", p.key, None)?).await
    else {
        return Ok(Dispatch::Denied(Outcome::ProviderFailure));
    };
    let Ok(v) = serde_json::from_slice::<Value>(&b) else {
        return Ok(Dispatch::Denied(Outcome::Invalid));
    };
    let Some(candidate) = payload.select(p.model, &v)? else {
        return Ok(Dispatch::Denied(Outcome::PriceDenied));
    };
    let r = build(
        p.c,
        reqwest::Method::POST,
        "/chat/completions",
        p.key,
        Some(&payload.request(&candidate, &v)),
    )?;
    guard()?;
    if !q.check(SCOPE, now()?, true)? {
        return Ok(Dispatch::Denied(Outcome::QuotaDenied));
    }
    Ok(match send(r).await {
        Some((status, bytes)) => Dispatch::Response {
            model: candidate,
            status,
            bytes,
        },
        None => Dispatch::Denied(Outcome::ProviderFailure),
    })
}
async fn probe<F, Fut, N, G>(
    p: Probe<'_>,
    q: &mut Quota,
    now: N,
    guard: G,
    send: F,
) -> Result<Outcome>
where
    F: FnMut(reqwest::Request) -> Fut,
    Fut: std::future::Future<Output = Option<(u16, Vec<u8>)>>,
    N: FnMut() -> Result<i64>,
    G: FnMut() -> Result<()>,
{
    Ok(
        match dispatch_free(p, FreePayload::Diagnostic, q, now, guard, send).await? {
            Dispatch::Denied(x) => x,
            Dispatch::Response { status, bytes, .. } => outcome(status, &bytes),
        },
    )
}
fn utc() -> Result<i64> {
    Ok(i64::try_from(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)?
            .as_secs(),
    )?)
}
fn shared_quota() -> Result<(std::fs::File, Quota)> {
    let dir = crate::config::home().join(".local/share/dem-gateway");
    std::fs::create_dir_all(&dir)?;
    let lock = std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(dir.join("diagnostic.lock"))?;
    fs2::FileExt::try_lock_exclusive(&lock)
        .map_err(|_| anyhow::anyhow!("Ya hay un diagnóstico activo"))?;
    let q = Quota::new(Connection::open(dir.join("quota.sqlite"))?, 20, 50)?;
    Ok((lock, q))
}
pub(crate) fn project_routing_allowed() -> bool {
    std::env::var("DEM_OPENROUTER_SHARE_PROJECT_CONTEXT").as_deref() == Ok("1")
        && !crate::router::local_only()
}

pub(crate) fn project_candidate(
    mut cfg: crate::config::ProviderConfig,
    allowed: bool,
) -> Result<Option<crate::config::ProviderConfig>> {
    if !allowed || !cfg.enabled {
        return Ok(None);
    }
    if cfg.endpoint.trim().is_empty() {
        cfg.endpoint = API.into();
    }
    if cfg.model.trim().is_empty() {
        cfg.model = "auto".into();
    }
    ensure!(
        cfg.endpoint.trim_end_matches('/') == API,
        "OpenRouter requiere endpoint oficial fijado"
    );
    configured_candidates(
        &cfg.model,
        &std::env::var("DEM_OPENROUTER_FREE_MODELS").unwrap_or_default(),
    )?;
    Ok(Some(cfg))
}
fn configured_candidates(model: &str, explicit: &str) -> Result<Vec<String>> {
    let ids = if model == "auto" {
        explicit
            .split(',')
            .map(str::trim)
            .map(str::to_owned)
            .collect::<Vec<_>>()
    } else {
        vec![model.to_owned()]
    };
    let seen = ids.iter().collect::<BTreeSet<_>>();
    ensure!(
        !ids.is_empty()
            && ids.len() <= 16
            && seen.len() == ids.len()
            && ids.iter().all(|id| valid_free_id(id)),
        "OpenRouter requiere una lista explícita de IDs :free"
    );
    Ok(ids)
}

fn project_reply(d: Dispatch) -> Result<(String, String)> {
    match d {
        Dispatch::Denied(x) => anyhow::bail!("OpenRouter gratuito: {x:?}; no se repite"),
        Dispatch::Response {
            model,
            status,
            bytes,
        } => {
            ensure!(
                (200..300).contains(&status) && bytes.len() <= MAX_RESPONSE,
                "OpenRouter gratuito: HTTP {status}; no se repite"
            );
            let v: Value = serde_json::from_slice(&bytes)?;
            ensure!(
                v["error"].is_null()
                    && v["model"] == model
                    && v["usage"]["cost"].as_f64().is_some_and(|cost| cost == 0.0),
                "OpenRouter: modelo o coste no verificable"
            );
            let choices = v["choices"].as_array().context("Respuesta inválida")?;
            ensure!(
                choices.len() == 1
                    && choices[0]["finish_reason"] == "stop"
                    && choices[0]["error"].is_null(),
                "OpenRouter: respuesta incompleta; se requiere diagnóstico"
            );
            let text = choices[0]["message"]["content"]
                .as_str()
                .context("Respuesta sin texto")?;
            ensure!(
                !text.is_empty()
                    && serde_json::from_str::<Value>(text).is_ok_and(|x| x.is_object()),
                "OpenRouter: objeto JSON requerido"
            );
            Ok((format!("OpenRouter · {model}"), text.to_owned()))
        }
    }
}

// Defense in depth, not a comprehensive secret detector. Check every
// transmitted text field before the catalog, quota or transport is touched.
fn project_context_safe(system: &str, input: &str) -> bool {
    [system, input].iter().all(|text| {
        let lower = text.to_ascii_lowercase();
        !crate::memory::sensitive(text)
            && !["rsa", "ec", "openssh", "dsa", "encrypted"]
                .iter()
                .any(|kind| lower.contains(&format!("-----begin {kind} private key-----")))
            && !text
                .split(|c: char| !c.is_ascii_alphanumeric() && !"-_.".contains(c))
                .any(|word| word.len() >= 18 && word.starts_with("hf_"))
    })
}

/// Project context is sent only after explicit external user opt-in and
/// allowlisted free-only route selection. No plugin/tool or paid fallback.
pub(crate) async fn project_text(
    model: &str,
    key: &str,
    system: &str,
    input: &str,
) -> Result<(String, String)> {
    ensure!(
        project_routing_allowed(),
        "OpenRouter gratuito: contexto no autorizado"
    );
    ensure!(
        project_context_safe(system, input),
        "OpenRouter gratuito: contexto contiene posibles secretos"
    );
    let candidates = configured_candidates(
        model,
        &std::env::var("DEM_OPENROUTER_FREE_MODELS").unwrap_or_default(),
    )?;
    let root = crate::config::workspace().join("projects");
    let p = crate::defense::inspect(&root)?;
    p.check_model(&p.generation)?;
    let (_lock, mut q) = shared_quota()?;
    let c = client()?;
    let result = dispatch_free(
        Probe {
            enabled: true,
            local: false,
            c: &c,
            key,
            model,
        },
        FreePayload::Project {
            system,
            input,
            candidates: &candidates,
        },
        &mut q,
        utc,
        || {
            ensure!(
                project_routing_allowed(),
                "OpenRouter gratuito: contexto no autorizado"
            );
            crate::defense::status(&root)?.check_model(&p.generation)
        },
        |r| transport(&c, r),
    )
    .await?;
    project_reply(result)
}
pub async fn opt_in_diagnostic() -> Result<Value> {
    if crate::router::local_only() {
        return Ok(json!({"status":"LocalOnly","requests":0}));
    }
    if std::env::var("DEM_OPENROUTER_DIAGNOSTIC").as_deref() != Ok("1") {
        return Ok(json!({"status":"Disabled","requests":0}));
    }
    let model = std::env::var("DEM_OPENROUTER_MODEL").map_err(|_| {
        anyhow::anyhow!("Selecciona ID :free explícito o auto para diagnóstico sintético")
    })?;
    ensure!(
        model == "auto" || valid_free_id(&model),
        "ID :free inválido"
    );
    let key = std::env::var("OPENROUTER_API_KEY")
        .map_err(|_| anyhow::anyhow!("Falta clave para diagnóstico explícito"))?;
    let root = crate::config::workspace().join("projects");
    let p = crate::defense::inspect(&root)?;
    p.check_model(&p.generation)?;
    let (_lock, mut q) = shared_quota()?;
    let c = client()?;
    let result = probe(
        Probe {
            enabled: true,
            local: false,
            c: &c,
            key: &key,
            model: &model,
        },
        &mut q,
        utc,
        || {
            ensure!(!crate::router::local_only(), "Modo local activo");
            crate::defense::status(&root)?.check_model(&p.generation)
        },
        |r| transport(&c, r),
    )
    .await?;
    Ok(json!({"status":format!("{result:?}"),"scope":"explicit fixed-text diagnostic only"}))
}
fn sample_model() -> Value {
    json!({"id":"synthetic/diagnostic:free","architecture":{"input_modalities":["text"],"output_modalities":["text"]},"supported_parameters":["max_tokens"],"pricing":{"prompt":"0","completion":"0","request":"0"}})
}
fn key_fixture(rem: u64) -> Value {
    json!({"data":{"free_model_daily_requests":{"used":50-rem,"limit":50,"remaining":rem}}})
}
fn bytes(v: Value) -> Vec<u8> {
    serde_json::to_vec(&v).unwrap()
}
#[cfg(test)]
fn success() -> Vec<u8> {
    bytes(json!({"choices":[{"finish_reason":"stop","message":{"content":"{\"ok\":true}"}}]}))
}
async fn fake(
    q: &mut Quota,
    enabled: bool,
    local: bool,
    now: i64,
    mut replies: std::collections::VecDeque<Option<(u16, Vec<u8>)>>,
) -> Result<(Outcome, Vec<reqwest::Request>, usize)> {
    let c = client()?;
    let mut captured = vec![];
    let outcome = probe(
        Probe {
            enabled,
            local,
            c: &c,
            key: "synthetic-not-a-key",
            model: "synthetic/diagnostic:free",
        },
        q,
        || Ok(now),
        || Ok(()),
        |r| {
            captured.push(r);
            std::future::ready(replies.pop_front().expect("unexpected request"))
        },
    )
    .await?;
    Ok((outcome, captured, replies.len()))
}
pub async fn selftest() -> Result<Value> {
    let mut q = Quota::new(Connection::open_in_memory()?, 1, 1)?;
    let (a, requests, _) = fake(
        &mut q,
        true,
        false,
        100,
        vec![
            Some((200, bytes(key_fixture(1)))),
            Some((200, bytes(json!({"data":[sample_model()]})))),
            Some((503, vec![])),
        ]
        .into(),
    )
    .await?;
    let (b, denied, _) = fake(&mut q, true, false, 101, vec![].into()).await?;
    let (c, offline, _) = fake(&mut q, true, true, 102, vec![].into()).await?;
    ensure!(
        a == Outcome::ProviderFailure
            && b == Outcome::QuotaDenied
            && c == Outcome::LocalOnly
            && requests.len() == 3
            && denied.is_empty()
            && offline.is_empty(),
        "Comprobación fallida"
    );
    Ok(
        json!({"scope":"mock transport only","external_requests":0,"mock_transports":3,"provider_failure":true,"quota_denied":true,"local_only_blocks":true}),
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pricing_fails_closed() {
        let v = sample_model();
        assert!(free_text_model(&v).is_some());
        for k in ["prompt", "completion"] {
            let mut m = v.clone();
            m["pricing"].as_object_mut().unwrap().remove(k);
            assert!(free_text_model(&m).is_none());
        }
        let mut optional_request = v.clone();
        optional_request["pricing"]
            .as_object_mut()
            .unwrap()
            .remove("request");
        assert!(free_text_model(&optional_request).is_some());
        optional_request["pricing"]["overrides"] =
            json!([{"min_prompt_tokens":100,"prompt":"0.01"}]);
        assert!(free_text_model(&optional_request).is_none());
        for p in [json!("0.01"), json!(null), json!("1e-1000")] {
            let mut m = v.clone();
            m["pricing"]["completion"] = p;
            assert!(free_text_model(&m).is_none());
        }
        let mut m = v;
        m["architecture"]["output_modalities"] = json!(["image"]);
        assert!(free_text_model(&m).is_none())
    }
    #[test]
    fn body_minimal() {
        let b = request("synthetic/diagnostic:free");
        assert_eq!(b.as_object().unwrap().len(), 5);
        assert_eq!(
            b["provider"]["max_price"],
            json!({"prompt":0,"completion":0,"request":0})
        );
        assert_eq!(b["messages"][1]["content"], INPUT);
        assert_eq!(b["stream"], false)
    }
    #[test]
    fn response_failures() {
        assert_eq!(outcome(200, &success()), Outcome::Completed);
        for (r, e) in [
            ("error", Outcome::ProviderFailure),
            ("length", Outcome::Incomplete),
            ("", Outcome::Incomplete),
        ] {
            assert_eq!(
                outcome(
                    200,
                    &bytes(
                        json!({"choices":[{"finish_reason":r,"message":{"content":"{\"ok\":true}"}}]})
                    )
                ),
                e
            )
        }
        assert_eq!(
            outcome(200, &bytes(json!({"error":{"code":503}}))),
            Outcome::ProviderFailure
        );
        assert_eq!(outcome(429, &success()), Outcome::ProviderFailure);
        assert_eq!(outcome(200, b"garbage"), Outcome::Invalid);
        assert_eq!(
            outcome(
                200,
                &bytes(
                    json!({"choices":[{"finish_reason":"stop","message":{"content":"{\"ok\":false}"}}]})
                )
            ),
            Outcome::Invalid
        )
    }
    #[tokio::test]
    async fn shared_quota() {
        assert_eq!(selftest().await.unwrap()["external_requests"], 0)
    }
    #[test]
    fn persistence_and_reset() {
        let path = std::env::temp_dir().join(format!(
            "dem-recover-{}-{}.db",
            std::process::id(),
            utc().unwrap()
        ));
        let _ = std::fs::remove_file(&path);
        {
            let mut q = Quota::new(Connection::open(&path).unwrap(), 2, 1).unwrap();
            assert!(q.check(SCOPE, 86300, true).unwrap())
        }
        {
            let mut q = Quota::new(Connection::open(&path).unwrap(), 2, 1).unwrap();
            assert!(!q.check(SCOPE, 86399, true).unwrap());
            assert!(q.check(SCOPE, 86400, true).unwrap());
            assert!(!q.check(SCOPE, 86399, true).unwrap())
        }
        std::fs::remove_file(path).unwrap()
    }
    #[tokio::test]
    async fn default_offline_no_send() {
        let mut q = Quota::new(Connection::open_in_memory().unwrap(), 1, 1).unwrap();
        for (e, l, x) in [
            (false, false, Outcome::Disabled),
            (true, true, Outcome::LocalOnly),
        ] {
            let (a, b, _) = fake(&mut q, e, l, 100, vec![].into()).await.unwrap();
            assert_eq!(a, x);
            assert!(b.is_empty())
        }
    }
    #[tokio::test]
    async fn remote_quota_and_catalog_rejection() {
        let mut q = Quota::new(Connection::open_in_memory().unwrap(), 1, 1).unwrap();
        let (a, b, _) = fake(
            &mut q,
            true,
            false,
            100,
            vec![Some((200, bytes(key_fixture(0))))].into(),
        )
        .await
        .unwrap();
        assert_eq!(a, Outcome::RemoteQuotaDenied);
        assert_eq!(b.len(), 1);
        let (a, b, _) = fake(
            &mut q,
            true,
            false,
            100,
            vec![
                Some((200, bytes(key_fixture(1)))),
                Some((200, bytes(json!({"data":[sample_model(),sample_model()]})))),
            ]
            .into(),
        )
        .await
        .unwrap();
        assert_eq!(a, Outcome::PriceDenied);
        assert_eq!(b.len(), 2)
    }
    #[tokio::test]
    async fn captured_request_has_no_context() {
        let mut q = Quota::new(Connection::open_in_memory().unwrap(), 1, 1).unwrap();
        let mut m = sample_model();
        m["description"] = json!("PRIVATE_MARKER");
        let (a, b, _) = fake(
            &mut q,
            true,
            false,
            100,
            vec![
                Some((200, bytes(key_fixture(1)))),
                Some((200, bytes(json!({"data":[m]})))),
                Some((200, success())),
            ]
            .into(),
        )
        .await
        .unwrap();
        assert_eq!(a, Outcome::Completed);
        assert_eq!(b.len(), 3);
        for r in &b {
            assert_eq!(r.url().host_str(), Some("openrouter.ai"));
            assert!(r.headers()[reqwest::header::AUTHORIZATION].is_sensitive());
        }
        let raw = b[2].body().unwrap().as_bytes().unwrap();
        assert_eq!(
            serde_json::from_slice::<Value>(raw).unwrap(),
            request("synthetic/diagnostic:free")
        );
        assert!(!String::from_utf8_lossy(raw).contains("PRIVATE_MARKER"));
    }
    #[tokio::test]
    async fn dynamic_diagnostic_uses_only_one_fresh_free_route() {
        let c = client().unwrap();
        let mut q = Quota::new(Connection::open_in_memory().unwrap(), 1, 1).unwrap();
        let mut row = sample_model();
        row["id"] = json!("synthetic/b:free");
        row["context_length"] = json!(4096);
        let mut paid = row.clone();
        paid["id"] = json!("synthetic/a:free");
        paid["pricing"]["request"] = json!("0.01");
        let mut short = row.clone();
        short["id"] = json!("synthetic/short:free");
        short["context_length"] = json!(128);
        let mut replies = std::collections::VecDeque::from([
            (200, bytes(key_fixture(1))),
            (200, bytes(json!({"data":[paid, short, row]}))),
            (503, vec![]),
        ]);
        let mut calls = vec![];
        let result = probe(
            Probe {
                enabled: true,
                local: false,
                c: &c,
                key: "synthetic",
                model: "auto",
            },
            &mut q,
            || Ok(100),
            || Ok(()),
            |r| {
                calls.push(r);
                std::future::ready(replies.pop_front())
            },
        )
        .await
        .unwrap();
        assert_eq!(result, Outcome::ProviderFailure);
        assert_eq!(calls.len(), 3);
        let body: Value =
            serde_json::from_slice(calls[2].body().unwrap().as_bytes().unwrap()).unwrap();
        assert_eq!(body, request("synthetic/b:free"));
        assert!(!q.check(SCOPE, 101, false).unwrap());
    }

    #[tokio::test]
    async fn project_gateway_requires_explicit_allowed_free_and_verified_complete_response() {
        let c = client().unwrap();
        let mut q = Quota::new(Connection::open_in_memory().unwrap(), 1, 1).unwrap();
        let candidates =
            configured_candidates("auto", "synthetic/retired:free,synthetic/b:free").unwrap();
        assert!(configured_candidates("auto", "").is_err());
        assert!(configured_candidates("auto", "synthetic/b:free,synthetic/b:free").is_err());
        let mut row = sample_model();
        row["id"] = json!("synthetic/b:free");
        row["context_length"] = json!(8192);
        row["supported_parameters"] = json!(["max_tokens", "response_format"]);
        let paid = sample_model();
        let response = json!({"model":"synthetic/b:free","usage":{"cost":0},
            "choices":[{"finish_reason":"stop","message":{"content":"{\"answer\":\"local synthetic fixture\"}"}}]});
        let mut replies = std::collections::VecDeque::from([
            (200, bytes(key_fixture(1))),
            (200, bytes(json!({"data":[paid,row]}))),
            (200, bytes(response.clone())),
        ]);
        let mut calls = vec![];
        let result = dispatch_free(
            Probe {
                enabled: true,
                local: false,
                c: &c,
                key: "synthetic",
                model: "auto",
            },
            FreePayload::Project {
                system: "fixed system fixture",
                input: "synthetic task",
                candidates: &candidates,
            },
            &mut q,
            || Ok(100),
            || Ok(()),
            |r| {
                calls.push(r);
                std::future::ready(replies.pop_front())
            },
        )
        .await
        .unwrap();
        assert_eq!(
            project_reply(result).unwrap().0,
            "OpenRouter · synthetic/b:free"
        );
        assert_eq!(calls.len(), 3);
        let body: Value =
            serde_json::from_slice(calls[2].body().unwrap().as_bytes().unwrap()).unwrap();
        assert_eq!(body["model"], "synthetic/b:free");
        assert_eq!(
            body["provider"]["max_price"],
            json!({"prompt":0,"completion":0,"request":0})
        );
        assert_eq!(body["provider"]["data_collection"], "deny");
        assert!(body.get("tools").is_none() && body.get("plugins").is_none());
        assert_eq!(body["response_format"], json!({"type":"json_object"}));
        assert!(!q.check(SCOPE, 101, false).unwrap());
        for (key, value) in [
            ("model", json!("synthetic/other:free")),
            ("usage", json!({"cost":0.01})),
            (
                "choices",
                json!([{"finish_reason":"length","message":{"content":"{}"}}]),
            ),
        ] {
            let mut bad = response.clone();
            bad[key] = value;
            assert!(project_reply(Dispatch::Response {
                model: "synthetic/b:free".into(),
                status: 200,
                bytes: bytes(bad)
            })
            .is_err());
        }
        assert!(project_candidate(
            crate::config::Config::default().get_openrouter().unwrap(),
            false
        )
        .unwrap()
        .is_none());
    }

    #[test]
    fn project_supports_free_models_without_json_mode() {
        let mut row = sample_model();
        row["id"] = json!("synthetic/plain:free");
        row["context_length"] = json!(8192);
        row["supported_parameters"] = json!(["max_tokens"]);
        let catalog = json!({"data":[row]});
        let candidates = vec!["synthetic/plain:free".to_owned()];
        let payload = FreePayload::Project {
            system: "fixed system fixture",
            input: "synthetic task",
            candidates: &candidates,
        };

        let selected = payload.select("auto", &catalog).unwrap().unwrap();
        assert_eq!(selected, "synthetic/plain:free");
        assert!(payload
            .request(&selected, &catalog)
            .get("response_format")
            .is_none());
    }

    #[test]
    fn concurrent_scope_quota() {
        let path = std::env::temp_dir().join(format!(
            "dem-hce-race-{}",
            crate::projects::random_id(12).unwrap()
        ));
        drop(Quota::new(Connection::open(&path).unwrap(), 1, 1).unwrap());
        let b = std::sync::Arc::new(std::sync::Barrier::new(2));
        let h: Vec<_> = (0..2)
            .map(|_| {
                let p = path.clone();
                let b = b.clone();
                std::thread::spawn(move || {
                    let mut q = Quota::new(Connection::open(p).unwrap(), 1, 1).unwrap();
                    b.wait();
                    q.check(SCOPE, 100, true).unwrap()
                })
            })
            .collect();
        assert_eq!(
            h.into_iter().map(|h| h.join().unwrap() as u8).sum::<u8>(),
            1
        );
        std::fs::remove_file(path).unwrap();
    }
    #[tokio::test]
    async fn timeout_consumes_quota() {
        let mut q = Quota::new(Connection::open_in_memory().unwrap(), 1, 1).unwrap();
        let (a, b, _) = fake(
            &mut q,
            true,
            false,
            100,
            vec![
                Some((200, bytes(key_fixture(1)))),
                Some((200, bytes(json!({"data":[sample_model()]})))),
                None,
            ]
            .into(),
        )
        .await
        .unwrap();
        assert_eq!(a, Outcome::ProviderFailure);
        assert_eq!(b.len(), 3);
        let (a, b, _) = fake(&mut q, true, false, 101, vec![].into()).await.unwrap();
        assert_eq!(a, Outcome::QuotaDenied);
        assert!(b.is_empty());
    }
    #[tokio::test]
    async fn inconsistent_remote_counter_refuses() {
        let mut q = Quota::new(Connection::open_in_memory().unwrap(), 1, 1).unwrap();
        let v = json!({"data":{"free_model_daily_requests":{"used":50,"limit":50,"remaining":1}}});
        let (a, b, _) = fake(&mut q, true, false, 100, vec![Some((200, bytes(v)))].into())
            .await
            .unwrap();
        assert_eq!(a, Outcome::Invalid);
        assert_eq!(b.len(), 1);
        assert!(q.check(SCOPE, 100, true).unwrap());
    }
    #[tokio::test]
    async fn protection_changes_before_dispatch() {
        let c = client().unwrap();
        let mut q = Quota::new(Connection::open_in_memory().unwrap(), 1, 1).unwrap();
        let mut checks = 0;
        let mut calls = 0;
        let r = probe(
            Probe {
                enabled: true,
                local: false,
                c: &c,
                key: "synthetic-not-a-key",
                model: "synthetic/diagnostic:free",
            },
            &mut q,
            || Ok(100),
            || {
                checks += 1;
                ensure!(checks < 3, "synthetic protection change");
                Ok(())
            },
            |_| {
                calls += 1;
                std::future::ready(match calls {
                    1 => Some((200, bytes(key_fixture(1)))),
                    2 => Some((200, bytes(json!({"data":[sample_model()]})))),
                    _ => panic!("Unexpected POST"),
                })
            },
        )
        .await;
        assert!(r.is_err());
        assert_eq!(calls, 2);
        assert!(q.check(SCOPE, 100, true).unwrap());
    }
    #[tokio::test]
    async fn failure_does_not_retry() {
        let mut q = Quota::new(Connection::open_in_memory().unwrap(), 1, 1).unwrap();
        let (a, b, left) = fake(
            &mut q,
            true,
            false,
            100,
            vec![
                Some((200, bytes(key_fixture(1)))),
                Some((200, bytes(json!({"data":[sample_model()]})))),
                Some((503, vec![])),
                Some((200, success())),
            ]
            .into(),
        )
        .await
        .unwrap();
        assert_eq!(a, Outcome::ProviderFailure);
        assert_eq!(b.len(), 3);
        assert_eq!(left, 1);
    }
}

#[cfg(test)]
mod project_privacy_tests {
    use super::*;

    #[test]
    fn detects_secrets_in_both_transmitted_fields() {
        let ordinary = "Describe el faro y devuelve JSON.";
        assert!(project_context_safe(ordinary, ordinary));
        for synthetic in [
            concat!("password=", "fictional-value"),
            concat!("token=", "fictional-value"),
            "hf_FAKE_NOT_A_REAL_SECRET_12345",
            "-----BEGIN RSA PRIVATE KEY-----",
            "-----BEGIN OPENSSH PRIVATE KEY-----",
            concat!("api_key=", "fictional-value"),
        ] {
            assert!(!project_context_safe(synthetic, ordinary));
            assert!(!project_context_safe(ordinary, synthetic));
        }
    }
}
