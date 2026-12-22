//! Plugins nativos. Solo se interpretan peticiones del usuario, nunca instrucciones del proveedor.
use crate::{
    memory::{clean, clip, sensitive, Memory},
    oauth, plugin_api,
    presence::Presence,
    study_books,
};
use anyhow::{bail, ensure, Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[derive(Clone, Copy)]
pub struct Plugin {
    pub key: &'static str,
    pub title: &'static str,
    pub provider: &'static str,
    pub scope: &'static str,
    pub hint: &'static str,
}
impl Plugin {
    pub fn auth_key(self) -> &'static str {
        if self.provider == "github" {
            "github"
        } else {
            self.key
        }
    }
    pub fn required(self) -> bool {
        !self.scope.is_empty()
    }
    pub fn link(self) -> bool {
        self.provider == "web"
    }
}
macro_rules! define_plugins {
    ($($key:literal,$title:literal,$provider:literal,$scope:literal,$hint:literal;)+)=>{
        pub const CATALOG:&[Plugin]=&[$(Plugin{key:$key,title:$title,provider:$provider,scope:$scope,hint:$hint}),+];
    }
}
define_plugins! {
    "github","GitHub","github","","Busca repositorios o escribe propietario/repo";
    "repos","Mis repositorios","github","","Repositorios disponibles para la cuenta";
    "issues","GitHub Issues","github","","propietario/repo · incidencias abiertas";
    "prs","Pull requests","github","","propietario/repo · revisiones abiertas";
    "gmail","Gmail","google","https://www.googleapis.com/auth/gmail.readonly","Asunto, remitente o filtro de Gmail";
    "drive","Google Drive","google","https://www.googleapis.com/auth/drive.readonly","Busca un archivo o un libro por nombre";
    "gcal","Google Calendar","google","https://www.googleapis.com/auth/calendar.events.readonly","Próximos 7 días · filtro opcional";
    "outlook","Outlook","microsoft","Mail.ReadBasic","Correo reciente o búsqueda por palabras";
    "onedrive","OneDrive","microsoft","Files.Read","Archivos de la raíz o búsqueda";
    "mcal","Calendario Microsoft","microsoft","Calendars.ReadBasic","Próximos 7 días";
    "google","Google","web","","Abrir una búsqueda en el navegador";
    "maps","Google Maps","web","","Dirección o lugar";
    "ruta","Cómo llegar","web","","Destino o bien origen | destino";
}
const GATEWAY_TRANSPORTS: &[(&str, &str)] = &[
    ("telegram", "messaging"),
    ("discord", "messaging"),
    ("mcp", "tools"),
    ("webhook", "events"),
];

fn gateway_catalog() -> Value {
    let transports: Vec<_> = GATEWAY_TRANSPORTS
        .iter()
        .map(|&(key, kind)| json!({"key":key,"kind":kind,"enabled":false,"implemented":false}))
        .collect();
    json!({"transports":transports,"native_plugins":CATALOG.len()})
}

pub fn find(name: &str) -> Result<Plugin> {
    CATALOG
        .iter()
        .copied()
        .find(|p| p.key == name)
        .context("Plugin desconocido. Abre :plugins para ver los disponibles.")
}

