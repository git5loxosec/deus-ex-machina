//! Conservative, symmetric checks for aligned arguments in Spanish.
//! No corpus identifiers, query history, inference, or model adjustment.
use std::collections::{BTreeMap, BTreeSet};
use unicode_normalization::UnicodeNormalization;

fn words(s: &str) -> Vec<String> {
    s.nfc()
        .collect::<String>()
        .to_lowercase()
        .split(|c: char| !c.is_alphanumeric() && !matches!(c, '-' | '−' | '+' | '%'))
        .filter(|w| !w.is_empty())
        .flat_map(|w| match w {
            "al" => vec!["a", "el"],
            "del" => vec!["de", "el"],
            _ => vec![w],
        })
        .map(str::to_owned)
        .collect()
}

fn different_roles(l: &[String], r: &[String]) -> bool {
    // Match A P B against B P A. P must be the same directed predicate
    // and both entire arguments must be present. No bag-of-words reversal.
    if l.len() != r.len() || l.len() < 4 || l == r || l.len() > 64 {
        return false;
    }
    let noun = |w: &[String]| {
        !w.is_empty()
            && w.len() <= 6
            && w.iter().all(|x| {
                x.chars().all(char::is_alphabetic)
                    && !matches!(
                        x.as_str(),
                        "y" | "o"
                            | "ni"
                            | "que"
                            | "se"
                            | "con"
                            | "por"
                            | "a"
                            | "entre"
                            | "es"
                            | "no"
                            | "fue"
                            | "son"
                    )
            })
    };
    for j in 1..l.len() - 1 {
        let pre = l[j].as_str();
        if !matches!(pre, "a" | "hacia" | "hasta" | "por") {
            continue;
        }
        let right = &l[j + 1..];
        if !noun(right) {
            continue;
        }
        // Directed route with identical surrounding context.
        if pre != "por" {
            for from in 0..j {
                if matches!(l[from].as_str(), "de" | "desde") && l[..=from] == r[..=from] {
                    let left = &l[from + 1..j];
                    let k = from + 1 + right.len();
                    if noun(left)
                        && left != right
                        && k < r.len()
                        && r[k] == pre
                        && r[from + 1..k] == *right
                        && r[k + 1..] == *left
                    {
                        return true;
                    }
                }
            }
        }
        if !r.starts_with(right) {
            continue;
        }
        for i in 1..j.min(7) {
            let left = &l[..i];
            if left == right
                || !noun(left)
                || !r.ends_with(left)
                || r[right.len()..r.len() - i] != l[i..=j]
            {
                continue;
            }
            let v = l[i].as_str();
            let passive = pre == "por"
                && i + 2 == j
                && matches!(v, "fue" | "fueron" | "es" | "son" | "era" | "eran")
                && ["ado", "ada", "ados", "adas", "ido", "ida", "idos", "idas"]
                    .iter()
                    .any(|x| l[i + 1].ends_with(x));
            let active = pre == "a"
                && (v.ends_with('ó') || v.ends_with("aron") || v.ends_with("ieron"))
                && !matches!(v, "llegó" | "viajó" | "regresó" | "volvió" | "salió")
                && l[i + 1..j].iter().all(|w| {
                    !matches!(
                        w.as_str(),
                        "con" | "por" | "entre" | "de" | "y" | "a" | "que" | "se"
                    )
                });
            if passive || active {
                return true;
            }
        }
    }
    false
}

