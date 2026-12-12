//! Instalación local solicitada por el usuario. Solo se sustituye el dem instalado en uso.
use crate::{memory::Memory, projects, source};
use anyhow::{ensure, Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    env,
    fs::{self, OpenOptions},
    io::Write,
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Package {
    pub source: String,
    pub digest: String,
    pub backup: Option<String>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Install {
    pub run: String,
    pub confirm: Option<String>,
}
fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
fn candidate(dir: &Path) -> Result<Vec<u8>> {
    let root = dir.join("target");
    projects::real_dir(&root)?;
    projects::real_dir(&root.join("release"))?;
    projects::bytes(&root.join("release/deus-ex-machina"), 64 * 1024 * 1024)
}
pub fn record(dir: &Path, source: &str) -> Result<Package> {
    Ok(Package {
        source: source.to_string(),
        digest: digest(&candidate(dir)?),
        backup: None,
    })
}
fn installed() -> Result<PathBuf> {
    let current = env::current_exe()?;
    let folder = if let Some(d) = env::var_os("DEM_BIN_DIR") {
        PathBuf::from(d)
    } else if cfg!(target_os = "android") {
        PathBuf::from(env::var_os("PREFIX").context("Abre DEM desde Termux")?).join("bin")
    } else {
        dirs::home_dir()
            .context("No se encontró el directorio personal")?
            .join(".local/bin")
    };
    let dest = folder.canonicalize()?.join("dem");
    ensure!(
        dest == current && dest.symlink_metadata()?.is_file(),
        "Abre la copia instalada mediante bash install.sh para actualizar desde Studio."
    );
    Ok(dest)
}
fn create_binary(path: &Path, data: &[u8]) -> Result<()> {
    let mut file = OpenOptions::new()
        .create_new(true)
        .write(true)
        .mode(0o755)
        .custom_flags(libc::O_NOFOLLOW)
        .open(path)?;
    if let Err(e) = file.write_all(data).and_then(|_| file.sync_all()) {
        let _ = fs::remove_file(path);
        return Err(e.into());
    }
    Ok(())
}
pub fn install(m: &Memory, req: Install) -> Result<Value> {
    let _guard = m.writable()?;
    let mut r = m.last()?.context("Primero prepara una versión")?;
    ensure!(
        r.id == req.run && r.status == "done" && r.prompt == ":core release",
        "Esta preparación caducó. Repite :core release."
    );
    let package = r
        .package
        .as_mut()
        .context("No hay una compilación preparada")?;
    ensure!(package.backup.is_none(), "Actualización ya instalada");
    let dest = installed()?;
    ensure!(
        source::fingerprint(&m.dir)? == package.source,
        "El proyecto cambió. Vuelve a probar y compilar."
    );
    let data = candidate(&m.dir)?;
    ensure!(
        digest(&data) == package.digest,
        "Cambió el ejecutable preparado. Compila de nuevo."
    );
    let old = projects::bytes(&dest, 64 * 1024 * 1024)?;
    ensure!(old != data, "La versión instalada es idéntica.");
    let previous = digest(&old);
    let proof = projects::hash(&format!(
        "{}:{}:{}:{}",
        r.id, package.source, package.digest, previous
    ));
    let backup = dest.with_file_name(format!("dem.bak-{}-{}", &previous[..10], r.id));
    let mut result = json!({"proof":proof,"target":dest,"backup":backup,"old":previous,"new":package.digest,"size":data.len()});
    if let Some(confirm) = req.confirm {
        ensure!(
            proof == confirm,
            "Las versiones cambiaron. Revísalas de nuevo."
        );
        let tmp = dest.with_file_name(format!(".dem-{}", projects::random_id(10)?));
        create_binary(&tmp, &data)?;
        let commit = || -> Result<()> {
            ensure!(
                projects::bytes(&dest, 64 * 1024 * 1024)? == old,
                "Otra instalación cambió la versión activa"
            );
            create_binary(&backup, &old)?;
            fs::rename(&tmp, &dest)?;
            Ok(())
        };
        if let Err(e) = commit() {
            let _ = fs::remove_file(&tmp);
            return Err(e);
        }
        package.backup = Some(backup.display().to_string());
        r.reply=format!("Instalación completada. Cierra esta instancia de DEM y vuelve a iniciarla. Copia anterior en {}",backup.display());
        m.save(&mut r, None)?;
        result["installed"] = json!(true);
    }
    Ok(result)
}
