//! Comandos definidos en la copia de DEM Core. Se propone el texto exacto de
//! la versión leída, no una ruta que pueda cambiar entre revisión y ejecución.
use crate::{
    agent::{Action, Plan},
    intent::{has, normalize, quoted, Intent},
    projects::{self, Store},
    safety::SafetyFilter,
};
use anyhow::{ensure, Context, Result};

pub fn name(path: &str) -> Option<&str> {
    path.strip_prefix("commands/")?
        .strip_suffix(".sh")
        .filter(|id| projects::valid_id(id))
}
pub fn natural(text: &str, n: &str) -> Option<Intent> {
    if !has(n,"comando|orden de terminal") || !has(n,"tu terminal|terminal de dem|en dem|de dem|tu consola|para dem") ||
       has(n,"boton|menu|panel|interfaz|web ui|no|nunca|dime|como|explica|ejemplo|prueba|sin hacer|solo analiza") {
        return None
    }
    if !has(n,"crea|creame|agrega|anade|define|programa|modifica|actualiza|quita|borra|elimina|ejecuta|corre") {return None}
    if let Some(label) = quoted(text) {
        let key = normalize(&label).trim().replace(' ', "-");
        if !projects::valid_id(&key) {
            return Some(Intent::Core);
        }
        if has(n, "quita|borra|elimina") && n.split_whitespace().count() < 10 {
            return Some(Intent::Command(format!(":eliminar-comando {key}")));
        }
        if !has(
            n,
            "crea|creame|agrega|anade|define|programa|modifica|actualiza",
        ) {
            if has(n, "ejecuta|corre") && n.split_whitespace().count() < 10 {
                return Some(Intent::Command(format!(":ejecutar {key}")));
            }
            return None;
        }
        if has(n, "que ejecute|que corra")
            && n.trim().ends_with(" literal")
            && n.split_whitespace().filter(|x| *x == "literal").count() == 2
            && !has(
                n,
                "y|pero|luego|ademas|despues|antes|cada|automaticamente|si",
            )
        {
            let tail = text
                .split_once(&label)?
                .1
                .trim_start_matches(['»', '”', '"', '\'']);
            if let Some(command) = quoted(tail) {
                return Some(Intent::Command(format!(":comando {key} {command}")));
            }
        }
    }
    Some(Intent::Core)
}
pub fn plan(store: &Store, project: &str, text: &str) -> Result<Plan> {
    let (cmd, args) = text.split_once(' ').unwrap_or((text, ""));
    let (id, script) = args
        .trim()
        .split_once(char::is_whitespace)
        .unwrap_or((args.trim(), ""));
    ensure!(
        projects::valid_id(id),
        "Indica el nombre en minúsculas con letras, números o guion."
    );
    let path = format!("commands/{id}.sh");
    let (goal, answer, action) = match cmd {
        ":ejecutar" => {
            ensure!(script.is_empty(), "Usa :ejecutar nombre");
            let command = projects::read_text(&store.dir("dem-core")?, &path)
                .with_context(|| format!("No encontré el comando {id}. Usa :comandos."))?;
            (
                format!("Ejecutar {id}"),
                "Revisa la versión del comando y su directorio de ejecución.".to_string(),
                Action::RunShell { command },
            )
        }
        ":eliminar-comando" => {
            ensure!(
                project == "dem-core" && script.is_empty(),
                "Usa :eliminar-comando nombre en DEM Core"
            );
            (
                format!("Retirar {id}"),
                "Se retirará el comando guardado.".to_string(),
                Action::RemoveFile { path },
            )
        }
        _ => {
            ensure!(
                project == "dem-core" && !script.is_empty(),
                "Usa :comando nombre instrucción en DEM Core."
            );
            (format!("Guardar comando {id}"),format!("Disponible tras aprobar el archivo. Usa :ejecutar {id} desde el proyecto deseado."),Action::WriteFile{path,content:format!("{}\n",script.trim())})
        }
    };
    Ok(Plan {
        intent: None,
        goal,
        answer,
        actions: vec![action],
        more: false,
    })
}
pub fn validate(path: &str, content: &str) -> Result<()> {
    if path.starts_with("commands/") && path.ends_with(".sh") {
        ensure!(name(path).is_some(), "Usa commands/nombre.sh");
        SafetyFilter::check_and_sanitize(content).map_err(anyhow::Error::msg)?;
    }
    Ok(())
}
pub fn list(store: &Store) -> Result<String> {
    if store.root.join("dem-core").try_exists()? {
        let dir = store.dir("dem-core")?;
        let cmds: Vec<_> = projects::files(&dir)?
            .iter()
            .filter_map(|f| name(&f.path))
            .map(|id| format!(":ejecutar {id}"))
            .collect();
        if !cmds.is_empty() {
            return Ok(cmds.join("\n"));
        }
    }
    Ok("Aún no hay comandos. Puedes pedirme que escriba uno en mi terminal.".into())
}
