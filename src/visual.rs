//! Continuidad visual dentro de una conversación. Solo se hereda el destino.
//! El texto de un turno anterior nunca se convierte en una orden nueva.
use crate::{
    agent::Action,
    continuity::{self, Local, Need},
    intent::{self, has, language, Intent},
    live::{self, Live, Op},
    memory::{Memory, Run},
    projects::{DEFAULT, STUDIO},
};
use anyhow::Result;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Surface {
    Chat,
    Project,
}
use Surface::*;

impl Surface {
    pub fn suffix(self) -> &'static str {
        match self {
            Chat => "en este chat de DEM",
            Project => "en mi proyecto",
        }
    }
}

#[derive(Debug)]
pub enum Reply {
    Select(Surface),
    Redesign,
    Check {
        requested: Option<String>,
        question: bool,
    },
    Custom,
}

fn explicit_chat(n: &str) -> bool {
    has(n,"este chat|mi chat de dem|tu chat|chat de dem|en el chat|del chat|aqui en el chat|esta conversacion|tu interfaz|tu ui|tu pantalla|dem studio|en studio|ui de dem|esta interfaz|tu fondo|tu apariencia")
}

fn visual(n: &str) -> bool {
    has(n,"ui|interfaz|wallpaper|fondo|tapiz|background|tema|paleta|colores|glass|cristal|desenfoque|estilo|diseno|apariencia|tipografia|intensidad|atenuacion|oscurecimiento|efectos|efecto|animacion|transparencia|estrellas|brillo|arcoiris|arco iris|rainbow|espaciado|bordes|contraste|modo oscuro|modo claro")
        || intent::target(n).is_some() || intent::effect(n).is_some()
}

pub fn selection(q: &str) -> Option<Surface> {
    continuity::chosen_destination(q).map(|s| if s == Chat.suffix() { Chat } else { Project })
}

fn anchor(run: &Run) -> Option<Surface> {
    if let Some(s) = run.visual_scope {
        return Some(s);
    }
    // Las conversaciones anteriores a este cambio ya guardaban el foco y el pedido.
    if !matches!(run.status.as_str(), "done" | "partial") {
        return None;
    }
    if run.ui_focus.is_some()
        || run
            .steps
            .iter()
            .any(|s| s.tool == "ui_apply" && s.state == "done")
    {
        return Some(Chat);
    }
    let n = language(run.origin.as_deref().unwrap_or(&run.prompt));
    if visual(&n) && intent::project_ref(&n) && run.version.is_some() {
        return Some(Project);
    }
    None
}

fn previous(m: &Memory, before: Option<&str>) -> Result<Option<Surface>> {
    // El índice del diario omite notas y consultas de memoria. El camino común
    // necesita solo un turno, aunque el proyecto tenga miles de mensajes.
    let mut cursor = before.map(str::to_owned);
    for _ in 0..5 {
        let Some(r) = continuity::previous(m, cursor.as_deref())? else {
            break;
        };
        if let Some(s) = anchor(&r) {
            return Ok(Some(s));
        }
        if !crate::mission::passive(&r.prompt)
            && !matches!(
                language(&r.prompt).trim(),
                "gracias"
                    | "muchas gracias"
                    | "gracias dem"
                    | "ok"
                    | "perfecto"
                    | "muy bien"
                    | "genial"
                    | "listo"
                    | "excelente"
                    | "me gusta"
            )
        {
            break;
        }
        cursor = Some(r.id);
    }
    Ok(None)
}

fn last_request(m: &Memory, before: Option<&str>) -> Result<Option<String>> {
    // Leer una fila por vez. Los turnos de texto o de memoria no desplazan
    // el último motivo y no hay que cargar una página entera de conversación.
    let db = m.db()?;
    let mut stmt = db.prepare(
        "SELECT r.data FROM journal j JOIN runs r ON j.seq=r.seq
        WHERE j.seq < COALESCE((SELECT seq FROM runs WHERE id=?1),9223372036854775807)
        AND j.kind NOT IN ('decision','question') ORDER BY j.seq DESC",
    )?;
    let mut rows = stmt.query([before])?;
    while let Some(row) = rows.next()? {
        let r: Run = serde_json::from_str(row.get_ref(0)?.as_str()?)?;
        if anchor(&r) == Some(Project)
            || matches!(
                r.prompt.as_str(),
                ":ui deshacer" | ":ui rehacer" | ":ui restablecer"
            )
        {
            break;
        }
        if r.goal == "Fondo personalizado" {
            break;
        }
        if anchor(&r) != Some(Chat) || !r.touched("scene") {
            continue;
        }
        let n = language(r.origin.as_deref().unwrap_or(&r.prompt));
        if has(
            &n,
            "quita el fondo|quita el wallpaper|elimina el fondo|borra el fondo|deshaz el fondo",
        ) {
            break;
        }
        if let Some(name) = intent::wallpaper(&n) {
            return Ok(Some(name.to_owned()));
        }
        if has(&n, "wallpaper|fondo de|tapiz") && !has(&n,"al wallpaper|del wallpaper|del fondo|al fondo|sobre el fondo|sobre el wallpaper|sin quitar el fondo"){
            break;
        }
    }
    Ok(None)
}