// An oriented reference must have the same anchor, not just a different
// word somewhere else in the sentence. Plural or repeated anchors abstain.
fn bearings(s: &str) -> BTreeMap<String, BTreeSet<i8>> {
    let tokens: Vec<_> = s
        .split(|c: char| !c.is_alphabetic())
        .filter(|w| !w.is_empty())
        .collect();
    let mut slots = BTreeMap::<String, BTreeSet<i8>>::new();
    for (i, w) in tokens.iter().enumerate() {
        let dir = match *w {
            "oriental" => 1,
            "occidental" => -1,
            "septentrional" => 2,
            "meridional" => -2,
            "este" | "oeste" | "norte" | "sur"
                if i > 0 && matches!(tokens[i - 1], "al" | "del") =>
            {
                match *w {
                    "este" => 1,
                    "oeste" => -1,
                    "norte" => 2,
                    _ => -2,
                }
            }
            _ => continue,
        };
        let mut j = i;
        while j > 0
            && matches!(
                tokens[j - 1],
                "está" | "queda" | "al" | "del" | "hacia" | "el"
            )
        {
            j -= 1;
        }
        if j == 0 || tokens.get(i + 1) == Some(&"de") || tokens.get(i + 1) == Some(&"del") {
            continue;
        }
        let key = tokens[j - 1];
        if key.chars().count() >= 3 && key.starts_with(char::is_uppercase) {
            slots.entry(key.to_lowercase()).or_default().insert(dir);
        }
    }
    slots
}
fn opposed(a: &str, b: &str) -> bool {
    let x = bearings(a);
    if x.is_empty() {
        return false;
    }
    let y = bearings(b);
    x.iter().any(|(k, v)| {
        v.len() == 1
            && y.get(k)
                .is_some_and(|other| other.len() == 1 && v.iter().any(|n| other.contains(&-n)))
    })
}

