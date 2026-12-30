//! Explicit, project-local reads through a trusted MCP stdio filesystem server.
use crate::projects;
use anyhow::{bail, ensure, Context, Result};
use serde_json::{json, Value};
use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
    process::Stdio,
    time::Duration,
};
use tokio::{
    io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader},
    process::{ChildStdin, ChildStdout, Command},
};

const TOOL: &str = "read_text_file";
const MAX_FILE: usize = 16 * 1024;
const MAX_MESSAGE: usize = 256 * 1024;

struct Session {
    input: ChildStdin,
    output: BufReader<ChildStdout>,
    next_id: u64,
}

impl Session {
    async fn send(&mut self, message: Value) -> Result<()> {
        let mut line = serde_json::to_vec(&message)?;
        line.push(b'\n');
        self.input.write_all(&line).await?;
        self.input.flush().await?;
        Ok(())
    }

    async fn request(&mut self, method: &str, params: Value) -> Result<Value> {
        let id = self.next_id;
        self.next_id += 1;
        self.send(json!({"jsonrpc":"2.0","id":id,"method":method,"params":params}))
            .await?;

        for _ in 0..32 {
            let mut line = Vec::new();
            let count = (&mut self.output)
                .take((MAX_MESSAGE + 1) as u64)
                .read_until(b'\n', &mut line)
                .await?;
            if count == 0 {
                return Err(std::io::Error::from(std::io::ErrorKind::UnexpectedEof).into());
            }
            ensure!(
                count <= MAX_MESSAGE && line.ends_with(b"\n"),
                "Mensaje MCP incompleto o demasiado grande."
            );
            let reply: Value = serde_json::from_slice(&line)?;
            ensure!(reply["jsonrpc"] == "2.0", "Respuesta JSON-RPC inválida.");
            if reply.get("method").is_some() {
                ensure!(
                    reply["method"].is_string()
                        && reply.get("result").is_none()
                        && reply.get("error").is_none(),
                    "Mensaje MCP ambiguo"
                );
            }
            if let Some(method) = reply["method"].as_str() {
                if let Some(request_id) = reply.get("id") {
                    let response = if method == "ping" {
                        json!({"jsonrpc":"2.0","id":request_id,"result":{}})
                    } else {
                        json!({"jsonrpc":"2.0","id":request_id,"error":{
                            "code":-32601,"message":"Method not supported by DEM"
                        }})
                    };
                    self.send(response).await?;
                }
                continue;
            }
            ensure!(
                reply["id"].as_u64() == Some(id),
                "Respuesta MCP fuera de secuencia."
            );
            ensure!(
                reply.get("error").is_none(),
                "El servidor rechazó {method}."
            );
            return reply
                .get("result")
                .cloned()
                .context("Resultado MCP ausente.");
        }
        bail!("Demasiados mensajes MCP antes de la respuesta.")
    }

    async fn initialize(&mut self) -> Result<String> {
        let reply = self
            .request(
                "initialize",
                json!({"protocolVersion":"2025-11-25","capabilities":{},
                    "clientInfo":{"name":"DEM","version":env!("CARGO_PKG_VERSION")}}),
            )
            .await?;
        ensure!(
            matches!(
                reply["protocolVersion"].as_str(),
                Some("2025-11-25" | "2025-06-18" | "2025-03-26" | "2024-11-05")
            ) && reply["capabilities"]["tools"].is_object(),
            "El servidor no ofrece herramientas en una versión MCP compatible."
        );
        self.send(json!({"jsonrpc":"2.0","method":"notifications/initialized"}))
            .await?;
        Ok(reply["protocolVersion"].as_str().unwrap().to_owned())
    }