fn allowed(n: &str, words: &str) -> bool {
    n.split_whitespace()
        .all(|w| words.split_whitespace().any(|v| v == w))
}

fn redesign(n: &str) -> bool {
    has(n,"ui|interfaz") && has(n,"genera|crea|haz|redisena|renueva|cambia|dame|quiero|disena")
        && allowed(n,"dem por favor genera generame crea haz redisena renueva cambia dame quiero disena otra nueva diferente distinta una la tu esta ui interfaz para en de el del este chat aqui ahora")
}

fn spectrum(on: bool) -> Op {
    Op::Theme {
        accent: None,
        background: None,
        surface: None,
        text: None,
        scale: None,
        motion: None,
        spectrum: Some(on),
    }
}
// Las frases nominales pueden describir una escena completa. Una frase
// compuesta con controles o instrucciones adicionales sigue al planificador.
fn scene(n: &str) -> Option<Vec<Op>> {
    let (positive, negative) = n
        .split_once(" sin ")
        .map_or((n.to_string(), String::new()), |(a, b)| {
            (format!("{a} "), format!(" {b} "))
        });
    let wall = intent::wallpaper(&positive);
    let mut effect = intent::effect(&positive);
    let glass = has(&negative, "glass|cristal|blur|desenfoque");
    if !negative.is_empty() {
        if !allowed(&negative,"el la las los y de efecto efectos estrellas lluvia nieve particulas movimiento animacion matrix glass cristal blur desenfoque"){return None}
        if intent::effect(&negative).is_some() || has(&negative, "efectos|animacion|movimiento") {
            if effect.is_some() {
                return None;
            }
            effect = Some("none");
        } else if !glass {
            return None;
        }
    }
    if wall.is_none() && effect.is_none() {
        if has(&positive,"fondo|wallpaper|background|tapiz") && intent::named_color(&positive).is_some() && !glass && negative.is_empty()
            && allowed(&positive,"fondo wallpaper background tapiz color de el en un la por favor ahora mejor aqui este chat dem azul marino verde turquesa menta cian celeste negro blanco violeta morado purpura lila gris naranja rosa amarillo dorado magenta fucsia rojo") {
            if let Intent::Direct(ops)=intent::base(STUDIO,&format!("pon {positive}")){
                if matches!(ops.as_slice(),[Op::Scene{wallpaper:Some(c),..}] if c.starts_with('#')){return Some(ops)}
            }
        }
        return None;
    }
    if !allowed(&positive,"y ahora mejor luego quiero necesito que sea de un una el la al en a con solo por favor porfa dem del para aqui este esta chat tu interfaz ui fondo pantalla wallpaper tapiz background tema estilo efecto efectos como mas pon ponme ponle ponlo poner cambia cambiar cambialo coloca aplica usa hazlo genera crea agrega anade puedes me podrias dije pedi era queria referia corrige quise decir arcoiris arco iris rainbow aurora boreal galaxia galaxias cosmos galaxy eclipse dunas dunes oceano ocean mar olas rejilla grid orbita cuadricula synthwave estrellas estrellitas stars fugaces estrella fugaz meteoritos meteoros meteors cometas matrix nieve snow lluvia rain particulas particles constelaciones network destellos"){
        return None
    }
    if wall.is_none()
        && has(&positive, "al fondo|sobre el fondo|en el fondo")
        && !has(&positive, "agrega|anade|pon|ponle|con")
    {
        return None;
    }
    if wall.is_none()
        && has(
            &positive,
            "wallpaper|fondo de|fondo con|fondo y|tapiz|background",
        )
    {
        return None;
    }
    // No escoger arbitrariamente entre dos motivos incompatibles.
    if positive
        .split_whitespace()
        .filter_map(|w| intent::wallpaper(&format!(" {w} ")))
        .any(|w| Some(w) != wall)
    {
        return None;
    }
    if has(&positive, "y")
        && [
            "estrellas",
            "lluvia",
            "nieve",
            "matrix",
            "particulas",
            "constelaciones",
        ]
        .iter()
        .filter(|w| has(&positive, w))
        .count()
            > 1
        && !has(&positive, "lluvia de estrellas")
    {
        return None;
    }
    let mut ops = vec![Op::Scene {
        wallpaper: wall.map(str::to_owned),
        effect: effect.map(str::to_owned),
        dim: None,
        intensity: None,
        tint: None,
    }];
    if has(&positive, "tema") && wall.is_some() {
        ops.insert(0, spectrum(wall == Some("rainbow")));
    }
    if glass {
        ops.push(Op::ChatGlass { enabled: false })
    }
    Some(ops)
}

