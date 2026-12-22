//! Explicit, project-local reads through a trusted MCP stdio filesystem server.
use crate::projects;
use anyhow::{bail, ensure, Context, Result};
use serde_json::{json, Value};
use std::{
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
            ensure!(count > 0, "El servidor MCP cerró la conexión.");
            ensure!(
                count <= MAX_MESSAGE && line.ends_with(b"\n"),
                "Mensaje MCP incompleto o demasiado grande."
            );
            let reply: Value = serde_json::from_slice(&line)?;
            ensure!(reply["jsonrpc"] == "2.0", "Respuesta JSON-RPC inválida.");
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

    async fn initialize(&mut self) -> Result<()> {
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
            .await
    }

    async fn discover_read_tool(&mut self) -> Result<()> {
        let mut params = json!({});
        for _ in 0..8 {
            let page = self.request("tools/list", params).await?;
            let tools = page["tools"]
                .as_array()
                .context("Lista de herramientas inválida.")?;
            if tools.iter().any(|tool| {
                tool["name"] == TOOL
                    && tool["inputSchema"]["properties"]["path"]["type"] == "string"
            }) {
                return Ok(());
            }
            let Some(cursor) = page["nextCursor"].as_str() else {
                break;
            };
            ensure!(cursor.len() <= 2048, "Cursor MCP demasiado grande.");
            params = json!({"cursor":cursor});
        }
        bail!("El servidor no ofrece read_text_file con un argumento path compatible.")
    }

    async fn read(&mut self, path: &Path) -> Result<Value> {
        let path = path.to_str().context("Ruta MCP no UTF-8.")?;
        let reply = self
            .request("tools/call", json!({"name":TOOL,"arguments":{"path":path}}))
            .await?;
        ensure!(
            reply["isError"] != true,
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

pub async fn cli(project: &Path, argument: &str) -> Result<Value> {
    let root = project.join("mcp-docs");
    let relative = argument.strip_prefix("leer ");
    ensure!(
        argument == "herramientas" || relative.is_some(),
        "Usa :mcp herramientas o :mcp leer RUTA."
    );
    projects::real_dir(&root).context("Crea mcp-docs dentro de este proyecto.")?;
    let root = root.canonicalize()?;
    let document = if let Some(relative) = relative {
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
        Some(path)
    } else {
        None
    };
    let node = configured_path("DEM_MCP_NODE")?;
    let server = configured_path("DEM_MCP_FILESYSTEM")?;
    let mut server_process = Command::new(node)
        .arg(server)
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
    let result = tokio::time::timeout(Duration::from_secs(12), async {
        session.initialize().await?;
        session.discover_read_tool().await?;
        match document {
            Some(path) => session.read(&path).await,
            None => Ok(json!({"transport":"stdio","tools":[TOOL]})),
        }
    })
    .await;
    drop(session);
    if tokio::time::timeout(Duration::from_millis(500), server_process.wait())
        .await
        .is_err()
    {
        let _ = server_process.kill().await;
    }
    result.context("El servidor MCP superó el tiempo de espera.")?
}