fn attribute(w: &str) -> Option<(u8, i8)> {
    Some(match w {
        "máximo" | "máxima" | "máximos" | "máximas" => (0, 1),
        "mínimo" | "mínima" | "mínimos" | "mínimas" => (0, -1),
        "norte" | "septentrional" => (1, 1),
        "sur" | "meridional" => (1, -1),
        "este" | "oriental" => (2, 1),
        "oeste" | "occidental" => (2, -1),
        "vigente" | "vigentes" | "válido" | "válida" => (3, 1),
        "vencido" | "vencida" | "caducado" | "caducada" | "expirado" | "expirada" => (3, -1),
        "abierto" | "abierta" | "pendiente" | "pendientes" => (4, 1),
        "cerrado" | "cerrada" | "resuelto" | "resuelta" | "finalizado" | "finalizada" => (4, -1),
        "activa" | "activo" | "habilitado" | "habilitada" => (5, 1),
        "inactiva" | "inactivo" | "deshabilitado" | "deshabilitada" => (5, -1),
        "diaria" | "diario" | "diariamente" => (6, 1),
        "semanal" | "semanalmente" | "semanales" => (6, 2),
        "mensual" | "mensualmente" | "mensuales" => (6, 3),
        "anual" | "anualmente" | "anuales" => (6, 4),
        "únicamente" | "solamente" | "exclusivamente" => (7, -1),
        "todos" | "todas" => (7, 1),
        "abre" | "abren" | "abrió" | "abrieron" => (8, 1),
        "cierra" | "cierran" | "cerró" | "cerraron" => (8, -1),
        "calienta" | "calientan" | "calentó" | "calentaron" => (9, 1),
        "enfría" | "enfrían" | "enfrió" | "enfriaron" => (9, -1),
        "enciende" | "encienden" | "encendió" | "encendieron" => (10, 1),
        "apaga" | "apagan" | "apagó" | "apagaron" => (10, -1),
        "sube" | "suben" | "subió" | "subieron" => (11, 1),
        "baja" | "bajan" | "bajó" | "bajaron" => (11, -1),
        _ => return None,
    })
}
fn contrast(l: &[String], r: &[String]) -> bool {
    if l.len() != r.len() || l.len() < 3 {
        return false;
    }
    let mut found = false;
    for (i, (a, b)) in l.iter().zip(r).enumerate() {
        if a == b {
            continue;
        }
        if matches!(
            (a.as_str(), b.as_str()),
            ("ya", "todavía") | ("todavía", "ya") | ("aún", "ya") | ("ya", "aún")
        ) {
            continue;
        }
        match (attribute(a), attribute(b)) {
            (Some((k, x)), Some((j, y))) if k == j && x != y => {
                if k == 7
                    && (i == 0
                        || !l
                            .get(i + 1)
                            .is_some_and(|x| matches!(x.as_str(), "los" | "las")))
                {
                    return false;
                }
                if k == 2
                    && (a == "este" || b == "este")
                    && (i == 0 || !matches!(l[i - 1].as_str(), "el" | "hacia" | "de"))
                {
                    return false;
                }
                found = true;
            }
            _ => return false,
        }
    }
    found
}
fn count_slots(words: &[String]) -> BTreeMap<&str, Vec<u64>> {
    let mut slots = BTreeMap::<&str, Vec<u64>>::new();
    for p in words.windows(2) {
        let Ok(n) = p[0].parse::<u64>() else {
            continue;
        };
        if p[0].starts_with(['+', '0'])
            || !p[1].ends_with('s')
            || p[1].chars().count() < 4
            || !p[1].chars().all(char::is_alphabetic)
            || matches!(
                p[1].as_str(),
                "veces"
                    | "más"
                    | "menos"
                    | "años"
                    | "millones"
                    | "miles"
                    | "billones"
                    | "meses"
                    | "horas"
                    | "grados"
            )
        {
            continue;
        }
        slots.entry(&p[1]).or_default().push(n);
    }
    slots
}
fn scale(w: &str) -> Option<(u8, i8)> {
    Some(
        match if w.len() >= 5 {
            w.strip_suffix('s').unwrap_or(w)
        } else {
            w
        } {
            "metro" | "m" => (1, 0),
            "milímetro" | "mm" => (1, -3),
            "centímetro" | "cm" => (1, -2),
            "kilómetro" | "km" => (1, 3),
            "litro" | "l" => (2, 0),
            "mililitro" | "ml" => (2, -3),
            "gramo" | "g" => (3, 0),
            "miligramo" | "mg" => (3, -3),
            "kilogramo" | "kg" => (3, 3),
            _ => return None,
        },
    )
}
fn quantities(a: &str, b: &str, l: &[String], r: &[String]) -> bool {
    if !a.chars().any(|x| x.is_ascii_digit()) || !b.chars().any(|x| x.is_ascii_digit()) {
        return false;
    }
    if [a, b].iter().any(|s| {
        s.contains([':', '%', '-', '−', '+'])
            || s.as_bytes().windows(3).any(|w| {
                w[0].is_ascii_digit() && matches!(w[1], b',' | b'.') && w[2].is_ascii_digit()
            })
    }) {
        return false;
    }
    if l.iter().chain(r).any(|s| {
        matches!(
            s.as_str(),
            "unos"
                | "unas"
                | "aproximadamente"
                | "casi"
                | "cerca"
                | "entre"
                | "más"
                | "menos"
                | "alrededor"
                | "hasta"
                | "desde"
                | "cada"
                | "por"
                | "sobre"
                | "superior"
                | "inferior"
        )
    }) {
        return false;
    }
    if l.len() == r.len() {
        let mut diff = l.iter().zip(r).enumerate().filter(|(_, (x, y))| x != y);
        if let Some((i, (x, y))) = diff.next() {
            if diff.next().is_none()
                && i > 0
                && l[i - 1].parse::<u64>().is_ok_and(|n| n > 0)
                && matches!((scale(x),scale(y)),(Some((k,v)),Some((j,t))) if k==j && v!=t)
            {
                return true;
            }
        }
    }
    let x = count_slots(l);
    let y = count_slots(r);
    // Same object with an unambiguous count. Require some shared context.
    let common = l
        .iter()
        .filter(|w| w.chars().count() >= 4 && r.contains(w))
        .count();
    common >= 2
        && x.iter().any(|(noun, counts)| {
            counts.len() == 1
                && y.get(noun)
                    .is_some_and(|others| others.len() == 1 && others != counts)
        })
}
// Resolve only complete, single-clause rewrites. A changed name, modifier,
// order-dependent instruction or unmatched token must reach normal review.
fn entity(w: &[String]) -> bool {
    (1..=4).contains(&w.len())
        && w.iter().all(|x| {
            x.chars().all(char::is_alphabetic)
                && !matches!(
                    x.as_str(),
                    "y" | "o"
                        | "a"
                        | "de"
                        | "por"
                        | "no"
                        | "ni"
                        | "nunca"
                        | "se"
                        | "que"
                        | "sin"
                        | "con"
                        | "si"
                        | "es"
                        | "ya"
                        | "ayer"
                        | "hoy"
                        | "todavía"
                        | "también"
                )
        })
}
fn passive_equivalent(active: &[String], passive: &[String]) -> bool {
    let Some(i) = passive.iter().position(|x| x == "fue") else {
        return false;
    };
    if i + 3 >= passive.len() || passive[i + 2] != "por" {
        return false;
    }
    let (patient, agent) = (&passive[..i], &passive[i + 3..]);
    if !entity(agent) || !entity(patient) || !active.starts_with(agent) {
        return false;
    }
    let Some((verb, object)) = active[agent.len()..].split_first() else {
        return false;
    };
    let object = if object.first().is_some_and(|a| a == "a") {
        &object[1..]
    } else {
        object
    };
    if object != patient {
        return false;
    }
    let part = &passive[i + 1];
    // Only regular participles whose complete stem can be recovered.
    for (ending, tense) in [("ada", "ó"), ("ado", "ó"), ("ida", "ió"), ("ido", "ió")] {
        if let Some(stem) = part.strip_suffix(ending) {
            if stem.chars().count() >= 3 && verb == &format!("{stem}{tense}") {
                return true;
            }
        }
    }
    false
}
fn spatial(t: &[String]) -> Option<(&[String], i8, &[String])> {
    let i = t.iter().position(|w| w == "está" || w == "queda")?;
    if i + 5 >= t.len() || t[i + 1] != "a" || t[i + 2] != "el" || t[i + 4] != "de" {
        return None;
    }
    let dir = match t[i + 3].as_str() {
        "este" => 1,
        "oeste" => -1,
        "norte" => 2,
        "sur" => -2,
        _ => return None,
    };
    let (x, y) = (&t[..i], &t[i + 5..]);
    (entity(x) && entity(y)).then_some((x, dir, y))
}
fn reciprocal(t: &[String]) -> Option<(&[String], &str, &[String])> {
    let i = t.iter().position(|w| w == "se")?;
    if i + 3 >= t.len()
        || t[i + 2] != "con"
        || !matches!(
            t[i + 1].as_str(),
            "reunió" | "reúne" | "casó" | "asoció" | "encontró" | "entrevistó"
        )
    {
        return None;
    }
    let (x, y) = (&t[..i], &t[i + 3..]);
    (entity(x) && entity(y)).then_some((x, &t[i + 1], y))
}
fn unordered(t: &[String]) -> Option<(&[String], &[String], &[String])> {
    let n = t.len().checked_sub(5)?;
    if t[n + 2] != "y"
        || (n > 0
            && !matches!(
                t[n - 1].as_str(),
                "tiene" | "incluye" | "contiene" | "hay" | "quedan" | "son"
            ))
    {
        return None;
    }
    for i in [n, n + 3] {
        if !(t[i].parse::<u64>().is_ok()
            || matches!(
                t[i].as_str(),
                "dos" | "tres" | "cuatro" | "cinco" | "seis" | "siete" | "ocho" | "nueve" | "diez"
            ))
            || !t[i + 1].ends_with('s')
            || !t[i + 1].chars().all(char::is_alphabetic)
        {
            return None;
        }
    }
    Some((&t[..n], &t[n..n + 2], &t[n + 3..]))
}
fn measure(s: &str) -> Option<(&str, u8, u128)> {
    let (body, unit) = s.rsplit_once(' ')?;
    let (prefix, n) = body.rsplit_once(' ')?;
    if !matches!(
        prefix.split_whitespace().last()?,
        "mide" | "pesa" | "contiene" | "equivale" | "de"
    ) || n.starts_with('0')
    {
        return None;
    }
    let (kind, factor) = scale(unit)?;
    let value = n.parse::<u64>().ok()?;
    Some((
        prefix,
        kind,
        u128::from(value) * 10u128.pow((factor + 3) as u32),
    ))
}
pub(crate) fn equivalent(a: &str, b: &str) -> bool {
    let (a, b) = (
        a.strip_suffix('.').unwrap_or(a),
        b.strip_suffix('.').unwrap_or(b),
    );
    if a == b
        || [a, b].iter().any(|s| {
            s.split_whitespace().count() > 18
                || s.chars()
                    .any(|x| !x.is_alphabetic() && !x.is_ascii_digit() && x != ' ')
        })
    {
        return false;
    }
    if let (Some(x), Some(y)) = (measure(a), measure(b)) {
        return x == y;
    }
    let (l, r) = (words(a), words(b));
    if remaining40(&l,&r) {return true;}
    if l == r
        || l.iter().chain(&r).any(|w| {
            matches!(
                w.as_str(),
                "sin"
                    | "no"
                    | "nunca"
                    | "antes"
                    | "después"
                    | "luego"
                    | "primero"
                    | "orden"
                    | "ordenados"
                    | "respectivamente"
            )
        })
    {
        return false;
    }
    if let (Some((p, x, y)), Some((q, s, t))) = (unordered(&l), unordered(&r)) {
        return p == q && x == t && y == s;
    }
    if let (Some((x, u, y)), Some((s, v, t))) = (spatial(&l), spatial(&r)) {
        return x != y && u == -v && x == t && y == s;
    }
    if let (Some((x, u, y)), Some((s, v, t))) = (reciprocal(&l), reciprocal(&r)) {
        return u == v && x == t && y == s;
    }
    passive_equivalent(&l, &r) || passive_equivalent(&r, &l)
}

