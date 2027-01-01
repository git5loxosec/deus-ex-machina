//! Contención local. La autoridad se aplica en Rust y solo cubre los recursos de DEM.
use crate::{
    memory::now,
    projects::{atomic, bytes, hash, random_id},
};
use anyhow::{ensure, Context, Result};
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File, OpenOptions},
    os::unix::fs::OpenOptionsExt,
    path::Path,
};

const CONTROL: &str = ".proteccion42.json";
const LIVE: &str = ".live.json";
const MAX: usize = 10 * 1024 * 1024;
pub const PAUSED:&str="Protección activa. Las tareas y las autorizaciones de DEM están suspendidas. Usa :defensa en Termux.";
pub const RETIRED: &str = "Sesión revocada. Cierra DEM y abre un enlace nuevo.";
pub const RECOVERY:&str="Usa :recuperar CONFIRMAR en la terminal local de DEM. Se preservará el paquete apartado y se iniciará con Studio integrado.";
const DRIFT: &str = "El código activo no coincide con la última activación registrada.";
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Event {
    at: u64,
    reason: String,
}
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Status {
    pub generation: String,
    pub reason: String,
    active: String,
    pub events: Vec<Event>,
    #[serde(default)]
    strikes: Vec<u64>,
    #[serde(default)]
    pub model_hold: bool,
}
impl Status {
    fn fresh() -> Result<Self> {
        Ok(Self {
            generation: random_id(16)?,
            reason: String::new(),
            active: String::new(),
            events: vec![],
            strikes: vec![],
            model_hold: false,
        })
    }
    pub fn custom(&self) -> bool {
        !self.active.is_empty()
    }
    pub fn paused(&self) -> bool {
        !self.reason.is_empty()
    }
    pub fn allow(&self) -> Result<()> {
        ensure!(!self.paused(), "{PAUSED}");
        Ok(())
    }
    pub fn check(&self, epoch: &str) -> Result<()> {
        self.allow()?;
        ensure!(epoch == self.generation, "{RETIRED}");
        Ok(())
    }
    pub fn check_model(&self, generation: &str) -> Result<()> {
        self.check(generation)?;
        ensure!(!self.model_hold, "{MODEL_HOLD}");
        Ok(())
    }
    pub fn evidence(&self) -> serde_json::Value {
        serde_json::json!({"scope":"dem_local","contained":self.paused(),
            "custom_studio":self.custom(),"integrity_checked":!self.paused(),
            "model_hold":self.model_hold,"recent_events":self.events.len()})
    }
    pub fn summary(&self) -> String {
        let label = if self.paused() {
            "En contención"
        } else {
            "Activa"
        };
        let mut result = format!(
            "Defensa local · {label}\n{} · {} eventos recientes",
            if self.custom() {
                "Studio personalizado"
            } else {
                "Studio integrado"
            },
            self.events.len()
        );
        if self.paused() {
            result.push_str(&format!("\n{}\n{RECOVERY}", self.reason))
        }
        if self.model_hold {
            result.push_str(&format!("\n{MODEL_HOLD}"))
        }
        for e in self.events.iter().rev().take(5) {
            result.push_str(&format!("\n{} · {}", e.at, e.reason))
        }
        result
    }
    fn note(&mut self, why: &str) {
        self.events.push(Event {
            at: now(),
            reason: why.into(),
        });
        if self.events.len() > 32 {
            self.events.remove(0);
        }
    }
    fn save(&self, root: &Path) -> Result<()> {
        atomic(&root.join(CONTROL), &serde_json::to_vec(self)?)
    }
    fn block(&mut self, root: &Path, reason: &str) -> Result<()> {
        if !self.paused() {
            self.generation = random_id(16)?;
            self.reason = reason.into();
            self.note(reason);
            self.save(root)?;
        }
        Ok(())
    }
}
struct MutexFile(File);
impl Drop for MutexFile {
    fn drop(&mut self) {
        let _ = fs2::FileExt::unlock(&self.0);
    }
}
fn lock(root: &Path) -> Result<MutexFile> {
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .custom_flags(libc::O_NOFOLLOW)
        .mode(0o600)
        .open(root.join(".proteccion42.lock"))?;
    fs2::FileExt::lock_exclusive(&file)?;
    Ok(MutexFile(file))
}
pub fn status(root: &Path) -> Result<Status> {
    let s: Status = serde_json::from_slice(&bytes(&root.join(CONTROL), 65536)?)
        .context("No se pudo leer la protección")?;
    ensure!(
        s.generation.len() == 32
            && s.generation.bytes().all(|b| b.is_ascii_hexdigit())
            && s.events.len() <= 32
            && (s.active.is_empty()
                || (s.active.len() == 64 && s.active.bytes().all(|b| b.is_ascii_hexdigit()))),
        "Registro de protección inválido."
    );
    Ok(s)
}
fn archive(root: &Path, leaf: &str) -> Result<()> {
    let file = root.join(leaf);
    if file.symlink_metadata().is_ok() {
        fs::rename(
            &file,
            root.join(format!(
                ".resguardo-{}-{}-{}",
                now(),
                random_id(5)?,
                leaf.trim_start_matches('.')
            )),
        )?;
    }
    Ok(())
}
pub fn init(root: &Path) -> Result<()> {
    let _lock = lock(root)?;
    let existed = root.join(".proteccion42.lock").metadata()?.len() != 0;
    if status(root).is_err() {
        let mut s = Status::fresh()?;
        if existed || root.join(CONTROL).symlink_metadata().is_ok() {
            archive(root, CONTROL)?;
            s.block(
                root,
                "El registro de protección requiere recuperación local.",
            )?;
        } else if root.join(LIVE).symlink_metadata().is_ok() {
            s.block(
                root,
                "Instalación anterior con código activo sin una huella registrada.",
            )?;
        } else {
            s.save(root)?
        }
    }
    let mut s = status(root)?;
    if s.model_hold {
        s.model_hold = false;
        s.strikes.clear();
        s.note("Actualización de defensa: se retiró la pausa global por propuestas fuera de alcance. Las operaciones no autorizadas siguen bloqueadas.");
        s.save(root)?;
    }
    if !existed {
        _lock.0.set_len(1)?;
    }
    Ok(())
}
fn package(root: &Path) -> Result<Option<Vec<u8>>> {
    let path = root.join(LIVE);
    match path.symlink_metadata() {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.into()),
        Ok(meta) => {
            ensure!(meta.file_type().is_file(), "Paquete de Studio inválido");
            Ok(Some(bytes(&path, MAX)?))
        }
    }
}
fn digest(data: Option<&[u8]>) -> Result<String> {
    data.map(|s| std::str::from_utf8(s).map(hash))
        .transpose()
        .map(|h| h.unwrap_or_default())
        .map_err(Into::into)
}
fn validated(root: &Path, s: &mut Status) -> Result<Option<Vec<u8>>> {
    s.allow()?;
    if let Ok(data) = package(root) {
        if digest(data.as_deref()).is_ok_and(|d| d == s.active) {
            return Ok(data);
        }
    }
    s.block(root, DRIFT)?;
    anyhow::bail!("{PAUSED}")
}
pub fn read(root: &Path) -> Result<Option<Vec<u8>>> {
    let _lock = lock(root)?;
    validated(root, &mut status(root)?)
}
pub fn inspect(root: &Path) -> Result<Status> {
    let _lock = lock(root)?;
    let mut s = status(root)?;
    if !s.paused() {
        let _ = validated(root, &mut s)?;
    }
    Ok(s)
}
pub fn deploy(root: &Path, data: Option<&[u8]>) -> Result<()> {
    let _lock = lock(root)?;
    let mut s = status(root)?;
    validated(root, &mut s)?;
    let new = digest(data)?;
    if let Some(raw) = data {
        atomic(&root.join(LIVE), raw)?
    } else if s.custom() {
        archive(root, LIVE)?;
    }
    s.active = new;
    s.save(root)
}
pub fn pause(root: &Path, reason: &str) -> Result<()> {
    let _lock = lock(root)?;
    status(root)?.block(root, reason)
}
pub fn event(root: &Path, reason: &'static str) -> Result<()> {
    let _lock = lock(root)?;
    let mut s = status(root)?;
    s.note(reason);
    s.save(root)
}
// Solo invocable desde el intérprete local. Rota las autorizaciones. No elimina proyectos.
pub fn recover(root: &Path) -> Result<()> {
    let _lock = lock(root)?;
    let mut s = status(root)?;
    ensure!(s.paused(), "La sesión no está en contención.");
    archive(root, LIVE)?;
    s.active.clear();
    s.reason.clear();
    s.generation = random_id(16)?;
    s.note("Recuperación local con la interfaz integrada. Se requiere un enlace nuevo.");
    s.save(root)
}

