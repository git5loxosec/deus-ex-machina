//! Autorizaciones de usuario. Clientes y permisos se mantienen fuera de los turnos y del modelo.
use crate::{
    defense,
    memory::{now, Memory},
    plugins::{Plugin, CATALOG},
    presence::Presence,
    projects,
};
use anyhow::{bail, ensure, Context, Result};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use reqwest::{Client, Url};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::future::IntoFuture;
use std::{
    fs,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::Duration,
};
use tokio::{
    net::TcpListener,
    sync::oneshot,
    task::JoinHandle,
    time::{sleep, timeout},
};

pub const CALLBACK: &str = "http://127.0.0.1:8976/oauth/google";
const GOOGLE_TOKEN: &str = "https://oauth2.googleapis.com/token";
const MS_TOKEN: &str = "https://login.microsoftonline.com/common/oauth2/v2.0/token";
const GH_TOKEN: &str = "https://github.com/login/oauth/access_token";
const RECONNECT: &str = "Vuelve a conectar el servicio desde Plugins.";
const INVALID_CONFIG: &str = "Revisa el registro de la aplicación en Plugins.";

#[derive(Serialize, Deserialize)]
struct Registration {
    id: String,
    secret: String,
}
#[derive(Serialize, Deserialize)]
struct Grant {
    client: String,
    access: String,
    refresh: String,
    until: u64,
}

