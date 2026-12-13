//! Respaldo local de conversaciones. No incluye propuestas ejecutables ni salidas de terminal.
use crate::{
    journal,
    memory::{clean, now, sensitive, Memory, Run},
    projects::{random_id, real_dir},
};
use anyhow::{ensure, Context, Result};
use rusqlite::params;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, OpenOptions},
    io::{BufRead, BufReader, BufWriter, Read, Write},
    os::unix::fs::OpenOptionsExt,
    path::PathBuf,
};

#[derive(Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum Record {
    Header {
        format: u32,
        project: String,
        created: u64,
    },
    Note {
        text: String,
    },
    Agenda {
        board: crate::agenda::Board,
    },
    Turn {
        run: Box<Run>,
    },
    End {
        rows: usize,
        sha256: String,
    },
}
fn path(m: &Memory, key: &str) -> Result<PathBuf> {
    ensure!(
        key.len() == 16 && key.bytes().all(|b| b.is_ascii_hexdigit()),
        "Usa el identificador de 16 caracteres del respaldo."
    );
    let dir = m.dir.join(".presence");
    real_dir(&dir)?;
    Ok(dir.join(format!("historial-{key}.jsonl")))
}
fn history(r: Run) -> Run {
    if journal::private(&r) {
        return Run {
            id: r.id,
            created: r.created,
            updated: r.updated,
            status: "archived".into(),
            prompt: "Operación local".into(),
            reply: "Contenido excluido del respaldo.".into(),
            ..Run::default()
        };
    }
    let status = match r.status.as_str() {
        "done" | "waiting" | "partial" | "failed" | "stopped" | "interrupted" | "expired"
        | "rejected" => r.status,
        _ => "archived".into(),
    };
    Run {
        id: r.id,
        created: r.created,
        updated: r.updated,
        status,
        prompt: clean(&r.prompt),
        goal: clean(&r.goal),
        reply: clean(&r.reply),
        reaction: r.reaction,
        evidence: clean(&r.evidence),
        criteria: r.criteria.iter().map(|s| clean(s)).collect(),
        decision: r.decision.map(|s| clean(&s)),
        origin: r.origin.map(|s| clean(&s)),
        resume_id: r.resume_id,
        task_id: r.task_id,
        need: r.need,
        portrait: r.portrait,
        ui_focus: r.ui_focus,
        ui_property: r.ui_property,
        provider: "Historial recuperado".into(),
        ..Run::default()
    }
}
fn push(w: &mut impl Write, hash: &mut Sha256, data: Record) -> Result<()> {
    let mut buf = serde_json::to_vec(&data)?;
    buf.push(b'\n');
    ensure!(
        buf.len() <= 2 * 1024 * 1024,
        "Turno demasiado grande para respaldar."
    );
    w.write_all(&buf)?;
    hash.update(buf);
    Ok(())
}
pub fn backup(m: &Memory, id: &str) -> Result<(String, PathBuf)> {
    let _guard = m.writable()?;
    let key = random_id(8)?;
    let file = path(m, &key)?;
    let mut w = BufWriter::new(
        OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&file)?,
    );
    let result = (|| -> Result<()> {
        let mut hash = Sha256::new();
        let mut count = 0;
        push(
            &mut w,
            &mut hash,
            Record::Header {
                format: 1,
                project: id.into(),
                created: now(),
            },
        )?;
        for pin in m.pins()?.into_iter().rev() {
            push(
                &mut w,
                &mut hash,
                Record::Note {
                    text: clean(&pin.text),
                },
            )?;
            count += 1
        }
        let db = m.db()?;
        let board = crate::agenda::read(&db)?;
        if !board.empty() {
            push(&mut w, &mut hash, Record::Agenda { board })?;
            count += 1;
        }
        let mut stmt = db.prepare("SELECT data FROM runs ORDER BY seq")?;
        let mut rows = stmt.query([])?;
        while let Some(row) = rows.next()? {
            let r = history(serde_json::from_str(&row.get::<_, String>(0)?)?);
            push(&mut w, &mut hash, Record::Turn { run: Box::new(r) })?;
            count += 1
        }
        serde_json::to_writer(
            &mut w,
            &Record::End {
                rows: count,
                sha256: format!("{:x}", hash.finalize()),
            },
        )?;
        w.write_all(b"\n")?;
        w.flush()?;
        w.get_ref().sync_all()?;
        Ok(())
    })();
    if let Err(error) = result {
        drop(w);
        let _ = fs::remove_file(&file);
        return Err(error);
    }
    Ok((key, file))
}
pub fn restore(m: &Memory, id: &str, key: &str) -> Result<usize> {
    let _guard = m.writable()?;
    let file = path(m, key)?;
    ensure!(file.symlink_metadata()?.is_file(), "Archivo no válido.");
    let f = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW)
        .open(file)?;
    let mut reader = BufReader::new(f);
    let mut db = m.db()?;
    let tx = db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    let empty:bool=tx.query_row("SELECT NOT EXISTS(SELECT 1 FROM runs) AND NOT EXISTS(SELECT 1 FROM pins) AND NOT EXISTS(SELECT 1 FROM routines)",[],|r|r.get(0))?;
    ensure!(empty && crate::agenda::read(&tx)?.empty(),"El proyecto ya tiene memoria. Para conservarla, abre el respaldo en otro espacio de trabajo vacío con el mismo identificador de proyecto.");
    let mut hash = Sha256::new();
    let mut count = 0usize;
    let mut line = Vec::new();
    let mut notes = 0;
    let mut header = false;
    loop {
        line.clear();
        let n = reader
            .by_ref()
            .take(2 * 1024 * 1024)
            .read_until(b'\n', &mut line)?;
        ensure!(n > 0 && line.last() == Some(&b'\n'), "Respaldo incompleto.");
        let record: Record =
            serde_json::from_slice(&line).context("Registro de memoria inválido")?;
        match record {
            Record::Header {
                format: 1, project, ..
            } if !header && project == id => header = true,
            Record::Agenda { board }
                if header && !board.empty() && crate::agenda::read(&tx)?.empty() =>
            {
                board.store(&tx)?;
                count += 1;
            }
            Record::Note { text } if header => {
                ensure!(
                    notes < 16
                        && !text.is_empty()
                        && text.chars().count() <= 320
                        && !sensitive(&text),
                    "Nota no válida"
                );
                tx.execute("INSERT INTO pins(text) VALUES(?)", [text])?;
                count += 1;
                notes += 1;
            }
            Record::Turn { run } if header => {
                let r = history(*run);
                ensure!(
                    !r.id.is_empty()
                        && r.id.len() <= 80
                        && r.id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-'),
                    "Turno no válido."
                );
                tx.execute(
                    "INSERT INTO runs(id,data,todo) VALUES(?,?,NULL)",
                    params![r.id, serde_json::to_string(&r)?],
                )?;
                journal::index(&tx, tx.last_insert_rowid(), &r)?;
                count += 1
            }
            Record::End { rows, sha256 } if header => {
                ensure!(
                    rows == count
                        && sha256 == format!("{:x}", hash.finalize())
                        && reader.fill_buf()?.is_empty(),
                    "El respaldo está incompleto o dañado."
                );
                break;
            }
            _ => anyhow::bail!("Versión o proyecto incorrecto en el respaldo."),
        }
        hash.update(&line);
    }
    tx.commit()?;
    Ok(count)
}
