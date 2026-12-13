//! Copia de trabajo explícita. Nunca modifica el ejecutable activo.
use crate::projects::{self, ProjectMeta, Store};
use anyhow::Result;

macro_rules! embedded {
    ($($name:literal),* $(,)?)=>{&[$(($name,include_str!(concat!("../",$name)))),*]};
}
pub const SOURCE: &[(&str, &str)] = embedded!(
    "src/pre_android.sha256",
    "src/android.rs",
    "studio/android.js",
    "tests/android.py",
    "src/before_agenda.sha256",
    "src/agenda.rs",
    "studio/agenda.js",
    "tests/agenda.py",
    "docs/DOT.md",
    "src/dot.sha256",
    "src/plus.sha256",
    "src/resolution.rs",
    "src/review.rs",
    "studio/progress.js",
    "tests/reasoning.py",
    "Cargo.toml",
    "Cargo.lock",
    "config.toml.example",
    "install.sh",
    "src/main.rs",
    "src/live.rs",
    "src/lab.rs",
    "src/upgrade.rs",
    "src/legacy31.sha256",
    "src/legacy32.sha256",
    "src/legacy33.sha256",
    "src/legacy40.sha256",
    "src/legacy41.sha256",
    "src/legacy42.sha256",
    "src/legacy43.sha256",
    "src/legacy44.sha256",
    "src/legacy441.sha256",
    "src/legacy200.sha256",
    "src/prerelease.sha256",
    "studio/release.js",
    "studio/portrait.js",
    "src/portrait.rs",
    "tests/portrait.py",
    "tests/version.py",
    "src/snapshot.rs",
    "tests/checkpoint.py",
    "studio/history.js",
    "src/continuity.rs",
    "src/journal.rs",
    "src/archive.rs",
    "studio/palette.js",
    "tests/continuity.py",
    "src/dialogue.rs",
    "studio/vision.js",
    "tests/dialogue.py",
    "src/defense.rs",
    "src/objective.rs",
    "studio/plan.js",
    "studio/protection.html",
    "tests/defense.py",
    "tests/objective.py",
    "src/component.rs",
    "src/commands.rs",
    "studio/runtime.js",
    "tests/components.py",
    "tests/commands.py",
    "src/mission.rs",
    "src/catalog.rs",
    "studio/missions.js",
    "tests/aceptacion.py",
    "tests/contracts.py",
    "tests/improve.py",
    "tests/interpret.py",
    "tests/lab_core.py",
    "tests/lab_ui.py",
    "tests/missions.py",
    "tests/release.py",
    "tests/universe.py",
    "src/universe.rs",
    "src/intent.rs",
    "studio/universe.js",
    "src/legacy.sha256",
    "src/source.rs",
    "src/agent.rs",
    "src/api_manager.rs",
    "src/config.rs",
    "src/memory.rs",
    "src/presence.rs",
    "src/projects.rs",
    "src/router.rs",
    "src/safety.rs",
    "src/web_server.rs",
    "src/tests.rs",
    "studio/index.html",
    "studio/studio.css",
    "studio/studio.js",
    "studio/picker.js",
    "studio/live.js",
    "studio/lab.js",
    "studio/audit.js",
    "studio/extension.js",
    "tests/live.py",
    "tests/workflow.py",
    "tests/studio.py",
);
pub fn draft_notice(store: &Store) -> Option<&'static str> {
    let dir = store.root.join("dem-core");
    if !dir.is_dir() {
        return None;
    }
    let manifest = projects::read_text(&dir, "Cargo.toml")
        .ok()
        .and_then(|text| text.parse::<toml::Table>().ok());
    let version = manifest
        .as_ref()?
        .get("package")?
        .get("version")?
        .as_str()?;
    if version == env!("CARGO_PKG_VERSION") && !dir.join("src/agenda.rs").is_file() {
        return Some("El borrador de DEM Core es anterior a la agenda. Se conservó tu código. Revisa los cambios antes de compilar.");
    }
    if version == env!("CARGO_PKG_VERSION") && !dir.join("src/pre_android.sha256").is_file() {
        return Some("Tu copia de DEM Core conserva cambios propios. Compara las fuentes de v2.0.0 antes de recompilar.");
    }
    (version!=env!("CARGO_PKG_VERSION")).then_some("El código editable de DEM Core tiene otra versión. Se conservó tu borrador. Revisa Cargo.toml y el historial antes de compilar.")
}
pub fn open(store: &Store) -> Result<ProjectMeta> {
    if store.root.join("dem-core").try_exists()? {
        let dir = store.dir("dem-core")?;
        if !dir.join("src/pre_android.sha256").exists() {
            upgrade(&dir, false)?;
        }
        return store.meta("dem-core");
    }
    let meta = store.create("DEM Core")?;
    let base = store.dir(&meta.id)?;
    let edits: Vec<_> = SOURCE
        .iter()
        .map(|(path, text)| (path.to_string(), Some(text.to_string()), "new".into()))
        .collect();
    projects::apply(&base, &edits)?;
    Ok(meta)
}