fn bare_motif(n: &str) -> bool {
    has(n,"wallpaper de|fondo de|tapiz de|background de|wallpaper con|fondo con") &&
    !has(n,"de pantalla|de este chat|de mi|del chat|del boton|de dem|de tu|de la ui|actual|efecto|animado|animada|sin|degradado|gradiente|imagen|foto|solo el fondo|transparente")
    && intent::target(n).is_none() && intent::named_color(n).is_none()
    && !has(n,"quita|remueve|borra|elimina|retira|deshaz|agrega al|cambia el color")
}

pub(crate) fn scoped_control(id: &str, n: &str) -> bool {
    matches!(id, DEFAULT | STUDIO)
        && intent::target(n) == Some("send")
        && has(n, "boton|control|flecha")
        && intent::scoped_action(n).1
        && !intent::project_ref(n)
}

pub fn resolve(id: &str, q: &str, m: &Memory, before: Option<&str>) -> Result<Option<Intent>> {
    if q.len() > 440
        || q.starts_with(':')
        || q.contains(['\n', '`', '{', '}', '|'])
        || q.contains("://")
    {
        return Ok(None);
    }
    let n = language(q);
    if let Some(surface) = selection(q).filter(|_| !matches!(n.trim(), "dem" | "chat" | "proyecto"))
    {
        if surface == Chat
            && continuity::previous(m, before)?
                .is_some_and(|r| r.touched("scene") || r.touched("chat_glass"))
        {
            return Ok(Some(Intent::Dialogue(crate::dialogue::Turn::Inspect)));
        }
        return Ok(Some(Intent::Local(Local::Visual(Reply::Select(surface)))));
    }
    if has(&n,"telefono|movil|android|termux|terminal|comando|ejecuta|corre|instala|archivo|archivos|javascript|html|css|codigo|literal|modulo|programa|aplicacion|cuando|al pulsar|al tocar|muestrame como|recuerda|recuerdame|dibuja un retrato|foto|galeria|pantalla de inicio|whatsapp|telegram")||crate::component::feature(&n){return Ok(None)}
    let correction=has(&n,"te dije|dije|te pedi|pedi|habia pedido|lo que dije|lo que pedi|no era eso|no es eso|nada que ver|no coincide|no se parece|ya lo dije|ya te lo dije|otra vez preguntas|vuelvas a preguntar|vuelves a preguntar|sigues preguntando|ya te lo pedi");
    let motif = intent::wallpaper(&n);
    let ask_again=has(&n,"preguntas|preguntar|preguntando|preguntes|veces|repetir|repito|otra vez|como es posible|por que");
    if !visual(&n) && motif.is_none() && !correction && !has(&n,"mas suave|mas oscuro|mas claro|mas intenso|mas grande|mas pequeno|mas redondeado|mas compacta|mas compactos"){return Ok(None)}
    let studio = intent::studio_surface(&n);
    let project = continuity::project(&n)
        || (!studio
            && has(
                &n,
                "proyecto|cliente|pagina|juego|sitio|mi web|app|tienda|blog|landing",
            ));
    if project {
        return Ok(None);
    }
    let prior = previous(m, before)?;
    let (_, preservation) = intent::scoped_action(&n);
    if (studio
        || scoped_control(id, &n)
        || (prior == Some(Chat) && preservation && intent::target(&n).is_some()))
        && intent::mutation(id, q)
        && !crate::resolution::read_only(q)
        && !crate::dialogue::read_only(q)
    {
        return Ok(Some(Intent::Visual(Chat)));
    }
    if prior==Some(Chat) && has(&n,"que fondo|que wallpaper|cual era el fondo|cual es el fondo|que tapiz|cual era el wallpaper") && !intent::mutation(id,q) {
        if has(&n,"pedi|pedido|dije|queria|solicite") {
            return Ok(Some(Intent::Local(Local::Visual(Reply::Check{requested:last_request(m,before)?,question:true}))));
        }
        return Ok(Some(Intent::Dialogue(crate::dialogue::Turn::Inspect)));
    }
    let own = explicit_chat(&n);
    let target = if own || id == STUDIO {
        Some(Chat)
    } else {
        prior
    };
    if correction && (target==Some(Chat)||target.is_none()&&has(&n,"wallpaper|tapiz|fondo")&&motif.is_some()&&id==DEFAULT)
        && (ask_again||has(&n,"nada que ver|no era eso|no es eso|no coincide|no se parece|lo que dije|lo que pedi")) {
        let requested=match motif {Some(v)=>Some(v.to_string()),None=>last_request(m,before)?};
        if requested.is_some()||has(&n,"wallpaper|tapiz|fondo"){
            return Ok(Some(Intent::Local(Local::Visual(Reply::Check {
                requested,question:ask_again||q.contains('?')||crate::resolution::read_only(q)||crate::dialogue::read_only(q)
                    ||has(&n,"no cambies|no hagas|no toques|no modifiques|no apliques|sin cambios|solo explica")
            }))))
        }
    }
    // Contraste explícito como «No, dije arcoíris» o «arcoíris, no galaxia».
    // Una prohibición del usuario nunca se interpreta como una orden positiva.
    if target==Some(Chat) && !q.contains('?') && !crate::resolution::read_only(q)
        && !crate::dialogue::read_only(q) && !has(&n,"nunca|no quiero|no hagas|no pongas|no apliques|no cambies|sin cambiar|sin tocar|sin modificar|no quites") {
        let corrected=n.strip_prefix(" no ").filter(|_|correction || q.trim().to_lowercase().starts_with("no,"))
            .or_else(|| n.split_once(" no ").map(|(a,_)|a));
        if let Some(ops)=corrected.and_then(|v|scene(&format!(" {} ",v.trim()))){
            return Ok(Some(Intent::Direct(ops)))
        }
    }
    if continuity::forbid(&n)||crate::dialogue::read_only(q)||crate::resolution::read_only(q)||has(&n,"como se|si|quizas|dime|revisa|comprueba|inspecciona|verifica|solo ver|sin editar|que es|donde|que paso|que tal|y el wallpaper|y el fondo|que color|que tema|no quiero|instrucciones|escenario|ejemplos|antes|siempre|me gustaria saber|sabes|por que|posible|idea|tutorial|ayuda|podria|consulta|puedo|pregunta")||n.starts_with(" que ")||n.starts_with(" cual "){return Ok(None)}
    if (target == Some(Chat) || target.is_none() && id == DEFAULT)
        && matches!(
            n.trim(),
            "quita el tema rainbow"
                | "quita el tema arcoiris"
                | "quita el tema arco iris"
                | "quita los acentos arcoiris"
        )
    {
        return Ok(Some(Intent::Direct(vec![spectrum(false)])));
    }
    let redesign = redesign(&n);
    let bare = has(
        &n,
        "fondo|wallpaper|tapiz|tema|background|arcoiris|arco iris|rainbow",
    );
    let direct = bare || target == Some(Chat) || intent::mutation(id, q);
    let item = if direct { scene(&n) } else { None };
    if target == Some(Project) && (visual(&n) || motif.is_some() || item.is_some()) {
        return Ok(Some(Intent::Visual(Project)));
    }
    if redesign || item.is_some() {
        if target.is_none() && id != DEFAULT && !intent::self_ref(&n) {
            return Ok(Some(Intent::Local(Local::Ask(Need::Destination))));
        }
        return Ok(Some(if let Some(ops) = item {
            Intent::Direct(ops)
        } else {
            Intent::Local(Local::Visual(Reply::Redesign))
        }));
    }
    if bare_motif(&n) && motif.is_none() && !has(&n,"fondo de estrellas|fondo con estrellas|wallpaper de estrellas|wallpaper con estrellas|fondo con particulas|fondo de particulas|fondo de matrix|fondo de lluvia|fondo de nieve|fondo de meteoritos|fondo de constelaciones|fondo con animaciones") {
        if target==Some(Chat)||id==DEFAULT||intent::self_ref(&n){return Ok(Some(Intent::Local(Local::Visual(Reply::Custom))))}
        return Ok(Some(Intent::Local(Local::Ask(Need::Destination))))
    }
    if target != Some(Chat) || q.contains('?') && !intent::mutation(id, q) {
        return Ok(None);
    }
    // Resolver órdenes nuevas en la misma superficie sin cambiar de proyecto.
    // Las continuaciones de color, foco, nivel o intensidad conservan su ruta específica.
    if !visual(&n) || has(&n,"tono|primario|secundario|al reves|inviertelos|intercambialos|intensidad|oscurecimiento|atenuacion") {return Ok(None)}
    if let Some(action) = continuity::standalone(id, q) {
        return Ok(Some(action));
    }
    // Dar prioridad al seguimiento de un control antes de solicitar un plan.
    let candidate = if intent::target(&n).is_some() {
        intent::follow(STUDIO, q, m, before)?
    } else {
        intent::classify(STUDIO, q)
    };
    match candidate {
        Intent::Direct(ref ops) if ops.iter().all(|o|matches!(o,Op::Scene{..}|Op::ChatGlass{..}|Op::Style{..}|Op::Palette{..}|Op::Decorate{..}|Op::Theme{..}|Op::Text{..})) => Ok(Some(candidate)),
        Intent::Dialogue(_)|Intent::Photo|Intent::Local(_)|Intent::Bundle(..)|Intent::Snippet(_)|Intent::Core|Intent::Command(_)=>Ok(None),
        _ if !intent::needs_file(q) && (intent::mutation(id,q)||has(&n,"con|otra|otro|estilo|tema|mas|menos|ahora|mejor|hazlo|hazla|ponlo|ponla|wallpaper")) => Ok(Some(Intent::Visual(Chat))),
        _=>Ok(None)
    }
}