    async fn discover_read_tool(&mut self) -> Result<(usize, usize)> {
        let mut params = json!({});
        let mut cursors = BTreeSet::new();
        let mut count = 0usize;
        let mut found = false;
        for pages in 1..=8 {
            let page = self.request("tools/list", params).await?;
            let tools = page["tools"]
                .as_array()
                .context("Lista de herramientas inválida.")?;
            ensure!(tools.len() <= 128, "Página MCP demasiado grande.");
            count += tools.len();
            for tool in tools {
                // Never use or pass through descriptions, instructions, or arbitrary tools.
                if tool["name"] != TOOL {
                    continue;
                }
                ensure!(!found, "Herramienta MCP duplicada.");
                let schema = &tool["inputSchema"];
                ensure!(
                    schema["type"] == "object"
                        && schema["properties"]["path"]["type"] == "string"
                        && schema["required"]
                            .as_array()
                            .is_some_and(|keys| keys.len() == 1
                                && keys.first().is_some_and(|key| key == "path")),
                    "Esquema incompatible para read_text_file."
                );
                found = true;
            }
            match page.get("nextCursor") {
                None | Some(Value::Null) => {
                    ensure!(
                        found,
                        "El servidor no ofrece read_text_file con un argumento path compatible."
                    );
                    return Ok((pages, count));
                }
                Some(Value::String(cursor)) => {
                    ensure!(
                        !cursor.is_empty()
                            && cursor.len() <= 2048
                            && cursors.insert(cursor.to_owned()),
                        "Cursor MCP inválido o repetido."
                    );
                    params = json!({"cursor":cursor});
                }
                _ => bail!("Cursor MCP inválido."),
            }
        }
        bail!("El inventario MCP supera el límite de páginas.")
    }

    async fn read(&mut self, path: &Path) -> Result<Value> {
        let path = path.to_str().context("Ruta MCP no UTF-8.")?;
        let reply = self
            .request("tools/call", json!({"name":TOOL,"arguments":{"path":path}}))
            .await?;
        ensure!(
            reply
                .get("isError")
                .is_none_or(|v| v.as_bool() == Some(false)),
            "El servidor MCP no pudo leer el documento."
        );
        let content = reply["content"]
            .as_array()
            .context("Contenido MCP inválido.")?;
        ensure!(
            content.len() == 1 && content[0]["type"] == "text",
            "Se esperaba un documento de texto."
        );
        let document = content[0]["text"].as_str().context("Texto MCP ausente.")?;
        ensure!(
            document.len() <= MAX_FILE,
            "Documento MCP demasiado grande."
        );
        Ok(json!({"tool":TOOL,"source":path,"text":document}))
    }
}

fn configured_path(key: &str) -> Result<PathBuf> {
    let path = PathBuf::from(std::env::var_os(key).with_context(|| format!("Configura {key}."))?);
    ensure!(path.is_absolute(), "{key} requiere una ruta absoluta.");
    let path = path
        .canonicalize()
        .with_context(|| format!("Ruta inválida en {key}."))?;
    ensure!(path.is_file(), "{key} requiere un archivo.");
    Ok(path)
}

type Identity = (PathBuf, PathBuf, PathBuf);
struct Live {
    key: Identity,
    child: tokio::process::Child,
    session: Session,
    protocol: String,
    lease: std::time::Instant,
}
static LIVE: tokio::sync::Mutex<Option<Live>> = tokio::sync::Mutex::const_new(None);
const TTL: Duration = Duration::from_secs(30);

