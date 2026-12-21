use anyhow::{anyhow, bail, ensure, Context, Result};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    os::unix::fs::{OpenOptionsExt, PermissionsExt},
    path::{Component, Path, PathBuf},
};

pub const STUDIO: &str = "dem-studio";
pub const DEFAULT: &str = "principal";
pub const MAX_TEXT: usize = 1024 * 1024;
pub const ASSETS: [(&str, &str); 18] = [
    ("android.js", include_str!("../studio/android.js")),
    ("progress.js", include_str!("../studio/progress.js")),
    ("agenda.js", include_str!("../studio/agenda.js")),
    ("portrait.js", include_str!("../studio/portrait.js")),
    ("release.js", include_str!("../studio/release.js")),
    ("history.js", include_str!("../studio/history.js")),
    ("palette.js", include_str!("../studio/palette.js")),
    ("vision.js", include_str!("../studio/vision.js")),
    ("plan.js", include_str!("../studio/plan.js")),
    ("runtime.js", include_str!("../studio/runtime.js")),
    ("index.html", include_str!("../studio/index.html")),
    ("studio.css", include_str!("../studio/studio.css")),
    ("studio.js", include_str!("../studio/studio.js")),
    ("live.js", include_str!("../studio/live.js")),
    ("lab.js", include_str!("../studio/lab.js")),
    ("missions.js", include_str!("../studio/missions.js")),
    ("universe.js", include_str!("../studio/universe.js")),
    ("extension.js", include_str!("../studio/extension.js")),
];

pub fn random_id(n: usize) -> Result<String> {
    let mut buf = vec![0; n];
    File::open("/dev/urandom")?.read_exact(&mut buf)?;
    Ok(buf.iter().map(|b| format!("{b:02x}")).collect())
}
pub fn hash(text: &str) -> String {
    format!("{:x}", Sha256::digest(text.as_bytes()))
}
pub fn atomic(path: &Path, data: &[u8]) -> Result<()> {
    let parent = path.parent().context("Ruta sin directorio")?;
    fs::create_dir_all(parent)?;
    let tmp = parent.join(format!(".dem-{}", random_id(10)?));
    let mut f = OpenOptions::new()
        .create_new(true)
        .write(true)
        .mode(0o600)
        .open(&tmp)?;
    let result = (|| -> Result<()> {
        f.write_all(data)?;
        if let Ok(m) = path.symlink_metadata() {
            ensure!(m.is_file(), "Destino no regular");
            f.set_permissions(fs::Permissions::from_mode(m.permissions().mode() & 0o777))?;
        }
        f.sync_all()?;
        fs::rename(&tmp, path)?;
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(tmp);
    }
    result
}

#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct ProjectMeta {
    pub id: String,
    pub name: String,
    pub description: String,
    pub category: String,
    pub visibility: String,
    pub tags: Vec<String>,
    pub avatar: String,
    pub status: String,
}

#[derive(Clone)]
pub struct Store {
    pub root: PathBuf,
}
#[derive(Serialize, Clone)]
pub struct Entry {
    pub path: String,
    pub size: u64,
}

pub fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 48
        && id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}
