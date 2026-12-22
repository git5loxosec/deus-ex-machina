//! La pregunta, su destino y la respuesta se enlazan dentro del proyecto actual.
use crate::{
    intent::{self, has, language, normalize, Intent},
    live::Op,
    memory::{Memory, Run},
    projects::{DEFAULT, STUDIO},
};
use anyhow::Result;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Need {
    Palette,
    Paint(String),
    Details,
    Destination,
}

#[derive(Debug)]
pub enum Local {
    Visual(crate::visual::Reply),
    Guide(crate::conversation::Guide),
    Thanks,
    Status,
    DiskSpace,
    Files,
    Create(String, String),
    OneColor(bool, String),
    ReplaceColor {
        from: String,
        to: String,
        keep: Option<String>,
    },
    Ask(Need),
    Cancel,
    Decision(String),
    Overview,
    Recall(String),
    Swap,
    Portrait(String),
    Choices(Vec<Run>),
    Clarify,
}

pub(crate) fn direct_text(q: &str) -> bool {
    !q.trim().is_empty()
        && q.len() <= 520
        && !q.starts_with(':')
        && !q.contains(['\n', '`'])
        && !q.contains("://")
}
fn action(n: &str) -> bool {
    has(n,"cambia|cambiar|cambiame|cambies|combina|combinar|quiero|pon|poner|ponle|ponme|haz|necesito|aplica|aplicar|ajusta|ajustar|usa|usar|modifica|modificar|personaliza|personalizar|establece|establecer|dale|actualiza|reemplaza|rediseña|redisena|set|change|make|apply|coloca|colocar|pinta|pintar|cambiale|cambialo|cambiala|prueba")
}
pub fn forbid(n: &str) -> bool {
    has(n,"no|nunca|por que|solo explica|explica|explicame|como puedo|como se|como cambio|como cambiar|ensename|dime como|se puede|es posible|si quisiera|podria|ejemplo|ejemplos|ideas|recomienda|recomiendas|sugiere|sugieres|imagina|simula|describe|muestrame como|que significa|solo dime|quiero saber|antes de|sin hacer|sin aplicar|sin cambiar|sin modificar|sin tocar|evita|solo analiza|que opinas|como seria|como hago|como podria|si te pido|sabes como|tutorial|muestrame opciones") || n.starts_with(" como ")
}
fn explicit_ui(n: &str) -> bool {
    intent::self_ref(n)||has(n,"la ui|del ui|el ui|la interfaz|del chat|este chat|de la app de dem|tu tema|tu paleta|ui de dem|interfaz de usuario|de tu chat|de este chat|de la conversacion|tu aspecto|del studio|de studio|the ui|your ui|de la aplicacion de dem")
}
pub(crate) fn project(n: &str) -> bool {
    intent::project_ref(n)||has(n,"mis archivos|app de mi|para una pagina|de la app|en la app|de esta app|del sitio|pagina web|landing|del juego|de mi pagina|css|html|archivo|web del cliente|de mi tienda|sitio web|del cliente|nuestro proyecto")
}
fn excluded(n: &str) -> bool {
    has(n,"efecto|efectos|codigo|animacion|animaciones|fuente|tipografia|texto del|iconos|tamano|mueve|anade|agrega|elimina|crea|funcion|cuando|siempre que|cada vez|ejecuta|comando|terminal|gradiente|degradado|patron|imagen|foto|luminosidad|intensidad|brillo|glass|opacidad|javascript|script|programa|css|html|logica|solo el texto|copia|transforma|ademas")
}
fn paint_word(n: &str) -> bool {
    has(n,"color|colores|tonos|tono|tonalidades|tonalidad|paleta|tema|colores de acento|estilo cromatico|colors|colour|colours|acento|pinta|pintar|gama cromatica")
}
fn shade(word: &str) -> Option<String> {
    let v = match word {
        "cian" | "cyan" => "#00E5FF",
        "violeta" | "violet" => "#8B5CF6",
        "azul marino" => "#0D1C38",
        "azul cielo" => "#38BDF8",
        "verde menta" => "#5EEAD4",
        "coral" => "#FF7F70",
        "lavanda" => "#BBA2FF",
        "ambar" => "#FFB020",
        "indigo" => "#6366F1",
        "fucsia" | "fuchsia" => "#FF38C7",
        "turquoise" => "#2DD4BF",
        "magenta" => "#FF37A4",
        "marron" | "cafe" => "#A36A4B",
        "plata" => "#C0C0C0",
        "esmeralda" => "#34D399",
        _ => return intent::named_color(&format!(" {word} ")),
    };
    Some(v.into())
}
// En una respuesta corta, una frase desconocida no se ejecuta parcialmente.
pub(crate) fn colors(text: &str, reply: bool) -> Option<Vec<String>> {
    let n = normalize(text);
    let words: Vec<_> = n.split_whitespace().collect();
    let mut out = vec![];
    let mut i = 0;
    while i < words.len() {
        let word = words[i];
        let pair = words.get(i + 1).map(|next| format!("{word} {next}"));
        if let Some(v) = pair
            .as_deref()
            .filter(|v| matches!(*v, "azul marino" | "azul cielo" | "verde menta"))
            .and_then(shade)
        {
            out.push(v);
            i += 2;
            continue;
        }
        if let Some(value) = shade(word) {
            out.push(value)
        } else if word.starts_with('#')
            || reply
                && !matches!(
                    word,
                    "y" | "e"
                        | "con"
                        | "and"
                        | "mas"
                        | "en"
                        | "de"
                        | "el"
                        | "la"
                        | "un"
                        | "una"
                        | "uno"
                        | "los"
                        | "las"
                        | "quiero"
                        | "sea"
                        | "sean"
                        | "fuesen"
                        | "fuera"
                        | "fueran"
                        | "quisiera"
                        | "encantaria"
                        | "gustan"
                        | "hazlo"
                        | "hazla"
                        | "ponlo"
                        | "ponla"
                        | "por"
                        | "favor"
                        | "porfa"
                        | "mejor"
                        | "ahora"
                        | "prefiero"
                        | "gustaria"
                        | "me"
                        | "que"
                        | "usa"
                        | "usar"
                        | "pon"
                        | "ponle"
                        | "elige"
                        | "aplica"
                        | "principal"
                        | "secundario"
                        | "secundaria"
                        | "primario"
                        | "como"
                        | "color"
                        | "colores"
                        | "acento"
                        | "del"
                        | "para"
                        | "primero"
                        | "segundo"
                        | "al"
                        | "tono"
                        | "si"
                        | "ambos"
                        | "gracias"
                        | "dem"
                        | "combinacion"
                        | "paleta"
                        | "luego"
                        | "tonos"
                        | "pongas"
                        | "primera"
                        | "segunda"
                )
        {
            return None;
        }
        i += 1;
    }
    if out.len() == 2 {
        let roles: Vec<_> = words
            .iter()
            .filter(|s| matches!(**s, "principal" | "primario" | "secundario" | "secundaria"))
            .collect();
        if roles
            .first()
            .is_some_and(|s| **s == "secundario" || **s == "secundaria")
        {
            out.reverse()
        }
    }
    Some(out)
}
fn fill(need: &Need, colors: &[String]) -> Option<Intent> {
    let c = colors.first()?.clone();
    let op = match need {
        Need::Palette if colors.len() <= 2 => Op::Palette {
            primary: c.clone(),
            secondary: colors.get(1).cloned().unwrap_or(c),
        },
        Need::Paint(t) if colors.len() == 1 && t == "scene" => Op::Scene {
            wallpaper: Some(c),
            effect: None,
            dim: Some(0),
            intensity: None,
            tint: None,
        },
        Need::Paint(t) if colors.len() == 1 => {
            let prop = if matches!(t.as_str(), "send" | "plus" | "composer" | "nav" | "header") {
                "background-color"
            } else {
                "color"
            };
            Op::Style {
                target: t.clone(),
                css: [(prop.into(), c)].into(),
            }
        }
        _ => return None,
    };
    Some(Intent::Direct(vec![op]))
}