fn path(m: &Memory, kind: &str, name: &str) -> Result<PathBuf> {
    let dir = m.dir.join(".presence");
    projects::real_dir(&dir)?;
    ensure!(
        name.bytes().all(|b| b.is_ascii_lowercase()),
        "Nombre no válido."
    );
    Ok(dir.join(format!("plugin-{kind}-{name}.json")))
}
fn read<T: serde::de::DeserializeOwned>(p: &Path) -> Result<T> {
    let meta = p.symlink_metadata().context(INVALID_CONFIG)?;
    ensure!(
        meta.is_file() && meta.permissions().mode() & 0o077 == 0,
        "Los archivos de conexión deben ser privados."
    );
    serde_json::from_slice(&projects::bytes(p, 65536)?).map_err(|_| anyhow::anyhow!(INVALID_CONFIG))
}
fn write<T: Serialize>(p: &Path, data: &T) -> Result<()> {
    if let Ok(md) = p.symlink_metadata() {
        ensure!(
            md.is_file() && md.permissions().mode() & 0o077 == 0,
            "Comprueba los permisos de la conexión."
        )
    }
    projects::atomic(p, &serde_json::to_vec(data)?)
}
fn erase(file: PathBuf) -> Result<()> {
    match fs::remove_file(file) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e.into()),
    }
}
pub fn clear(m: &Memory) -> Result<()> {
    for provider in ["google", "microsoft", "github"] {
        erase(path(m, "client", provider)?)?
    }
    for p in CATALOG.iter().filter(|p| !p.link()) {
        erase(path(m, "grant", p.auth_key())?)?;
    }
    Ok(())
}
fn registration(provider: &str, raw: &str) -> Result<Registration> {
    let raw = raw.trim();
    let error="En Google Cloud elige un cliente OAuth de aplicación web y registra http://127.0.0.1:8976/oauth/google como URI de redirección. Importa su JSON.";
    ensure!(raw.len() <= 32768, "Archivo de registro demasiado grande.");
    let (id, secret) = match provider {
        "google" => {
            let v: Value = serde_json::from_str(raw).map_err(|_| anyhow::anyhow!(error))?;
            let c = &v["web"];
            ensure!(
                c["redirect_uris"]
                    .as_array()
                    .is_some_and(|a| a.iter().any(|s| s == CALLBACK)),
                "{error}"
            );
            let id = c["client_id"].as_str().context(error)?;
            let secret = c["client_secret"].as_str().context(error)?;
            ensure!(
                id.ends_with(".apps.googleusercontent.com")
                    && (6..=256).contains(&secret.len())
                    && !secret.chars().any(char::is_control),
                "{error}"
            );
            (id.to_owned(), secret.to_owned())
        }
        "microsoft" => {
            ensure!(
                raw.len() == 36
                    && raw
                        .chars()
                        .enumerate()
                        .all(|(i, c)| if matches!(i, 8 | 13 | 18 | 23) {
                            c == '-'
                        } else {
                            c.is_ascii_hexdigit()
                        }),
                "Introduce el ID de aplicación de Microsoft Entra."
            );
            (raw.to_owned(), String::new())
        }
        "github" => {
            ensure!(
                (12..=32).contains(&raw.len()) && !raw.starts_with("gh") && !raw.contains('_'),
                "Usa el Client ID de la aplicación de GitHub. Nunca pegues un token personal."
            );
            (raw.to_owned(), String::new())
        }
        _ => bail!("Proveedores disponibles · google, microsoft, github."),
    };
    ensure!(
        id.len() <= 180
            && id
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c)),
        "ID de aplicación no válido."
    );
    Ok(Registration { id, secret })
}
pub fn configure(m: &Memory, provider: &str, raw: &str) -> Result<()> {
    let data = registration(provider, raw)?;
    let _guard = m.writable()?;
    let file = path(m, "client", provider)?;
    if file.try_exists()? {
        let old: Registration = read(&file)?;
        ensure!(old.id==data.id,"Este proyecto tiene otro cliente registrado. Desvincula antes sus servicios y elimina el registro anterior desde Termux con :plugins retirar PROVEEDOR.");
    }
    write(&file, &data)
}
pub fn forget_registration(m: &Memory, provider: &str) -> Result<()> {
    ensure!(
        matches!(provider, "google" | "microsoft" | "github"),
        "Proveedor desconocido."
    );
    let _guard = m.writable()?;
    for p in CATALOG.iter().filter(|p| p.provider == provider) {
        ensure!(
            !path(m, "grant", p.auth_key())?.try_exists()?,
            "Desconecta antes los servicios vinculados del proveedor."
        );
    }
    erase(path(m, "client", provider)?)
}
pub fn disconnect(m: &Memory, p: Plugin) -> Result<()> {
    ensure!(!p.link(), "Este enlace no tiene una cuenta conectada.");
    let _guard = m.writable()?;
    erase(path(m, "grant", p.auth_key())?)
}
pub fn status(m: &Memory, p: Plugin) -> Result<(bool, bool, bool)> {
    if p.link() {
        return Ok((false, false, false));
    }
    let configured = path(m, "client", p.provider)?.try_exists()?;
    let file = path(m, "grant", p.auth_key())?;
    let stored = file.try_exists()?;
    let connected = configured
        && stored
        && read::<Grant>(&file).is_ok_and(|g| g.until > now() + 30 || !g.refresh.is_empty());
    Ok((configured, connected, stored))
}
fn token_url(p: Plugin) -> &'static str {
    match p.provider {
        "google" => GOOGLE_TOKEN,
        "microsoft" => MS_TOKEN,
        _ => GH_TOKEN,
    }
}
async fn post(client: &Client, url: &str, fields: &[(&str, &str)]) -> Result<Value> {
    let mut resp = client
        .post(url)
        .header("Accept", "application/json")
        .form(fields)
        .send()
        .await
        .map_err(|_| {
            anyhow::anyhow!("No hay conexión verificable con el servicio de autorización.")
        })?;
    let mut data = Vec::new();
    while let Some(part) = resp
        .chunk()
        .await
        .map_err(|_| anyhow::anyhow!("Autorización interrumpida."))?
    {
        ensure!(
            data.len() + part.len() <= 65536,
            "Respuesta de autorización demasiado grande."
        );
        data.extend_from_slice(&part);
    }
    let v: Value = serde_json::from_slice(&data).map_err(|_| anyhow::anyhow!(INVALID_CONFIG))?;
    ensure!(
        resp.status().is_success() || v["error"].is_string(),
        "{INVALID_CONFIG}"
    );
    Ok(v)
}
fn parse_token(p: Plugin, reg: &Registration, v: &Value, prior: Option<&Grant>) -> Result<Grant> {
    if let Some(e) = v["error"].as_str() {
        bail!(
            "{}",
            match e {
                "access_denied" | "authorization_declined" => "Se rechazó la autorización.",
                "invalid_grant" | "expired_token" => RECONNECT,
                _ => INVALID_CONFIG,
            }
        )
    }
    if let Some(s) = v["scope"].as_str().filter(|_| p.required()) {
        ensure!(
            s.split_whitespace()
                .any(|v| v == p.scope
                    || v.strip_prefix("https://graph.microsoft.com/") == Some(p.scope)),
            "No se concedió el permiso de lectura solicitado."
        );
    }
    let access = v["access_token"].as_str().context(RECONNECT)?;
    ensure!(
        !access.is_empty() && access.len() <= 32768 && !access.chars().any(char::is_whitespace),
        "{RECONNECT}"
    );
    let refresh = v["refresh_token"]
        .as_str()
        .or_else(|| prior.map(|g| g.refresh.as_str()))
        .unwrap_or("");
    ensure!(refresh.len() <= 16384, "{RECONNECT}");
    let ttl = v["expires_in"]
        .as_u64()
        .unwrap_or(if p.provider == "github" {
            u64::MAX
        } else {
            3600
        });
    Ok(Grant {
        client: reg.id.clone(),
        access: access.into(),
        refresh: refresh.into(),
        until: now().saturating_add(ttl),
    })
}
pub async fn access(m: &Memory, p: Plugin, client: &Client) -> Result<Option<String>> {
    let file = path(m, "grant", p.auth_key())?;
    let public = !p.required() && p.key != "repos";
    if !file.try_exists()? {
        ensure!(
            public,
            "Conecta {} desde Plugins o usa :plugins conectar {}.",
            p.title,
            p.auth_key()
        );
        return Ok(None);
    }
    let grant: Grant = read(&file)?;
    let reg: Registration = read(&path(m, "client", p.provider)?)?;
    ensure!(grant.client == reg.id, "{RECONNECT}");
    if grant.until > now() + 30 {
        return Ok(Some(grant.access));
    }
    if public && p.provider == "github" {
        return Ok(None);
    }
    ensure!(
        !grant.refresh.is_empty() && p.provider != "github",
        "{RECONNECT}"
    );
    let mut form = vec![
        ("client_id", reg.id.as_str()),
        ("grant_type", "refresh_token"),
        ("refresh_token", &grant.refresh),
    ];
    if p.provider == "google" {
        form.push(("client_secret", &reg.secret));
    } else {
        form.push(("scope", p.scope));
    }
    let v = post(client, token_url(p), &form).await?;
    let next = parse_token(p, &reg, &v, Some(&grant))?;
    write(&file, &next)?;
    Ok(Some(next.access))
}

