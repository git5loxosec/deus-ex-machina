//! Copia de trabajo explícita. Nunca modifica el ejecutable activo.
use crate::projects::{self, ProjectMeta, Store};
use anyhow::Result;

macro_rules! embedded {
    ($($name:literal),* $(,)?)=>{&[$(($name,include_str!(concat!("../",$name)))),*]};
}
pub const SOURCE: &[(&str, &str)] = embedded!(
    "src/nx_studio.rs",
    "src/cognition.rs",
    "src/hce.rs",
    "src/gateway.rs",
    "src/gateway_candidates.rs",
    "src/gateway_policy.rs",
    "src/policy_bench.rs",
    "tests/gateway_candidates_fixture.json",
    "src/pre_concepts.sha256",
    "src/conceptos.txt",
    "src/pre_meaning.sha256",
    "src/meaning.rs",
    "src/pre_voice.sha256",
    "src/conversation.rs",
    "src/pre_audit.sha256",
    "tests/flow.py",
    "src/oauth.rs",
    "src/plugins.rs",
    "src/mcp.rs",
    "tests/mcp_discovery.py",
    "src/plugin_api.rs",
    "src/pre_plugins.sha256",
    "tests/plugins.py",
    "docs/PLUGINS.md",
    "src/reaction.rs",
    "tests/reactions.py",
    "src/study.rs",
    "src/study_books.rs",
    "src/study_epub.py",
    "src/study_rust.rs",
    "src/pre_study.sha256",
    "tests/study.py",
    "tests/lecturas.py",
    "docs/ESTUDIO.md",
    "src/pre_dialogue.sha256",
    "src/visual.rs",
    "tests/visual.py",
    "src/pre_android.sha256",
    "src/android.rs",
    "studio/android.js",
    "tests/android.py",
    "qa/ANDROID.html",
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
    "src/daemon.rs",
    "tests/gateway.py",
    "tests/gateway_agenda.py",
    "tests/gateway_restart.py",
    "docs/GATEWAY.md",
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
    "src/evolution.rs",
    "docs/EVOLUTION.md",
    "tests/evolution.py",
    "tests/recovery_guard.py",
    "studio/vision.js",
    "tests/dialogue.py",
    "src/defense.rs",
    "src/objective.rs",
    "src/orchestration.rs",
    "docs/ORQUESTACION.md",
    "tests/orchestration.py",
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
    "src/workspace.rs",
    "src/tests.rs",
    "studio/index.html",
    "studio/studio.css",
    "studio/studio.js",
    "studio/picker.js",
    "studio/live.js",
    "studio/lab.js",
    "studio/audit.js",
    "studio/surface.js",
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
    if !dir.join("Cargo.toml").is_file() {
        return Some("La copia de DEM Core está incompleta. Conservé tus archivos. Revisa el contenido antes de usar :core-base CONFIRMAR.");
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
    if version == env!("CARGO_PKG_VERSION") && !dir.join("src/pre_concepts.sha256").is_file() {
        return Some("Tu copia de DEM Core conserva cambios propios. Compara las fuentes de v2.0.0 antes de recompilar.");
    }
    (version!=env!("CARGO_PKG_VERSION")).then_some("El código editable de DEM Core tiene otra versión. Se conservó tu borrador. Revisa Cargo.toml y el historial antes de compilar.")
}
pub fn open(store: &Store) -> Result<ProjectMeta> {
    let _catalog = store.catalog_lock()?;
    if store.root.join("dem-core").try_exists()? {
        let dir = store.dir("dem-core")?;
        if !dir.join("src/pre_concepts.sha256").exists() {
            // Una versión anterior permitía crear un proyecto vacío con este nombre.
            if projects::files(&dir)?.is_empty() && !dir.join(".versions").try_exists()? {
                write_base(&dir, false)?;
            } else {
                upgrade(&dir, false)?;
            }
        }
        return store.meta("dem-core");
    }
    store.create_core()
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

const ANDROID: &str = include_str!("pre_dialogue.sha256");

fn previous_renderer(text: &str) -> bool {
    text != include_str!("../studio/universe.js")
        && ANDROID
            .lines()
            .filter_map(|line| line.split_once(' '))
            .find(|(_, p)| *p == "studio/universe.js")
            .is_some_and(|(digest, _)| projects::hash(text) == digest)
}

const DIALOGUE: &str = include_str!("pre_study.sha256");
fn previous_studio(text: &str) -> bool {
    text != include_str!("../studio/studio.js")
        && DIALOGUE
            .lines()
            .filter_map(|s| s.split_once(' '))
            .any(|(h, k)| k == "studio/studio.js" && projects::hash(text) == h)
}
const BEFORE_VOICE: &str = include_str!("pre_voice.sha256");
fn previous_settings_studio(text: &str) -> bool {
    projects::hash(text) == "59650087a38053addd91c266a2744390d7cc1846d2e32fafc1df8559e7b08a37"
}
fn original_studio(text: &str) -> bool {
    text != include_str!("../studio/studio.js")
        && BEFORE_VOICE
            .lines()
            .filter_map(|s| s.split_once(' '))
            .any(|(hash, file)| file == "studio/studio.js" && projects::hash(text) == hash)
}

const PLUGINS: &str = include_str!("pre_audit.sha256");
fn plugins_studio(text: &str) -> bool {
    text != include_str!("../studio/studio.js")
        && PLUGINS
            .lines()
            .filter_map(|l| l.split_once(' '))
            .any(|(h, k)| k == "studio/studio.js" && projects::hash(text) == h)
}
const STUDY: &str = include_str!("pre_plugins.sha256");
fn study_studio(text: &str) -> bool {
    text != include_str!("../studio/studio.js")
        && STUDY
            .lines()
            .filter_map(|l| l.split_once(' '))
            .any(|(h, k)| k == "studio/studio.js" && projects::hash(text) == h)
}
pub fn legacy_studio(dir: &std::path::Path) -> bool {
    !dir.join("android.js").is_file()
        || projects::read_text(dir, "studio.js").is_ok_and(|s| {
            original_studio(&s) || plugins_studio(&s) || study_studio(&s) || previous_studio(&s)
        })
        || projects::read_text(dir, "universe.js").is_ok_and(|s| previous_renderer(&s))
        || !dir.join("progress.js").is_file()
        || !dir.join("agenda.js").is_file()
        || !dir.join("portrait.js").is_file()
        || !dir.join("release.js").is_file()
        || projects::read_text(dir, "agenda.js").is_ok_and(|s| previous_agenda(&s))
}

// Reconocer el paquete completo antes de servir un recurso. Si solo se añadieron
// módulos a la base anterior, conservarlos con la nueva base sin reescribir la copia guardada.
const REFRESHABLE: [&str; 4] = ["studio.js", "lab.js", "vision.js", "studio.css"];

pub(crate) fn needs_refresh(dir: &std::path::Path) -> bool {
    REFRESHABLE.iter().any(|path| {
        projects::read_text(dir, path).is_ok_and(|old| {
            refreshed_studio_asset(path, &old).is_some_and(|current| current != old)
        })
    })
}

fn refreshed_studio_asset(path: &str, source: &str) -> Option<&'static str> {
    match path {
        "studio.js"
            if original_studio(source)
                || previous_settings_studio(source)
                || projects::hash(source)
                    == "592b3bcfdb9801463c18a45b13fbe78ffacfcda4bff15cc8421d7afb04fa8a5b"
                || projects::hash(source)
                    == "c9d63226468f8d54154dbbac2dea1ddab95d0f5521bebaf31a02bfc031d04df9"
                || projects::hash(source)
                    == "dd5f309f5c92a2da55969c2cde16328529b29137214aeac74b916604e371ebb6" =>
        {
            Some(include_str!("../studio/studio.js"))
        }
        "studio.css"
            if projects::hash(source)
                == "bd2042d27e89b318a402a7534c1814959d0bda68fa35e860308cd6897cee61b5"
                || projects::hash(source)
                    == "4c98572ed3627657620b310bff7d0443007c2e497db3ef23ec9679d19296fccc" =>
        {
            Some(include_str!("../studio/studio.css"))
        }
        "vision.js"
            if projects::hash(source)
                == "833fdbf0f194541f72f51c437b4b3f67c872c0b7cb0981578eba90df918482f4"
                || projects::hash(source)
                    == "bd86f592473df7ff9cfd8d34d81306f9bc597616fd3b9055c9d25fdcdd79ca4d" =>
        {
            Some(include_str!("../studio/vision.js"))
        }
        "lab.js"
            if projects::hash(source)
                == "6b8bcbfa37387e8c358755e56e69630343226dda82e4cfaef55eabb2c5b3ac4c"
                || projects::hash(source)
                    == "653c79abb2b88b586762cfb27ca3949e9a97918e7df95ab8e68bc786b8bb903a" =>
        {
            Some(include_str!("../studio/lab.js"))
        }
        _ => None,
    }
}
pub fn compatible(data: &mut std::collections::BTreeMap<String, String>) -> bool {
    // Actualiza solo recursos distribuidos intactos. Conserva el código personalizado.
    for path in REFRESHABLE {
        if let Some(text) = data.get_mut(path) {
            if let Some(new) = refreshed_studio_asset(path, text) {
                *text = new.into();
            }
        }
    }
    let plus = data.contains_key("progress.js")
        && data.get("agenda.js").is_some_and(|s| previous_agenda(s));
    let release = !plus && data.contains_key("progress.js") && !data.contains_key("android.js");
    let android = data.contains_key("android.js")
        && data
            .get("universe.js")
            .is_some_and(|s| previous_renderer(s));
    let dialogue = !android && data.get("studio.js").is_some_and(|s| previous_studio(s));
    let plugins = data.get("studio.js").is_some_and(|s| plugins_studio(s));
    let study = data.get("studio.js").is_some_and(|s| study_studio(s));
    if android
        || plugins
        || study
        || dialogue
        || release
        || plus
        || (!data.contains_key("progress.js") && data.contains_key("portrait.js"))
    {
        let manifest = if plugins {
            PLUGINS
        } else if study {
            STUDY
        } else if dialogue {
            DIALOGUE
        } else if android {
            ANDROID
        } else if release {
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
    let android = if studio {
        dir.join("android.js").is_file()
    } else {
        dir.join("src/pre_android.sha256").is_file()
    };
    let dialogue = if studio {
        projects::read_text(dir, "studio.js").is_ok_and(|s| previous_studio(&s))
            && projects::read_text(dir, "universe.js").is_ok_and(|s| !previous_renderer(&s))
    } else {
        dir.join("src/pre_dialogue.sha256").is_file()
    };
    let study = if studio {
        projects::read_text(dir, "studio.js").is_ok_and(|s| study_studio(&s))
    } else {
        dir.join("src/pre_study.sha256").is_file()
    };
    let plugins = if studio {
        projects::read_text(dir, "studio.js").is_ok_and(|s| plugins_studio(&s))
    } else {
        dir.join("src/pre_plugins.sha256").is_file()
    };
    let voice = if studio {
        projects::read_text(dir, "studio.js").is_ok_and(|s| original_studio(&s))
    } else {
        dir.join("src/pre_audit.sha256").is_file()
    };
    let legacy = if !studio && dir.join("src/pre_meaning.sha256").is_file() {
        include_str!("pre_concepts.sha256")
    } else if !studio && dir.join("src/pre_voice.sha256").is_file() {
        include_str!("pre_meaning.sha256")
    } else if voice {
        BEFORE_VOICE
    } else if plugins {
        PLUGINS
    } else if study {
        STUDY
    } else if dialogue {
        DIALOGUE
    } else if android {
        ANDROID
    } else if release {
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
    if studio {
        let edits = REFRESHABLE
            .into_iter()
            .filter_map(|path| {
                let old = projects::read_text(dir, path).ok()?;
                let new = refreshed_studio_asset(path, &old)?;
                Some((path.into(), Some(new.into()), projects::hash(&old)))
            })
            .collect::<Vec<_>>();
        if !edits.is_empty() && !dialogue && !study && !plugins {
            projects::apply(dir, &edits)?;
            return Ok(());
        }
    }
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
            projects::read_text(dir, p).is_ok_and(|s| {
                let sha = projects::hash(&s);
                // La primera distribución Android solo difería en la guía de DOT.
                sha == *digest
                    || (android
                        && !plugins
                        && !study
                        && !dialogue
                        && !studio
                        && *p == "docs/DOT.md"
                        && sha
                            == "519f9e57acab745e8ee3f6077545de21288e17270fd6b51749c42ced1333b5c6")
            })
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