pub fn remember(r: &mut Run) {
    if r.visual_scope.is_none() && matches!(r.status.as_str(), "done" | "partial" | "waiting") {
        let n = language(r.origin.as_deref().unwrap_or(&r.prompt));
        r.visual_scope =
            if r.ui_focus.is_some() || matches!(r.need, Some(Need::Palette | Need::Paint(_))) {
                Some(Chat)
            } else if visual(&n)
                && intent::project_ref(&n)
                && (r.version.is_some() || selection(&r.prompt) == Some(Project))
            {
                Some(Project)
            } else {
                None
            };
    }
}

fn design(look: &live::Look) -> Vec<Op> {
    let (primary, secondary, bg, surface, shape, control) =
        match look.colors.get("accent").map(String::as_str) {
            Some("#58E5E0") => ("#FFB56B", "#FF729E", "#150F1C", "#281B2C", "14px", "12px"),
            Some("#FFB56B") => ("#B3ED8F", "#60B6FF", "#081413", "#122826", "26px", "22px"),
            _ => ("#58E5E0", "#A68FFF", "#090E1F", "#161E35", "18px", "14px"),
        };
    // Una regla anterior con !important puede impedir que se vea la nueva paleta.
    // Se retiran solo los colores locales de los controles que se rediseñan.
    let round = |target: &str, value: &str| {
        let mut css = std::collections::BTreeMap::from([("border-radius".into(), value.into())]);
        if let Some(old) = look.rules.get(target) {
            for key in ["color", "background-color", "border-color"] {
                if old.contains_key(key) {
                    css.insert(key.into(), String::new());
                }
            }
        }
        Op::Style {
            target: target.into(),
            css,
        }
    };
    vec![
        Op::Theme {
            accent: None,
            background: Some(bg.into()),
            surface: Some(surface.into()),
            text: Some("#F2F6FF".into()),
            scale: None,
            motion: None,
            spectrum: None,
        },
        round("composer", shape),
        round("prompt", control),
        round("send", control),
        round("plus", control),
        Op::Palette {
            primary: primary.into(),
            secondary: secondary.into(),
        },
    ]
}

