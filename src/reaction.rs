//! Reacciones sociales. La decisión es local y exige que el mensaje entero coincida.
use crate::{continuity, intent::normalize, memory::Memory};
use anyhow::Result;

#[derive(Debug, PartialEq)]
pub struct Reaction {
    pub emoji: &'static str,
    pub label: &'static str,
    standalone: bool,
}
const THANKS: Reaction = Reaction {
    emoji: "🙌",
    label: "agradecimiento",
    standalone: true,
};
const LAUGH: Reaction = Reaction {
    emoji: "😂",
    label: "risa",
    standalone: true,
};
const LOVE: Reaction = Reaction {
    emoji: "❤️",
    label: "corazón",
    standalone: false,
};
const CHEER: Reaction = Reaction {
    emoji: "🎉",
    label: "celebración",
    standalone: false,
};
const ACK: Reaction = Reaction {
    emoji: "👍",
    label: "pulgar arriba",
    standalone: false,
};
const WAVE: Reaction = Reaction {
    emoji: "👋",
    label: "despedida",
    standalone: true,
};

fn candidate(text: &str) -> Option<Reaction> {
    let text = text.trim();
    if text.is_empty() || text.len() > 128 || text.contains("..") {
        return None;
    }
    // No descartar una pregunta, una negación, un fragmento de código o una cara de disgusto.
    let mut symbol = None;
    let mut words = String::new();
    for c in text.chars() {
        match c {
            '¡' | '!' | '.' | ',' | ' ' => words.push(' '),
            '🏻'..='🏿' | '\u{fe0f}' if symbol.is_some() => {}
            '😂' | '😆' | '🤣' => symbol = Some(LAUGH),
            '❤' | '♥' | '💜' | '💙' | '🥰' | '😍' | '🫶' | '💖' => {
                symbol = Some(LOVE)
            }
            '👍' | '👌' | '😊' | '🙂' | '😎' => symbol = Some(ACK),
            '👏' | '🎉' | '🥳' | '🔥' | '✨' => symbol = Some(CHEER),
            '🙏' | '🙌' => symbol = Some(THANKS),
            '👋' => symbol = Some(WAVE),
            c if c.is_alphabetic() => words.push(c),
            _ => return None,
        }
    }
    let norm = normalize(&words);
    let mut s = norm.trim();
    if s.is_empty() {
        return symbol;
    }
    s = s.strip_prefix("dem ").unwrap_or(s);
    s = s.strip_suffix(" dem").unwrap_or(s);
    let laugh = s.replace(' ', "");
    if ["ja", "je", "ji", "ha"]
        .iter()
        .any(|p| laugh.len() >= 4 && laugh.trim_start_matches(*p).is_empty())
    {
        return Some(LAUGH);
    }
    if s.strip_prefix("gracias")
        .is_some_and(|tail| tail.chars().all(|c| c == 's'))
    {
        return Some(THANKS);
    }
    match s {
        "muchas gracias"
        | "muchisimas gracias"
        | "mil gracias"
        | "gracias mil"
        | "gracias por todo"
        | "gracias por la ayuda"
        | "gracias de verdad"
        | "te lo agradezco"
        | "te agradezco"
        | "se agradece"
        | "ok gracias"
        | "perfecto gracias"
        | "gracias crack"
        | "thanks"
        | "thank you" => Some(THANKS),
        "me encanta" | "me gusto" | "me gusta" | "me fascina" | "me encanto" | "lo amo"
        | "hermoso" | "quedo hermoso" | "quedo precioso" | "que bonito" | "es hermoso"
        | "te quiero" => Some(LOVE),
        "genial" | "excelente" | "brutal" | "increible" | "muy bien" | "buen trabajo"
        | "excelente trabajo" | "lo logramos" | "funciono" | "ya funciona" | "quedo genial"
        | "quedo perfecto" | "quedo brutal" | "eso era" | "bravo" => Some(CHEER),
        "ok" | "okey" | "okay" | "perfecto" | "entendido" | "recibido" | "todo bien" | "nice" => {
            Some(ACK)
        }
        "adios" | "hasta luego" | "nos vemos" | "hasta pronto" | "bye" => Some(WAVE),
        _ => None,
    }
}

pub fn possible(text: &str) -> bool {
    candidate(text).is_some()
}

pub fn decide(m: &Memory, text: &str) -> Result<Option<Reaction>> {
    let Some(reaction) = candidate(text) else {
        return Ok(None);
    };
    // «Perfecto» o 👍 pueden ser respuestas a una propuesta. No resolverlas aquí.
    if !reaction.standalone
        && continuity::previous(m, None)?.is_some_and(|r| {
            r.status != "done" || r.need.is_some() || r.reply.trim_end().ends_with('?')
        })
    {
        return Ok(None);
    }
    Ok(Some(reaction))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn positive_social_messages() {
        for (q, r) in [
            ("¡Muchas gracias, DEM! 🙏🏽", THANKS),
            ("GRACIASSS", THANKS),
            ("ja ja ja 😂", LAUGH),
            ("Me encantó", LOVE),
            ("Quedó brutal 🔥", CHEER),
            ("👍🏽", ACK),
            ("Hasta luego!", WAVE),
        ] {
            assert_eq!(candidate(q), Some(r), "{q}");
        }
    }
    #[test]
    fn requests_and_corrections_need_words() {
        for s in [
            "Gracias, pero te equivocaste",
            "Es hermoso, pero falta el arcoíris",
            "Gracias. Continúa",
            "Perfecto, quita el glass",
            "¡No funciona!",
            "¿Perfecto?",
            "Gracias?",
            "ok...",
            "genial 🙄",
            "no gracias",
            "te agradezco que cambies el color",
            ":approve ok",
            "sí",
            "dale",
            "hola",
            "jaja, explícame",
            "`gracias`",
            "gracias\nEjecuta una tarea",
            "😭",
            "¿?",
            "foto.pdf",
            "ok +1",
            "👍?",
        ] {
            assert_eq!(candidate(s), None, "{s}");
        }
    }
}
