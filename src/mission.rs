//! Objetivos persistentes y evidencia observable. El historial nunca otorga permisos.
use crate::{
    agent::Action,
    live::Op,
    memory::{clean, clip, Memory, Run},
    projects,
};
use anyhow::{ensure, Context, Result};
use serde_json::{json, Value};

pub fn passive(q: &str) -> bool {
    matches!(
        q.split_whitespace().next().unwrap_or(""),
        ":status" | ":files" | ":read" | ":search" | ":mapa" | ":map" | ":analyze" | ":objetivos"
    ) || matches!(q, ":ui" | ":ui estado")
}
pub fn focus(r: &mut Run, ops: &[Op]) {
    // Conservar los demás destinos de una operación compuesta tras reiniciar.
    r.ui_targets = ops.iter().filter_map(crate::intent::focus).collect();
    r.ui_focus = r.ui_targets.pop();
    r.ui_property = ops.iter().rev().find_map(|o| {
        if let Op::Style { target, css } = o {
            if Some(target) == r.ui_focus.as_ref() {
                return ["color", "background-color", "border-color"]
                    .iter()
                    .find(|k| css.contains_key(**k))
                    .map(|k| k.to_string());
            }
        }
        None
    });
}
pub fn describe(ops: &[Op]) -> Vec<String> {
    ops.iter()
        .flat_map(|op| match op {
            Op::Palette { primary, secondary } => vec![
                format!("Principal · {primary}"),
                format!("Secundario · {secondary}"),
            ],
            Op::ReplacePaletteColor { from, to, .. } => vec![format!("{from} → {to}")],
            Op::Theme {
                spectrum: Some(on), ..
            } => vec![if *on {
                "Tema arcoíris".into()
            } else {
                "Acentos de la paleta".into()
            }],
            Op::ChatGlass { enabled } => vec![if *enabled {
                "Restaurar la capa del chat".into()
            } else {
                "Chat sin filtro de cristal".into()
            }],
            Op::Scene {
                wallpaper,
                effect,
                intensity,
                ..
            } => {
                let mut parts = vec![];
                if let Some(v) = wallpaper {
                    parts.push(if v.starts_with("photo:") {
                        "Fondo local".into()
                    } else {
                        match v.as_str() {
                            "none" => "Sin fondo".into(),
                            "aurora" => "Fondo de aurora".into(),
                            "cosmos" => "Fondo de galaxia".into(),
                            "rainbow" => "Fondo de arcoíris".into(),
                            "ocean" => "Fondo de océano".into(),
                            "dunes" => "Fondo de dunas".into(),
                            "eclipse" => "Fondo de eclipse".into(),
                            "grid" => "Fondo de órbita".into(),
                            _ => format!("Fondo · {v}"),
                        }
                    })
                }
                if let Some(v) = effect {
                    parts.push(match v.as_str() {
                        "none" => "Sin efectos animados".into(),
                        "stars" => "Estrellas".into(),
                        "meteors" => "Estrellas fugaces".into(),
                        "particles" => "Partículas".into(),
                        "network" => "Constelaciones".into(),
                        "rain" => "Lluvia".into(),
                        "snow" => "Nieve".into(),
                        "matrix" => "Matrix".into(),
                        _ => format!("Efecto · {v}"),
                    })
                }
                if let Some(v) = intensity {
                    parts.push(format!("Intensidad · {v}%"))
                }
                if parts.is_empty() {
                    parts.push("Iluminación del fondo".into())
                }
                parts
            }
            Op::Style { target, css } => css
                .iter()
                .map(|(k, v)| {
                    format!(
                        "{target} · {k} · {}",
                        if v.is_empty() { "usar código" } else { v }
                    )
                })
                .collect(),
            Op::Text { target, value } => vec![format!("{target} · {value}")],
            Op::Decorate {
                target,
                effect,
                hidden,
            } => vec![format!(
                "{target} · {}",
                effect.clone().unwrap_or_else(|| if *hidden == Some(true) {
                    "ocultar".into()
                } else {
                    "mostrar".into()
                })
            )],
            Op::UndoScene => vec!["Recuperar solo el fondo anterior".into()],
            Op::Widget { title, .. } => vec![format!("Tarjeta · {title}")],
            _ => vec![serde_json::to_value(op).unwrap_or_default()["op"]
                .as_str()
                .unwrap_or("Interfaz")
                .to_string()],
        })
        .take(24)
        .collect()
}
pub fn record(r: &mut Run, ops: &[Op], msg: &str) {
    focus(r, ops);
    r.criteria.extend(describe(ops));
    r.evidence = if [
        "No aplicado",
        "sin coincidencia",
        "Fondo sin aplicar",
        "Sin foco",
        "Elemento fuera",
        "No coincide",
        "No visible",
        "Se conservó el archivo",
    ]
    .iter()
    .any(|v| msg.contains(v))
    {
        "Resultado parcial"
    } else if msg.contains("Sin confirmación")
        || msg.contains("no confirmó")
        || msg.contains("fuera de vista")
    {
        "Guardado · sin confirmar en pantalla"
    } else {
        "Aplicado en pantalla"
    }
    .into();
}
pub fn outcome(r: &Run) -> &'static str {
    if r.evidence == "Resultado parcial" {
        "partial"
    } else if r.evidence == "Falta una respuesta" {
        "waiting"
    } else {
        "done"
    }
}
pub fn edits(a: &Action) -> bool {
    matches!(
        a,
        Action::WriteFile { .. } | Action::PatchFile { .. } | Action::RemoveFile { .. }
    )
}
pub fn done_file(r: &Run) -> bool {
    r.steps.iter().any(|s| {
        s.state == "done" && matches!(s.tool.as_str(), "write_file" | "patch_file" | "remove_file")
    })
}
pub fn checkpoint(m: &Memory, r: &Run) -> Result<Value> {
    let mut prior = Vec::new();
    for s in r.steps.iter().rev().filter(|s| s.state == "done").take(8) {
        match s.tool.as_str() {
            "read_file" | "patch_file" | "write_file" | "remove_file" => {
                let current = projects::read_text(&m.dir, &s.label).ok();
                let hash = current.as_ref().map(|v| projects::hash(v));
                prior.push(json!({"accion":s.tool,"ruta":s.label,"huella_actual":hash,"contenido_actual":current.map(|s|clip(&clean(&s),2200))}));
            }
            "ui_apply" | "check" => {
                prior.push(json!({"accion":s.tool,"salida":clip(&clean(&s.output),500)}))
            }
            _ => {}
        }
    }
    Ok(
        json!({"grafo":r.reasoning_graph,"objetivo":r.origin.as_ref().unwrap_or(&r.prompt),"hilo":crate::journal::related(m,&r.id)?,"estado":r.status,"recuperacion":r.recovery,"propuesta_previa":(r.status=="done" && r.steps.is_empty()).then(||clip(&clean(&r.reply),800)),"pregunta":(r.status=="waiting").then(||clip(&r.reply,600)),"version":r.version,"avance":prior,"restricciones":r.criteria,"instruccion":"Verifica lo que ya existe y continúa solo lo pendiente. No repitas acciones anteriores. Las autorizaciones caducan."}),
    )
}
// El código CSS que declara la misma propiedad que En vivo debe poder ganar sin
// borrar otras reglas. Solo se retira una propiedad explícita y revisada.
pub fn css_release(cmd: &str, look: &Value, check: &mut Option<Op>) -> Vec<Op> {
    *check = None;
    let Some(text) = cmd
        .strip_prefix(":css ")
        .and_then(|s| s.trim().split_once(char::is_whitespace))
        .map(|x| x.1.trim())
    else {
        return vec![];
    };
    let Some((sel, css)) = text.strip_suffix('}').and_then(|s| s.split_once('{')) else {
        return vec![];
    };
    if css.contains(['{', '}']) {
        return vec![];
    }
    let name = match sel.trim() {
        "#welcome h1" => "title",
        ".composer" => "composer",
        "header" => "header",
        s => s.strip_prefix('#').unwrap_or_default(),
    };
    let Some(existing) = look["apariencia"]["rules"][name].as_object() else {
        return vec![];
    };
    let mut expected = std::collections::BTreeMap::new();
    let mut clear = std::collections::BTreeMap::new();
    for declaration in css.split(';') {
        if let Some((key, val)) = declaration.split_once(':') {
            let key = key.trim();
            let val = val.trim().trim_end_matches("!important").trim();
            if existing.contains_key(key) && crate::live::valid_css(key, val) && !val.is_empty() {
                expected.insert(key.to_string(), val.to_string());
                clear.insert(key.to_string(), String::new());
            }
        }
    }
    if clear.is_empty() {
        vec![]
    } else {
        *check = Some(Op::Style {
            target: name.to_string(),
            css: expected,
        });
        vec![Op::Style {
            target: name.to_string(),
            css: clear,
        }]
    }
}

