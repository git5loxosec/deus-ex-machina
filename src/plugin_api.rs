//! Clientes de lectura con orígenes cerrados. Los datos externos se presentan como texto.
use crate::{
    memory::{clean, clip, Memory},
    plugins::Plugin,
    study_books,
};
use anyhow::{bail, ensure, Context, Result};
use reqwest::{Client, RequestBuilder, Url};
use serde::Serialize;
use serde_json::{json, Value};
use std::time::Duration;

const GITHUB: &str = "https://api.github.com";
const GOOGLE: &str = "https://www.googleapis.com";
const GMAIL: &str = "https://gmail.googleapis.com/gmail/v1/users/me/messages";
const GRAPH: &str = "https://graph.microsoft.com/v1.0/me";
const LIMIT: usize = 10;
const INVALID: &str = "El servicio devolvió un formato inesperado.";

#[derive(Serialize)]
pub struct Row {
    title: String,
    detail: String,
    url: Option<String>,
    book: Option<String>,
}
fn value<'a>(item: &'a Value, field: &str) -> &'a str {
    item.pointer(field).and_then(Value::as_str).unwrap_or("")
}
fn label(s: &str, n: usize) -> String {
    clip(
        &clean(s).split_whitespace().collect::<Vec<_>>().join(" "),
        n,
    )
}
fn safe_url(raw: &str) -> Option<String> {
    let u = Url::parse(raw).ok()?;
    let h = u.host_str()?;
    if u.scheme() != "https"
        || !u.username().is_empty()
        || u.password().is_some()
        || u.port().is_some()
    {
        return None;
    }
    if matches!(
        h,
        "github.com"
            | "mail.google.com"
            | "drive.google.com"
            | "docs.google.com"
            | "calendar.google.com"
            | "www.google.com"
            | "onedrive.live.com"
            | "outlook.live.com"
            | "outlook.office.com"
            | "outlook.office365.com"
            | "outlook.cloud.microsoft"
            | "1drv.ms"
    ) || h.ends_with(".sharepoint.com")
    {
        Some(u.into())
    } else {
        None
    }
}
fn row(name: &str, detail: &str, link: &str) -> Row {
    let title = label(name, 220);
    Row {
        title: if title.is_empty() {
            "Sin título".into()
        } else {
            title
        },
        detail: label(detail, 360),
        url: safe_url(link),
        book: None,
    }
}
pub fn link(p: Plugin, q: &str) -> Result<Value> {
    ensure!(!q.is_empty(), "Indica qué quieres buscar o el destino.");
    let mut u = Url::parse(match p.key {
        "google" => "https://www.google.com/search",
        "maps" => "https://www.google.com/maps/search/",
        "ruta" => "https://www.google.com/maps/dir/",
        _ => bail!("Enlace desconocido."),
    })?;
    if p.key == "google" {
        u.query_pairs_mut().append_pair("q", q);
    } else {
        u.query_pairs_mut().append_pair("api", "1");
        if p.key == "ruta" {
            let destination = if let Some((a, b)) = q.split_once('|') {
                ensure!(
                    !a.trim().is_empty() && !b.trim().is_empty() && !b.contains('|'),
                    "Usa origen | destino."
                );
                u.query_pairs_mut().append_pair("origin", a.trim());
                b.trim()
            } else {
                q
            };
            u.query_pairs_mut().append_pair("destination", destination);
        } else {
            u.query_pairs_mut().append_pair("query", q);
        }
    }
    Ok(
        json!({"items":[row(q,"La consulta se envía al abrir el enlace.",u.as_str())],"title":p.title}),
    )
}
fn identifier(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 256
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
}
fn repository(q: &str) -> Result<&str> {
    let (name, repo) = q.split_once('/').context("Usa propietario/repositorio.")?;
    ensure!(
        identifier(name)
            && !matches!(repo, "" | "." | "..")
            && repo.len() <= 128
            && repo
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b)),
        "Usa propietario/repositorio."
    );
    Ok(q)
}
fn check(status: u16) -> Result<()> {
    match status{
        200..=299=>Ok(()),
        401=>bail!("El acceso venció o se retiró. Vuelve a conectar el servicio."),
        403=>bail!("El servicio rechazó la consulta. Comprueba los permisos, la API habilitada y la cuota."),
        404=>bail!("No se encontró el recurso o no es visible para esta cuenta."),
        429=>bail!("Se alcanzó el límite de solicitudes. Vuelve a intentar más tarde."),
        300..=399=>bail!("El servicio redirigió la consulta. Abre el archivo en su aplicación."),
        code=>bail!("La consulta no se completó · HTTP {code}.")
    }
}
async fn bytes(req: RequestBuilder, max: usize) -> Result<Vec<u8>> {
    let mut response = req.send().await.map_err(|e| {
        anyhow::anyhow!(if e.is_timeout() {
            "Se agotó el tiempo de consulta."
        } else {
            "Sin conexión verificable con el servicio."
        })
    })?;
    check(response.status().as_u16())?;
    ensure!(
        response.content_length().is_none_or(|s| s <= max as u64),
        "El recurso supera el tamaño permitido."
    );
    let mut data = vec![];
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|_| anyhow::anyhow!("Lectura interrumpida."))?
    {
        ensure!(
            data.len() + chunk.len() <= max,
            "Respuesta demasiado grande."
        );
        data.extend_from_slice(&chunk);
    }
    Ok(data)
}
async fn get(req: RequestBuilder) -> Result<Value> {
    serde_json::from_slice(&bytes(req, 2 * 1024 * 1024).await?)
        .map_err(|_| anyhow::anyhow!(INVALID))
}
fn array<'a>(v: &'a Value, field: &str) -> Result<&'a Vec<Value>> {
    v.pointer(field).and_then(Value::as_array).context(INVALID)
}
fn github_repo(item: &Value) -> Row {
    let name = value(item, "/full_name");
    let language = value(item, "/language");
    let stars = item["stargazers_count"].as_u64().unwrap_or_default();
    let desc = value(item, "/description");
    row(
        name,
        &format!("★ {stars} · {language} · {desc}"),
        value(item, "/html_url"),
    )
}
fn github_rows(key: &str, data: &Value) -> Result<Vec<Row>> {
    if key == "github" && data.get("full_name").is_some() {
        return Ok(vec![github_repo(data)]);
    }
    let list = if key == "github" {
        array(data, "/items")?
    } else {
        array(data, "")?
    };
    let mut out = vec![];
    for i in list {
        if key == "issues" && i.get("pull_request").is_some() {
            continue;
        }
        if matches!(key, "github" | "repos") {
            out.push(github_repo(i));
        } else {
            let num = i["number"].as_u64().unwrap_or_default();
            out.push(row(
                &format!("#{num} · {}", value(i, "/title")),
                &format!("{} · {}", value(i, "/user/login"), value(i, "/updated_at")),
                value(i, "/html_url"),
            ));
        }
        if out.len() >= LIMIT {
            break;
        }
    }
    Ok(out)
}
fn gmail_row(item: &Value) -> Row {
    let header = |key: &str| {
        item.pointer("/payload/headers")
            .and_then(Value::as_array)
            .and_then(|h| {
                h.iter()
                    .find(|x| value(x, "/name").eq_ignore_ascii_case(key))
            })
            .map_or("", |x| value(x, "/value"))
    };
    let thread = value(item, "/threadId");
    let url = if identifier(thread) {
        format!("https://mail.google.com/mail/u/0/#all/{thread}")
    } else {
        String::new()
    };
    row(
        header("subject"),
        &format!("{} · {}", header("from"), header("date")),
        &url,
    )
}
fn drive_rows(list: &[Value]) -> Vec<Row> {
    list.iter()
        .take(LIMIT)
        .map(|v| {
            let name = value(v, "/name");
            let mime = value(v, "/mimeType");
            let id = value(v, "/id");
            let stamp = value(v, "/modifiedTime");
            let mut r = row(name, &format!("{mime} · {stamp}"), value(v, "/webViewLink"));
            if study_file(name, mime) && identifier(id) {
                r.book = Some(id.into())
            }
            r
        })
        .collect()
}
fn study_file(name: &str, mime: &str) -> bool {
    !mime.starts_with("application/vnd.google-apps.")
        && !name.contains(['/', '\\'])
        && name.rsplit_once('.').is_some_and(|(_, e)| {
            matches!(
                e.to_ascii_lowercase().as_str(),
                "pdf" | "txt" | "md" | "epub"
            )
        })
}
fn date(s: &str) -> String {
    if s.ends_with('Z') {
        s.replace('T', " ").replace('Z', " UTC")
    } else if s.contains('T')
        && s.rsplit_once('.')
            .is_some_and(|(_, frac)| frac.bytes().all(|b| b.is_ascii_digit()))
    {
        format!(
            "{} UTC",
            s.split('.').next().unwrap_or("").replace('T', " ")
        )
    } else {
        s.replace('T', " ")
    }
}
fn dates(m: &Memory) -> Result<(String, String)> {
    Ok(m.db()?.query_row("SELECT strftime('%Y-%m-%dT%H:%M:%SZ','now'),strftime('%Y-%m-%dT%H:%M:%SZ','now','+7 days')",[],|r|Ok((r.get(0)?,r.get(1)?)))?)
}
fn events(data: &Value, google: bool) -> Result<Vec<Row>> {
    let arr = if google {
        data.get("items")
    } else {
        data.get("value")
    };
    let mut out = vec![];
    if let Some(arr) = arr {
        for v in arr.as_array().context(INVALID)?.iter().take(LIMIT) {
            let stamp = if let Some(dt) = v.pointer("/start/dateTime").and_then(Value::as_str) {
                date(dt)
            } else {
                value(v, "/start/date").into()
            };
            let where_ = value(
                v,
                if google {
                    "/location"
                } else {
                    "/location/displayName"
                },
            );
            let info = if where_.is_empty() {
                stamp
            } else {
                format!("{stamp} · {where_}")
            };
            out.push(row(
                value(v, if google { "/summary" } else { "/subject" }),
                &info,
                value(v, if google { "/htmlLink" } else { "/webLink" }),
            ))
        }
    }
    Ok(out)
}
fn graph_rows(key: &str, data: &Value) -> Result<Vec<Row>> {
    Ok(array(data, "/value")?
        .iter()
        .take(LIMIT)
        .map(|i| {
            if key == "outlook" {
                let from = value(i, "/from/emailAddress/address");
                let when = date(value(i, "/receivedDateTime"));
                row(
                    value(i, "/subject"),
                    &format!("{from} · {when}"),
                    value(i, "/webLink"),
                )
            } else {
                let what = if i.get("folder").is_some() {
                    "Carpeta"
                } else {
                    "Archivo"
                };
                row(
                    value(i, "/name"),
                    &format!("{what} · {}", date(value(i, "/lastModifiedDateTime"))),
                    value(i, "/webUrl"),
                )
            }
        })
        .collect())
}

