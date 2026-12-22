//! Entender a qué se refiere el usuario sin usar una respuesta del modelo como permiso.
use crate::{
    intent::{self, has, language, Intent},
    live::{Live, Op},
    memory::{Memory, Run},
    projects::{DEFAULT, STUDIO},
};
use anyhow::Result;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Turn {
    Greeting,
    Decline,
    Capabilities,
    Inspect,
    Clarify,
    NoChange,
    NeedContext,
}

fn wall(n: &str) -> bool {
    has(n, "wallpaper|wallpapers|fondo|background|tapiz")
}
fn glass(n: &str) -> bool {
    has(n,"glass|glassmorphism|cristal|vidrio|desenfoque|blur|esmerilado|capa translucida|capa semitransparente|capa opaca|filtro borroso|capa borrosa|velo")
}
fn chat(n: &str) -> bool {
    has(n, "chat|conversacion|mensajes|historial|timeline|presencia")
}
fn elsewhere(n: &str) -> bool {
    intent::project_ref(n)||has(n,"index html|style css|styles css|del sitio|del juego|del proyecto|pagina web|mi chatbot|de la app|de mi bot|de mi web|de whatsapp|de telegram|del navegador|de android|pantalla de inicio del telefono|de mi telefono|para mi telefono|en mi telefono|en el telefono|en mi movil|para mi movil")
}
fn correction(n: &str) -> bool {
    has(n,"este chat|este mismo chat|esta conversacion|tu chat|tu interfaz|esta interfaz|aqui en el chat|el chat de dem|en el chat|del chat|dem studio|aqui mismo|me referia a este chat")&&
        (has(n,"hablo|hablaba|dije|digo|decir|me refiero|me referia|quise|queria|es aqui|era aqui|aqui mismo|no en")||
         matches!(n.trim(),"este chat"|"en este chat"|"en el chat"|"tu interfaz"|"en tu interfaz"|"en esta conversacion"|"aqui en el chat"|"en este mismo chat"))
}
fn uncertainty(q: &str) -> bool {
    q.contains('?') && q.chars().all(|c| c.is_whitespace() || "?¿!¡.".contains(c))
}
fn inquiry(n: &str) -> bool {
    (wall(n)||glass(n)) && (n.starts_with(" y el ") || n.starts_with(" y la ") || has(n,"donde esta|que paso con|donde quedo|se ve|sigue ahi|falta el|sigo viendo|no veo|no aparece|no lo veo|no se ve|lo pusiste|no ha cambiado|verifica|comprueba"))||
    matches!(n.trim(),"no lo veo"|"no se ve"|"sigue igual"|"sigue ahi"|"no cambio nada"|"y eso"|"y ahora"|"no veo nada"|"y mi wallpaper"|"sigue sin verse")
}
fn remove(n: &str) -> bool {
    has(n,"quita|quites|quitar|quitame|quitale|quitalo|saca|sacar|saques|remueve|remuevas|remover|removieras|retira|retires|retirar|elimina|eliminar|elimines|borra|borrar|borres|desactiva|desactivar|desactives|oculta|ocultar|suprime|elimine|remove|disable|deshaz")
}
fn add(n: &str) -> bool {
    has(n,"pon|ponme|ponle|ponlo|poner|pongas|agrega|agregues|agregar|agregame|anade|anadir|anadas|anademe|aplica|aplicar|apliques|coloca|colocar|colocame|coloques|restaura|recupera|devuelve|reactiva|activa|activar|restablece|habilita|vuelve a poner|cambia|cambiar|usa|haz|quiero|necesito|crea|genera|cambies|cambialo|cambiame|dejame|deja")
}
fn guarded(n: &str) -> bool {
    n.starts_with(" como ") || has(n,"explica|explicame|explicarme|explicas|explicarias|que es|que significa|tutorial|pasos para|solo explica|solo analiza|analiza|inspecciona|describe|como puedo|como se|como quitar|como poner|ejemplo|imagina|simula|antes de cambiar|antes de aplicar|ensename|si quisiera|dime|por que|posible|pregunta|sin aplicar|sin cambiar|sin hacer|sin modificar|hipoteticamente|me gustaria saber|sabes|si quito|si pongo|instrucciones|muestrame como|quiero saber|solo dime")
}
fn harmless(q: &str) -> bool {
    !q.starts_with(':')
        && !q.contains('\n')
        && !q.contains("http")
        && !q.contains("```")
        && q.len() <= 460
}
pub fn read_only(q: &str) -> bool {
    let n = language(
        q.split("\nReferencia de diseño o archivo (datos):")
            .next()
            .unwrap_or(q),
    );
    let (action, preservation) = intent::scoped_action(&n);
    if preservation && intent::target(action).is_some() && !crate::resolution::read_only(q) {
        return (glass(action) || wall(action) || chat(action))
            && (prohibited(action) || guarded(action));
    }
    (glass(&n) || wall(&n) || chat(&n)) && (prohibited(&n) || guarded(&n))
}
fn prohibited(n: &str) -> bool {
    has(n,"no quites|no remuevas|no elimines|no pongas|no agregues|no cambies|no modifiques|no anadas|no borres|no apliques|no hagas|no quiero que quites|no toques|no quiero que cambies|nunca quites")&&!has(n,"pero|y cambia|y pon|y agrega")
}
fn general(n: &str) -> Option<Turn> {
    if n.trim()
        .trim_end_matches(" dem")
        .strip_prefix("hol")
        .is_some_and(|tail| !tail.is_empty() && tail.chars().all(|c| c == 'a'))
    {
        return Some(Turn::Greeting);
    }
    if (has(n,"todo lo que haces|de que eres capaz|tus capacidades|todo lo que puedes hacer") ||
        matches!(n.trim().trim_start_matches("dem "),"que haces"|"que sabes hacer"|"que puedes hacer"))
        && !has(n,"cambia|crea|anade|agrega|edita|ejecuta|elimina|modifica|haz|pon|y luego|despues|en mi proyecto|con este archivo") {
        return Some(Turn::Capabilities);
    }
    if matches!(
        n.trim(),
        "hola"
            | "hola dem"
            | "hola de nuevo"
            | "buenas"
            | "buenos dias"
            | "buenas tardes"
            | "buenas noches"
            | "hey dem"
            | "saludos"
            | "hola que tal"
            | "hola como estas"
            | "hello"
            | "hi"
    ) {
        return Some(Turn::Greeting);
    }
    if has(
        n,
        "necesito que entiendas|quiero que entiendas|recuerda que|quiero que sepas",
    ) && has(
        n,
        "tu entorno|tu interfaz|tu propio codigo|tienes el control",
    ) && !has(
        n,
        "cambia|agrega|anade|quita|remueve|elimina|construye|crea|ejecuta|modifica|programa",
    ) {
        return Some(Turn::Capabilities);
    }
    None
}
fn transparent(n: &str) -> bool {
    chat(n)
        && has(
            n,
            "transparente|transparencia|transparencia total|transparente el fondo",
        )
}
fn specific(n: &str) -> bool {
    has(n,"boton|botones|compositor|campo de texto|barra de mensajes|editor|cabecera|encabezado|menu|tarjeta|icono|logo|orbe|esfera|navegacion|caja de texto|barra inferior|codigo|css|html|archivo|javascript|funcion|al pulsar|widget|modulo|cuando|scripts|terminal|comando")
}
fn frost(n: &str, enabled: bool) -> Option<Intent> {
    if specific(n) {
        return None;
    }
    if has(n,"y elimina|y quita|y remueve|y borra|y agrega|y pon|y cambia|y anade|y oculta|y mueve|y crea|y ejecuta|y desactiva|y el wallpaper|y el fondo|y la imagen|y las estrellas|y los efectos") {
        return Some(Intent::Studio)
    }
    Some(Intent::Direct(vec![Op::ChatGlass { enabled }]))
}
pub fn classify(id: &str, q: &str, context: bool) -> Option<Intent> {
    let q = q.trim();
    if !harmless(q) {
        return None;
    }
    let n = language(q);
    if let Some(t) = general(&n) {
        return Some(Intent::Dialogue(t));
    }
    if elsewhere(&n) {
        return if (wall(&n) || glass(&n) || chat(&n)) && !intent::self_ref(&n) {
            Some(Intent::Model)
        } else {
            None
        };
    }
    if !(wall(&n) || glass(&n) || transparent(&n) || chat(&n)) {
        return None;
    }
    if crate::component::feature(&n) {
        return None;
    }
    if guarded(&n) {
        return Some(Intent::Model);
    }
    if prohibited(&n) {
        return Some(Intent::Model);
    }
    if has(&n, "no|nunca")
        && !has(
            &n,
            "no quiero glass|no quiero el glass|no quiero que se vea el glass",
        )
    {
        return None;
    }
    let own = chat(&n) || intent::self_ref(&n) || id == DEFAULT || id == STUDIO || context;
    if !own {
        return None;
    }
    if glass(&n) && wall(&n) && remove(&n) &&
        has(&n,"sin quitar el glass|sin quitar el efecto glass|sin quitar el desenfoque|sin remover el glass|sin tocar el glass|sin modificar el glass|sin cambiar el glass|conserva el glass") {
        return Some(Intent::Direct(vec![Op::Scene {wallpaper:Some("none".into()),effect:None,dim:None,intensity:None,tint:None}]))
    }
    if glass(&n) || transparent(&n) {
        let without=has(&n,"sin glass|sin efecto glass|sin el efecto glass|sin blur|sin desenfoque|sin cristal|sin vidrio|sin el glass|sin filtro|sin velo|sin la capa|sin capa|no quiero glass|no quiero el glass|no quiero que se vea el glass");
        let with_glass = has(&n, "con glass|con efecto glass|con desenfoque");
        if (without || with_glass) && !remove(&n) && wall(&n) && add(&n) && !specific(&n) {
            let join = if without { " sin " } else { " con " };
            if let Some((base, layer)) = n.rsplit_once(join) {
                if !has(layer, "y|ademas|tambien") && glass(&format!(" {layer}")) {
                    if let Intent::Direct(mut ops) = intent::base(STUDIO, base.trim()) {
                        if ops.iter().any(|o| {
                            matches!(
                                o,
                                Op::Scene {
                                    wallpaper: Some(_),
                                    ..
                                }
                            )
                        }) {
                            ops.push(Op::ChatGlass { enabled: !without });
                            return Some(Intent::Direct(ops));
                        }
                    }
                }
            }
            return Some(Intent::Studio);
        }
        if wall(&n) && specific(&n) {
            return Some(Intent::Studio);
        }
        if remove(&n) || without || transparent(&n) && add(&n) {
            return frost(&n, false);
        }
        if add(&n) && glass(&n) {
            return frost(&n, true);
        }
        if chat(&n) || wall(&n) {
            return Some(Intent::Dialogue(Turn::Inspect));
        }
    }
    if (wall(&n) || chat(&n))
        && (add(&n) || remove(&n))
        && !specific(&n)
        && matches!(intent::base(id, q), Intent::Model)
    {
        if context || chat(&n) {
            if let Intent::Direct(ops) = intent::base(STUDIO, q) {
                return Some(Intent::Direct(ops));
            }
        }
        return Some(Intent::Studio);
    }
    None
}