pub async fn respond(reply: Reply, live: &Live, id: &str, r: &mut Run) -> Result<()> {
    r.goal = "Conversación".into();
    r.visual_scope = Some(Chat);
    r.objective.destination = STUDIO.into();
    match reply {
        Reply::Select(surface) => {
            r.goal = "Destino visual".into();
            r.visual_scope = Some(surface);
            r.reply = if surface == Chat {
                "De acuerdo, seguimos en este chat.".into()
            } else {
                r.objective.destination = id.to_owned();
                "De acuerdo, seguimos en el proyecto.".into()
            };
        }
        Reply::Custom => {
            r.goal = "Fondo personalizado".into();
            r.evidence = "Resultado parcial".into();
            r.reply="Conservé tu fondo. Para representar ese motivo hace falta un dibujo personalizado en Studio o una imagen de tu galería.".into();
        }
        Reply::Redesign => {
            r.goal = "Nuevo diseño del chat".into();
            let (rev, look) = live.appearance()?;
            let ops = design(&look);
            let msg = live.apply(id, &r.client, Some(rev), &ops).await?;
            crate::mission::record(r, &ops, &msg);
            r.reply = msg;
        }
        Reply::Check {
            requested,
            question,
        } => {
            let Some(key) = requested else {
                r.reply = live.scene_status(id, &r.client)?;
                return Ok(());
            };
            let (rev, look) = live.appearance()?;
            let name = live::scene_name(&key);
            if question {
                r.reply = format!(
                    "Ya habías indicado {name} para este chat. {}",
                    live.scene_status(id, &r.client)?
                );
            } else if look.scene.wallpaper == key {
                r.reply = format!(
                    "Pediste {name}. {} Conservé la escena.",
                    live.scene_status(id, &r.client)?
                );
            } else {
                let ops = [Op::Scene {
                    wallpaper: Some(key),
                    effect: None,
                    dim: None,
                    intensity: None,
                    tint: None,
                }];
                let msg = live.apply(id, &r.client, Some(rev), &ops).await?;
                r.goal = "Corregir solo el fondo".into();
                crate::mission::record(r, &ops, &msg);
                r.reply = msg;
            }
        }
    }
    Ok(())
}

