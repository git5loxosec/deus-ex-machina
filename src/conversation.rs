//! El historial aporta el objetivo de trabajo. Solo una decisión con ticket autoriza un plan.
use crate::{
    continuity::{self, Local, Need},
    intent::{self, has, normalize, Intent},
    memory::{Memory, Run},
    projects::{DEFAULT, STUDIO},
};
use anyhow::Result;

#[derive(Debug, PartialEq)]
pub enum Guide {
    Books,
    Voice,
}

impl Guide {
    pub fn respond(self, r: &mut Run) {
        r.evidence = "Respondida".into();
        match self {
            Self::Books => {
                r.goal = "Biblioteca de estudio".into();
                r.reply = "Sí. En Memoria → Biblioteca de estudio → Añadir libros puedes cargar un PDF, un EPUB o un texto. Luego puedes pedirme un pasaje y consultar la fuente.".into();
            }
            Self::Voice => {
                r.goal = "Live Mode".into();
                r.reply = "En Studio, toca el botón de voz junto a Enviar para iniciar Live Mode. Te escucharé y responderé en voz alta por turnos. El micrófono queda apagado hasta que lo actives.".into();
            }
        }
    }
}

pub fn guide(id: &str, q: &str) -> Option<Guide> {
    if !continuity::direct_text(q) || q.contains(['{', '}']) {
        return None;
    }
    let n = normalize(q);
    let short = n
        .trim()
        .trim_start_matches("dem ")
        .trim_end_matches(" por favor");
    if ["puedes ", "sabes ", "eres capaz de ", "serias capaz de "]
        .iter()
        .filter_map(|p| short.strip_prefix(p))
        .any(|s| {
            matches!(
                s,
                "estudiar libros"
                    | "leer libros"
                    | "analizar libros"
                    | "estudiar un libro"
                    | "leer un libro"
                    | "leer pdf"
                    | "leer archivos pdf"
                    | "leer epub"
            )
        })
    {
        return Some(Guide::Books);
    }
    let own =
        has(&n, "contigo|hablarme|anadirte|ponerte|escucharme|tu voz") || intent::self_ref(&n);
    if (!matches!(id, DEFAULT | STUDIO) && !own)
        || continuity::project(&n)
        || continuity::forbid(&n)
        || has(&n, "desactiva|apaga|elimina|quita|borra|cambia|modifica|mejora|arregla|error|falla|deten|para de|terminal|codigo|api|archivo|html|css|javascript|graba|grabacion|elevenlabs|cartesia|personalizada|boton|menu|color|velocidad|acento|masculina|femenina|traducir|traduce")
    {
        return None;
    }
    let voice = has(&n, "live mode|live-mode|modo de voz|modo voz|chat de voz");
    if matches!(short, "live mode" | "live-mode" | "modo voz" | "modo de voz")
        || (voice && has(&n, "inicia|activar|activa|abre|usa|crear|crea|anade|agrega|implementa|quiero|necesito|hablar contigo"))
        || (own && has(&n, "voz|hablar por audio") && has(&n, "anadirte|ponerte|hablar contigo|hablarme|escucharme|hablar por voz"))
    {
        return Some(Guide::Voice);
    }
    None
}

fn assent(q: &str) -> bool {
    if q.len() > 110 || !continuity::direct_text(q) || q.contains(['?', '¿']) {
        return false;
    }
    let n = normalize(q);
    let text = n
        .trim()
        .trim_start_matches("dem ")
        .trim_end_matches(" por favor")
        .trim_end_matches(" porfa")
        .trim_end_matches(" dem");
    // En teclados móviles a veces queda una letra en lugar del espacio.
    if text
        .strip_prefix("editalo")
        .and_then(|tail| tail.strip_suffix("tu"))
        .is_some_and(|gap| gap.chars().count() <= 1)
    {
        return true;
    }
    matches!(
        text,
        "si" | "si quiero"
            | "claro"
            | "dale"
            | "adelante"
            | "continua"
            | "sigue"
            | "procede"
            | "hazlo"
            | "hazlo tu"
            | "solo hazlo"
            | "si hazlo"
            | "si adelante"
            | "si lo confirmo"
            | "si confirmo"
            | "lo confirmo"
            | "confirmo"
            | "implementalo"
            | "hazlo por mi"
            | "reintenta"
            | "intenta de nuevo"
            | "vuelve a intentar"
    )
}

fn untouched(prior: &Run) -> bool {
    prior.task_id.is_none()
        && prior.version.is_none()
        && prior.ui_focus.is_none()
        && prior.portrait.is_none()
        && prior.ticket.is_empty()
        && prior.steps.iter().all(|s| {
            matches!(
                s.tool.as_str(),
                "list_dir" | "read_file" | "search" | "check" | "ui_inspect"
            )
        })
}

pub fn repeated_permission(answer: &str) -> bool {
    let n = intent::language(answer);
    has(&n, "quieres que lo haga|quieres que lo cree|deseas que lo haga|deseas que lo cree|quieres que proceda|confirmas que proceda|quieres que lo implemente|procedo con la implementacion|deseas que proceda")
        && !has(&n, "o|con que|como prefieres|en cual|en que|donde|cuando|especifica|indica")
}

fn offer(answer: &str) -> bool {
    let n = intent::language(answer);
    has(&n, "quieres que|deseas que|procedo|lo implemento|lo creo|puedo crear|puedo anadir|puedo implementar|puedo hacerlo|podemos implementar|podemos crear|podemos anadir|puedo preparar|puedo revisar|puedo generar|si quieres")
}

pub fn follow(
    id: &str,
    q: &str,
    m: &Memory,
    before: Option<&str>,
) -> Result<Option<(Intent, Run)>> {
    if !continuity::direct_text(q) || q.len() > 140 {
        return Ok(None);
    }
    let n = normalize(q);
    let reminder = has(&n, "voz|live mode|live-mode")
        && has(&n, "implementacion|acabamos de hablar|lo de|hablamos");
    let flag = n.trim() == "puede editar studio true";
    if !assent(q) && !reminder && !flag {
        return Ok(None);
    }
    let Some(prior) = Memory::latest(&m.db()?, 1, before)?.pop() else {
        return Ok(None);
    };
    if !untouched(&prior)
        || !matches!(
            prior.status.as_str(),
            "waiting" | "done" | "partial" | "failed" | "interrupted"
        )
        || matches!(
            prior.need,
            Some(Need::Destination | Need::Palette | Need::Paint(_))
        )
    {
        return Ok(None);
    }
    let root = prior.origin.as_deref().unwrap_or(&prior.prompt);
    if guide(id, root) == Some(Guide::Voice)
        && (!reminder || (!continuity::forbid(&n) && !continuity::project(&n)))
    {
        return Ok(Some((Intent::Local(Local::Guide(Guide::Voice)), prior)));
    }
    if flag || reminder || root.starts_with(':') || assent(root) || root.len() > 24000 {
        return Ok(None);
    }
    let recover = matches!(prior.status.as_str(), "partial" | "interrupted")
        || (prior.status == "failed"
            && (prior.reply.contains("HTTP 503") || prior.evidence == "Sin cambios"));
    let suggested = offer(&prior.reply);
    let goal = intent::mutation(id, root);
    if recover
        || (prior.status == "waiting" && prior.need == Some(Need::Details))
        || (prior.status == "done" && prior.rounds > 0 && (goal || suggested))
    {
        // No copies código de una respuesta ni cambies de espacio de trabajo al retomar.
        return Ok(Some((Intent::Model, prior)));
    }
    Ok(None)
}