// Solo se recupera una intención visual acotada del usuario. Nunca se reenvían
// código, órdenes, respuestas del proveedor ni fragmentos de archivos.
fn previous_turn(history: &[Run]) -> Option<&Run> {
    history.iter().rev().find(|r| {
        let q = &r.prompt;
        let n = language(q);
        !(crate::mission::passive(q)
            || uncertainty(q)
            || correction(&n)
            || inquiry(&n)
            || matches!(general(&n), Some(Turn::Capabilities)))
    })
}
fn resume(r: &Run) -> Option<Intent> {
    resume_text(&r.prompt)
}
fn resume_text(text: &str) -> Option<Intent> {
    let n = language(text);
    if !harmless(text)
        || guarded(&n)
        || has(&n, "no|nunca|sin cambiar|sin tocar|sin modificar|literal")
        || specific(&n)
        || !(add(&n) || remove(&n))
    {
        return None;
    }
    if glass(&n) || transparent(&n) {
        return frost(
            &n,
            !remove(&n)
                && !transparent(&n)
                && !has(&n, "sin glass|sin efecto glass|sin cristal|sin desenfoque"),
        );
    }
    if !wall(&n) {
        return None;
    }
    // Corrección de destino, incluida una conversación iniciada en una versión anterior.
    let mut prompt = n;
    for token in [
        " en mi pagina ",
        " en mi proyecto ",
        " en mi app ",
        " en la pagina ",
        " de mi pagina ",
        " de la pagina ",
        " del proyecto ",
        " para mi pagina ",
        " a mi pagina ",
        " en mi web ",
        " en el proyecto ",
    ] {
        prompt = prompt.replace(token, " ");
    }
    if let Intent::Direct(ops) = intent::base(STUDIO, prompt.trim()) {
        if ops.iter().all(|o| matches!(o, Op::Scene { .. })) {
            return Some(Intent::Direct(ops));
        }
    }
    None
}
pub fn follow(id: &str, q: &str, mem: &Memory, before: Option<&str>) -> Result<Option<Intent>> {
    if let Some((prior, answer)) = q.split_once("\nAclaración del usuario · ") {
        let n = language(answer);
        if harmless(prior)
            && harmless(answer)
            && correction(&n)
            && !elsewhere(&n)
            && !specific(&n)
            && !remove(&n)
            && !add(&n)
        {
            return Ok(resume_text(prior));
        }
    }
    if !harmless(q) {
        return Ok(None);
    }
    let n = language(q);
    if prohibited(&n) && (wall(&n) || glass(&n)) && !elsewhere(&n) && !guarded(&n) {
        return Ok(Some(Intent::Dialogue(Turn::NoChange)));
    }
    let clarify = correction(&n) && !remove(&n) && !add(&n);
    let question = uncertainty(q) || inquiry(&n) && !remove(&n) && !add(&n);
    let short=has(&n,"quitalo|quitala|quitale|sacalo|retiralo|quitamelo|remuevelo|eliminalo|ahora sin|dejalo|hazlo")||glass(&n)||wall(&n);
    if !clarify && !question && !short {
        return Ok(None);
    }
    if (!clarify && elsewhere(&n)) || guarded(&n) {
        return Ok(None);
    }
    let history = mem.dialogue_history(before)?;
    let prior = previous_turn(&history);
    let was_scene = prior.is_some_and(|r| {
        r.ui_focus.as_deref() == Some("scene") || r.ui_focus.as_deref() == Some("chat_glass")
    });
    if clarify {
        if was_scene {
            return Ok(Some(Intent::Dialogue(Turn::Inspect)));
        }
        if let Some(intent) = prior.and_then(resume) {
            return Ok(Some(intent));
        }
        return Ok(Some(Intent::Dialogue(Turn::Clarify)));
    }
    if question {
        if was_scene || wall(&n) || glass(&n) || prior.is_some_and(|r| resume(r).is_some()) {
            return Ok(Some(Intent::Dialogue(Turn::Inspect)));
        }
        if uncertainty(q) {
            return Ok(Some(Intent::Dialogue(Turn::NeedContext)));
        }
    }
    if !has(&n, "no|nunca|sin cambiar")
        && !wall(&n)
        && !glass(&n)
        && !specific(&n)
        && remove(&n)
        && prior.is_some_and(|r| r.ui_focus.as_deref() == Some("chat_glass"))
    {
        return Ok(frost(&n, false));
    }
    if !was_scene
        && id != DEFAULT
        && id != STUDIO
        && !intent::self_ref(&n)
        && !chat(&n)
        && !specific(&n)
        && (glass(&n) || has(&n, "wallpaper"))
        && (add(&n) || remove(&n))
    {
        return Ok(Some(Intent::Dialogue(Turn::Clarify)));
    }
    if was_scene && id != DEFAULT && id != STUDIO {
        return Ok(classify(id, q, true));
    }
    Ok(None)
}