fn reserved(s: &str) -> bool {
    s.starts_with('.')
        || matches!(
            s,
            "project.json"
                | "node_modules"
                | "target"
                | "config.toml"
                | "id_rsa"
                | "id_ed25519"
                | "credentials.json"
                | "secrets.json"
        )
        || s.ends_with(".pem")
        || s.ends_with(".key")
        || s.chars().any(|c| c.is_control() || c == '\\')
}
pub fn real_dir(path: &Path) -> Result<()> {
    ensure!(
        path.symlink_metadata()?.is_dir(),
        "Se requiere directorio local sin enlaces"
    );
    Ok(())
}
fn mkdir(path: &Path) -> Result<()> {
    if !path.try_exists()? {
        fs::create_dir(path)?;
    }
    real_dir(path)
}
pub fn resolve(base: &Path, rel: &str) -> Result<PathBuf> {
    real_dir(base)?;
    ensure!(
        !rel.is_empty()
            && rel.len() <= 512
            && rel == rel.trim()
            && !rel.ends_with('/')
            && !rel.split('/').any(|p| p.is_empty() || reserved(p)),
        "Ruta no permitida"
    );
    let mut p = base.to_path_buf();
    for c in Path::new(rel).components() {
        let Component::Normal(name) = c else {
            bail!("Usa una ruta relativa al proyecto")
        };
        p.push(name);
        match p.symlink_metadata() {
            Ok(m) => ensure!(
                m.is_dir() || m.is_file(),
                "No se admiten enlaces ni archivos especiales"
            ),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(e.into()),
        }
    }
    Ok(p)
}
pub(crate) fn bytes(p: &Path, cap: usize) -> Result<Vec<u8>> {
    let f = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(p)?;
    let md = f.metadata()?;
    ensure!(
        md.is_file() && md.len() <= cap as u64,
        "Archivo no regular o demasiado grande"
    );
    let mut b = Vec::new();
    f.take((cap + 1) as u64).read_to_end(&mut b)?;
    ensure!(b.len() <= cap, "Archivo demasiado grande");
    Ok(b)
}
pub fn read_text(base: &Path, path: &str) -> Result<String> {
    let text = String::from_utf8(bytes(&resolve(base, path)?, MAX_TEXT)?)?;
    ensure!(
        !text.contains('\0'),
        "Solo se editan archivos de texto UTF-8"
    );
    Ok(text)
}
pub fn before(base: &Path, path: &str) -> Result<Option<String>> {
    let p = resolve(base, path)?;
    if !p.try_exists()? {
        return Ok(None);
    }
    Ok(Some(read_text(base, path)?))
}
pub fn revision(text: Option<&str>) -> String {
    text.map(hash).unwrap_or_else(|| "new".into())
}