// One local grammatical edit in a short unquoted statement. Questions,
// clausal scope, negative concord and punctuation go to the general path.
fn aligned_polarity(a: &str, b: &str, l: &[String], r: &[String]) -> bool {
    if l.len().abs_diff(r.len()) > 1
        || l.len().min(r.len()) < 2
        || l.len().max(r.len()) > 16
        || [a, b].iter().any(|s| {
            !s.trim()
                .trim_end_matches('.')
                .chars()
                .all(|c| c.is_alphabetic() || c == ' ')
                || s.trim().ends_with("..")
        })
        || l.iter().chain(r).any(|w| {
            matches!(
                w.as_str(),
                "ni" | "nunca"
                    | "nadie"
                    | "nada"
                    | "ninguno"
                    | "ningún"
                    | "ninguna"
                    | "tampoco"
                    | "jamás"
                    | "apenas"
                    | "solo"
                    | "sólo"
                    | "solamente"
                    | "salvo"
                    | "excepto"
                    | "menos"
                    | "más"
                    | "que"
                    | "si"
                    | "sino"
                    | "casi"
                    | "hasta"
                    | "aunque"
                    | "cuando"
                    | "duda"
                    | "evita"
                    | "palabra"
                    | "término"
                    | "literal"
                    | "y"
                    | "e"
                    | "o"
                    | "u"
                    | "pero"
                    | "pues"
                    | "mientras"
                    | "como"
                    | "antes"
            )
        })
    {
        return false;
    }
    if l.len() == r.len() {
        if l.iter().chain(r).any(|t| t == "no") {
            return false;
        }
        let mut edits = l.iter().zip(r).enumerate().filter(|(_, (x, y))| x != y);
        let Some((i, (x, y))) = edits.next() else {
            return false;
        };
        if i == 0 || i + 1 == l.len() || edits.next().is_some() {
            return false;
        }
        return matches!((x.as_str(), y.as_str()), ("con", "sin") | ("sin", "con"))
            && !l
                .iter()
                .enumerate()
                .any(|(j, t)| j != i && matches!(t.as_str(), "con" | "sin"))
            && !matches!(l[i + 1].as_str(), "embargo" | "duda" | "falta");
    }
    let (neg, pos) = if l.len() > r.len() { (l, r) } else { (r, l) };
    if pos.iter().any(|w| matches!(w.as_str(), "no" | "sin")) {
        return false;
    }
    let Some(i) = neg.iter().position(|w| w == "no") else {
        return false;
    };
    if i >= pos.len() || neg[..i] != pos[..i] || pos[i..] != neg[i + 1..] {
        return false;
    }
    match &pos[..i] {
        [name]
            if matches!(
                name.as_str(),
                "yo" | "tú"
                    | "él"
                    | "ella"
                    | "usted"
                    | "nosotros"
                    | "nosotras"
                    | "ellos"
                    | "ellas"
                    | "ustedes"
            ) || (name.chars().count() >= 3
                && [a, b]
                    .iter()
                    .all(|s| s.trim().starts_with(char::is_uppercase))
                && !matches!(
                    name.as_str(),
                    "hoy"
                        | "ayer"
                        | "mañana"
                        | "ahora"
                        | "aquí"
                        | "quizá"
                        | "quizás"
                        | "aún"
                        | "siempre"
                        | "todo"
                        | "toda"
                        | "todos"
                        | "todas"
                        | "cada"
                        | "aun"
                        | "solo"
                )) =>
        {
            ()
        }
        [article, noun]
            if matches!(
                article.as_str(),
                "el" | "la"
                    | "los"
                    | "las"
                    | "un"
                    | "una"
                    | "mi"
                    | "tu"
                    | "su"
                    | "mis"
                    | "tus"
                    | "sus"
            ) && noun.chars().count() >= 3 =>
        {
            ()
        }
        _ => return false,
    }
    let verb = pos[i].as_str();
    verb.chars().count() >= 2
        && !(verb == "es" && pos.get(i + 1).is_some_and(|w| w == "otro"))
        && !matches!(
            verb,
            "un" | "una"
                | "el"
                | "la"
                | "los"
                | "las"
                | "con"
                | "de"
                | "por"
                | "para"
                | "muy"
                | "tan"
        )
}

