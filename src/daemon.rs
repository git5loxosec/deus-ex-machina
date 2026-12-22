//! Instancia supervisada local; no conserva la clave HTTP.
use crate::{
    memory::now,
    projects::{atomic, bytes, real_dir},
};
use anyhow::{ensure, Context, Result};
use fs2::FileExt;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    fs::{File, OpenOptions},
    io::ErrorKind,
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
};

const LOCK: &str = ".daemon.lock";
const STATE: &str = ".daemon.json";

#[derive(Serialize, Deserialize)]
struct Record {
    pid: u32,
    started: u64,
    updated: u64,
    phase: String,
    port: Option<u16>,
}

pub struct Lease {
    _lock: File,
    state: PathBuf,
    record: Record,
}

fn lock_file(root: &Path, create: bool) -> std::io::Result<File> {
    let f = OpenOptions::new()
        .read(true)
        .write(true)
        .create(create)
        .truncate(false)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(root.join(LOCK))?;
    if !f.metadata()?.is_file() {
        return Err(std::io::Error::new(
            ErrorKind::InvalidData,
            "Bloqueo de Daemon no regular",
        ));
    }
    Ok(f)
}

impl Lease {
    pub fn acquire(root: &Path) -> Result<Self> {
        real_dir(root)?;
        let lock = lock_file(root, true)?;
        FileExt::try_lock_exclusive(&lock)
            .context("Ya hay un Daemon o el bloqueo no está disponible")?;
        let stamp = now();
        let lease = Self {
            _lock: lock,
            state: root.join(STATE),
            record: Record {
                pid: std::process::id(),
                started: stamp,
                updated: stamp,
                phase: "starting".into(),
                port: None,
            },
        };
        lease.persist()?;
        Ok(lease)
    }

    fn persist(&self) -> Result<()> {
        atomic(&self.state, &serde_json::to_vec(&self.record)?)
    }

    pub fn running(&mut self, port: u16) -> Result<()> {
        ensure!(port != 0, "Puerto de Daemon inválido");
        self.record.phase = "running".into();
        self.record.updated = now();
        self.record.port = Some(port);
        self.persist()
    }

    pub fn finish(&mut self) -> Result<()> {
        self.record.phase = "stopped".into();
        self.record.updated = now();
        self.record.port = None;
        self.persist()
    }
}

pub fn status(root: &Path) -> Result<Value> {
    if !root.try_exists()? {
        return Ok(json!({"status":"inactive"}));
    }
    real_dir(root)?;
    let lock = match lock_file(root, false) {
        Ok(f) => f,
        Err(e) if e.kind() == ErrorKind::NotFound => {
            return Ok(json!({"status":"inactive"}));
        }
        Err(e) => return Err(e.into()),
    };
    // La propiedad del bloqueo, no la mera existencia de un PID, acredita actividad.
    let held = match FileExt::try_lock_exclusive(&lock) {
        Ok(()) => false,
        Err(e) if e.kind() == ErrorKind::WouldBlock => true,
        Err(e) => return Err(e.into()),
    };
    let path = root.join(STATE);
    if !path.try_exists()? {
        return Ok(json!({"status":if held {"starting"} else {"inactive"}}));
    }
    let r: Record = serde_json::from_slice(&bytes(&path, 4096)?)?;
    let phase = if held {
        match r.phase.as_str() {
            "running" => "running",
            "stopped" => "stopping",
            _ => "starting",
        }
    } else if r.phase == "stopped" {
        "stopped"
    } else {
        "interrupted"
    };
    Ok(json!({
        "status":phase,
        "pid":r.pid,
        "started":r.started,
        "updated":r.updated,
        "port":if phase == "running" {r.port} else {None}
    }))
}

pub async fn shutdown_signal() -> Result<()> {
    let mut terminate = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())?;
    tokio::select! {
        result=tokio::signal::ctrl_c()=>result?,
        _=terminate.recv()=>{},
    }
    Ok(())
}
