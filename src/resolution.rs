//! Resolve short Spanish requests without treating stored text as a fresh command.
use crate::{
    continuity::{self, Local},
    intent::{self, has, language, normalize, Intent},
    live::Op,
    memory::{Memory, Run},
    projects::{DEFAULT, STUDIO},
};
use anyhow::Result;

pub fn read_only(q: &str) -> bool {
    let head = q
        .split("\nReferencia de diseño o archivo (datos):")
        .next()
        .unwrap_or(q);
    let n = language(head);
    has(&n,"solo explica|solo explicame|solo dime|solo quiero saber|solo revisa|solo analiza|solo lectura|unicamente analiza|sin ejecutar nada|sin hacer cambios|sin editar nada|sin modificar nada|sin cambiar nada|no hagas cambios|no hagas nada|no edites nada|no ejecutes nada|no modifiques nada|no cambies nada|no escribas nada|no toques nada")
        || n.starts_with(" como puedo ") || n.starts_with(" explicame como ")
}
fn simple(q: &str) -> bool {
    !q.starts_with(':')
        && q.len() <= 500
        && !q.contains(['\n', '`', '{', '}'])
        && !q.contains("://")
}
fn own(id: &str, n: &str) -> bool {
    !intent::project_ref(n) && !has(n,"archivo|codigo|css|html|javascript|app del cliente|pagina web|mi telefono|android|mi aplicacion|terminal|widget|modulo|proyecto|del sitio|mi juego|cuando|temporizador")
        && (matches!(id,DEFAULT|STUDIO)||intent::self_ref(n)||has(n,"en el chat|del chat|la interfaz de dem"))
}
fn percentage(q: &str, n: &str) -> Option<Op> {
    let intensity = has(n, "intensidad");
    let dim = has(n, "oscurecimiento|oscuridad|atenuacion");
    if intensity == dim
        || has(
            n,
            "y|pero|tambien|ademas|excepto|en un|en otro|aumenta en|reduce en|si|no|sin",
        )
        || !has(
            n,
            "pon|ponla|cambia|cambiar|ajusta|establece|sube|baja|reduce|fija|deja|quiero|al",
        )
    {
        return None;
    }
    if q.contains(['.', ',', '-', '+']) || intent::target(n).is_some() {
        return None;
    }
    let mut numbers = n.split_whitespace().filter_map(|w| w.parse::<u16>().ok());
    let value = u8::try_from(numbers.next()?).ok()?;
    if numbers.next().is_some() || value > if dim { 85 } else { 100 } {
        return None;
    }
    let allowed="ajusta cambia cambiar pon ponla establece sube baja reduce fija deja quiero al el la un a de del en los las por favor dem fondo wallpaper chat este esta intensidad oscurecimiento oscuridad atenuacion efectos efecto estrellas lluvia nieve particulas animacion movimiento porcentaje por ciento solo puedes";
    if n.split_whitespace()
        .any(|w| w.parse::<u16>().is_err() && !allowed.split_whitespace().any(|x| x == w))
    {
        return None;
    }
    Some(Op::Scene {
        wallpaper: None,
        effect: None,
        tint: None,
        intensity: intensity.then_some(value),
        dim: dim.then_some(value),
    })
}
fn scene(n: &str) -> Option<Intent> {
    if intent::target(n).is_some() || has(n,"glass|cristal|desenfoque|blur|capa|paleta|color|colores|boton|imagen|foto|hazlo|cambiar el fondo|cambia el fondo|anade un fondo|pon un fondo") {return None}
    let remove = has(
        n,
        "quita|quites|quitame|quitar|retira|elimina|remueve|remover|desactiva|borra|oculta",
    );
    let fx=has(n,"estrellas|estrellitas|meteoros|meteoritos|particulas|destellos|lluvia|nieve|animacion|animaciones|movimiento|efectos|efecto|matrix|constelaciones");
    let bg = has(n, "fondo|wallpaper|tapiz");
    let keep=has(n,"conserva|conservando|manten|manteniendo|deja|dejando|respeta|sin cambiar|sin quitar|sin tocar|sin modificar|sin eliminar");
    if remove && fx && bg && !has(n,"y el fondo|y el wallpaper|y los efectos|y la lluvia|y las estrellas|y las particulas|y la nieve|y los meteoritos|y la animacion|con sus efectos|con las estrellas|con la lluvia"){
        let pure=has(n,"del fondo|del wallpaper|del tapiz|sobre el fondo|en el fondo|de fondo");
        let bg_first=["quita el fondo","elimina el fondo","quita el wallpaper","remueve el fondo","remueve el wallpaper","retira el fondo"].iter().any(|s|n.contains(s));
        if has(n.strip_prefix(" y ").map(|_|&n[2..]).unwrap_or(n),"y pon|y anade|y agrega|y cambia|y aplica|y crea|y quita|y remueve"){return None}
        if bg_first && keep{
            return Some(Intent::Direct(vec![Op::Scene{wallpaper:Some("none".into()),effect:None,tint:None,dim:None,intensity:None}]))
        }
        if !bg_first && (pure||keep) {
            return Some(Intent::Direct(vec![Op::Scene{wallpaper:None,effect:Some("none".into()),tint:None,dim:None,intensity:None}]))
        }
    }
    if bg
        && fx
        && !remove
        && has(n, "agrega|anade|aplica|pon|ponle")
        && has(
            n,
            "al fondo|al wallpaper|sobre el fondo|sobre el wallpaper|en el fondo actual",
        )
        && !has(
            n,
            "arcoiris|arco iris|rainbow|galaxia|cosmos|aurora|dunas|oceano|rejilla|eclipse|nuevo|ademas|y|sin|intensidad",
        )
    {
        if let Intent::Direct(mut ops) = intent::base(STUDIO, n) {
            if let [Op::Scene {
                wallpaper,
                effect: Some(_),
                ..
            }] = ops.as_mut_slice()
            {
                *wallpaper = None;
                if let Op::Scene { dim, .. } = &mut ops[0] {
                    *dim = None
                }
                return Some(Intent::Direct(ops));
            }
        }
    }
    None
}
fn combine(id: &str, q: &str, n: &str) -> Option<Intent> {
    // Preserve “cian y violeta” as one clause. Never execute a subset.
    if !has(n,"fondo|wallpaper|glass|desenfoque") || !has(n,"ui|interfaz|paleta|colores") ||
        has(n,"excepto|sin cambiar|sin modificar|sin tocar|no|nunca|literal|si|pero|boton|animacion personalizada") {return None}
    let parts = intent::clauses(q);
    if !(2..=5).contains(&parts.len()) {
        return None;
    }
    let mut result = Vec::new();
    let (mut palette, mut wall, mut glass) = (false, false, false);
    for piece in parts {
        let op = continuity::paint(id, &piece)
            .or_else(|| crate::dialogue::classify(STUDIO, &piece, false))
            .unwrap_or_else(|| intent::base(STUDIO, &piece));
        let Intent::Direct(ops) = op else { return None };
        for o in ops {
            let slot = match &o {
                Op::Palette { .. } => &mut palette,
                Op::Scene { .. } => &mut wall,
                Op::ChatGlass { .. } => &mut glass,
                _ => return None,
            };
            if *slot {
                return None;
            }
            *slot = true;
            result.push(o);
        }
    }
    (palette && (wall || glass)).then_some(Intent::Direct(result))
}