pub(crate) fn difference(a: &str, b: &str) -> Option<&'static str> {
    if a == b
        || [a, b].iter().any(|s| {
            s.contains(['`', '/', '\\', '@', '#', '=', '_', '|'])
                || s.contains("--")
                || s.split_whitespace().count() > 96
        })
    {
        return None;
    }
    let l = words(a);
    let r = words(b);
    if let Some(reason)=aligned41(&l,&r){return Some(reason)}
    if aligned_polarity(a, b, &l, &r) {
        return Some("polarity");
    }
    if l == r
        || l.iter().chain(&r).any(|w| {
            matches!(
                w.as_str(),
                "no" | "nunca" | "sin" | "ningún" | "ninguna" | "tampoco"
            )
        })
    {
        return None;
    }
    if different_roles(&l, &r) {
        return Some("roles");
    }
    if contrast(&l, &r) || opposed(a, b) || changed_event40(&l,&r) {
        return Some("attribute");
    }
    if quantities(a, b, &l, &r) {
        return Some("quantity");
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn aligned_polarity_pairs_and_exclusions() {
        for (x, y) in [
            ("Ana viajó en tren.", "Ana no viajó en tren."),
            ("El atleta compite.", "El atleta no compite."),
            ("Viaje con escala", "Viaje sin escala"),
        ] {
            assert_eq!(difference(x, y), Some("polarity"));
            assert_eq!(difference(y, x), Some("polarity"));
        }
        for (x, y) in [
            ("¿Marta no viene?", "¿Marta viene?"),
            ("No hay nadie.", "Hay nadie."),
            ("Ana no dijo nada.", "Ana dijo nada."),
            ("Él no solo toca.", "Él solo toca."),
            ("Ella no dice «sí».", "Ella dice «sí»."),
            ("No, ya llegué.", "Ya llegué."),
            ("A menos que no venga.", "A menos que venga."),
            ("Frase con `no`.", "Frase con ``."),
            ("Luis no vende el auto.", "Luis vende la moto."),
            ("Va sin duda", "Va con duda"),
            ("No tengo pan.", "Tengo pan."),
            ("Juan no duda.", "Juan duda."),
        ] {
            assert!(!aligned_polarity(x, y, &words(x), &words(y)), "{x}");
            assert!(!aligned_polarity(y, x, &words(y), &words(x)), "{y}");
        }
    }
    #[test]
    fn predicate_opposition() {
        for (x, y) in [
            ("Se encendió la luz.", "Se apagó la luz."),
            ("El precio subió.", "El precio bajó."),
        ] {
            assert_eq!(difference(x, y), Some("attribute"));
            assert_eq!(difference(y, x), Some("attribute"));
        }
    }
    #[test]
    fn distinguish_total_quantity_from_exclusivity() {
        let a = "Descarga exclusivamente los informes aprobados.";
        let b = "Descarga todos los informes aprobados.";
        assert_eq!(difference(a, b), Some("attribute"));
        assert_eq!(difference(b, a), Some("attribute"));
        assert_eq!(difference("Ella trabaja sola", "Ella trabaja todos"), None);
        assert_eq!(
            difference("Solo las dos tablas", "Todas las dos tablas"),
            None
        );
    }
    #[test]
    fn simple_equivalences_preserve_every_argument() {
        for (a, b) in [
            ("Iris entregó el acta.", "El acta fue entregada por Iris."),
            ("Ariel se reunió con Darío.", "Darío se reunió con Ariel."),
            (
                "El hotel queda al sur del lago.",
                "El lago queda al norte del hotel.",
            ),
            (
                "La caja contiene 3 llaves y 2 sobres.",
                "La caja contiene 2 sobres y 3 llaves.",
            ),
            ("El tubo mide 24 cm.", "El tubo mide 240 mm."),
        ] {
            assert!(equivalent(a, b), "{a}");
            assert!(equivalent(b, a));
        }
        for (a, b) in [
            ("Iris entregó el acta.", "El acta fue entregada por Irene."),
            ("Luis entregó el acta.", "Luis fue entregado por el acta."),
            ("Pilar visitó a Eva.", "Eva visitó a Pilar."),
            (
                "El hotel queda al sur del lago.",
                "El lago queda al sur del hotel.",
            ),
            ("El tubo mide 24 cm.", "El tubo mide 240 m."),
            ("El tubo mide 24 cm.", "El tubo mide 240 mg."),
            ("El tubo mide 5 ms.", "El tubo mide 5 m."),
            ("El tubo mide 2 km.", "El tubo mide 2000 M."),
            ("El tubo mide 2 km.", "El tubo mide 2000 m más."),
            (
                "Entrega 3 llaves y 2 sobres.",
                "Entrega 2 sobres y 3 llaves.",
            ),
            (
                "La caja tiene 2 llaves y 3 sobres.",
                "La caja tiene 2 sobres y 3 llaves.",
            ),
        ] {
            assert!(!equivalent(a, b), "{a}");
            assert!(!equivalent(b, a));
        }
    }
    #[test]
    fn contrasts_are_symmetric() {
        for (a, b, k) in [
            (
                "Marta Ruiz envió la foto a Luis.",
                "Luis envió la foto a Marta Ruiz.",
                "roles",
            ),
            (
                "La carta fue enviada por Rita.",
                "Rita fue enviada por la carta.",
                "roles",
            ),
            (
                "El vuelo sale de París a Lima.",
                "El vuelo sale de Lima a París.",
                "roles",
            ),
            (
                "Están al norte de casa.",
                "Están al sur de casa.",
                "attribute",
            ),
            (
                "La isla cuenta con 12 casas.",
                "Hoy la isla cuenta con 15 casas.",
                "quantity",
            ),
            ("La cuerda mide 7 cm.", "La cuerda mide 7 m.", "quantity"),
        ] {
            assert_eq!(difference(a, b), Some(k));
            assert_eq!(difference(b, a), Some(k));
        }
    }
    #[test]
    fn avoid_conflating_anchors_or_conversions() {
        for (a, b) in [
            ("Leo habló con Alba.", "Alba habló con Leo."),
            ("Rosa fue invitada por Luz.", "Luz invitó a Rosa."),
            ("El este de Vigo.", "Vigo oriental."),
            (
                "El cine está al sur de la casa.",
                "La casa está al norte del cine.",
            ),
            ("La tela mide 2 m.", "La tela mide 200 cm."),
            (
                "El taller espera 23 piezas.",
                "El taller espera unas 25 piezas.",
            ),
            (
                "El taller espera 1,25 piezas.",
                "El taller espera 2,5 piezas.",
            ),
            ("Conserva `A al norte`", "Conserva `A al sur`"),
            (
                "Se admiten 3 cajas y 5 cajas.",
                "Se admiten 5 cajas y 3 cajas.",
            ),
            ("El taller tiene 2 litros.", "El taller tiene 2 litros."),
        ] {
            assert_eq!(difference(a, b), None, "{a}");
            assert_eq!(difference(b, a), None, "{b}");
        }
    }
}