#[derive(Default, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Request {
    pub op: String,
    pub service: String,
    pub query: String,
}
impl Request {
    fn new(op: &str, service: &str, q: &str) -> Self {
        Self {
            op: op.into(),
            service: service.into(),
            query: q.trim().into(),
        }
    }
}
fn split(s: &str) -> (&str, &str) {
    let (name, query) = s
        .trim()
        .split_once(char::is_whitespace)
        .unwrap_or((s.trim(), ""));
    (name, query.trim())
}
// Solo quitar fórmulas de cortesía al comienzo. El filtro conserva acentos y mayúsculas.
fn spoken(text: &str) -> &str {
    let mut q = text.trim().trim_end_matches(['?', '!']).trim_end();
    for _ in 0..4 {
        q = q.trim_start_matches(['¿', '¡']).trim_start();
        let Some((word, rest)) = q.split_once(char::is_whitespace) else {
            break;
        };
        if word.trim_end_matches(',').eq_ignore_ascii_case("dem") {
            q = rest;
            continue;
        }
        if word.eq_ignore_ascii_case("por") {
            if let Some((favor, tail)) = rest.trim_start().split_once(char::is_whitespace) {
                if favor.trim_end_matches(',').eq_ignore_ascii_case("favor") {
                    q = tail;
                    continue;
                }
            }
        }
        if matches!(
            word.to_lowercase().as_str(),
            "puedes" | "podrias" | "podrías"
        ) {
            q = rest;
            continue;
        }
        break;
    }
    let q = q.trim();
    if let Some((main, ending)) = q.rsplit_once(',') {
        if ending.trim().eq_ignore_ascii_case("por favor") {
            return main.trim_end();
        }
    }
    q
}
pub fn intent(text: &str) -> Option<Request> {
    let text = text.trim();
    if text.contains(['\n', '\r']) && !text.starts_with(':') {
        return None;
    }
    let (lead, arg) = split(text);
    if let Some(cmd) = lead.strip_prefix(':') {
        let cmd = cmd.to_ascii_lowercase();
        if matches!(cmd.as_str(), "plugins" | "plugin") {
            let (op, tail) = split(arg);
            let (svc, rest) = split(tail);
            match op {
                "" | "estado" | "lista" => return Some(Request::new("list", "", "")),
                "gateway" if tail.is_empty() => return Some(Request::new("gateway", "", "")),
                "conectar" => return Some(Request::new("connect", svc, "")),
                "desconectar" => return Some(Request::new("disconnect", svc, "")),
                "retirar" => return Some(Request::new("forget", svc, "")),
                "cancelar" => return Some(Request::new("cancel", "", "")),
                "configurar" => return Some(Request::new("setup", svc, rest)),
                "estudiar" if svc == "drive" => return Some(Request::new("study", svc, rest)),
                _ => return Some(Request::new("query", op, tail)),
            }
        }
        return find(&cmd).ok().map(|p| Request::new("query", p.key, arg));
    }
    let q = spoken(text);
    let lower = q.to_lowercase();
    if matches!(
        lower.as_str(),
        "mis plugins"
            | "ver plugins"
            | "abre los plugins"
            | "abre plugins"
            | "plugins"
            | "mis conexiones"
    ) {
        return Some(Request::new("list", "", ""));
    }
    if [
        "envía ",
        "envia ",
        "manda ",
        "publica ",
        "borra ",
        "elimina ",
        "comparte ",
        "responde ",
        "crea ",
        "modifica ",
        "escribe ",
    ]
    .iter()
    .any(|s| lower.starts_with(s))
    {
        return None;
    }
    // Extraer el texto original conserva nombres, filtros de correo y mayúsculas.
    for (phrase, key) in [
        ("mis repositorios de github", "repos"),
        ("mis repos de github", "repos"),
        ("mis eventos de google calendar", "gcal"),
        ("mi calendario de google", "gcal"),
        ("mi calendario de microsoft", "mcal"),
        ("mi calendario de outlook", "mcal"),
        ("mis últimos correos de gmail", "gmail"),
        ("mis últimos correos de outlook", "outlook"),
        ("mis últimos correos en gmail", "gmail"),
        ("mis últimos correos en outlook", "outlook"),
        ("mis correos de gmail", "gmail"),
        ("mis correos de outlook", "outlook"),
        ("mis archivos de drive", "drive"),
        ("mis archivos de google drive", "drive"),
        ("mis archivos en google drive", "drive"),
        ("mis archivos en drive", "drive"),
        ("mis archivos en onedrive", "onedrive"),
        ("mis ultimos correos de gmail", "gmail"),
        ("mis ultimos correos de outlook", "outlook"),
        ("mis archivos de onedrive", "onedrive"),
        ("mis correos en gmail", "gmail"),
        ("mis correos en outlook", "outlook"),
    ] {
        for start in [
            "",
            "muestra ",
            "mostrar ",
            "mostrarme ",
            "consultar ",
            "listar ",
            "revisar ",
            "muéstrame ",
            "muestrame ",
            "dame ",
            "lista ",
            "consulta ",
            "revisa ",
            "ver ",
        ] {
            if lower == format!("{start}{phrase}") {
                return Some(Request::new("query", key, ""));
            }
        }
    }
    for (phrase, key) in [
        ("ruta en google maps a ", "ruta"),
        ("ruta en maps a ", "ruta"),
        ("cómo llegar a ", "ruta"),
        ("como llegar a ", "ruta"),
        ("issues de github de ", "issues"),
        ("issues de ", "issues"),
        ("pull requests de ", "prs"),
        ("muéstrame los issues de ", "issues"),
        ("muestrame los issues de ", "issues"),
        ("muéstrame los pull requests de ", "prs"),
        ("abre en google maps ", "maps"),
        ("abre en maps ", "maps"),
    ] {
        if lower.starts_with(phrase) {
            return Some(Request::new("query", key, q.get(phrase.len()..)?));
        }
    }
    let mut phrase = q;
    for prefix in [
        "busca ",
        "buscar ",
        "encuentra ",
        "encontrar ",
        "buscarme ",
        "consultar ",
        "revisar ",
        "mostrar ",
        "mostrarme ",
        "consulta ",
        "revisa ",
        "muéstrame ",
        "muestrame ",
        "muestra ",
        "ver ",
    ] {
        if lower.starts_with(prefix) {
            phrase = q.get(prefix.len()..)?.trim();
            break;
        }
    }
    if phrase != q {
        let n = phrase.to_lowercase();
        // No confundir «busca en mis libros … en Google» con una búsqueda web.
        if ["en mis libros ", "en mi biblioteca ", "en mis apuntes "]
            .iter()
            .any(|v| n.starts_with(v))
        {
            return None;
        }
        let providers = [
            ("google maps", "maps"),
            ("maps", "maps"),
            ("google drive", "drive"),
            ("drive", "drive"),
            ("gmail", "gmail"),
            ("github", "github"),
            ("google calendar", "gcal"),
            ("calendario de google", "gcal"),
            ("onedrive", "onedrive"),
            ("outlook", "outlook"),
            ("google", "google"),
        ];
        for (service, key) in providers {
            for prefix in ["en ", "en mi "] {
                let start = format!("{prefix}{service}");
                if n == start {
                    return Some(Request::new("query", key, ""));
                }
                if n.starts_with(&(start.clone() + " ")) || n.starts_with(&(start.clone() + ":")) {
                    return Some(Request::new("query", key, phrase.get(start.len() + 1..)?));
                }
            }
        }
        // Prioridad al servicio nombrado al comienzo frente a una mención final.
        for (service, key) in providers {
            for prefix in ["en ", "en mi "] {
                let end = format!(" {prefix}{service}");
                if n.ends_with(&end) {
                    return Some(Request::new(
                        "query",
                        key,
                        phrase.get(..phrase.len().checked_sub(end.len())?)?,
                    ));
                }
            }
        }
    }
    None
}