#[derive(Clone)]
pub struct Session {
    client: Client,
    token: Option<String>,
    #[cfg(test)]
    fixture: Option<Url>,
}
impl Session {
    pub fn new(client: Client, token: Option<String>) -> Self {
        Self {
            client,
            token,
            #[cfg(test)]
            fixture: None,
        }
    }
    fn request(&self, url: &str) -> Result<RequestBuilder> {
        let target = Url::parse(url)?;
        let host = target.host_str().context(INVALID)?;
        ensure!(
            matches!(
                host,
                "api.github.com"
                    | "gmail.googleapis.com"
                    | "www.googleapis.com"
                    | "graph.microsoft.com"
            ) && target.scheme() == "https"
                && target.port().is_none(),
            "Origen de consulta no válido."
        );
        let dest = target.clone();
        #[cfg(test)]
        let dest = match &self.fixture {
            Some(base) => base.join(target.path())?,
            None => dest,
        };
        let mut req = self.client.get(dest);
        if host == "api.github.com" {
            req = req
                .header("Accept", "application/vnd.github+json")
                .header("X-GitHub-Api-Version", "2026-03-10");
        }
        if let Some(token) = &self.token {
            req = req.bearer_auth(token)
        }
        Ok(req)
    }
    async fn github(&self, p: Plugin, q: &str) -> Result<Vec<Row>> {
        let req = match p.key {
            "github" if q.contains('/') && !q.contains(' ') && !q.contains(':') => {
                self.request(&format!("{GITHUB}/repos/{}", repository(q)?))?
            }
            "github" => {
                ensure!(!q.is_empty(), "Escribe un tema o propietario/repositorio.");
                self.request(&format!("{GITHUB}/search/repositories"))?
                    .query(&[("q", q), ("per_page", "10")])
            }
            "repos" if !q.is_empty() => bail!("Usa :repos sin filtros o :github con una búsqueda."),
            "repos" => self
                .request(&format!("{GITHUB}/user/repos"))?
                .query(&[("sort", "updated"), ("per_page", "10")]),
            "issues" | "prs" => {
                let resource = if p.key == "prs" { "pulls" } else { "issues" };
                self.request(&format!("{GITHUB}/repos/{}/{resource}", repository(q)?))?
                    .query(&[("state", "open"), ("per_page", "30")])
            }
            _ => bail!("Acción de GitHub desconocida."),
        };
        github_rows(p.key, &get(req).await?)
    }
    async fn gmail(&self, q: &str) -> Result<Vec<Row>> {
        let mut req = self
            .request(GMAIL)?
            .query(&[("maxResults", "5"), ("fields", "messages(id)")]);
        if !q.is_empty() {
            req = req.query(&[("q", q)])
        }
        let data = get(req).await?;
        let Some(list) = data.get("messages").and_then(Value::as_array) else {
            return Ok(vec![]);
        };
        let mut requests = tokio::task::JoinSet::new();
        for (i, v) in list.iter().take(5).enumerate() {
            let id = value(v, "/id");
            ensure!(identifier(id), "{INVALID}");
            let req = self.request(&format!("{GMAIL}/{id}"))?.query(&[
                ("format", "metadata"),
                ("metadataHeaders", "Subject"),
                ("metadataHeaders", "From"),
                ("metadataHeaders", "Date"),
                ("fields", "threadId,payload(headers)"),
            ]);
            requests.spawn(async move { Ok::<_, anyhow::Error>((i, gmail_row(&get(req).await?))) });
        }
        let mut rows = vec![];
        while let Some(out) = requests.join_next().await {
            rows.push(out??)
        }
        rows.sort_by_key(|r| r.0);
        Ok(rows.into_iter().map(|(_, r)| r).collect())
    }
    async fn drive(&self, q: &str) -> Result<Vec<Row>> {
        let filter = if q.is_empty() {
            "trashed = false".into()
        } else {
            format!(
                "trashed = false and name contains '{}'",
                q.replace('\\', "\\\\").replace('\'', "\\'")
            )
        };
        let req = self.request(&format!("{GOOGLE}/drive/v3/files"))?.query(&[
            ("q", filter.as_str()),
            ("orderBy", "modifiedTime desc"),
            ("fields", "files(id,name,webViewLink,mimeType,modifiedTime)"),
            ("pageSize", "10"),
        ]);
        Ok(drive_rows(array(&get(req).await?, "/files")?))
    }
    pub async fn download(&self, id: &str) -> Result<(String, Vec<u8>)> {
        ensure!(identifier(id), "Selecciona un libro de Google Drive.");
        let url = format!("{GOOGLE}/drive/v3/files/{id}");
        let info = get(self
            .request(&url)?
            .query(&[("fields", "name,mimeType,size,capabilities(canDownload)")]))
        .await?;
        let name = value(&info, "/name");
        ensure!(
            study_file(name, value(&info, "/mimeType")),
            "Admite PDF con texto, EPUB, TXT o Markdown."
        );
        ensure!(
            info.pointer("/capabilities/canDownload")
                .and_then(Value::as_bool)
                != Some(false),
            "No tienes permiso de descarga."
        );
        let size = value(&info, "/size").parse::<usize>().ok();
        ensure!(
            size.is_none_or(|n| n <= study_books::MAX),
            "El libro supera 64 MiB."
        );
        let data = bytes(
            self.request(&url)?
                .query(&[("alt", "media")])
                .timeout(Duration::from_secs(90)),
            study_books::MAX,
        )
        .await?;
        ensure!(
            size.is_none_or(|n| n == data.len()),
            "El archivo cambió durante la descarga. Vuelve a consultarlo."
        );
        Ok((name.into(), data))
    }
    async fn graph(&self, key: &str, q: &str) -> Result<Vec<Row>> {
        let req = if key == "outlook" {
            let req = self.request(&format!("{GRAPH}/messages"))?.query(&[
                ("$select", "subject,from,receivedDateTime,webLink"),
                ("$top", "10"),
            ]);
            if q.is_empty() {
                req.query(&[("$orderby", "receivedDateTime desc")])
            } else {
                req.query(&[("$search", format!("\"{}\"", q.replace('"', " ")))])
            }
        } else {
            let mut url = Url::parse(&format!("{GRAPH}/drive/root"))?;
            if q.is_empty() {
                url.path_segments_mut()
                    .map_err(|_| anyhow::anyhow!(INVALID))?
                    .push("children");
            } else {
                url.path_segments_mut()
                    .map_err(|_| anyhow::anyhow!(INVALID))?
                    .push(&format!("search(q='{}')", q.replace('\'', "''")));
            }
            self.request(url.as_str())?.query(&[
                ("$select", "name,webUrl,folder,lastModifiedDateTime"),
                ("$top", "10"),
            ])
        };
        graph_rows(key, &get(req).await?)
    }
    pub async fn query(&self, m: &Memory, p: Plugin, q: &str) -> Result<Vec<Row>> {
        match p.key {
            "repos" | "github" | "issues" | "prs" => self.github(p, q).await,
            "drive" => self.drive(q).await,
            "gmail" => self.gmail(q).await,
            "onedrive" | "outlook" => self.graph(p.key, q).await,
            "mcal" | "gcal" => {
                let (start, end) = dates(m)?;
                let google = p.key == "gcal";
                let req = if google {
                    let b = self
                        .request(&format!("{GOOGLE}/calendar/v3/calendars/primary/events"))?
                        .query(&[
                            ("timeMin", start.as_str()),
                            ("timeMax", end.as_str()),
                            ("singleEvents", "true"),
                            ("orderBy", "startTime"),
                            ("maxResults", "10"),
                            ("fields", "items(summary,start,location,htmlLink)"),
                        ]);
                    if q.is_empty() {
                        b
                    } else {
                        b.query(&[("q", q)])
                    }
                } else {
                    ensure!(
                        q.is_empty(),
                        "El calendario de Microsoft admite :mcal sin filtros."
                    );
                    self.request(&format!("{GRAPH}/calendar/calendarView"))?
                        .query(&[
                            ("startDateTime", start.as_str()),
                            ("endDateTime", end.as_str()),
                            ("$top", "10"),
                            ("$orderby", "start/dateTime"),
                            ("$select", "subject,start,location,webLink"),
                        ])
                };
                events(&get(req).await?, google)
            }
            _ => bail!("Acción de consulta desconocida."),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plugins::{find, intent, validate_query};
    use axum::{
        http::{HeaderMap, Uri},
        response::{IntoResponse, Response},
        routing::get as route,
        Json, Router,
    };

    #[test]
    fn peticiones_de_usuario() {
        for (q, svc, search) in [
            ("Busca en Google Maps Café & Sol", "maps", "Café & Sol"),
            ("busca Rust en mi Drive", "drive", "Rust"),
            ("Revisa en mi Gmail from:ana", "gmail", "from:ana"),
            ("¿Cómo llegar a Rincón?", "ruta", "Rincón"),
            ("Consulta mi calendario de Outlook", "mcal", ""),
            ("Muéstrame mis últimos correos de Gmail", "gmail", ""),
            ("Busca libros en OneDrive", "onedrive", "libros"),
            (":github rust-lang/book", "github", "rust-lang/book"),
            ("Busca en Google Calendar Reunión", "gcal", "Reunión"),
        ] {
            let r = intent(q).unwrap();
            assert_eq!((r.service.as_str(), r.query.as_str()), (svc, search));
        }
        for q in [
            "Envía un correo en Gmail",
            "Elimina esto en Drive",
            "Crea un menú para GitHub",
            "¿Qué es Maps?",
            "Gracias",
            "Busca en un proyecto de Google Drive",
        ] {
            assert!(intent(q).is_none(), "{q}");
        }
        assert!(validate_query("hola\nmundo").is_err());
        assert!(validate_query(&"x".repeat(601)).is_err());
    }
    #[test]
    fn redireccion_y_destinos() -> Result<()> {
        let data = link(find("ruta")?, "Café & Sol | Rincón")?;
        let url = Url::parse(data["items"][0]["url"].as_str().unwrap())?;
        let pairs = url
            .query_pairs()
            .collect::<std::collections::HashMap<_, _>>();
        assert_eq!(pairs["origin"], "Café & Sol");
        assert_eq!(pairs["destination"], "Rincón");
        assert!(link(find("ruta")?, "x | ").is_err());
        assert!(link(find("ruta")?, "x | y | z").is_err());
        assert!(safe_url("https://example.org").is_none());
        assert!(safe_url("http://github.com").is_none());
        assert!(safe_url("https://team.sharepoint.com/test").is_some());
        assert!(repository("user/repo/extra").is_err());
        assert!(repository("git5loxosec/deus-ex-machina").is_ok());
        assert!(!study_file(
            "doc.pdf",
            "application/vnd.google-apps.document"
        ));
        assert!(!study_file("sub/test.txt", "text/plain"));
        assert!(study_file("Rust.EPUB", "application/epub+zip"));
        assert_eq!(
            date("2030-01-10T10:00:00.500-04:00"),
            "2030-01-10 10:00:00.500-04:00"
        );
        Ok(())
    }

    async fn fixtures(uri: Uri, headers: HeaderMap) -> Response {
        let params = Url::parse(&format!("http://localhost{uri}")).unwrap();
        let query = params
            .query_pairs()
            .collect::<std::collections::HashMap<_, _>>();
        assert!(headers.get("authorization").is_some());
        let v = match uri.path() {
            "/gmail/v1/users/me/messages" => {
                assert_eq!(query["maxResults"], "5");
                assert_eq!(query["q"], "is:unread");
                json!({"messages":[{"id":"msg1"},{"id":"msg2"}]})
            }
            "/gmail/v1/users/me/messages/msg1" | "/gmail/v1/users/me/messages/msg2" => {
                assert_eq!(query["format"], "metadata");
                assert_eq!(
                    params
                        .query_pairs()
                        .filter(|(k, _)| k == "metadataHeaders")
                        .count(),
                    3
                );
                let id = uri.path().rsplit('/').next().unwrap();
                json!({"threadId":id,"payload":{"headers":[{"name":"Subject","value":id},{"name":"From","value":"Ana"}]}})
            }
            "/drive/v3/files" => {
                assert_eq!(query["q"], "trashed = false and name contains 'L\\'Arte'");
                json!({"files":[{"id":"item-9","name":"L'Arte.txt","mimeType":"text/plain"},{"id":"item-2","name":"imagen.jpg","mimeType":"image/jpeg"}]})
            }
            "/drive/v3/files/item-9" if query.get("alt").is_some_and(|v| v == "media") => {
                return "Libro".into_response()
            }
            "/drive/v3/files/item-9" => {
                json!({"name":"L'Arte.txt","size":"5","mimeType":"text/plain","capabilities":{"canDownload":true}})
            }
            "/drive/v3/files/item-3" => json!({"name":"Grande.pdf","size":"90000000"}),
            "/drive/v3/files/item-4" => {
                json!({"name":"Otro.txt","capabilities":{"canDownload":false}})
            }
            "/calendar/v3/calendars/primary/events" => {
                assert!(query["timeMin"] < query["timeMax"]);
                json!({"items":[{"summary":"Vacaciones","start":{"date":"2030-02-03"}}]})
            }
            "/v1.0/me/calendar/calendarView" => {
                assert!(query["startDateTime"] < query["endDateTime"]);
                json!({"value":[{"subject":"Reunión","start":{"dateTime":"2030-01-01T10:00:00.0000000"},"location":{"displayName":"Sala 1"}}]})
            }
            "/v1.0/me/messages" => {
                assert_eq!(query["$search"], "\"viaje\"");
                assert!(!query["$select"].contains("body"));
                json!({"value":[{"subject":"Reserva","from":{"emailAddress":{"address":"ana@example.org"}}}]})
            }
            "/v1.0/me/drive/root/children" => json!({"value":[{"name":"Planos","folder":{}}]}),
            path if path.starts_with("/v1.0/me/drive/root/search(") => {
                json!({"value":[{"name":"Capítulo.pdf"}]})
            }
            "/repos/demo/libro/issues" => {
                json!([{"number":2,"title":"PR","pull_request":{}},{"number":1,"title":"Nota"}])
            }
            "/repos/demo/libro/pulls" => json!([{"number":2,"title":"PR"}]),
            "/user/repos" => json!([{"full_name":"demo/libro"}]),
            "/search/repositories" => {
                json!({"items":[{"full_name":"demo/libro","language":"Rust"}]})
            }
            _ => panic!("Consulta imprevista {uri}"),
        };
        Json(v).into_response()
    }

    #[tokio::test]
    async fn servicios_con_respuestas_locales() -> Result<()> {
        let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0)).await?;
        let base = Url::parse(&format!("http://{}", listener.local_addr()?))?;
        let job = tokio::spawn(async move {
            axum::serve(listener, Router::new().fallback(route(fixtures)))
                .await
                .unwrap()
        });
        let mut session = Session::new(Client::builder().no_proxy().build()?, Some("demo".into()));
        session.fixture = Some(base);
        let dir = std::env::temp_dir().join(crate::projects::random_id(12)?);
        std::fs::create_dir(&dir)?;
        let m = Memory::open(dir.clone())?;
        for (svc, query, title) in [
            ("github", "libro", "demo/libro"),
            ("repos", "", "demo/libro"),
            ("issues", "demo/libro", "#1 · Nota"),
            ("prs", "demo/libro", "#2 · PR"),
            ("gcal", "", "Vacaciones"),
            ("mcal", "", "Reunión"),
            ("gmail", "is:unread", "msg1"),
            ("drive", "L'Arte", "L'Arte.txt"),
            ("outlook", "viaje", "Reserva"),
            ("onedrive", "", "Planos"),
            ("onedrive", "capítulo", "Capítulo.pdf"),
        ] {
            let rows = session.query(&m, find(svc)?, query).await?;
            assert_eq!(rows[0].title, title, "{svc}");
            if svc == "drive" {
                assert_eq!(rows[0].book.as_deref(), Some("item-9"));
                assert!(rows[1].book.is_none());
            }
            if svc == "gmail" {
                assert_eq!(rows[1].title, "msg2");
                assert!(rows[0].detail.contains("Ana"));
            }
            if svc == "mcal" {
                assert!(rows[0].detail.contains("UTC · Sala 1"));
            }
        }
        assert_eq!(session.download("item-9").await?.1, b"Libro");
        for id in ["item-3", "item-4", "../libro"] {
            assert!(session.download(id).await.is_err());
        }
        assert!(session.request("https://example.org/").is_err());
        job.abort();
        std::fs::remove_dir_all(dir)?;
        Ok(())
    }
}