// Only compare aligned simple clauses. Different predicates do not imply
// mutually exclusive events, but they cannot certify the same assertion.
fn changed_event40(l: &[String], r: &[String]) -> bool {
    if l.len() != r.len()
        || !(3..=14).contains(&l.len())
        || l.iter().chain(r).any(|w| {
            matches!(
                w.as_str(),
                "ni" | "pero" | "o" | "y" | "que" | "si" | "excepto"
            )
        })
    {
        return false;
    }
    let time = |s: &str| matches!(s, "ayer" | "hoy" | "mañana" | "anteayer");
    let end = l.len() - 1;
    if l[end] != r[end]
        && time(&l[end])
        && time(&r[end])
        && l[..end - 1] == r[..end - 1]
        && !matches!(
            l[end - 1].as_str(),
            "la" | "una" | "de" | "por" | "para" | "a" | "hasta"
        )
        && !matches!(
            r[end - 1].as_str(),
            "la" | "una" | "de" | "por" | "para" | "a" | "hasta"
        )
    {
        return true;
    }
    let class = |w: &str| match w {
        "permite" | "permitió" | "autoriza" | "autorizó" | "admite" | "admitió" => 1,
        "prohíbe" | "prohibió" | "deniega" | "denegó" | "impide" | "impidió" => 2,
        "revisa" | "revisó" | "inspecciona" | "inspeccionó" | "examina" | "examinó" => 3,
        "repara" | "reparó" | "arregla" | "arregló" | "restaura" | "restauró" => 4,
        _ => 0,
    };
    let mut diff = l.iter().zip(r).filter(|(x, y)| x != y);
    if let Some((a, b)) = diff.next() {
        return diff.next().is_none()
            && matches!((class(a), class(b)), (1, 2) | (2, 1) | (3, 4) | (4, 3));
    }
    false
}