fn walk(base: &Path, prefix: &str, out: &mut Vec<Entry>, depth: u8) -> Result<()> {
    ensure!(depth < 24, "El proyecto tiene demasiados niveles");
    for item in fs::read_dir(base)? {
        let item = item?;
        let Ok(name) = item.file_name().into_string() else {
            continue;
        };
        if reserved(&name) {
            continue;
        }
        let kind = item.file_type()?;
        let path = format!("{prefix}{name}");
        if kind.is_dir() {
            walk(&item.path(), &format!("{path}/"), out, depth + 1)?;
        } else if kind.is_file() {
            ensure!(
                out.len() < 12000,
                "Más de 12 000 archivos. Separa el proyecto."
            );
            out.push(Entry {
                path,
                size: item.metadata()?.len(),
            });
        }
    }
    Ok(())
}
pub fn files(base: &Path) -> Result<Vec<Entry>> {
    real_dir(base)?;
    let mut out = vec![];
    walk(base, "", &mut out, 0)?;
    out.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(out)
}
pub(crate) fn copy_tree(from: &Path, to: &Path) -> Result<()> {
    let entries = files(from)?;
    ensure!(
        entries.iter().map(|e| e.size).sum::<u64>() <= 32 * 1024 * 1024,
        "El proyecto supera el límite de 32 MiB para versiones"
    );
    for ent in entries {
        let src = resolve(from, &ent.path)?;
        let dst = resolve(to, &ent.path)?;
        fs::create_dir_all(dst.parent().unwrap())?;
        fs::copy(src, dst)?;
    }
    Ok(())
}
pub fn version_dir(dir: &Path, v: Option<u32>) -> Result<PathBuf> {
    real_dir(dir)?;
    if let Some(v) = v {
        let versions = dir.join(".versions");
        real_dir(&versions)?;
        let path = versions.join(format!("v{v}"));
        real_dir(&path)?;
        Ok(path)
    } else {
        Ok(dir.to_path_buf())
    }
}
pub fn versions(dir: &Path) -> Result<Vec<u32>> {
    let root = dir.join(".versions");
    mkdir(&root)?;
    let mut list = vec![];
    for e in fs::read_dir(root)? {
        let e = e?;
        if e.file_type()?.is_dir() {
            if let Some(n) = e
                .file_name()
                .to_string_lossy()
                .strip_prefix('v')
                .and_then(|s| s.parse::<u32>().ok())
            {
                list.push(n);
            }
        }
    }
    list.sort_unstable_by(|a, b| b.cmp(a));
    Ok(list)
}
pub fn snapshot(dir: &Path) -> Result<u32> {
    let old = versions(dir)?;
    let next = old
        .first()
        .copied()
        .unwrap_or(0)
        .checked_add(1)
        .context("Límite de versiones")?;
    let root = dir.join(".versions");
    let stage = root.join(format!(".stage-{}", random_id(8)?));
    fs::create_dir(&stage)?;
    let result =
        copy_tree(dir, &stage).and_then(|_| Ok(fs::rename(&stage, root.join(format!("v{next}")))?));
    if let Err(e) = result {
        let _ = fs::remove_dir_all(&stage);
        return Err(e);
    }
    for v in old.iter().skip(29) {
        let _ = fs::remove_dir_all(root.join(format!("v{v}")));
    }
    Ok(next)
}
fn same_tree(a: &Path, b: &Path) -> Result<bool> {
    let x = files(a)?;
    let y = files(b)?;
    if x.len() != y.len() {
        return Ok(false);
    }
    // Reuse two fixed-size buffers across the entire tree, including binary assets.
    let mut left = vec![0u8; 64 * 1024];
    let mut right = vec![0u8; left.len()];
    for (l, r) in x.iter().zip(y.iter()) {
        if l.path != r.path || l.size != r.size || l.size > 32 * 1024 * 1024 {
            return Ok(false);
        }
        let mut options = OpenOptions::new();
        options
            .read(true)
            .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK);
        let mut current = options.open(a.join(&l.path))?;
        let mut saved = options.open(b.join(&r.path))?;
        let current_meta = current.metadata()?;
        let saved_meta = saved.metadata()?;
        if !current_meta.is_file()
            || !saved_meta.is_file()
            || current_meta.permissions() != saved_meta.permissions()
        {
            return Ok(false);
        }
        let mut remaining = l.size as usize;
        while remaining > 0 {
            let count = remaining.min(left.len());
            current.read_exact(&mut left[..count])?;
            saved.read_exact(&mut right[..count])?;
            if left[..count] != right[..count] {
                return Ok(false);
            }
            remaining -= count;
        }
        if current.read(&mut left[..1])? != 0 || saved.read(&mut right[..1])? != 0 {
            return Ok(false);
        }
    }
    Ok(true)
}
fn backup(dir: &Path) -> Result<Option<u32>> {
    if let Some(&last) = versions(dir)?.first() {
        if same_tree(dir, &version_dir(dir, Some(last))?)? {
            return Ok(Some(last));
        }
    } else if files(dir)?.is_empty() {
        return Ok(None);
    }
    Ok(Some(snapshot(dir)?))
}
fn replace_tree(dir: &Path, src: Option<&Path>) -> Result<()> {
    let required = src.map(files).transpose()?.unwrap_or_default();
    let current = files(dir)?;
    for e in &current {
        if required.binary_search_by(|r| r.path.cmp(&e.path)).is_err() {
            fs::remove_file(resolve(dir, &e.path)?)?;
        }
    }
    if let Some(src) = src {
        for e in required {
            let from = resolve(src, &e.path)?;
            let to = resolve(dir, &e.path)?;
            atomic(&to, &bytes(&from, 32 * 1024 * 1024)?)?;
            fs::set_permissions(to, from.metadata()?.permissions())?;
        }
    }
    Ok(())
}
fn transaction(dir: &Path, change: impl FnOnce() -> Result<()>) -> Result<u32> {
    let prev = backup(dir)?;
    match change().and_then(|_| snapshot(dir)) {
        Ok(v) => Ok(v),
        Err(e) => {
            let src = prev.map(|v| version_dir(dir, Some(v))).transpose()?;
            replace_tree(dir, src.as_deref())
                .context("Error de reversión. Revisa las versiones.")?;
            Err(e)
        }
    }
}
pub type Edit = (String, Option<String>, String);
pub fn apply(dir: &Path, changes: &[Edit]) -> Result<u32> {
    for (name, text, base) in changes {
        ensure!(
            revision(before(dir, name)?.as_deref()) == *base,
            "{name} cambió. Vuelve a abrirlo."
        );
        if let Some(s) = text {
            ensure!(
                s.len() <= MAX_TEXT && !s.contains('\0'),
                "Máximo 1 MiB de texto por archivo"
            );
        }
    }
    transaction(dir, || {
        for (name, text, _) in changes {
            let path = resolve(dir, name)?;
            if let Some(text) = text {
                atomic(&path, text.as_bytes())?;
                ensure!(read_text(dir, name)? == *text, "No se verificó {name}");
            } else {
                fs::remove_file(&path)?;
                ensure!(!path.try_exists()?, "No se eliminó {name}");
            }
        }
        Ok(())
    })
}
pub fn restore(dir: &Path, v: u32) -> Result<u32> {
    let src = version_dir(dir, Some(v))?;
    // Mantener una copia independiente aunque el respaldo pode la versión más antigua.
    let tmp = dir
        .join(".versions")
        .join(format!(".restore-{}", random_id(8)?));
    fs::create_dir(&tmp)?;
    let r = copy_tree(&src, &tmp).and_then(|_| transaction(dir, || replace_tree(dir, Some(&tmp))));
    let _ = fs::remove_dir_all(tmp);
    r
}