pub fn respond(turn: Turn, live: &Live, id: &str, r: &mut Run) -> Result<()> {
    r.provider = "Local".into();
    r.goal = "Conversación".into();
    r.reply=match turn {
        Turn::Decline=>"Entendido. Lo dejamos aquí.".into(),
        Turn::Greeting=>"¡Hola! Soy DEM. ¿Qué quieres hacer hoy?".into(),
        Turn::Capabilities=>"Soy DEM, Deus Ex Machina, una Presencia Cognitiva Autónoma. Puedo organizar proyectos y tareas, consultar documentación y libros que me facilites, guardar aprendizajes por proyecto y recuperar trabajo anterior. Puedo cambiar este chat en vivo, crear escenas 3D y probar cambios de código en Studio. Si me pides un cambio en tu página, trabajaré en el proyecto. Con un modelo configurado puedo escribir y revisar código en distintos lenguajes como Rust, Python y JavaScript. Para compilar, ejecutar comandos o usar funciones de Android dependo de las herramientas instaladas y tus permisos. Si falta una herramienta, puedo buscar otra vía y distinguir lo probado de lo pendiente.".into(),
        Turn::Inspect=>{
            r.goal="Comprobar el fondo de este chat".into();
            r.visual_scope=Some(crate::visual::Surface::Chat);
            r.objective.destination=STUDIO.into();
            r.evidence="Consulta visual".into();
            live.scene_status(id,&r.client)?
        },
        Turn::Clarify=>{
            r.evidence="Falta una respuesta".into();
            r.goal="Aclarar el destino".into();
            if correction(&language(&r.prompt)){"Entendido, en este chat. ¿Qué elemento quieres cambiar?".into()}
            else {"¿Te refieres al fondo de este chat o a la página del proyecto? No he cambiado nada.".into()}
        }
        Turn::NeedContext=>{
            r.evidence="Falta una respuesta".into();
            "¿Qué esperabas ver y qué apareció en su lugar?".into()
        }
        Turn::NoChange=>"De acuerdo. Dejo la interfaz como está.".into()
    };
    Ok(())
}