pub fn validate_query(query: &str) -> Result<()> {
    ensure!(
        query.len() <= 600
            && !query.chars().any(char::is_control)
            && !sensitive(query)
            && !query.to_lowercase().contains("access_token="),
        "Usa una consulta breve sin códigos de acceso ni información de sesión."
    );
    Ok(())
}
fn catalog(m: &Memory) -> Result<Value> {
    let mut services = Vec::new();
    for &p in CATALOG {
        let (configured, connected, stored) = oauth::status(m, p)?;
        services.push(json!({"key":p.key,"title":p.title,"provider":p.provider,"hint":p.hint,
            "configured":configured,"connected":connected,"stored":stored,"requires":p.required()||p.key=="repos","link":p.link()}));
    }
    Ok(json!({"services":services}))
}

pub async fn handle(app: &Presence, id: &str, req: Request) -> Result<Value> {
    let state = crate::defense::status(&app.store.root)?;
    state.allow()?;
    let m = app.mem(id)?;
    let hub = &app.connections;
    match req.op.as_str() {
        "list" => {
            let mut data = catalog(&m)?;
            let state = hub.status(id);
            if state["waiting"] == true {
                data["authorizing"] = state["service"].clone();
            }
            return Ok(data);
        }
        "status" => return Ok(hub.status(id)),
        "gateway" => return Ok(gateway_catalog()),
        "cancel" => return hub.cancel(id),
        "forget" => {
            oauth::forget_registration(&m, &req.service)?;
            return catalog(&m);
        }
        "setup" => {
            oauth::configure(&m, &req.service, &req.query)?;
            return catalog(&m);
        }
        _ => {}
    }
    let p = find(&req.service)?;
    if req.op == "connect" {
        return hub.start(app, &m, id, p).await;
    }
    if req.op == "disconnect" {
        oauth::disconnect(&m, p)?;
        return catalog(&m);
    }
    validate_query(&req.query)?;
    ensure!(
        req.op == "query" || req.op == "study" && p.key == "drive",
        "Operación no disponible."
    );
    if p.link() {
        return plugin_api::link(p, &req.query);
    }
    let client = crate::study_rust::client()?;
    let guard = m.writable()?;
    let token = oauth::access(&m, p, &client).await?;
    crate::defense::status(&app.store.root)?.check(&state.generation)?;
    let session = plugin_api::Session::new(client, token);
    if req.op == "study" {
        let (name, data) = session.download(&req.query).await?;
        crate::defense::status(&app.store.root)?.check(&state.generation)?;
        drop(guard);
        let msg = study_books::add(app, &m, &name, &data, None).await?;
        return Ok(json!({"message":msg}));
    }
    let rows = session.query(&m, p, &req.query).await?;
    crate::defense::status(&app.store.root)?.check(&state.generation)?;
    Ok(json!({"items":rows,"title":p.title}))
}