enum Flow {
    Browser {
        listener: TcpListener,
        state: String,
        verifier: String,
    },
    Device {
        ticket: String,
        interval: u64,
    },
}
struct Login {
    url: String,
    code: Option<String>,
    flow: Flow,
    ttl: u64,
}
fn google_url(reg: &Registration, state: &str, verifier: &str) -> Result<String> {
    let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
    let mut url = Url::parse("https://accounts.google.com/o/oauth2/v2/auth")?;
    url.query_pairs_mut().extend_pairs([
        ("response_type", "code"),
        ("client_id", reg.id.as_str()),
        ("redirect_uri", CALLBACK),
        ("state", state),
        ("code_challenge_method", "S256"),
        ("code_challenge", challenge.as_str()),
        ("access_type", "offline"),
        ("prompt", "consent select_account"),
    ]);
    Ok(url.to_string())
}
async fn prepare(p: Plugin, reg: &Registration, client: &Client) -> Result<Login> {
    if p.provider == "google" {
        let listener = TcpListener::bind(("127.0.0.1", 8976))
            .await
            .context("El puerto 8976 está ocupado. Termina la conexión anterior.")?;
        let state = projects::random_id(32)?;
        let verifier = projects::random_id(32)?;
        let mut url = Url::parse(&google_url(reg, &state, &verifier)?)?;
        url.query_pairs_mut().append_pair("scope", p.scope);
        return Ok(Login {
            url: url.to_string(),
            code: None,
            ttl: 600,
            flow: Flow::Browser {
                listener,
                state,
                verifier,
            },
        });
    }
    let mut form = vec![("client_id", reg.id.as_str())];
    let ms_scope = format!("offline_access https://graph.microsoft.com/{}", p.scope);
    let (endpoint, url) = if p.provider == "microsoft" {
        form.push(("scope", ms_scope.as_str()));
        (
            "https://login.microsoftonline.com/common/oauth2/v2.0/devicecode",
            "https://microsoft.com/devicelogin",
        )
    } else {
        (
            "https://github.com/login/device/code",
            "https://github.com/login/device",
        )
    };
    let v = post(client, endpoint, &form).await?;
    let code = v["user_code"]
        .as_str()
        .context("Revisa el Client ID y activa la autorización por dispositivo en el proveedor.")?;
    ensure!(
        (4..=30).contains(&code.len())
            && code.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-'),
        "{INVALID_CONFIG}"
    );
    Ok(Login {
        url: url.into(),
        code: Some(code.into()),
        ttl: v["expires_in"].as_u64().unwrap_or(600).min(900),
        flow: Flow::Device {
            ticket: v["device_code"].as_str().context(INVALID_CONFIG)?.into(),
            interval: v["interval"].as_u64().unwrap_or(5).max(5),
        },
    })
}