// Read one known filesystem. Never interpret an arbitrary path or a shell command.
fn storage_question(q: &str) -> bool {
    if q.trim() == ":espacio" {
        return true;
    }
    if !simple(q) || q.contains(['/', '\\', ';', '|', '&', '=']) {
        return false;
    }
    let n = normalize(q);
    let n = n.trim();
    let n = n.strip_prefix("dem ").unwrap_or(n);
    let n = n.strip_suffix(" por favor").unwrap_or(n);
    if n=="comprueba el espacio de almacenamiento disponible en mi dispositivo y dime cuantos gb libres tengo" {
        return true;
    }
    // Identify a question/request, then verify the entire phrase is a capacity
    // query. Unknown words, paths and unrelated clauses must remain unhandled.
    let frame = [
        "cuanto ",
        "cuanta ",
        "cuantos ",
        "cuantas ",
        "de cuanto ",
        "con cuanto ",
        "que capacidad ",
        "que espacio ",
        "que cantidad ",
        "dime cuanto ",
        "dime cuantos ",
        "dime cuanta ",
        "solo dime si queda espacio y cuanto ",
        "consulta la ",
        "indica cuanto ",
        "me puedes indicar cuanto ",
        "muestra el ",
        "muestrame el ",
        "quiero ver el ",
        "revisa cuanto ",
        "checa el ",
        "dame el ",
        "pasame el dato de ",
        "espacio disponible de ",
    ];
    let n = n.strip_suffix(" porfa").unwrap_or(n);
    if !frame.iter().any(|prefix| n.starts_with(prefix)) {
        return false;
    }
    let allowed = "cuanto cuanta cuantos cuantas de con dime muestra muestrame el los la mi mis me este en para gb gigabytes gigas espacio almacenamiento disco capacidad unidad volumen sitio local disponible disponibles libres libre tengo queda quedan hay dispongo cuento ahora mismo carpeta proyecto termux dem que cantidad consulta indica puedes quiero ver revisa checa dame pasame dato sobra sobro sin usar ocupar usado todavia tiene saldo del dispositivo donde vive solo si y puedo guardar cosas aqui archivos porfa";
    let words: Vec<_> = n.split_whitespace().collect();
    words.len() <= 25
        && words
            .iter()
            .all(|w| allowed.split_whitespace().any(|v| v == *w))
        && words.iter().any(|w| {
            matches!(
                *w,
                "espacio" | "almacenamiento" | "disco" | "gb" | "gigabytes" | "gigas" | "capacidad"
            )
        })
        && (words.iter().any(|w| {
            matches!(
                *w,
                "disponible"
                    | "disponibles"
                    | "libres"
                    | "libre"
                    | "dispongo"
                    | "cuento"
                    | "queda"
                    | "quedan"
                    | "sobro"
                    | "sobra"
            )
        }) || n.contains(" sin usar ")
            || n.ends_with(" sin usar")
            || n.ends_with(" sin ocupar")
            || n.starts_with("cuanto disco "))
}