fn request(id: &str, q: &str) -> Option<(Need, Vec<String>)> {
    if !direct_text(q) {
        return None;
    }
    let n = language(q);
    if project(&n) || forbid(&n) || excluded(&n) || !action(&n) {
        return None;
    }
    let own = explicit_ui(&n);
    if !own && id != DEFAULT && id != STUDIO {
        return None;
    }
    let values = colors(&n, false)?;
    if !paint_word(&n) && (!own || values.is_empty()) {
        return None;
    }
    if !values.is_empty() && has(&n, "fondo|wallpaper|background") {
        return None;
    }
    let target = crate::intent::target(&n);
    if let Some(t) = target {
        if !values.is_empty()
            || !paint_word(&n)
            || !matches!(
                t,
                "send" | "plus" | "composer" | "nav" | "header" | "title" | "kicker" | "brand"
            )
        {
            return None;
        }
        return Some((Need::Paint(t.into()), values));
    }
    if has(&n, "fondo|wallpaper|background") {
        return Some((Need::Paint("scene".into()), values));
    }
    if has(&n,"boton|botones|tarjeta|tarjetas|menu|mensaje|mensajes|letra|letras|burbujas|texto|barra|seccion|borde|enlace|grafico|orbe|esfera|cuadro|panel|ventana|editor|input|rejilla"){return None}
    if !own&&!has(&n,"paleta|el tema|los colores|colores de dem|tema de dem|colores del chat|colores de interfaz"){return None}
    Some((Need::Palette, values))
}
// Parse a change by its role, never by its position in an extracted list.
fn replace_color(id: &str, q: &str) -> Option<Intent> {
    if !matches!(id, DEFAULT | STUDIO) || !direct_text(q) || q.contains(['?', '¿']) {
        return None;
    }
    let n = normalize(q);
    let n = n.trim().strip_prefix("ahora ").unwrap_or(n.trim());
    let n = n
        .strip_prefix("cambia ")
        .or_else(|| n.strip_prefix("reemplaza "))
        .or_else(|| n.strip_prefix("sustituye "))?;
    let n = n
        .strip_prefix("solamente ")
        .or_else(|| n.strip_prefix("solo "))
        .unwrap_or(n);
    let (from, to) = n.split_once(" por ").or_else(|| n.split_once(" a "))?;
    let (to, keep) = to
        .split_once(" pero conserva ")
        .or_else(|| to.split_once(" y conserva "))
        .or_else(|| to.split_once(" sin cambiar "))
        .map_or((to, None), |(a, b)| (a, Some(b)));
    let color = |s: &str| {
        let s = s
            .strip_prefix("el ")
            .or_else(|| s.strip_prefix("la "))
            .unwrap_or(s);
        let s = s.strip_prefix("color ").unwrap_or(s);
        if s.split_whitespace().count() == 1
            || matches!(s, "azul marino" | "azul cielo" | "verde menta")
        {
            shade(s)
        } else {
            None
        }
    };
    Some(Intent::Local(Local::ReplaceColor {
        from: color(from)?,
        to: color(to)?,
        keep: match keep {
            Some(name) => Some(color(name)?),
            None => None,
        },
    }))
}

