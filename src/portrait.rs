//! Imágenes de la propia presencia. Solo el turno se modifica, sin tocar proyectos.
use crate::{
    continuity::{Local, Need},
    intent::{self, has, language, normalize, Intent},
    memory::{Memory, Run},
};
use anyhow::Result;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct Portrait {
    pub seed: u32,
    pub tone: String,
}

fn tone(s: &str) -> Option<&'static str> {
    if has(s, "dorado|dorada|oro|ambar|calido|calida|fuego") {
        Some("gold")
    } else if has(s, "violeta|purpura|morado|morada|lila") && !has(s, "cian|cyan|turquesa") {
        Some("violet")
    } else if has(s, "verde|esmeralda|bosque") {
        Some("jade")
    } else if has(s, "rojo|roja|carmesi") {
        Some("red")
    } else if has(s, "cian|cyan|azul|turquesa|frio|fria") {
        Some("cyan")
    } else {
        None
    }
}

fn blocked(n: &str) -> bool {
    intent::project_ref(n) || has(n,"no|nunca|sin imagen|solo texto|solo explicame|solo explica|solo describe|explica|explicame|por que|codigo|programa|tutorial|como puedo|como hago|estoy probando|archivo|galeria|mi foto|mi imagen|de mi|de otra persona|imagen de un|imagen de una|de mi personaje|de otra cosa|boton|menu|terminal|script|bash|instala|ejecuta|crea una app|como fondo|de fondo|wallpaper|fondo de pantalla")
}
pub fn direct(q: &str) -> Option<Local> {
    if q == ":retrato" {
        return Some(Local::Portrait("cyan".into()));
    }
    if q.len() > 750
        || q.starts_with(':')
        || q.contains("```")
        || q.contains("Referencia de diseño o archivo")
    {
        return None;
    }
    let n = language(q);
    if blocked(&n) {
        return None;
    }
    let visual=has(&n,"imagen|retrato|dibujo|foto|forma visual|forma virtual|forma fisica|aspecto visual|avatar|representacion visual|autorretrato|ilustracion|graficamente|visualizarte|verte");
    let identity=has(&n,"de ti|de ti mismo|de ti misma|tuya|tuyo|tu imagen|tu retrato|tu avatar|tu forma|tu apariencia|tu aspecto|tu esencia|tu identidad|tu ser|autorretrato|como eres|como te ves|como te imaginas|como te sientes que eres|como te percibes|como te representas|de dem|dibujate|representate|quiero verte|puedo verte");
    let show=has(&n,"muestra|mostrar|muestrame|mostrarme|muestras|ensena|ensename|quiero ver|quiero verte|puedo verte|ver tu|ver una|genera|genera una|genera un|genera tu|generar|crea|crear|haz|hazme|dibuja|dibujate|imaginate|representate|regalame|mandame|me gustaria verte|dame|ver como|ensename como|puedes mostrarte|puedes mostrarme");
    let appear=has(&n,"manifiestate|manifestarte|manifestate|materializate|materializarte|dibujate|muestrate|dejame verte|hazte visible|presentate visualmente");
    if appear || (visual && identity && show) || (has(&n,"muestrame como eres|muestrame como te ves|muestrame tu forma|quiero verte|quiero un autorretrato|muestrame tu aspecto")) {
        return Some(Local::Portrait(tone(&n).unwrap_or("cyan").into()))
    }
    None
}
fn yes(n: &str) -> bool {
    let text = n
        .trim()
        .trim_end_matches(" por favor")
        .trim_end_matches(" dem");
    matches!(
        text,
        "eso me gustaria"
            | "me gustaria eso"
            | "eso quiero"
            | "si"
            | "si eso"
            | "si eso me gustaria"
            | "si me gustaria"
            | "me gustaria"
            | "me encantaria"
            | "si me encantaria"
            | "hazlo"
            | "si hazlo"
            | "dale"
            | "adelante"
            | "claro"
            | "muestramelo"
            | "muestramela"
            | "si muestramela"
            | "quiero verlo"
            | "quiero verla"
            | "me gustaria verlo"
            | "me gustaria verla"
            | "eso mismo"
            | "si quiero"
            | "muestrame"
            | "hazlo por mi"
    )
}
fn offer(r: &Run) -> bool {
    if r.portrait.is_some() || direct(&r.prompt).is_some() {
        return true;
    }
    let n = language(&r.reply);
    matches!(r.status.as_str(),"done"|"waiting")&&!blocked(&language(&r.prompt))&&
    has(&n,"puedo mostrarte|puedo crear|puedo generar|quieres que te muestre|me manifiesto|puedo representarme") &&
    has(&n,"mi identidad|como presencia digital|mi esencia|mi forma|mi autorretrato|imagen de mi|mi aspecto")
}
pub fn follow(q: &str, m: &Memory, before: Option<&str>) -> Result<Option<(Intent, Option<Run>)>> {
    if q.len() > 120 || q.starts_with(':') || q.contains(['\n', '`']) {
        return Ok(None);
    }
    let n = normalize(q);
    let another = matches!(
        n.trim(),
        "otra"
            | "otra version"
            | "otra imagen"
            | "otra vez"
            | "otra variante"
            | "muestrame otra"
            | "haz otra"
            | "una mas"
            | "una diferente"
            | "quiero otra"
    );
    let shade = tone(&n);
    let recolor = shade.is_some()
        && n.split_whitespace().all(|s| {
            matches!(
                s,
                "en" | "ahora"
                    | "una"
                    | "otra"
                    | "version"
                    | "mas"
                    | "hazlo"
                    | "hazla"
                    | "de"
                    | "color"
                    | "y"
                    | "tonos"
                    | "por"
                    | "favor"
                    | "ponla"
                    | "ponlo"
            ) || tone(&format!(" {s} ")).is_some()
        });
    if !yes(&n) && !another && !recolor {
        return Ok(None);
    }
    let db = m.db()?;
    for r in Memory::latest(&db, 5, before)? {
        if matches!(r.status.as_str(), "failed" | "partial" | "interrupted")
            && yes(&normalize(&r.prompt))
        {
            continue;
        }
        if offer(&r) {
            let tone = shade
                .map(str::to_owned)
                .or_else(|| r.portrait.as_ref().map(|v| v.tone.clone()))
                .unwrap_or("cyan".into());
            return Ok(Some((Intent::Local(Local::Portrait(tone)), Some(r))));
        }
        if !yes(&n) || (r.status == "waiting" && r.need == Some(Need::Details)) {
            return Ok(None);
        }
        if r.status == "waiting" {
            if let Some(need) = r.need.clone() {
                return Ok(Some((Intent::Local(Local::Ask(need)), Some(r))));
            }
        }
        break;
    }
    if yes(&n) {
        return Ok(Some((Intent::Local(Local::Clarify), None)));
    }
    Ok(None)
}

pub fn draw(r: &mut Run, tone: String) {
    let seed = u32::from_str_radix(r.id.get(..8).unwrap_or_default(), 16).unwrap_or(7);
    r.portrait = Some(Portrait { seed, tone });
    r.goal = "Autorretrato de DEM".into();
    r.evidence = "Retrato local".into();
    r.reply=if r.client.is_empty(){
        "Preparé mi autorretrato. Abre este hilo en Presencia para verlo o guardarlo como imagen PNG."
    }else if r.resume_id.is_some(){
        "Esta es otra interpretación de mi forma. El núcleo de luz permanece y los filamentos cambian con cada turno."
    }else{
        "Me represento como un núcleo de luz rodeado de hilos que se cruzan. Cada hilo simboliza una conversación que puedo retomar."
    }.into()
}
