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
                    | "leer un pdf"
                    | "leer un epub"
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
        || has(&n, "desactiva|apaga|elimina|quita|borra|cambia|cambiar|modifica|modificar|mejora|arregla|error|falla|deten|para de|terminal|codigo|api|archivo|html|css|javascript|graba|grabacion|elevenlabs|cartesia|personalizada|boton|menu|color|velocidad|acento|masculina|femenina|traducir|traduce|temporizador|atajo|subtitulos|idioma|efecto|panel|opciones|interruptor|exportar|prototipo|ejemplo|editar|configurar|configura|guardar")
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
    if [
        "adelante",
        "implementalo",
        "retomalo",
        "continua",
        "reintenta",
    ]
    .iter()
    .any(|word| crate::meaning::swapped(text, word))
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
            | "haz eso"
            | "haz eso mismo"
            | "haz lo que dijiste"
            | "hazlo como dijiste"
            | "tal como dijiste"
            | "dale con eso"
            | "eso mismo"
            | "metele"
            | "pues dale"
            | "vamos con eso"
            | "solo hazlo"
            | "si hazlo"
            | "si adelante"
            | "si dale"
            | "si continua"
            | "ok adelante"
            | "ok hazlo"
            | "hazlo ya"
            | "sigue adelante"
            | "retomalo"
            | "retoma eso"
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
                "list_dir" | "read_file" | "search" | "check" | "ui_inspect" | "defense"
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

fn eligible(r: &Run) -> bool {
    let goal = r.origin.as_deref().unwrap_or(&r.prompt);
    untouched(r)
        && r.choices.is_empty()
        && !crate::journal::private(r)
        && !goal.starts_with(':')
        && !assent(goal)
        && goal.len() <= 24000
        && r.visual_scope.is_none()
        && (r.status == "waiting" && r.need == Some(Need::Details)
            || matches!(r.status.as_str(), "partial" | "interrupted")
            || r.status == "failed"
                && (r.reply.contains("HTTP 503") || r.evidence == "Sin cambios"))
}

fn ordinal(s: &str) -> Option<usize> {
    match s.trim_end_matches(" por favor").trim_end_matches(" porfa") {
        "1" | "la 1" | "el 1" | "la primera" | "el primero" | "la uno" | "opcion 1" => Some(0),
        "2" | "la 2" | "el 2" | "la segunda" | "el segundo" | "la dos" | "opcion 2" => Some(1),
        "3" | "la 3" | "el 3" | "la tercera" | "el tercero" | "la tres" | "opcion 3" => Some(2),
        _ => None,
    }
}

pub fn named(q: &str, mem: &Memory, before: Option<&str>) -> Result<Option<(Intent, Option<Run>)>> {
    if !continuity::direct_text(q) || q.len() > 160 || q.contains(['?', '¿', '"', '«', '{']) {
        return Ok(None);
    }
    let n = normalize(q);
    let s = n.trim().trim_start_matches("dem ");
    if let Some(number) = ordinal(s) {
        if let Some(last) = continuity::previous(mem, before)? {
            if let Some(id) = last.choices.get(number) {
                let prior = mem
                    .open_goals()?
                    .into_iter()
                    .find(|r| &r.id == id && eligible(r));
                if let Some(r) = prior {
                    return Ok(Some((Intent::Model, Some(r))));
                }
            }
        }
        return Ok(None);
    }
    let Some(subject) = [
        "retoma lo de ",
        "retoma lo del ",
        "retoma el tema de ",
        "retoma ",
        "volvamos a ",
        "volvamos al ",
        "regresa al tema de ",
        "sigue con ",
        "continua con ",
        "sigamos con ",
        "retomemos ",
        "vuelve a lo de ",
    ]
    .iter()
    .find_map(|p| s.strip_prefix(p)) else {
        return Ok(None);
    };
    if continuity::forbid(&n)
        || has(
            &n,
            "borra|elimina|ejecuta|terminal|cancela|olvida|en vez de|pero|excepto",
        )
    {
        return Ok(None);
    }
    let query = crate::meaning::terms(subject);
    if query.is_empty() || query.len() > 6 {
        return Ok(None);
    }
    let mut ranked: Vec<_> = mem
        .open_goals()?
        .into_iter()
        .filter(eligible)
        .filter_map(|r| {
            let score = crate::meaning::topic(&query, r.origin.as_deref().unwrap_or(&r.prompt));
            (score >= crate::meaning::MIN_SCORE).then_some((score, r))
        })
        .collect();
    ranked.sort_by(|a, b| b.0.total_cmp(&a.0));
    if ranked.is_empty() {
        return Ok(None);
    }
    if ranked.len() > 1 && ranked[0].0 - ranked[1].0 < 0.10 {
        let choices = ranked.into_iter().take(3).map(|(_, r)| r).collect();
        return Ok(Some((Intent::Local(Local::Choices(choices)), None)));
    }
    Ok(Some((Intent::Model, Some(ranked.remove(0).1))))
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
    // Los informes de lectura y la antigua pregunta genérica no sustituyen el objetivo.
    // Un mensaje normal, una cancelación y un cambio de tema sí detienen esta búsqueda.
    let recent = Memory::latest(&m.db()?, 8, before)?;
    let Some(prior) = recent.into_iter().find(|r| {
        let report = matches!(r.prompt.trim(), ":status" | ":contexto" | ":objetivos");
        let legacy = r.goal == "Retomar la conversación"
            && r.need == Some(Need::Details)
            && assent(&r.prompt);
        !report && !legacy
    }) else {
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
    let topic = guide(id, root);
    if topic == Some(Guide::Voice)
        && (!reminder || (!continuity::forbid(&n) && !continuity::project(&n)))
    {
        return Ok(Some((Intent::Local(Local::Guide(Guide::Voice)), prior)));
    }
    if topic == Some(Guide::Books) && !reminder && !flag {
        return Ok(Some((Intent::Local(Local::Guide(Guide::Books)), prior)));
    }
    if flag || reminder || root.starts_with(':') || assent(root) || root.len() > 24000 {
        return Ok(None);
    }
    let recover = matches!(prior.status.as_str(), "partial" | "interrupted")
        || (prior.status == "failed"
            && (prior.reply.contains("HTTP 503") || prior.evidence == "Sin cambios"));
    let suggested = prior.evidence == "Propuesta" || offer(&prior.reply);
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