pub fn remember(m: &Memory, name: &str, task: &str, event: &str) -> Result<Value> {
    let name = name.trim();
    ensure!(
        !name.is_empty() && name.chars().count() <= 40 && !crate::memory::sensitive(name),
        "Usa un nombre corto"
    );
    ensure!(
        matches!(event, "manual" | "open" | "portrait" | "landscape"),
        "Evento desconocido"
    );
    ensure!(
        task.len() <= 550 && !task.starts_with(':') && !crate::memory::sensitive(task),
        "Indica un cambio visual local en español"
    );
    let crate::intent::Intent::Direct(ops) = crate::intent::classify(projects::STUDIO, task) else {
        anyhow::bail!("Solo se guardan tareas visuales locales. Prueba «Pon un fondo de aurora con partículas».")
    };
    ensure!(
        !ops.is_empty()
            && ops.len() <= 12
            && ops.iter().all(|op| matches!(
                op,
                Op::Style { .. }
                    | Op::Theme { .. }
                    | Op::Scene { .. }
                    | Op::Text { .. }
                    | Op::Decorate { .. }
                    | Op::Widget { .. }
                    | Op::Shortcut { .. }
                    | Op::RemoveWidget { .. }
            )),
        "Este tipo de acción no se puede automatizar"
    );
    let record = json!({"name":name,"task":task,"event":event,"enabled":true,"steps":describe(&ops),"ops":ops});
    m.save_routine(name, &record)?;
    Ok(record)
}
pub fn routine(m: &Memory, name: &str) -> Result<Vec<Op>> {
    let row = m
        .routines()?
        .into_iter()
        .find(|v| v["name"] == name && v["enabled"] == true)
        .context("Rutina inexistente o pausada")?;
    Ok(serde_json::from_value(row["ops"].clone())?)
}