#[derive(Deserialize)]
struct Callback {
    state: String,
    code: Option<String>,
}
async fn receive(listener: TcpListener, nonce: String) -> Result<String> {
    use axum::{
        extract::Query,
        http::{HeaderMap, StatusCode},
        routing::get,
        Router,
    };
    let (send, mut recv) = oneshot::channel::<Option<String>>();
    let sender = Arc::new(Mutex::new(Some(send)));
    let router = Router::new().route(
        "/oauth/google",
        get(
            move |headers: HeaderMap, Query(q): Query<Callback>| async move {
                let sensitive = [
                    ("cache-control", "no-store"),
                    ("referrer-policy", "no-referrer"),
                    ("content-security-policy", "default-src 'none'"),
                ];
                if headers.get("host").is_none_or(|v| v != "127.0.0.1:8976") || q.state != nonce {
                    return (
                        StatusCode::BAD_REQUEST,
                        sensitive,
                        "La solicitud no pertenece a esta conexión.",
                    );
                }
                if let Some(s) = sender.lock().unwrap().take() {
                    let _ = s.send(q.code);
                }
                (
                    StatusCode::OK,
                    sensitive,
                    "Vuelve a DEM para comprobar el resultado. Ya puedes cerrar esta pestaña.",
                )
            },
        ),
    );
    let serve = axum::serve(listener, router).into_future();
    tokio::pin!(serve);
    let code = tokio::select! {
        result=&mut recv=>result.context("Se cerró el retorno de Google.")?,
        _=&mut serve=>bail!("No se pudo recibir la autorización.")
    };
    code.filter(|s| !s.is_empty() && s.len() < 4096)
        .context("Google no concedió acceso.")
}

async fn exchange(client: &Client, p: Plugin, reg: &Registration, flow: Flow) -> Result<Grant> {
    let value = match flow {
        Flow::Browser {
            listener,
            state,
            verifier,
        } => {
            let code = receive(listener, state).await?;
            post(
                client,
                GOOGLE_TOKEN,
                &[
                    ("grant_type", "authorization_code"),
                    ("code", &code),
                    ("client_id", &reg.id),
                    ("client_secret", &reg.secret),
                    ("code_verifier", &verifier),
                    ("redirect_uri", CALLBACK),
                ],
            )
            .await?
        }
        Flow::Device {
            ticket,
            mut interval,
        } => loop {
            sleep(Duration::from_secs(interval.min(901))).await;
            let response = post(
                client,
                token_url(p),
                &[
                    ("client_id", &reg.id),
                    ("device_code", &ticket),
                    ("grant_type", "urn:ietf:params:oauth:grant-type:device_code"),
                ],
            )
            .await?;
            match response["error"].as_str() {
                Some("authorization_pending") => continue,
                Some("slow_down") => {
                    interval = interval
                        .saturating_add(5)
                        .max(response["interval"].as_u64().unwrap_or(0));
                    continue;
                }
                _ => break response,
            }
        },
    };
    parse_token(p, reg, &value, None)
}

