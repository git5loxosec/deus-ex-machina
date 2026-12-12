//! Una sola lectura coherente del historial y sus metadatos por actualización de Studio.
use crate::memory::Memory;
use anyhow::Result;
use serde_json::{json, Value};
use std::path::PathBuf;

const PAGE: usize = 12;

pub fn read(dir: PathBuf, before: Option<&str>, known: Option<&str>) -> Result<Value> {
    let (memory, db) = Memory::connect(dir)?;
    if before.is_none() {
        // El índice solo se publica al salir de planificación, ejecución y verificación.
        // Antes de tomar la instantánea, dar a las tareas huérfanas y propuestas caducadas
        // la misma oportunidad de recuperación que al abrir la terminal.
        let check:bool=db.query_row(
            "SELECT EXISTS(SELECT 1 FROM (SELECT seq FROM runs ORDER BY seq DESC LIMIT 1) last LEFT JOIN journal j ON j.seq=last.seq WHERE j.state IS NULL OR j.state='pending')",[],|r|r.get(0))?;
        if check {
            let _ = memory.lock();
        }
    }
    let tx = db.unchecked_transaction()?;
    let cursor = Memory::read_cursor(&tx)?;
    if before.is_none() && !cursor.is_empty() && known == Some(cursor.as_str()) {
        return Ok(json!({"idle":true}));
    }
    let mut runs = Memory::latest(&tx, (PAGE + 1) as i64, before)?;
    let more = runs.len() > PAGE;
    runs.truncate(PAGE);
    runs.reverse();
    Ok(
        json!({"cursor":cursor,"more":more,"runs":runs,"pins":Memory::read_pins(&tx)?,"cwd":memory.read_cwd(&tx)?}),
    )
}
