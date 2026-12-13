//! Entradas de la biblioteca. Solo la terminal local puede elegir rutas del teléfono.
use crate::{
    defense,
    memory::{clean, clip, Memory},
    presence::Presence,
    projects, study,
};
use anyhow::{bail, ensure, Context, Result};
use rusqlite::{params, OptionalExtension};
use sha2::{Digest, Sha256};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Stdio,
    time::Duration,
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    process::Command,
};

pub const MAX: usize = 64 * 1024 * 1024;
const OUTPUT: usize = 16 * 1024 * 1024;
const FORMATS: &[&str] = &["pdf", "epub", "txt", "md"];
fn ext(p: &Path) -> String {
    p.extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase()
}

// Entrada y salida por tuberías. Ni el nombre ni el contenido se interpolan en comandos.
async fn extract(kind: &str, data: &[u8]) -> Result<String> {
    let (executable, args, missing) = match kind {
        "txt" | "md" => {
            ensure!(
                data.len() <= OUTPUT && !data.contains(&0),
                "Se requiere texto UTF-8 de hasta 16 MiB."
            );
            return Ok(std::str::from_utf8(data)
                .context("Convierte el libro a UTF-8.")?
                .to_owned());
        }
        "pdf" => {
            ensure!(data.starts_with(b"%PDF-"), "Cabecera PDF incorrecta.");
            (
                "pdftotext",
                vec!["-enc", "UTF-8", "-layout", "-", "-"],
                "Falta pdftotext. En Termux usa pkg install poppler.",
            )
        }
        "epub" => {
            ensure!(
                data.starts_with(b"PK\x03\x04"),
                "Contenedor EPUB incorrecto."
            );
            (
                "python3",
                vec!["-I", "-S", "-c", include_str!("study_epub.py")],
                "Falta Python para EPUB. En Termux usa pkg install python.",
            )
        }
        _ => bail!("Selecciona PDF, EPUB, TXT o MD."),
    };
    let run = async {
        let mut cmd = Command::new(executable);
        cmd.env_clear();
        for key in ["PATH", "PREFIX", "LD_LIBRARY_PATH", "TMPDIR", "LANG"] {
            if let Some(value) = std::env::var_os(key) {
                cmd.env(key, value);
            }
        }
        let mut child = cmd
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .kill_on_drop(true)
            .spawn()
            .context(missing)?;
        let mut stdin = child.stdin.take().context("Falta el canal de entrada.")?;
        let mut stdout = child
            .stdout
            .take()
            .context("Falta el canal de salida.")?
            .take((OUTPUT + 1) as u64);
        let mut out = Vec::new();
        let send = async move {
            stdin.write_all(data).await?;
            stdin.shutdown().await
        };
        let read = async {
            stdout.read_to_end(&mut out).await?;
            ensure!(
                out.len() <= OUTPUT,
                "Más de 16 MiB de texto. Divide el libro en tomos."
            );
            Ok::<_, anyhow::Error>(())
        };
        tokio::try_join!(
            async { send.await.context("El lector interrumpió la lectura.") },
            read
        )?;
        ensure!(
            child.wait().await?.success(),
            "Libro protegido, dañado o incompatible. Comprueba que se pueda seleccionar el texto."
        );
        Ok(String::from_utf8(out)?)
    };
    tokio::time::timeout(Duration::from_secs(90), run)
        .await
        .context("El lector tardó más de 90 segundos. Divide el libro.")?
}

pub struct Location {
    shelf: i64,
    path: String,
    size: u64,
    stamp: String,
}
fn record(db: &rusqlite::Connection, loc: &Option<Location>, doc: i64) -> Result<()> {
    if let Some(l) = loc {
        ensure!(
            db.query_row(
                "SELECT EXISTS(SELECT 1 FROM study_shelves WHERE id=?)",
                [l.shelf],
                |r| r.get::<_, bool>(0)
            )?,
            "Carpeta desvinculada."
        );
        let old = db
            .query_row(
                "SELECT doc FROM study_paths WHERE shelf=? AND path=?",
                params![l.shelf, l.path],
                |r| r.get::<_, i64>(0),
            )
            .optional()?;
        db.execute(
            "INSERT OR REPLACE INTO study_paths(shelf,path,size,stamp,doc) VALUES(?,?,?,?,?)",
            params![l.shelf, l.path, l.size, l.stamp, doc],
        )?;
        // Reemplazo atómico. Otra copia o un libro importado por separado retiene el índice.
        if let Some(prior) = old.filter(|v| *v != doc) {
            db.execute("DELETE FROM study_docs WHERE id=?1 AND saved=0 AND NOT EXISTS (SELECT 1 FROM study_paths WHERE doc=?1)",[prior])?;
        }
    } else {
        db.execute("UPDATE study_docs SET saved=1 WHERE id=?", [doc])?;
    }
    Ok(())
}