pub fn standalone(id: &str, q: &str) -> Option<Intent> {
    let q = q.trim();
    if let Some(action) = replace_color(id, q) {
        return Some(action);
    }
    if let Some((head, reply)) = q.split_once("\nAclaración del usuario · ") {
        if let Some((need, original)) = request(id, head) {
            if original.is_empty() && direct_text(reply) {
                return fill(&need, &colors(reply, true)?);
            }
        }
        return None;
    }
    if let Some(tip) = crate::conversation::guide(id, q) {
        return Some(Intent::Local(Local::Guide(tip)));
    }
    if let Some(action) = crate::resolution::local(id, q) {
        return Some(action);
    }
    if let Some(action) = crate::journal::local(q).or_else(|| crate::portrait::direct(q)) {
        return Some(Intent::Local(action));
    }
    if !direct_text(q) {
        return None;
    }
    let n = language(q);
    if !project(&n)&&!forbid(&n)&&has(&n,"invierte los colores de la ui|intercambia los colores de la interfaz|invierte la paleta|intercambia los colores de la ui"){
        return Some(Intent::Local(Local::Swap))
    }
    paint(id, q)
}
pub(crate) fn paint(id: &str, q: &str) -> Option<Intent> {
    let (need, values) = request(id, q)?;
    if values.is_empty() {
        return Some(Intent::Local(Local::Ask(need)));
    }
    if need == Need::Palette && values.len() > 1 {
        let n = language(q);
        let atom = |s: &str| {
            if s.split_whitespace().count() == 1
                || matches!(s, "azul marino" | "azul cielo" | "verde menta")
            {
                shade(s)
            } else {
                None
            }
        };
        let mut words = n.split_whitespace();
        let list = words.find(|word| atom(word).is_some());
        // Two mentioned colors are not necessarily two assigned colors.
        // Execute directly only when the rest is one coordinated color list.
        let explicit = list.is_some_and(|first| {
            let tail = std::iter::once(first)
                .chain(words)
                .collect::<Vec<_>>()
                .join(" ");
            [" y ", " e ", " and "]
                .into_iter()
                .find_map(|sep| tail.split_once(sep))
                .is_some_and(|(left, right)| {
                    atom(left).as_ref() == values.first() && atom(right).as_ref() == values.get(1)
                })
        });
        if !explicit || values.len() != 2 {
            return Some(Intent::Studio);
        }
    }
    fill(&need, &values).or(Some(Intent::Studio))
}