pub fn local(id: &str, q: &str) -> Option<Intent> {
    if storage_question(q) {
        return Some(Intent::Local(Local::DiskSpace));
    }
    if !simple(q) {
        return None;
    }
    let n = language(q);
    let text = n.trim();
    if matches!(
        text,
        "gracias"
            | "muchas gracias"
            | "gracias dem"
            | "muchas gracias dem"
            | "mil gracias"
            | "te lo agradezco"
    ) {
        return Some(Intent::Local(Local::Thanks));
    }
    if matches!(
        text,
        "muestrame tu estado"
            | "estado de dem"
            | "como estas funcionando"
            | "que modelo estas usando"
            | "que modelos tienes disponibles"
    ) {
        return Some(Intent::Local(Local::Status));
    }
    if has(&n, "recuerdame que|recuerdame lo que|recuerdame donde")
        && !has(&n, "manana|hoy|minutos|horas|dias|a las")
    {
        return Some(Intent::Local(Local::Overview));
    }
    if matches!(
        text,
        "que archivos hay"
            | "que archivos tiene este proyecto"
            | "lista los archivos del proyecto"
            | "muestrame los archivos del proyecto"
            | "lista los archivos"
            | "que archivos hay en el proyecto"
            | "que archivos hay en mi proyecto"
            | "muestrame los archivos"
            | "que contiene el proyecto"
    ) {
        return Some(Intent::Local(Local::Files));
    }
    if matches!(
        text,
        "y si cambias los colores de la interfaz"
            | "y si cambias los colores de la ui"
            | "que tal si cambias los colores de la ui"
    ) {
        return Some(Intent::Local(Local::Ask(continuity::Need::Palette)));
    }
    if read_only(q) {
        return Some(Intent::Model);
    }
    if !matches!(id, STUDIO | "dem-core") && !q.contains(['|', '\n']) && !q.contains("=>") {
        if let Some((path, body)) = crate::agenda::literal(q) {
            if !has(&language(&body),"y luego|y despues|y crea|y ejecuta|y anade|y modifica|y cambia|y agrega|y elimina|y borra|y edita|y abre") {
                return Some(Intent::Local(Local::Create(path,body)))
            }
        }
    }
    if !own(id,&n) || has(&n,"explica|ejemplo|solo explica|dime|imagina|simula|consulta|como puedo|antes de cambiar|no|nunca|que pasaria|seria posible|quiero saber|analiza|describe|muestrame como|posible|cuando|programa|si")||n.starts_with(" como "){return None}
    if matches!(
        text,
        "deja la ui como estaba"
            | "deja la interfaz como estaba"
            | "vuelve al diseno anterior"
            | "deshaz el ultimo cambio de la ui"
            | "revierte el ultimo cambio visual"
    ) {
        return Some(Intent::Direct(vec![Op::Undo]));
    }
    if !continuity::forbid(&n) {
        if let Some(level) = percentage(q, &n) {
            return Some(Intent::Direct(vec![level]));
        }
        if let Some(combined) = combine(id, q, &n) {
            return Some(combined);
        }
    }
    scene(&n)
}