pub async fn add(
    app: &Presence,
    m: &Memory,
    name: &str,
    data: &[u8],
    loc: Option<Location>,
) -> Result<String> {
    let epoch = defense::status(&app.store.root)?;
    epoch.allow()?;
    let _guard = m.writable()?;
    ensure!(
        !data.is_empty() && data.len() <= MAX,
        "Cada libro debe pesar entre 1 byte y 64 MiB."
    );
    let p = Path::new(name);
    let title = clip(
        &clean(
            p.file_name()
                .and_then(|s| s.to_str())
                .context("Falta el nombre del libro.")?,
        )
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" "),
        160,
    );
    let kind = ext(p);
    ensure!(
        FORMATS.contains(&kind.as_str()),
        "Solo PDF, EPUB, TXT o MD."
    );
    let sha = format!("{:x}", Sha256::digest(data));
    let cached = study::open(m)?
        .query_row(
            "SELECT id FROM study_docs WHERE sha=? AND url IS NULL",
            [&sha],
            |r| r.get::<_, i64>(0),
        )
        .optional()?;
    if let Some(id) = cached {
        let mut db = m.db()?;
        let tx = db.transaction()?;
        record(&tx, &loc, id)?;
        tx.commit()?;
        return Ok(format!("Ya indexado · #{id} · {title}"));
    }
    let text = extract(&kind, data).await?;
    let mem = m.clone();
    let root = app.store.root.clone();
    tokio::task::spawn_blocking(move || {
        defense::status(&root)?.check(&epoch.generation)?;
        let mut db = mem.db()?;
        let tx = db.transaction()?;
        let (id, pages, chunks) = study::store(&tx, &title, &kind, &sha, &text, None)?;
        record(&tx, &loc, id)?;
        defense::status(&root)?.check(&epoch.generation)?;
        tx.commit()?;
        let review = study::review_local(&db)
            .err()
            .map(|e| format!(" · revisión pendiente ({e})"))
            .unwrap_or_default();
        let unit = match kind.as_str() {
            "pdf" => "páginas",
            "epub" => "secciones",
            _ => "bloques",
        };
        Ok(format!(
            "Indexado · #{id} · {title} · {pages} {unit} · {chunks} fragmentos{review}"
        ))
    })
    .await?
}

fn path(input: &str) -> Result<PathBuf> {
    let text = input.trim().trim_matches(['\'', '"']);
    ensure!(
        !text.is_empty(),
        "Indica el archivo o la carpeta. Ejemplo · :estudiar ~/storage/downloads/Rust.pdf"
    );
    let p = if let Some(tail) = text
        .strip_prefix("~/")
        .or_else(|| text.strip_prefix("$HOME/"))
    {
        dirs::home_dir().context("Falta HOME.")?.join(tail)
    } else {
        PathBuf::from(text)
    };
    p.canonicalize().context("Ruta inaccesible. Comprueba el nombre y los permisos. En Termux puedes usar termux-setup-storage.")
}

async fn scan(app: &Presence, m: &Memory, id: i64, dir: &Path) -> Result<String> {
    ensure!(
        dir.is_dir() && dir.canonicalize()? == dir,
        "La carpeta cambió de ubicación o ya no está disponible."
    );
    let mut stack = vec![(dir.to_owned(), 0)];
    let (mut read, mut skipped, mut errors, mut count) = (0, 0, Vec::new(), 0);
    let mut updated = 0;
    let mut changes = Vec::new();
    let mut partial = false;
    'walk: while let Some((folder, depth)) = stack.pop() {
        let entries = match fs::read_dir(&folder) {
            Ok(it) => it,
            Err(_) => {
                errors.push("Una subcarpeta es inaccesible.".into());
                continue;
            }
        };
        for entry in entries {
            count += 1;
            if count > 50000 {
                partial = true;
                break 'walk;
            }
            let Ok(e) = entry else {
                errors.push("Entrada inaccesible".into());
                continue;
            };
            if e.file_name().to_string_lossy().starts_with('.') {
                continue;
            }
            let ty = e.file_type()?;
            let file = e.path();
            if ty.is_dir() {
                if depth < 16 {
                    stack.push((file, depth + 1))
                } else {
                    partial = true
                }
                continue;
            }
            if !ty.is_file() || !FORMATS.contains(&ext(&file).as_str()) {
                continue;
            }
            let name = e.file_name().to_string_lossy().to_string();
            let result: Result<Option<String>> = async {
                ensure!(
                    file.canonicalize()? == file && file.starts_with(dir),
                    "Ruta fuera de la carpeta."
                );
                let md = e.metadata()?;
                let loc = Location {
                    shelf: id,
                    path: file
                        .strip_prefix(dir)?
                        .to_str()
                        .context("Nombre no UTF-8.")?
                        .to_owned(),
                    size: md.len(),
                    stamp: format!("{:?}", md.modified()?),
                };
                let old = if id > 0 {
                    m.db()?
                        .query_row(
                            "SELECT size,stamp FROM study_paths WHERE shelf=? AND path=?",
                            params![id, loc.path],
                            |r| Ok((r.get::<_, u64>(0)?, r.get::<_, String>(1)?)),
                        )
                        .optional()?
                } else {
                    None
                };
                if old
                    .as_ref()
                    .is_some_and(|v| v.0 == loc.size && v.1 == loc.stamp)
                {
                    return Ok(None);
                }
                let bytes = projects::bytes(&file, MAX)?;
                let note = add(app, m, &name, &bytes, (id > 0).then_some(loc)).await?;
                if old.is_some() {
                    updated += 1;
                }
                Ok(Some(note))
            }
            .await;
            match result {
                Ok(Some(msg)) if msg.starts_with("Indexado") => {
                    read += 1;
                    if changes.len() < 10 {
                        changes.push(msg)
                    }
                }
                Ok(_) => skipped += 1,
                Err(err) => errors.push(format!("{} · {err}", clean(&name))),
            }
            if errors.len() >= 100 {
                partial = true;
                break 'walk;
            }
        }
    }
    let header=format!("Carpeta · {} · {read} nuevos · {updated} revisados · {skipped} sin duplicar · {} incidencias{}",clean(&dir.display().to_string()),errors.len(),if partial{" · recorrido parcial, divide la carpeta"}else{""});
    Ok(std::iter::once(header)
        .chain(changes)
        .chain(errors.into_iter().take(12))
        .collect::<Vec<_>>()
        .join("\n"))
}