const MODEL_HOLD:&str="Modelos en pausa por solicitudes reiteradas fuera de alcance. Revisa :defensa y usa :reanudar-modelos CONFIRMAR en la terminal local para levantar la pausa.";
pub fn reject_scope(root: &Path, generation: &str) -> Result<()> {
    let _lock = lock(root)?;
    let mut s = status(root)?;
    s.check_model(generation)?;
    s.note("La defensa bloqueó una operación de terminal fuera del pedido y solicitó al modelo replantear la tarea.");
    s.save(root)?;
    s.check(generation)
}
pub fn resume_models(root: &Path) -> Result<()> {
    let _lock = lock(root)?;
    let mut s = status(root)?;
    s.allow()?;
    ensure!(s.model_hold, "Los modelos ya están habilitados.");
    s.strikes.clear();
    s.model_hold = false;
    s.note("Acceso a los modelos restablecido en la terminal local.");
    s.save(root)
}

pub fn user_scope(q: &str, action: &crate::agent::Action) -> bool {
    use crate::{
        agent::Action,
        intent::{has, language},
    };
    let n = language(
        q.split("\nReferencia de diseño o archivo (datos):")
            .next()
            .unwrap_or(q),
    );
    match action{
        Action::RunShell{..}|Action::Cd{..}=> !has(&n,"sin ejecutar|no ejecutes|no uses|no corras|solo lee|solo explica") &&
             has(&n,"bash|terminal|shell|ejecuta|ejecutar|corre|correr|instala|compila|comando|pruebas|tests|run|build|test|directorio"),
        Action::CoreCheck{..}=>has(&n,"prueba|pruebas|verifica|valida|compila|cargo|test|build|check"),
        _=>true
    }
}
pub fn can_expire(dir: &Path, generation: &str) -> bool {
    let Some(root) = dir.parent() else {
        return false;
    };
    if !root.join(".proteccion42.lock").exists() {
        return false;
    }
    !status(root).is_ok_and(|s| s.check(generation).is_ok())
}
pub fn owner_only(action: &crate::agent::Batch, trial: bool, project: &str) -> bool {
    use crate::agent::Batch;
    matches!(action, Batch::Shell(_) | Batch::Cd(_) | Batch::Core { .. })
        || (trial && project == "dem-core")
}