const PREVIOUS: &str = include_str!("legacy200.sha256");

fn previous_file(path: &str, text: &str) -> bool {
    PREVIOUS
        .lines()
        .filter_map(|l| l.split_once(' '))
        .find(|(_, name)| *name == path)
        .is_some_and(|(sum, _)| sum == projects::hash(text))
}

const PLUS: &str = include_str!("plus.sha256");

fn previous_agenda(text: &str) -> bool {
    text != include_str!("../studio/agenda.js")
        && PLUS
            .lines()
            .filter_map(|line| line.split_once(' '))
            .find(|(_, p)| *p == "studio/agenda.js")
            .is_some_and(|(digest, _)| projects::hash(text) == digest)
}

pub fn legacy_studio(dir: &std::path::Path) -> bool {
    !dir.join("android.js").is_file()
        || !dir.join("progress.js").is_file()
        || !dir.join("agenda.js").is_file()
        || !dir.join("portrait.js").is_file()
        || !dir.join("release.js").is_file()
        || projects::read_text(dir, "agenda.js").is_ok_and(|s| previous_agenda(&s))
}

// Reconocer el paquete completo antes de servir un recurso. Si solo se añadieron
// módulos a la base anterior, conservarlos con la nueva base sin reescribir la copia guardada.
pub fn compatible(data: &mut std::collections::BTreeMap<String, String>) -> bool {
    let plus = data.contains_key("progress.js")
        && data.get("agenda.js").is_some_and(|s| previous_agenda(s));
    let release = !plus && data.contains_key("progress.js") && !data.contains_key("android.js");
    if release || plus || (!data.contains_key("progress.js") && data.contains_key("portrait.js")) {
        let manifest = if release {
            include_str!("pre_android.sha256")
        } else if plus {
            PLUS
        } else if data.contains_key("agenda.js") {
            include_str!("dot.sha256")
        } else {
            include_str!("before_agenda.sha256")
        };
        let unchanged = manifest
            .lines()
            .filter_map(|l| l.split_once(' '))
            .filter_map(|(digest, p)| p.strip_prefix("studio/").map(|k| (digest, k)))
            .filter(|(_, k)| projects::ASSETS.iter().any(|(name, _)| name == k))
            .all(|(digest, k)| data.get(k).is_some_and(|s| projects::hash(s) == digest));
        if unchanged {
            for &(k, text) in &projects::ASSETS {
                data.insert(k.into(), text.into());
            }
        } else if !plus {
            return false;
        }
    } else if !data.contains_key("portrait.js")
        && data
            .get("release.js")
            .is_some_and(|js| previous_file("studio/release.js", js))
    {
        if !projects::ASSETS
            .iter()
            .filter(|(k, _)| {
                !matches!(
                    *k,
                    "portrait.js" | "agenda.js" | "progress.js" | "android.js"
                )
            })
            .all(|(k, _)| {
                data.get(*k)
                    .is_some_and(|text| previous_file(&format!("studio/{k}"), text))
            })
        {
            return false;
        }
        for &(k, text) in &projects::ASSETS {
            data.insert(k.into(), text.into());
        }
    }
    projects::ASSETS
        .iter()
        .all(|(k, _)| data.get(*k).is_some_and(|s| !s.trim().is_empty()))
}