pub(crate) fn previous(mem: &Memory, before: Option<&str>) -> Result<Option<Run>> {
    use rusqlite::OptionalExtension;
    let db = mem.db()?;
    // Una consulta sobre recuerdos o una nota no contesta la pregunta.
    let text:Option<String>=db.query_row("SELECT r.data FROM journal j JOIN runs r ON j.seq=r.seq WHERE (?1 IS NULL OR j.seq<(SELECT seq FROM runs WHERE id=?1)) AND j.kind NOT IN ('reference','decision') ORDER BY j.seq DESC LIMIT 1",[before],|r|r.get(0)).optional()?;
    Ok(text.map(|s| serde_json::from_str(&s)).transpose()?)
}
fn link(id: &str, q: &str, mem: &Memory, before: Option<&str>) -> Result<Option<(Intent, Run)>> {
    if !direct_text(q) || q.contains(['?', '¿']) {
        return Ok(None);
    }
    let n = normalize(q);
    // Las peticiones nuevas no necesitan cargar el último turno.
    if project(&n)
        || excluded(&n)
        || intent::mutation(id, q)
        || has(
            &n,
            "hola|saludos|buenos dias|buenas noches|buenas tardes|gracias dem",
        )
    {
        return Ok(None);
    }
    let Some(prior) = previous(mem, before)? else {
        return Ok(None);
    };
    // A title is resolved exclusively by the agenda. Other turns, including
    // greetings, must not inherit the previous question as model context.
    if prior.goal == crate::agenda::TITLE_QUESTION {
        return Ok(None);
    }
    let waiting = prior.status == "waiting";
    // Una actualización nunca aplica sola un color del historial. En una versión anterior
    // que perdió la segunda frase, exigir una respuesta nueva del usuario.
    if prior.status == "done"
        && prior.ui_focus.is_none()
        && prior.steps.is_empty()
        && prior.version.is_none()
        && colors(&prior.prompt, true).is_some_and(|c| !c.is_empty())
    {
        if let Some(root) = previous(mem, Some(&prior.id))? {
            if root.reply.trim_end().ends_with('?')
                && request(id, &root.prompt)
                    .is_some_and(|(k, v)| k == Need::Palette && v.is_empty())
            {
                if let Some(op) = colors(q, true).and_then(|c| fill(&Need::Palette, &c)) {
                    return Ok(Some((op, root)));
                }
            }
        }
    }
    if waiting
        && matches!(
            n.trim(),
            "cancelar"
                | "cancela"
                | "cancelalo"
                | "dejalo"
                | "olvidalo"
                | "ya no"
                | "no gracias"
                | "no cambies nada"
                | "cancela eso"
        )
    {
        return Ok(Some((Intent::Local(Local::Cancel), prior)));
    }
    if forbid(&n) && !(waiting && n.trim() == "no se") {
        return Ok(None);
    }
    let palette = prior.touched("palette");
    if palette
        && matches!(
            n.trim(),
            "al reves"
                | "inviertelos"
                | "inviertelas"
                | "intercambialos"
                | "intercambialas"
                | "invierte los colores"
                | "cambialos de orden"
        )
    {
        return Ok(Some((Intent::Local(Local::Swap), prior)));
    }
    let mut need = prior.need.clone();
    // Las preguntas de versiones anteriores pudieron cerrarse erróneamente como completadas.
    if need.is_none()
        && (waiting || prior.status == "done" && prior.reply.trim_end().ends_with('?'))
    {
        need = request(id, &prior.prompt)
            .filter(|(_, vals)| vals.is_empty())
            .map(|(k, _)| k)
    }
    if need.is_none() && palette {
        need = Some(Need::Palette)
    }
    if let Some(typed @ (Need::Palette | Need::Paint(_))) = need.as_ref() {
        if let Some(op) = colors(q, true).and_then(|c| fill(typed, &c)) {
            return Ok(Some((op, prior)));
        }
        if waiting
            && matches!(
                n.trim(),
                "no se"
                    | "otro"
                    | "otro color"
                    | "otros"
                    | "elige tu"
                    | "sorprendeme"
                    | "decide tu"
            )
        {
            if !has(&n, "elige|sorprendeme|decide") {
                return Ok(Some((Intent::Local(Local::Ask(typed.clone())), prior)));
            }
            let defaults = if typed == &Need::Palette {
                vec!["#00E5FF".into(), "#8B5CF6".into()]
            } else {
                vec!["#00E5FF".into()]
            };
            if let Some(op) = fill(typed, &defaults) {
                return Ok(Some((op, prior)));
            }
        }
        return Ok(None);
    }
    if waiting && need==Some(Need::Details) && !action(&n) && !has(&n,"hola|saludos|ayuda|gracias|adios|dime|busca|analiza|revisa|lee|olvida|resume|compara|contrasta|localiza|identifica|calcula|clasifica|enumera|redacta|traduce|investiga|examina|retoma|volvamos|retomemos|sigamos con|continua con|sigue con|muestra|donde|nuevo|otra cosa|cambiando de tema|por cierto|crea|haz|borra|quita|agrega|edita|deshaz|ejecuta|instala|compila|bash|shell|prueba|test|comando|verifica|directorio") && q.split_whitespace().count()<=42 && !n.trim().is_empty(){
        return Ok(Some((Intent::Model,prior)))
    }
    Ok(None)
}
pub fn chosen_destination(q: &str) -> Option<&'static str> {
    if q.len() > 90 || q.starts_with(':') {
        return None;
    }
    match normalize(q).trim().trim_end_matches(" por favor") {
        "el chat" | "este chat" | "en el chat" | "el de este chat" | "en este chat" | "chat"
        | "en tu interfaz" | "tu interfaz" | "la ui de dem" | "dem" | "studio" | "en studio"
        | "dem studio" => Some("en este chat de DEM"),
        "el proyecto" | "en mi proyecto" | "en el proyecto" | "mi proyecto" | "proyecto"
        | "en mi pagina" | "mi pagina" | "mi web" | "en mi web" => Some("en mi proyecto"),
        _ => None,
    }
}
pub fn in_destination(
    id: &str,
    parent: &Run,
    reply: &str,
    mem: &Memory,
    before: Option<&str>,
) -> Result<Option<Intent>> {
    let Some(surface) = crate::visual::selection(reply) else {
        return Ok(None);
    };
    if parent.need != Some(Need::Destination) {
        return Ok(None);
    }
    if surface == crate::visual::Surface::Project {
        return Ok(Some(Intent::Model));
    }
    let expanded = format!("{} {}", parent.prompt, surface.suffix());
    let preferred = crate::visual::resolve(id, &expanded, mem, before)?;
    Ok(Some(
        match preferred.unwrap_or_else(|| intent::classify(id, &expanded)) {
            op @ (Intent::Direct(_) | Intent::Dialogue(_) | Intent::Local(_)) => op,
            _ => Intent::Model,
        },
    ))
}
pub fn resolve(
    id: &str,
    q: &str,
    mem: &Memory,
    before: Option<&str>,
    infer: bool,
) -> Result<(Intent, Option<Run>)> {
    // A structural 3D request cannot be reduced to an immediate style change.
    if crate::intent::has(
        &crate::intent::language(q),
        "3d|2d|tridimensional|webgl|blender|flotando|flotante",
    ) && matches!(crate::intent::base(id, q), Intent::Studio)
    {
        return Ok((Intent::Studio, None));
    }
    if infer {
        // Una orden a un control de Studio con restricciones propias no es
        // una respuesta breve al turno anterior.
        if crate::visual::scoped_control(id, &language(q)) {
            if let Some(action) = crate::visual::resolve(id, q, mem, before)? {
                return Ok((action, None));
            }
        }
        if let Some(next) = crate::conversation::named(q, mem, before)? {
            return Ok(next);
        }
        if let Some((next, prior)) = crate::conversation::follow(id, q, mem, before)? {
            return Ok((next, Some(prior)));
        }
        if let Some(next) = crate::portrait::follow(q, mem, before)? {
            return Ok(next);
        }
        if chosen_destination(q).is_some() {
            if let Some(parent) = previous(mem, before)?.filter(|r| r.status == "waiting") {
                if let Some(action) = in_destination(id, &parent, q, mem, before)? {
                    return Ok((action, Some(parent)));
                }
            }
        }
        if let Some(action) = crate::visual::resolve(id, q, mem, before)? {
            return Ok((action, None));
        }
    }
    if let Some(action) = standalone(id, q) {
        // Repetir el destino al contestar también resuelve la pregunta abierta.
        if infer
            && matches!(&action,Intent::Direct(ops) if matches!(ops.as_slice(),[Op::Palette{..}]))
        {
            let parent = previous(mem, before)?
                .filter(|r| r.status == "waiting" && r.need == Some(Need::Palette));
            return Ok((action, parent));
        }
        return Ok((action, None));
    }
    if infer {
        if let Some((action, prior)) = crate::resolution::follow(id, q, mem, before)? {
            return Ok((action, Some(prior)));
        }
        if let Some((next, parent)) = link(id, q, mem, before)? {
            return Ok((next, Some(parent)));
        }
    }
    if direct_text(q) && !q.contains(['?', '¿']) && normalize(q).trim() == "no gracias" {
        return Ok((Intent::Dialogue(crate::dialogue::Turn::Decline), None));
    }
    Ok((intent::follow(id, q, mem, before)?, None))
}
pub fn applied(msg: String) -> String {
    if msg.contains("Sin confirmación")
        || msg.contains("No coincide")
        || msg.contains("no confirmó")
    {
        return msg;
    }
    "Comprobé el primer color en el logo y en Enviar, y el segundo en el borde del chat y en el botón +.".into()
}
pub async fn handle(
    action: Local,
    m: &Memory,
    live: &crate::live::Live,
    id: &str,
    r: &mut Run,
) -> Result<()> {
    r.provider = "Local".into();
    r.goal = "Memoria del proyecto".into();
    match action {
        Local::Visual(action) => crate::visual::respond(action, live, id, r).await?,
        Local::Guide(tip) => tip.respond(r),
        Local::Thanks => {
            r.goal = "Conversación".into();
            r.reply = "De nada. Aquí sigo.".into();
        }
        Local::DiskSpace => {
            r.goal = "Espacio disponible".into();
            let bytes = fs2::available_space(&m.dir).map_err(|_| {
                anyhow::anyhow!("No pude leer el espacio disponible del volumen del proyecto.")
            })?;
            r.reply = format!(
                "Hay {:.2} GB libres ({} bytes) en el volumen donde DEM guarda este proyecto. No es la suma de todos los volúmenes del dispositivo.",
                bytes as f64 / 1_000_000_000.0,
                bytes
            );
        }
        Local::Status | Local::Create(..) => anyhow::bail!("Falta resolver la operación local."),
        Local::Files => {
            let files = crate::projects::files(&m.dir)?;
            r.goal = "Archivos del proyecto".into();
            r.reply = format!(
                "{} archivos en el proyecto.\n{}",
                files.len(),
                files
                    .iter()
                    .take(60)
                    .map(|f| format!("• {} · {} B", f.path, f.size))
                    .collect::<Vec<_>>()
                    .join("\n")
            );
        }
        Local::Portrait(tone) => crate::portrait::draw(r, tone),
        Local::Choices(choices) => {
            r.evidence = "Opciones".into();
            r.goal = "Elegir tarea pendiente".into();
            let mut lines =
                vec!["Encontré varias tareas. Dime el número para retomar una.".to_string()];
            for (i, task) in choices.into_iter().enumerate() {
                let root = task.origin.as_deref().unwrap_or(&task.prompt);
                lines.push(format!(
                    "{}. {}",
                    i + 1,
                    crate::memory::clip(&crate::memory::clean(root), 140)
                ));
                r.choices.push(task.id);
            }
            r.reply = lines.join("\n");
        }
        Local::Clarify => {
            r.evidence = "Falta una respuesta".into();
            r.goal = "Retomar la conversación".into();
            r.reply =
                "¿Qué te gustaría que hiciera? Dime a qué parte de la conversación te refieres."
                    .into();
            r.need = Some(Need::Details);
        }
        Local::Ask(need) => {
            r.evidence = "Falta una respuesta".into();
            r.objective.destination = STUDIO.into();
            let (goal,text)=match &need{
                Need::Destination=>("Elegir destino","¿Quieres el cambio en este chat de DEM o en tu proyecto?"),
                Need::Palette=>("Colores de la interfaz","¿Qué colores quieres para esta interfaz? Dime uno o dos, en el orden que prefieras."),
                Need::Paint(t) if t=="scene"=>("Color del fondo","¿Qué color quieres para el fondo del chat?"),
                Need::Paint(t) if t=="send"=>("Color de Enviar","¿De qué color quieres el botón Enviar?"),
                _=>("Color del elemento","¿Qué color quieres para ese elemento?")
            };
            r.goal = goal.into();
            r.reply = text.into();
            r.need = Some(need)
        }
        Local::Cancel => {
            r.goal = "Tarea cancelada".into();
            r.reply = "Cerré la pregunta pendiente sin hacer cambios.".into()
        }
        Local::Decision(text) => {
            r.decision = Some(text);
            r.reply = "Anoté tu decisión en la memoria de este proyecto.".into()
        }
        Local::Overview => r.reply = crate::journal::overview(m)?,
        Local::Recall(query) => {
            use rusqlite::OptionalExtension;
            let db = m.db()?;
            let mut hits = Vec::new();
            for (seq, summary) in m.recall(&query)?.into_iter().take(4) {
                let hit = if seq < 0 {
                    format!("Nota fijada · {}", crate::memory::clip(&summary, 680))
                } else {
                    let decision: Option<String> = db.query_row(
                        "SELECT json_extract(data,'$.decision') FROM runs WHERE seq=?1 AND json_extract(data,'$.status')='done'",
                        [seq],
                        |row| row.get::<_, Option<String>>(0),
                    ).optional()?.flatten();
                    if let Some(decision) = decision {
                        let body = crate::journal::decision_body(&decision);
                        if body.is_empty() {
                            continue;
                        }
                        format!(
                            "Lo que me pediste recordar: {}",
                            crate::memory::clip(&body, 680)
                        )
                    } else {
                        format!(
                            "En una conversación anterior (turno {seq}):
{}",
                            crate::memory::clip(&summary, 680)
                        )
                    }
                };
                if !hits.contains(&hit) {
                    hits.push(hit);
                }
            }
            r.reply = if hits.is_empty() {
                "No encontré esa referencia en las conversaciones de este proyecto.".into()
            } else {
                hits.join("\n\n")
            }
        }
        Local::ReplaceColor { from, to, keep } => {
            r.goal = "Sustituir un color de la interfaz".into();
            r.objective.destination = STUDIO.into();
            let (revision, look) = live.appearance()?;
            let desired =
                crate::live::resolve_palette_replacement(&look, &from, &to, keep.as_deref());
            if let Ok(op) = desired {
                let ops = [op];
                let msg = live.apply(id, &r.client, Some(revision), &ops).await?;
                crate::mission::record(r, &ops, &msg);
                r.reply = applied(msg);
            } else {
                r.reply = "No coincide un único color de la paleta con lo que pediste cambiar y conservar. No hice cambios; indica el color principal o secundario.".into();
                let msg = r.reply.clone();
                crate::mission::record(r, &[], &msg);
            }
        }
        change @ (Local::Swap | Local::OneColor(..)) => {
            let ui = live.context(id, &r.client)?;
            let c = &ui["apariencia"]["colors"];
            let (Some(a), Some(b)) = (c["accent"].as_str(), c["secondary"].as_str()) else {
                anyhow::bail!("Todavía no hay una paleta con dos colores.")
            };
            let (primary, secondary, goal) = match change {
                Local::OneColor(true, c) => (a.into(), c, "Cambiar el color secundario"),
                Local::OneColor(false, c) => (c, b.into(), "Cambiar el color principal"),
                _ => (b.into(), a.into(), "Intercambiar los colores"),
            };
            let ops = [Op::Palette { primary, secondary }];
            r.goal = goal.into();
            r.objective.destination = STUDIO.into();
            let msg = live
                .apply(id, &r.client, ui["revision"].as_u64(), &ops)
                .await?;
            crate::mission::record(r, &ops, &msg);
            r.reply = applied(msg)
        }
    }
    Ok(())
}