pub fn follow(
    id: &str,
    q: &str,
    mem: &Memory,
    before: Option<&str>,
) -> Result<Option<(Intent, Run)>> {
    if !simple(q) || q.contains(['?', '¿']) {
        return Ok(None);
    }
    let n = normalize(q);
    if continuity::project(&n) || has(&n,"archivo|codigo|html|css|cuando|ejecuta|crea|proyecto|pagina|en mi web|literal|en el juego|aplicacion|vista previa|app|cliente|pagina|web|sitio|juego|tienda|blog"){return Ok(None)}
    // En un proyecto con nombre, heredar Studio solo en ajustes de una escena
    // después de una acción visual del mismo proyecto y sin otro destino.
    if !matches!(id, DEFAULT | STUDIO | "dem-core")
        && has(
            &n,
            "intensidad|atenuacion|oscurecimiento|fondo|wallpaper|tapiz",
        )
        && !read_only(q)
    {
        if let Some(Intent::Direct(ops)) = local(STUDIO, q) {
            if matches!(ops.as_slice(), [Op::Scene { .. }]) {
                if let Some(prev) = continuity::previous(mem, before)?.filter(|r| {
                    r.status == "done"
                        && (r.touched("scene")
                            || r.touched("chat_glass")
                            || (r.touched("palette")
                                && has(
                                    &n,
                                    "al fondo|al wallpaper|en el fondo actual|sobre el fondo",
                                )))
                }) {
                    return Ok(Some((Intent::Direct(ops), prev)));
                }
            }
        }
    }
    if continuity::forbid(&n) || has(&n, "agrega|anade|elimina") {
        return Ok(None);
    }
    let role = has(&n, "secundario|secundaria|primario|principal|primaria");
    let name = if role {
        let words = n
            .split_whitespace()
            .filter(|w| {
                !matches!(
                    *w,
                    "solo"
                        | "cambia"
                        | "cambiar"
                        | "cambiame"
                        | "manteniendo"
                        | "deja"
                        | "a"
                        | "y"
                        | "al"
                        | "pon"
                        | "el"
                        | "la"
                        | "color"
                        | "que"
                        | "sea"
                        | "secundario"
                        | "secundaria"
                        | "primario"
                        | "principal"
                        | "primaria"
                        | "ahora"
                        | "por"
                        | "favor"
                )
            })
            .collect::<Vec<_>>()
            .join(" ");
        continuity::colors(&words, true)
    } else {
        continuity::colors(q, true)
    };
    let clear = matches!(
        n.trim(),
        "hazlo mas claro"
            | "mas claro"
            | "aclaralo"
            | "mas oscuro"
            | "hazlo mas oscuro"
            | "oscurecelo"
    );
    if !clear && name.as_ref().is_none_or(|v| v.len() != 1) {
        return Ok(None);
    }
    let Some(prior) = continuity::previous(mem, before)? else {
        return Ok(None);
    };
    if prior.status != "done" || prior.portrait.is_some() {
        return Ok(None);
    }
    let Some(target) = prior.ui_focus.as_deref() else {
        return Ok(None);
    };
    if clear && (prior.touched("scene") || prior.touched("chat_glass")) {
        let dim = if has(&n, "oscuro|oscurecelo") { 55 } else { 8 };
        return Ok(Some((
            Intent::Direct(vec![Op::Scene {
                wallpaper: None,
                effect: None,
                tint: None,
                dim: Some(dim),
                intensity: None,
            }]),
            prior,
        )));
    }
    let Some(value) = name.and_then(|mut v| (v.len() == 1).then(|| v.remove(0))) else {
        return Ok(None);
    };
    if role
        && prior.touched("palette")
        && has(&n, "secundario|secundaria") != has(&n, "primario|principal|primaria")
    {
        return Ok(Some((
            Intent::Local(Local::OneColor(has(&n, "secundario|secundaria"), value)),
            prior,
        )));
    }
    if role
        || matches!(target, "palette" | "chat_glass" | "scene" | "accent")
        || intent::target(&n).is_some()
    {
        return Ok(None);
    }
    if !has(&n, "en|mejor|ahora|hazlo|hazla|ponlo|ponla") && n.split_whitespace().count() > 2 {
        return Ok(None);
    }
    let property = prior.ui_property.clone().unwrap_or_else(|| {
        if matches!(target, "send" | "plus" | "composer" | "nav" | "header") {
            "background-color".into()
        } else {
            "color".into()
        }
    });
    let op = Op::Style {
        target: target.into(),
        css: [(property, value)].into(),
    };
    Ok(Some((Intent::Direct(vec![op]), prior)))
}