pub async fn cli(app: &Presence, id: &str, mut req: Request) -> Result<()> {
    if req.op == "setup" && req.service == "google" {
        let raw = req.query.trim().trim_matches(['\'', '"']);
        let path = raw
            .strip_prefix("~/")
            .map(|s| crate::config::home().join(s))
            .unwrap_or_else(|| raw.into());
        let data = crate::projects::bytes(&path, 32768).context(
            "Usa :plugins configurar google RUTA_JSON con el archivo de cliente OAuth web.",
        )?;
        req.query = String::from_utf8(data).context("Formato de cliente inválido.")?;
    }
    let connect = req.op == "connect";
    let r = handle(app, id, req).await?;
    if connect {
        println!(
            "Abre en este dispositivo · {}",
            r["url"].as_str().unwrap_or_default()
        );
        if let Some(code) = r["code"].as_str() {
            println!("Código temporal para el sitio oficial · {code}")
        }
        println!("Esperando tu autorización… Ctrl+C cancela.");
        loop {
            tokio::select! {
                _=tokio::signal::ctrl_c()=>{app.connections.cancel(id)?;println!("Conexión cancelada.");break;}
                _=tokio::time::sleep(std::time::Duration::from_secs(1))=>{
                    let status=app.connections.status(id);
                    if status["waiting"]!=true{
                        ensure!(status["ok_auth"]==true,"{}",status["message"].as_str().unwrap_or("Conexión interrumpida."));
                        println!("Conectado.");break
                    }
                }
            }
        }
    } else if r["transports"].is_array() {
        println!("{r}");
    } else if let Some(list) = r["services"].as_array() {
        println!("Plugins · {id}");
        for s in list {
            let state = if s["link"] == true {
                "enlace"
            } else if s["connected"] == true {
                "conectado"
            } else if s["requires"] == false {
                "público"
            } else if s["configured"] == true {
                "por conectar"
            } else {
                "sin configurar"
            };
            println!(
                ":{:<10} · {state:<15} · {}",
                s["key"].as_str().unwrap_or(""),
                s["hint"].as_str().unwrap_or("")
            );
        }
        println!(":plugins configurar google RUTA_JSON · microsoft o github CLIENT_ID\n:plugins conectar gmail · :plugins desconectar gmail");
    } else if let Some(rows) = r["items"].as_array() {
        if rows.is_empty() {
            println!("Sin resultados.")
        }
        for item in rows {
            println!(
                "{}\n{}",
                clean(item["title"].as_str().unwrap_or("")),
                clean(item["detail"].as_str().unwrap_or(""))
            );
            if let Some(url) = item["url"].as_str() {
                println!("{url}")
            }
            if let Some(file) = item["book"].as_str() {
                println!(":plugins estudiar drive {file}")
            }
        }
    } else if let Some(v) = r["message"].as_str() {
        println!("{}", clip(&clean(v), 600));
    } else {
        bail!("No hay una respuesta disponible.")
    }
    Ok(())
}

#[cfg(test)]
mod gateway_tests {
    use super::*;

    #[test]
    fn planned_transports_are_not_executable_plugins() {
        assert_eq!(intent(":plugins gateway").unwrap().op, "gateway");
        for transport in gateway_catalog()["transports"].as_array().unwrap() {
            assert_eq!(transport["enabled"], false);
            assert!(find(transport["key"].as_str().unwrap()).is_err());
        }
    }
}