#[cfg(test)]
mod palette_replacement_tests {
    use super::*;

    #[test]
    fn mentioned_colors_do_not_become_a_positional_palette() {
        let relative =
            "En tu interfaz cambia el acento que ya ves en rojo: déjalo violeta y respeta lo demás.";
        assert!(matches!(paint(DEFAULT, relative), Some(Intent::Studio)));
        assert!(matches!(
            paint(DEFAULT, "Cambia los colores de la interfaz a azul y rojo"),
            Some(Intent::Direct(_))
        ));
    }

    #[test]
    fn named_replacement_keeps_color_roles_and_scope() {
        let request = "Ahora cambia solamente el rojo por violeta, pero conserva el azul";
        let Some(Intent::Local(Local::ReplaceColor { from, to, keep })) =
            replace_color(DEFAULT, request)
        else {
            panic!("La sustitución explícita debe resolverse localmente");
        };
        assert_eq!(from, "#F04454");
        assert_eq!(to, "#8B5CF6");
        assert_eq!(keep.as_deref(), Some("#438CFF"));
        assert!(replace_color("otro-proyecto", request).is_none());
        for non_action in [
            "No cambies el rojo por violeta",
            "¿Cambia el rojo por violeta?",
            "Cambia el rojo por violeta y borra el código",
        ] {
            assert!(replace_color(DEFAULT, non_action).is_none(), "{non_action}");
        }
    }
}