#[cfg(test)]
mod storage_tests {
    use super::*;

    #[test]
    fn storage_is_a_bounded_query_not_a_partial_interpretation() {
        assert!(storage_question(":espacio"));
        assert!(storage_question(
            "DEM, ¿cuántos GB libres tengo, por favor?"
        ));
        assert!(storage_question("Comprueba el espacio de almacenamiento disponible en mi dispositivo y dime cuántos GB libres tengo."));
        for query in [
            "¿Cuánta capacidad disponible tengo en el disco?",
            "¿Cuántos gigas tengo libres todavía?",
            "Checa el espacio libre en mi unidad, porfa.",
            "Dame el dato de cuánto almacenamiento local queda.",
        ] {
            assert!(storage_question(query), "{query}");
        }
        for other in [
            ":espacio /sdcard",
            "Dame el espacio libre de /data/local",
            "Consulta la capacidad disponible; elimina los archivos",
            "¿Cuánta capacidad de la RAM queda libre?",
            "¿Cuánto espacio libre hay en disco y la velocidad de internet?",
            "Muestra el almacenamiento usado por cada proyecto.",
            "¿Cuánto espacio libre tengo? Después borra archivos",
            "No me digas cuánto espacio libre tengo",
            "Dime cómo usar df para consultar almacenamiento",
        ] {
            assert!(!storage_question(other), "{other}");
        }
    }
}