pub fn upgrade(dir: &std::path::Path, studio: bool) -> Result<()> {
    let release = (studio
        && dir.join("progress.js").is_file()
        && projects::read_text(dir, "agenda.js").is_ok_and(|s| !previous_agenda(&s)))
        || (!studio && dir.join("src/plus.sha256").is_file());
    let legacy = if release {
        include_str!("pre_android.sha256")
    } else if (studio && dir.join("progress.js").is_file())
        || (!studio && dir.join("src/dot.sha256").is_file())
    {
        PLUS
    } else if (studio && dir.join("agenda.js").is_file())
        || (!studio && dir.join("src/before_agenda.sha256").is_file())
    {
        include_str!("dot.sha256")
    } else if (studio && dir.join("portrait.js").is_file())
        || (!studio && dir.join("src/prerelease.sha256").is_file())
    {
        include_str!("before_agenda.sha256")
    } else if !studio && dir.join("src/legacy200.sha256").is_file() {
        include_str!("prerelease.sha256")
    } else if dir
        .join(if studio {
            "release.js"
        } else {
            "src/legacy441.sha256"
        })
        .is_file()
    {
        PREVIOUS
    } else if dir
        .join(if studio {
            "history.js"
        } else {
            "src/snapshot.rs"
        })
        .is_file()
    {
        include_str!("legacy441.sha256")
    } else if dir
        .join(if studio {
            "palette.js"
        } else {
            "src/continuity.rs"
        })
        .is_file()
    {
        include_str!("legacy44.sha256")
    } else if dir
        .join(if studio {
            "vision.js"
        } else {
            "src/dialogue.rs"
        })
        .is_file()
    {
        include_str!("legacy43.sha256")
    } else if dir
        .join(if studio { "plan.js" } else { "src/defense.rs" })
        .is_file()
    {
        include_str!("legacy42.sha256")
    } else if dir
        .join(if studio {
            "runtime.js"
        } else {
            "src/component.rs"
        })
        .exists()
    {
        include_str!("legacy41.sha256")
    } else if dir
        .join(if studio {
            "missions.js"
        } else {
            "src/mission.rs"
        })
        .exists()
    {
        include_str!("legacy40.sha256")
    } else if dir
        .join(if studio {
            "universe.js"
        } else {
            "src/universe.rs"
        })
        .exists()
    {
        include_str!("legacy33.sha256")
    } else if dir
        .join(if studio { "lab.js" } else { "src/lab.rs" })
        .exists()
    {
        include_str!("legacy32.sha256")
    } else if dir
        .join(if studio { "live.js" } else { "src/live.rs" })
        .exists()
    {
        include_str!("legacy31.sha256")
    } else {
        include_str!("legacy.sha256")
    };
    let guard = crate::memory::Memory::open(dir.to_path_buf())?;
    let Ok(_guard) = guard.writable() else {
        return Ok(());
    };
    let expected: Vec<_> = legacy
        .lines()
        .filter_map(|l| l.split_once(' '))
        .filter_map(|(digest, p)| {
            if studio {
                p.strip_prefix("studio/")
                    .filter(|s| !matches!(*s, "picker.js" | "audit.js" | "protection.html"))
                    .map(|p| (digest, p))
            } else {
                Some((digest, p))
            }
        })
        .collect();
    // Los módulos y comandos que creó el usuario no forman parte de las fuentes distribuidas.
    let base_files = projects::files(dir)?
        .into_iter()
        .filter(|f| {
            if studio {
                !crate::component::is_file(&f.path)
            } else {
                !f.path.starts_with("commands/")
            }
        })
        .count();
    if base_files != expected.len()
        || !expected.iter().all(|(digest, p)| {
            projects::read_text(dir, p).is_ok_and(|s| projects::hash(&s) == *digest)
        })
    {
        return Ok(());
    }
    write_base(dir, studio)?;
    Ok(())
}
pub fn write_base(dir: &std::path::Path, studio: bool) -> Result<u32> {
    let list = if studio {
        projects::ASSETS.as_slice()
    } else {
        SOURCE
    };
    let mut edits = vec![];
    for &(name, src) in list {
        let old = projects::before(dir, name)?;
        if old.as_deref() != Some(src) {
            edits.push((
                name.to_string(),
                Some(src.to_string()),
                projects::revision(old.as_deref()),
            ));
        }
    }
    anyhow::ensure!(!edits.is_empty(), "La copia ya está actualizada");
    projects::apply(dir, &edits)
}

pub fn fingerprint(dir: &std::path::Path) -> Result<String> {
    use sha2::{Digest, Sha256};
    let mut acc = Sha256::new();
    let mut total = 0;
    for e in projects::files(dir)? {
        total += e.size;
        anyhow::ensure!(total <= 32 * 1024 * 1024, "El núcleo supera 32 MiB");
        let data = projects::bytes(&projects::resolve(dir, &e.path)?, 4 * 1024 * 1024)?;
        acc.update(Sha256::digest(e.path.as_bytes()));
        acc.update(Sha256::digest(&data));
    }
    Ok(format!("{:x}", acc.finalize()))
}