// Una interpretación del modelo tampoco puede sustituir un motivo por otro,
// redirigir el chat a archivos o responder con un cambio a una consulta.
pub fn check_plan(surface: Option<Surface>, q: &str, actions: &[Action]) -> Option<&'static str> {
    if surface == Some(Project) && actions.iter().any(|a| matches!(a, Action::UiApply { .. })) {
        return Some("El destino elegido es el proyecto. Conserva intacta la pantalla de Studio.");
    }
    if surface == Some(Chat)
        && actions
            .iter()
            .any(|a| !matches!(a, Action::UiApply { .. } | Action::UiInspect { .. }))
    {
        return Some("El destino es este chat. Utiliza solo ui_inspect o ui_apply.");
    }
    let n = language(q);
    if !has(
        &n,
        "fondo|wallpaper|tapiz|background|tema|rainbow|arcoiris|arco iris",
    ) || intent::project_ref(&n)
        || has(
            &n,
            "quita|borra|elimina|deshaz|remueve|en vez de|no|sin cambiar",
        )
    {
        return None;
    }
    let wanted = intent::wallpaper(&n);
    let effect = intent::effect(&n);
    for a in actions {
        if let Action::UiApply { changes } = a {
            let mut wall = None;
            let mut fx = None;
            for op in changes {
                if let Op::Scene {
                    wallpaper, effect, ..
                } = op
                {
                    wall = wallpaper.as_deref().or(wall);
                    fx = effect.as_deref().or(fx);
                } else if wanted.is_some()
                    && !has(
                        &n,
                        "tema|ui|interfaz|boton|paleta|colores|glass|cristal|tambien|ademas",
                    )
                    && intent::target(&n).is_none()
                {
                    return Some("El pedido es solo de la escena. Conserva los controles.");
                }
            }
            if wanted.is_some() && wall != wanted {
                return Some(
                    "La escena debe usar el fondo exacto pedido. Para arcoíris usa rainbow.",
                );
            }
            if !has(&n, "sin|conserva|manten") && effect.is_some() && fx != effect {
                return Some("Falta el efecto solicitado. Revisa la escena.");
            }
        }
    }
    None
}