fn transport41(e: &anyhow::Error) -> bool {
    e.downcast_ref::<std::io::Error>().is_some_and(|err| {
        matches!(
            err.kind(),
            std::io::ErrorKind::UnexpectedEof
                | std::io::ErrorKind::BrokenPipe
                | std::io::ErrorKind::ConnectionReset
        )
    })
}
pub async fn cli(project: &Path, argument: &str, interactive: bool) -> Result<Value> {
    let root = project.join("mcp-docs");
    let batch = argument.strip_prefix("lote ");
    let relative = argument.strip_prefix("leer ");
    ensure!(
        matches!(argument, "herramientas" | "diagnostico") || relative.is_some() || batch.is_some(),
        "Usa :mcp herramientas, :mcp diagnostico o :mcp leer RUTA."
    );
    projects::real_dir(&root).context("Crea mcp-docs dentro de este proyecto.")?;
    let root = root.canonicalize()?;
    let paths: Vec<String> = match batch {
        Some(array) => {
            let paths: Vec<String> = serde_json::from_str(array)?;
            ensure!(
                (1..=4).contains(&paths.len()),
                "Usa de uno a cuatro archivos."
            );
            paths
        }
        None => relative.map(String::from).into_iter().collect(),
    };
    let mut documents = Vec::new();
    for name in &paths {
        let relative = name.as_str();
        ensure!(
            matches!(
                Path::new(relative).extension().and_then(|ext| ext.to_str()),
                Some("md" | "txt")
            ),
            "Se admiten documentos .md y .txt."
        );
        let path = projects::resolve(&root, relative)?;
        let data = projects::bytes(&path, MAX_FILE)?;
        ensure!(
            std::str::from_utf8(&data).is_ok(),
            "Se requiere texto UTF-8."
        );
        documents.push((path, data));
    }
    let node = configured_path("DEM_MCP_NODE")?;
    let server = configured_path("DEM_MCP_FILESYSTEM")?;
    let key = (root.clone(), node.clone(), server.clone());
    let mut lock = LIVE.lock().await;
    let mut old = lock
        .take()
        .filter(|p| interactive && p.key == key && p.lease.elapsed() < TTL);
    let request = async {
        for attempt in 0..2 {
            let mut live = if let Some(old) = old.take() {
                old
            } else {
                let mut server_process = Command::new(&node)
                    .arg(&server)
                    .arg(&root)
                    .current_dir(&root)
                    .env_clear()
                    .stdin(Stdio::piped())
                    .stdout(Stdio::piped())
                    .stderr(Stdio::null())
                    .kill_on_drop(true)
                    .spawn()
                    .context("No se pudo iniciar el servidor MCP configurado.")?;
                let mut session = Session {
                    input: server_process
                        .stdin
                        .take()
                        .context("MCP stdin no disponible.")?,
                    output: BufReader::new(
                        server_process
                            .stdout
                            .take()
                            .context("MCP stdout no disponible.")?,
                    ),
                    next_id: 1,
                };

                let protocol = match session.initialize().await {
                    Err(e) if attempt == 0 && transport41(&e) => continue,
                    result => result?,
                };
                Live {
                    key: key.clone(),
                    child: server_process,
                    session,
                    protocol,
                    lease: std::time::Instant::now(),
                }
            };
            let result:Result<Value>=async{
        let protocol=&live.protocol;
        let session=&mut live.session;
        let (pages, count) = session.discover_read_tool().await?;
        let mut results=Vec::new();
        for (path,before) in &documents {
                let result = session.read(&path).await?;
                // A trusted stdio server still cannot silently substitute
                // different document contents or mask a concurrent change.
                let relative = path.strip_prefix(&root)?.to_str().context("Ruta MCP no UTF-8.")?;
                let verified = projects::resolve(&root, relative)?;
                ensure!(&verified == path && &projects::bytes(&verified, MAX_FILE)? == before,
                        "El documento MCP cambió durante la lectura.");
                ensure!(result["text"].as_str().is_some_and(|t| t.as_bytes() == before),
                        "La respuesta MCP no coincide con el documento local.");
                results.push(result);
        }
        if batch.is_some(){return Ok(json!({"documents":results,"verified":true}));}
        match results.pop(){
            Some(r)=>Ok(r),
            None if argument == "diagnostico" => Ok(json!({"transport":"stdio","protocol":protocol,"tools":[TOOL],"pages":pages,"discovered_count":count,"ignored_count":count.saturating_sub(1),"scope":"explicit project-local read only","server_trust":"explicitly configured trusted process","os_sandbox":false,"autonomous_execution":false})),
            None => Ok(json!({"transport":"stdio","tools":[TOOL]})),
        }
        }.await;
            if let Err(ref err) = result {
                // Retry only idempotent reads after loss of the transport.
                // Never retry bad schemas, tool errors or a mismatched receipt.
                if attempt == 0 && transport41(err) {
                    continue;
                }
            } else {
                // Check all earlier documents again after the last response.
                for (path, before) in &documents {
                    let rel = path
                        .strip_prefix(&root)?
                        .to_str()
                        .context("Ruta no UTF-8")?;
                    ensure!(
                        &projects::resolve(&root, rel)? == path
                            && &projects::bytes(path, MAX_FILE)? == before,
                        "El lote cambió durante la lectura"
                    );
                }
                if interactive {
                    let token = std::time::Instant::now();
                    live.lease = token;
                    *lock = Some(live);
                    tokio::spawn(async move {
                        tokio::time::sleep(TTL).await;
                        let mut guard = LIVE.lock().await;
                        if guard.as_ref().is_some_and(|p| p.lease == token) {
                            guard.take();
                        }
                    });
                } else {
                    drop(live.session);
                    let _ =
                        tokio::time::timeout(Duration::from_millis(500), live.child.wait()).await;
                }
            }
            return result;
        }
        bail!("Transporte MCP cerrado")
    };
    tokio::time::timeout(Duration::from_secs(12), request)
        .await
        .context("El servidor MCP superó el tiempo de espera.")?
}