struct Active {
    project: String,
    service: String,
    job: JoinHandle<()>,
    result: Arc<Mutex<Option<Result<(), String>>>>,
}
#[derive(Default)]
pub struct Hub(Mutex<Option<Active>>);
impl Hub {
    pub fn stop(&self) {
        if let Some(s) = self.0.lock().unwrap().take() {
            s.job.abort()
        }
    }
    pub fn cancel(&self, id: &str) -> Result<Value> {
        let mut slot = self.0.lock().unwrap();
        ensure!(
            slot.as_ref().is_some_and(|s| s.project == id),
            "Este proyecto no tiene una conexión pendiente."
        );
        if let Some(s) = slot.take() {
            s.job.abort()
        }
        Ok(json!({"message":"Se cerró la solicitud de conexión."}))
    }
    pub fn status(&self, id: &str) -> Value {
        let slot = self.0.lock().unwrap();
        let Some(s) = slot.as_ref().filter(|s| s.project == id) else {
            return json!({"waiting":false});
        };
        let done = s.result.lock().unwrap();
        match done.as_ref() {
            None if !s.job.is_finished() => json!({"waiting":true,"service":s.service}),
            Some(Ok(())) => json!({"waiting":false,"ok_auth":true,"message":"Cuenta conectada."}),
            Some(Err(msg)) => json!({"waiting":false,"ok_auth":false,"message":msg}),
            _ => json!({"waiting":false,"message":"Conexión interrumpida."}),
        }
    }
    pub async fn start(&self, app: &Presence, m: &Memory, id: &str, p: Plugin) -> Result<Value> {
        ensure!(!p.link(), "Este servicio se abre sin conectar una cuenta.");
        let guard = m.writable()?;
        let epoch = defense::status(&app.store.root)?;
        epoch.allow()?;
        let reg: Registration = read(&path(m, "client", p.provider)?)
            .context("Primero configura la aplicación en Plugins.")?;
        let client = crate::study_rust::client()?;
        let login = prepare(p, &reg, &client).await?;
        let root = app.store.root.clone();
        defense::status(&root)?.check(&epoch.generation)?;
        let file = path(m, "grant", p.auth_key())?;
        let result = Arc::new(Mutex::new(None));
        let shared = result.clone();
        let mut slot = self.0.lock().unwrap();
        ensure!(
            slot.as_ref().is_none_or(|s| s.job.is_finished()),
            "Ya hay una conexión en curso. Termínala antes de iniciar otra."
        );
        let job = tokio::spawn(async move {
            let op = async {
                let grant = exchange(&client, p, &reg, login.flow).await?;
                defense::status(&root)?.check(&epoch.generation)?;
                write(&file, &grant)?;
                Ok::<_, anyhow::Error>(())
            };
            let status = match timeout(Duration::from_secs(login.ttl), op).await {
                Ok(Ok(())) => Ok(()),
                Ok(Err(e)) => Err(e.to_string()),
                Err(_) => Err("Caducó la autorización. Puedes volver a intentarlo.".to_owned()),
            };
            drop(guard);
            *shared.lock().unwrap() = Some(status);
        });
        *slot = Some(Active {
            project: id.into(),
            service: p.auth_key().into(),
            job,
            result,
        });
        Ok(json!({"url":login.url,"code":login.code,"seconds":login.ttl,"service":p.auth_key()}))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plugins::find;

    #[test]
    fn registros_permisos_y_renovacion() -> Result<()> {
        assert!(registration("microsoft", "no-valido").is_err());
        assert!(registration("github", "demo").is_err());
        assert!(registration("google", "{}").is_err());
        let client = registration("microsoft", "00000000-0000-0000-0000-000000000004")?;
        let p = find("outlook")?;
        let mut data = json!({"scope":"Mail.ReadBasic","expires_in":400});
        data["access_token"] = json!("demo");
        data["refresh_token"] = json!("ficticio");
        let grant = parse_token(p, &client, &data, None)?;
        assert!(grant.until > now() + 375);
        assert!(parse_token(find("mcal")?, &client, &data, None).is_err());
        let mut next = json!({"scope":"https://graph.microsoft.com/Mail.ReadBasic"});
        next["access_token"] = json!("segundo");
        assert_eq!(
            parse_token(p, &client, &next, Some(&grant))?.refresh,
            grant.refresh
        );
        assert!(parse_token(p, &client, &json!({"error":"authorization_declined"}), None).is_err());
        Ok(())
    }
    #[tokio::test]
    async fn retorno_google_y_cancelacion() -> Result<()> {
        let mut config = json!({"web":{"client_id":"demo.apps.googleusercontent.com","redirect_uris":[CALLBACK]}});
        config["web"]["client_secret"] = json!("prueba-local");
        let reg = registration("google", &config.to_string())?;
        let url = google_url(&reg, "estado", "verificador")?;
        assert!(!url.contains("prueba-local") && !url.contains("verificador"));
        assert!(url.contains("code_challenge_method=S256"));
        let client = Client::builder()
            .no_proxy()
            .timeout(Duration::from_secs(3))
            .build()?;
        for denied in [false, true] {
            let listener = TcpListener::bind(("127.0.0.1", 0)).await?;
            let addr = listener.local_addr()?;
            let job = tokio::spawn(receive(listener, "estado".into()));
            let url = format!("http://{addr}/oauth/google");
            let req = || client.get(&url).header("host", "127.0.0.1:8976");
            assert_eq!(
                req()
                    .query(&[("state", "incorrecto")])
                    .send()
                    .await?
                    .status(),
                400
            );
            assert!(!job.is_finished());
            let data = if denied {
                ("error", "access_denied")
            } else {
                ("code", "respuesta")
            };
            let resp = req().query(&[("state", "estado"), data]).send().await?;
            assert_eq!(resp.status(), 200);
            assert_eq!(resp.headers()["cache-control"], "no-store");
            let received = timeout(Duration::from_secs(3), job).await??;
            if denied {
                assert!(received.is_err())
            } else {
                assert_eq!(received?, "respuesta")
            }
        }
        Ok(())
    }
    #[tokio::test]
    async fn permisos_locales_separados_por_servicio() -> Result<()> {
        let dir = std::env::temp_dir().join(projects::random_id(12)?);
        fs::create_dir(&dir)?;
        let m = Memory::open(dir.clone())?;
        let id = "00000000-0000-0000-0000-000000000004";
        configure(&m, "microsoft", id)?;
        let p = find("outlook")?;
        let file = path(&m, "grant", p.key)?;
        write(
            &file,
            &Grant {
                client: id.into(),
                access: "muestra".into(),
                refresh: String::new(),
                until: now() + 3600,
            },
        )?;
        assert_eq!(status(&m, p)?, (true, true, true));
        assert_eq!(status(&m, find("mcal")?)?, (true, false, false));
        assert_eq!(status(&m, find("gmail")?)?, (false, false, false));
        assert!(forget_registration(&m, "microsoft").is_err());
        let client = Client::new();
        assert!(access(&m, find("mcal")?, &client).await.is_err());
        assert!(access(&m, find("repos")?, &client).await.is_err());
        assert!(access(&m, find("github")?, &client).await?.is_none());
        assert!(access(&m, p, &client).await?.is_some());
        fs::set_permissions(&file, fs::Permissions::from_mode(0o644))?;
        assert!(access(&m, p, &client).await.is_err());
        assert_eq!(status(&m, p)?, (true, false, true));
        disconnect(&m, p)?;
        forget_registration(&m, "microsoft")?;
        assert_eq!(status(&m, p)?, (false, false, false));
        fs::remove_dir_all(dir)?;
        Ok(())
    }
}