fn remaining40(l: &[String], r: &[String]) -> bool {
    l.len() == 3
        && r.len() == 3
        && l[1..] == r[1..]
        && matches!(
            (l[0].as_str(), r[0].as_str()),
            ("faltan", "quedan") | ("quedan", "faltan")
        )
        && (l[1].parse::<u32>().is_ok()
            || matches!(
                l[1].as_str(),
                "dos" | "tres" | "cuatro" | "cinco" | "seis" | "siete" | "ocho" | "nueve" | "diez"
            ))
        && matches!(
            l[2].as_str(),
            "segundos" | "minutos" | "horas" | "días" | "semanas" | "meses" | "años"
        )
}

// Distinct unit scales with an otherwise identical assertion. Convert
// determinants only when attached to the unit; never normalize bare numbers.
fn scale41(w:&[String])->Option<(u32,&[String])>{
    if !(4..=14).contains(&w.len()) || !matches!(w[0].as_str(),"un"|"una"|"el"|"la")
        || !matches!(w[2].as_str(),"tiene"|"dura"|"equivale"|"representa"|"abarca"|"contiene"){return None}
    let years=match w[1].as_str(){"año"=>1,"bienio"=>2,"trienio"=>3,"lustro"|"quinquenio"=>5,
        "década"|"decenio"=>10,"siglo"|"centuria"=>100,"milenio"=>1000,_=>return None};
    Some((years,&w[2..]))
}
fn aligned41(l:&[String],r:&[String])->Option<&'static str>{
    if let (Some((u,x)),Some((v,y)))=(scale41(l),scale41(r)){
        if x==y && u!=v{return Some("quantity")}
    }
    // A shared trailing restriction is not negation of the verb.
    let i=l.iter().position(|w|w=="sin")?;
    if i>=3 && i+1<l.len() && l.len()==r.len() && l[i..]==r[i..]
        && !l[..i].iter().chain(&r[..i]).any(|w|matches!(w.as_str(),"no"|"nunca"|"sin"|"ni"|"ninguna"|"tampoco"))
        && changed_event40(&l[..i],&r[..i]){return Some("attribute")}
    None
}
#[cfg(test)]
mod v41_tests{
    use super::*;
    #[test]fn scopes(){
        for (a,b) in [("Un lustro dura 60 meses.","Una década dura 60 meses."),
            ("El reglamento permite subir sin guía.","El reglamento prohíbe subir sin guía.")]{
            assert!(difference(a,b).is_some());assert_eq!(difference(a,b),difference(b,a));
        }
        assert_eq!(aligned41(&words("Un siglo dura cien años"),&words("Una centuria dura cien años")),None);
        assert_eq!(aligned41(&words("No permite viajar sin pago"),&words("No impide viajar sin pago")),None);
        assert_eq!(aligned41(&words("Una década tiene diez años"),&words("Un siglo tiene cien años")),None);
    }
}