// Un solo escritor del catálogo entre procesos. El bloqueo se libera al cerrar el archivo.
impl Store {
    pub(crate) fn catalog_lock(&self) -> Result<File> {
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .custom_flags(libc::O_NOFOLLOW)
            .mode(0o600)
            .open(self.root.join(".catalog.lock"))?;
        fs2::FileExt::lock_exclusive(&file)?;
        Ok(file)
    }
    pub fn new(root: PathBuf) -> Result<Self> {
        fs::create_dir_all(&root)?;
        let root = root.canonicalize()?;
        let s = Self { root };
        crate::defense::init(&s.root)?;
        let _ = crate::defense::inspect(&s.root);
        let catalog = s.catalog_lock()?;
        for (id, name) in [(DEFAULT, "Principal"), (STUDIO, "DEM Studio")] {
            if !s.root.join(id).try_exists()? {
                s.seed(id, name)?;
            }
            s.meta(id)?;
        }
        let draft = s.dir(STUDIO)?;
        if crate::source::legacy_studio(&draft) && crate::defense::status(&s.root)?.allow().is_ok()
        {
            crate::source::upgrade(&draft, true)?;
        }
        drop(catalog);
        Ok(s)
    }
    pub fn dir(&self, id: &str) -> Result<PathBuf> {
        ensure!(valid_id(id), "ID no válido");
        let dir = self.root.join(id);
        real_dir(&dir).context("Proyecto inexistente")?;
        Ok(dir)
    }
    pub fn meta(&self, id: &str) -> Result<ProjectMeta> {
        let mut m: ProjectMeta =
            serde_json::from_slice(&bytes(&self.dir(id)?.join("project.json"), 500_000)?)?;
        m.id = id.to_owned();
        Ok(m)
    }
    pub fn save(&self, m: &ProjectMeta) -> Result<()> {
        ensure!(
            !m.name.trim().is_empty()
                && m.name.len() <= 160
                && m.description.len() <= 1500
                && m.tags.len() <= 12
                && m.avatar.len() <= 300_000,
            "Revisa los datos del proyecto"
        );
        let data = serde_json::to_vec_pretty(m)?;
        ensure!(data.len() < 500_000, "Datos demasiado grandes");
        atomic(&self.dir(&m.id)?.join("project.json"), &data)
    }
    pub fn list(&self) -> Result<Vec<ProjectMeta>> {
        let mut out: Vec<_> = fs::read_dir(&self.root)?
            .flatten()
            .filter_map(|e| self.meta(&e.file_name().to_string_lossy()).ok())
            .collect();
        out.sort_by_key(|m| (m.id == STUDIO, m.id != DEFAULT, m.name.to_lowercase()));
        Ok(out)
    }
    fn seed(&self, id: &str, name: &str) -> Result<ProjectMeta> {
        let dst = self.root.join(id);
        ensure!(!dst.try_exists()?, "El proyecto ya existe");
        // Las otras pestañas solo verán el proyecto después de terminar su primera versión.
        let dir = self.root.join(format!(".creating-{}", random_id(10)?));
        fs::create_dir(&dir)?;
        let m = ProjectMeta {
            id: id.into(),
            name: name.into(),
            visibility: "private".into(),
            status: "draft".into(),
            ..Default::default()
        };
        let created = (|| -> Result<()> {
            atomic(&dir.join("project.json"), &serde_json::to_vec_pretty(&m)?)?;
            if id == STUDIO {
                for (name, text) in ASSETS {
                    atomic(&dir.join(name), text.as_bytes())?;
                }
                snapshot(&dir)?;
            } else if id == "dem-core" {
                crate::source::write_base(&dir, false)?;
            }
            fs::rename(&dir, &dst)?;
            Ok(())
        })();
        if created.is_err() {
            let _ = fs::remove_dir_all(&dir);
        }
        created?;
        Ok(m)
    }
    pub(crate) fn create_core(&self) -> Result<ProjectMeta> {
        self.seed("dem-core", "DEM Core")
    }
    pub fn create(&self, name: &str) -> Result<ProjectMeta> {
        let name = name.trim();
        ensure!(!name.is_empty() && name.len() <= 160, "Revisa el nombre");
        let slug = name
            .to_ascii_lowercase()
            .split(|c: char| !c.is_ascii_alphanumeric())
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join("-");
        ensure!(
            slug != "dem-core",
            "DEM Core está reservado para el núcleo. Usa :source para abrirlo o elige otro nombre."
        );
        let base = if slug.is_empty() {
            "proyecto"
        } else {
            &slug[..slug.len().min(40)]
        };
        let _catalog = self.catalog_lock()?;
        let mut id = base.to_owned();
        for n in 2..10000 {
            if self.root.join(&id).symlink_metadata().is_err() {
                return self.seed(&id, name);
            }
            id = format!("{base}-{n}");
        }
        bail!("Elige otro nombre")
    }
    pub fn delete(&self, id: &str) -> Result<()> {
        let _catalog = self.catalog_lock()?;
        ensure!(id != DEFAULT && id != STUDIO, "Proyecto del sistema");
        self.meta(id)?;
        fs::remove_dir_all(self.dir(id)?)?;
        Ok(())
    }
    pub fn serve(&self, id: &str, path: &str) -> Result<Vec<u8>> {
        bytes(&resolve(&self.dir(id)?, path)?, 8 * 1024 * 1024)
    }
    pub(crate) fn assets(
        &self,
        v: Option<u32>,
    ) -> Result<std::collections::BTreeMap<String, String>> {
        let mut data = std::collections::BTreeMap::new();
        // Un solo acceso al paquete activo para todos los recursos de una revisión.
        if v.is_none() {
            if let Some(raw) = crate::defense::read(&self.root)? {
                if let Ok(mut active) =
                    serde_json::from_slice::<std::collections::BTreeMap<String, String>>(&raw)
                {
                    if crate::source::compatible(&mut active) {
                        return Ok(active);
                    }
                }
            }
        }
        let dir = v
            .map(|n| version_dir(&self.dir(STUDIO)?, Some(n)))
            .transpose()?;
        for (key, builtin) in ASSETS {
            let text = if let Some(path) = &dir {
                read_text(path, key)?
            } else {
                builtin.to_owned()
            };
            ensure!(!text.trim().is_empty(), "{key} vacío");
            data.insert(key.to_string(), text);
        }
        if let Some(dir) = dir {
            crate::component::collect(&dir, &mut data)?;
            ensure!(crate::source::compatible(&mut data),"Esta versión de Studio necesita actualizarse. Conserva el historial y actualiza el borrador.");
        }
        Ok(data)
    }
    pub fn matches_active(&self, dir: &Path) -> Result<()> {
        let active = self.assets(None)?;
        let mut extensions = std::collections::BTreeMap::new();
        crate::component::collect(dir, &mut extensions)?;
        ensure!(
            extensions.iter().all(|(k, v)| active.get(k) == Some(v)),
            "Hay módulos pendientes en el borrador. Revisa la versión completa antes de activar."
        );
        for (path, text) in active {
            ensure!(read_text(dir,&path).is_ok_and(|s|s==text),"El borrador de {path} difiere de la versión activa. Usa Probar en copia para revisar todo antes de activar.");
        }
        Ok(())
    }
    pub fn live_hashes(&self) -> Result<(String, String, String)> {
        let mut data = self.assets(None)?;
        let css = data.remove("studio.css").unwrap_or_default();
        let mut extension = data.remove("extension.js").unwrap_or_default();
        extension.push_str(&crate::component::manifest(&data));
        data.retain(|k, _| !crate::component::is_file(k));
        Ok((
            hash(&serde_json::to_string(&data)?),
            hash(&css),
            hash(&extension),
        ))
    }
    fn deploy(&self, data: &[u8]) -> Result<()> {
        ensure!(
            data.len() <= 10 * 1024 * 1024,
            "La versión de Studio supera 10 MiB"
        );
        let current = self.assets(None)?;
        atomic(
            &self.root.join(".live-prev.json"),
            &serde_json::to_vec(&current)?,
        )?;
        crate::defense::deploy(&self.root, Some(data))
    }
    pub fn activate(&self, v: Option<u32>) -> Result<()> {
        if v.is_none() {
            return crate::defense::deploy(&self.root, None);
        }
        self.deploy(&serde_json::to_vec(&self.assets(v)?)?)
    }
    pub fn review(&self, version: Option<u32>, accept: Option<&str>) -> Result<serde_json::Value> {
        let mut target = if let Some(v) = version {
            self.assets(Some(v))?
        } else {
            let prev = bytes(&self.root.join(".live-prev.json"), 10 * 1024 * 1024)
                .context("No hay otra interfaz activa anterior")?;
            serde_json::from_slice(&prev)?
        };
        ensure!(
            crate::source::compatible(&mut target),
            "Base de Studio anterior. Recupera los cambios desde el historial."
        );
        let active = self.assets(None)?;
        let stamp = hash(&serde_json::to_string(&(&active, &target))?);
        let mut changes = vec![];
        let mut length = 0;
        ensure!(
            ASSETS.iter().all(|(key, _)| target.contains_key(*key)),
            "Versión anterior incompatible. Recupera el código desde el historial."
        );
        let paths = active
            .keys()
            .chain(target.keys())
            .collect::<std::collections::BTreeSet<_>>();
        for key in paths {
            let before = active.get(key).map(String::as_str).unwrap_or("");
            let after = target.get(key).map(String::as_str).unwrap_or("");
            if before == after {
                continue;
            }
            let diff = similar::TextDiff::configure()
                .timeout(std::time::Duration::from_millis(250))
                .diff_lines(before, after)
                .unified_diff()
                .context_radius(3)
                .header("activo", "propuesto")
                .to_string();
            length += diff.len();
            ensure!(
                length < 1024 * 1024,
                "Cambio demasiado amplio, divídelo en versiones."
            );
            changes.push(serde_json::json!({"file":key,"diff":diff}));
        }
        if let Some(digest) = accept {
            ensure!(
                digest == stamp && !changes.is_empty(),
                "La propuesta cambió o ya está activa. Revísala de nuevo."
            );
            self.deploy(&serde_json::to_vec(&target)?)?;
        }
        Ok(
            serde_json::json!({"version":version,"digest":stamp,"changes":changes,"previous":self.root.join(".live-prev.json").is_file()}),
        )
    }
    pub fn asset(&self, key: &str, safe: bool) -> Result<String> {
        if !safe && (key == "modules.js" || crate::component::is_file(key)) {
            let active = self.assets(None)?;
            if key == "modules.js" {
                return Ok(crate::component::manifest(&active));
            }
            return active.get(key).cloned().context("Módulo inactivo");
        }
        if !safe {
            if let Some(raw) = crate::defense::read(&self.root)? {
                if let Ok(mut data) = serde_json::from_slice(&raw) {
                    if crate::source::compatible(&mut data) {
                        if let Some(s) = data.remove(key) {
                            return Ok(s);
                        }
                    }
                }
            }
        }
        ASSETS
            .iter()
            .find(|a| a.0 == key)
            .map(|a| a.1.to_owned())
            .ok_or_else(|| anyhow!("Recurso inexistente"))
    }
}