pub async fn cli(app: &Presence, m: &Memory, line: &str) -> Result<String> {
    let (cmd, arg) = line.trim().split_once(' ').unwrap_or((line, ""));
    let arg = arg.trim();
    if cmd == ":estudiar" {
        let file = path(arg)?;
        if file.is_dir() {
            return scan(app, m, 0, &file).await;
        }
        let bytes = projects::bytes(&file, MAX)?;
        return add(app, m, &file.to_string_lossy(), &bytes, None).await;
    }
    if cmd == ":biblioteca" {
        let (op, tail) = arg.split_once(' ').unwrap_or((arg, ""));
        let db = study::open(m)?;
        if op == "vincular" {
            let dir = path(tail)?;
            ensure!(
                dir.is_dir() && dir.parent().is_some(),
                "Elige una carpeta de libros."
            );
            let p = dir.to_str().context("Ruta no UTF-8.")?;
            let id = {
                let _guard = m.writable()?;
                db.execute("INSERT OR IGNORE INTO study_shelves(root) VALUES(?)", [p])?;
                db.query_row("SELECT id FROM study_shelves WHERE root=?", [p], |r| {
                    r.get(0)
                })?
            };
            return Ok(format!(
                "Carpeta vinculada #{id}\n{}",
                scan(app, m, id, &dir).await?
            ));
        }
        if op == "desvincular" {
            let _guard = m.writable()?;
            ensure!(
                db.execute(
                    "DELETE FROM study_shelves WHERE id=?",
                    [tail.trim().parse::<i64>()?]
                )? > 0,
                "Carpeta desconocida."
            );
            return Ok("Carpeta desvinculada. Los fragmentos ya estudiados se conservan.".into());
        }
        if let Some(num) = arg.strip_prefix("quitar ") {
            let _guard = m.writable()?;
            study::remove(m, num.trim().parse()?)?;
            return Ok("Índice retirado. El original se conserva.".into());
        }
        if matches!(arg, "contexto si" | "contexto no") {
            let _guard = m.writable()?;
            study::set_context(m, arg == "contexto si")?;
            return Ok(format!("Lecturas en tareas de IA · {}", &arg[9..]));
        }
        if matches!(arg, "oficial si" | "oficial no") {
            let _guard = m.writable()?;
            study::set_online(m, arg == "oficial si")?;
            return Ok(format!("Consulta oficial · {}", &arg[8..]));
        }
        let roots = db
            .prepare("SELECT id,root FROM study_shelves ORDER BY id")?
            .query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        if arg == "sincronizar" {
            ensure!(
                !roots.is_empty(),
                "Usa :biblioteca vincular ~/storage/shared/Books"
            );
            let mut notes = Vec::new();
            for (id, p) in roots {
                notes.push(
                    scan(app, m, id, Path::new(&p))
                        .await
                        .unwrap_or_else(|e| format!("#{id} · {e}")),
                )
            }
            return Ok(notes.join("\n"));
        }
        if arg.is_empty() {
            let mut lines = vec![study::catalog_text(m)?];
            for (id, p) in roots {
                lines.push(format!("Carpeta #{id} · {}", clean(&p)))
            }
            return Ok(lines.join("\n"));
        }
        ensure!(arg=="actualizar","Usa :biblioteca, vincular RUTA, sincronizar, desvincular ID, quitar ID, oficial si/no, contexto si/no o actualizar.");
        return study::refresh(m).await;
    }
    let q = study::question(line).context("Usa :investigar tema")?;
    let answer = study::ask(app, m, q, cmd == ":explicar").await?;
    Ok(answer.text)
}
