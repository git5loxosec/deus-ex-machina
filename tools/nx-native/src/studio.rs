//! Studio only. Distinguish changes in aligned fields from ambiguous alerts.
use super::*;
use regex::Regex;
use std::sync::OnceLock;

fn notation(s: &str) -> String {
    // A dash between scores/years is neither an option nor a unary minus.
    // Never rewrite paths, CLI flags or identifiers.
    if s.contains(['`', '/', '\\', '='])
        || s.split_whitespace()
            .any(|w| w.starts_with("--") && w.len() > 2)
    {
        return s.to_owned();
    }
    static DASH: OnceLock<Regex> = OnceLock::new();
    static CLOCK: OnceLock<Regex> = OnceLock::new();
    let dash = DASH.get_or_init(|| Regex::new(r"([0-9])\s*(?:--?|–)\s*([0-9])").expect("dash"));
    let clock = CLOCK.get_or_init(|| Regex::new(r"\b0([0-9]):([0-5][0-9])\b").expect("clock"));
    // Equal decimal fractions may use a comma or point. Never normalize a
    // three-digit group, version number, currency identifier or technical path.
    static FRACTION: OnceLock<Regex> = OnceLock::new();
    let fraction = FRACTION
        .get_or_init(|| Regex::new(r"^([+−-]?[0-9]+)[.]([0-9]{1,2})(%?)$").expect("fraction"));
    let t = s
        .split_whitespace()
        .map(|w| fraction.replace(w, "${1},${2}${3}").into_owned())
        .collect::<Vec<_>>()
        .join(" ");
    // Printed ordinals may use a dot before º or ª. Never turn a
    // temperature sign, a fractional quantity, or a path into an ordinal.
    static ORD: OnceLock<Regex> = OnceLock::new();
    static PCT: OnceLock<Regex> = OnceLock::new();
    let ord = ORD.get_or_init(|| Regex::new(r"(^|\s)([0-9]+)\.([ºª])\b").expect("ordinal"));
    let percent = PCT.get_or_init(|| Regex::new(r"([0-9])\s+%([,.;:!?\s]|$)").expect("percent"));
    let t = ord.replace_all(&t, "$1$2$3");
    let t = percent.replace_all(&t, "${1}%$2");
    let t = dash.replace_all(&t, "${1} – ${2}");
    clock.replace_all(&t, "${1}:${2}").into_owned()
}

// Only canonicalize a recorded sports score in a strong sports context.
// Never treat a clock, ratio in a technical string or signed value as a score.
fn sports_notation(s: &str) -> String {
    let t = notation(s);
    if s.contains(['`', '/', '\\', '=', '@', '#'])
        || s.split_whitespace()
            .any(|w| w.starts_with("--") && w.len() > 2)
    {
        return t;
    }
    let lower = s.to_lowercase();
    let cue = |terms: &[&str]| {
        lower
            .split(|c: char| !c.is_alphabetic())
            .any(|w| terms.contains(&w))
    };
    if !cue(&[
        "ganó",
        "ganaron",
        "venció",
        "vencieron",
        "derrotó",
        "derrotaron",
        "empatado",
        "empataron",
        "perdió",
        "perdieron",
        "temporada",
        "liga",
        "campeonato",
        "marcador",
        "partido",
        "torneo",
        "sets",
        "set",
        "final",
    ]) {
        return t;
    }
    static SEASON: OnceLock<Regex> = OnceLock::new();
    static SET: OnceLock<Regex> = OnceLock::new();
    let season =
        SEASON.get_or_init(|| Regex::new(r"\b((?:18|19|20)\d{2}) – ([0-9]{2})\b").expect("season"));
    let t = season.replace_all(&t, |m: &regex::Captures| {
        let year = m[1].parse::<u16>().unwrap_or(0);
        if year > 0 && m[2].parse::<u16>().ok() == Some((year + 1) % 100) {
            format!("{} – {}", year, year + 1)
        } else {
            m[0].to_string()
        }
    });
    if cue(&[
        "hora",
        "horas",
        "duración",
        "minutos",
        "segundos",
        "proporción",
        "reloj",
    ]) || lower.contains("a las ")
    {
        return t.into_owned();
    }
    let set = SET.get_or_init(|| Regex::new(r"^([0-9]):([0-9])([.,;]?)$").expect("score"));
    t.split_whitespace()
        .map(|w| set.replace(w, "${1} – ${2}${3}"))
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod notation_tests {
    use super::*;
    #[test]
    fn ordinal_and_percent_are_conservative() {
        assert_eq!(
            notation("Ocupó el 4.º lugar"),
            notation("Ocupó el 4º lugar")
        );
        assert_eq!(notation("Subió un 4,2 %."), notation("Subió un 4,2%."));
        assert_ne!(notation("Grados 4.°"), notation("Grados 4º"));
        assert_ne!(notation("Ejecuta `3.º`"), notation("Ejecuta `3º`"));
        assert_ne!(notation("Subió 14 %."), notation("Subió 1,4 %."));
    }
    #[test]
    fn sports_notation_matches_only_in_context() {
        for (a, b) in [
            ("Ganaron el partido 3:1.", "Ganaron el partido 3-1."),
            (
                "La temporada 1999-00 terminó.",
                "La temporada 1999-2000 terminó.",
            ),
        ] {
            assert_eq!(sports_notation(a), sports_notation(b));
        }
    }
    #[test]
    fn time_paths_ratios_and_other_years_stay_distinct() {
        for (a, b) in [
            ("El partido inicia a las 2:4", "El partido inicia a las 2-4"),
            ("Proporción 4:2", "Proporción 4-2"),
            ("Lee /tmp/partido/3:1", "Lee /tmp/partido/3-1"),
            ("Temporada 2000-04", "Temporada 2000-2004"),
            ("ID 1999-00", "ID 1999-2000"),
        ] {
            assert_ne!(sports_notation(a), sports_notation(b));
        }
    }
}

fn changed_slot<'a>(a: &'a str, b: &'a str) -> Option<(&'a str, &'a str)> {
    let mut a = a.split_whitespace();
    let mut b = b.split_whitespace();
    let mut change = None;
    loop {
        match (a.next(), b.next()) {
            (Some(x), Some(y)) if x == y => (),
            (Some(x), Some(y)) if change.is_none() => change = Some((x, y)),
            (None, None) => return change,
            _ => return None,
        }
    }
}

fn hard_change(a: &str, b: &str, review: &Value) -> bool {
    let Some((x, y)) = changed_slot(a, b) else {
        return false;
    };
    let reasons = review["review_reasons"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or(&[]);
    let has = |k: &str| reasons.iter().any(|r| r == k);
    let clean = |c: char| matches!(c, ',' | '.' | '?' | '!' | ';' | ':' | '«' | '»');
    let (x, y) = (x.trim_matches(clean), y.trim_matches(clean));
    if x == y {
        return false;
    }
    if has("literal")
        && [x, y].iter().all(|v| {
            v.len() > 2
                && (v.starts_with('`') && v.ends_with('`')
                    || v.starts_with("--")
                    || v.starts_with('/')
                    || v.starts_with("https://"))
        })
    {
        return true;
    }
    if has("quantity") {
        // Two different integers in the same slot. Do not coerce units or decimals.
        let parse = |s: &str| s.replace('−', "-").parse::<i128>().ok();
        if let (Some(l), Some(r)) = (parse(x), parse(y)) {
            return l != r;
        }
    }
    if has("name") && a.split_whitespace().count() >= 3 {
        let proper = |s: &str| {
            s.starts_with(char::is_uppercase)
                && s.chars().all(char::is_alphabetic)
                && s.chars().skip(1).any(char::is_lowercase)
        };
        let plain = |s: &str| {
            s.to_lowercase()
                .nfd()
                .filter(|c| c.is_alphabetic())
                .collect::<String>()
        };
        if proper(x) && proper(y) && plain(x) != plain(y) {
            let words: Vec<_> = a.split_whitespace().collect();
            return words.windows(2).any(|w| {
                w[1].trim_matches(clean) == x && matches!(w[0], "en" | "desde" | "hacia" | "hasta")
            }) || words.first() == Some(&x)
                && matches!(
                    words[1],
                    "es" | "vive" | "nació" | "ganó" | "viajó" | "llegó"
                );
        }
    }
    false
}

// For Spanish descriptions, a capitalized cardinal is a count, not a name.
// Compare counts only for the same following noun. Do not guess the meaning
// of "uno/una", compound numbers, units or fractions.
fn leading_count(text: &str) -> Option<(u8, String)> {
    let mut w = text.split_whitespace();
    let token = w.next()?.to_lowercase();
    let count = match token.as_str() {
        "dos" => 2,
        "tres" => 3,
        "cuatro" => 4,
        "cinco" => 5,
        "seis" => 6,
        "siete" => 7,
        "ocho" => 8,
        "nueve" => 9,
        "diez" => 10,
        "once" => 11,
        "doce" => 12,
        "trece" => 13,
        "catorce" => 14,
        "quince" => 15,
        "dieciséis" => 16,
        "diecisiete" => 17,
        "dieciocho" => 18,
        "diecinueve" => 19,
        "veinte" => 20,
        x if x.bytes().all(|b| b.is_ascii_digit()) && !x.starts_with('0') => x.parse().ok()?,
        _ => return None,
    };
    let noun = w.next()?.trim_end_matches(['.', ',', ';']).to_lowercase();
    if !noun.chars().all(char::is_alphabetic)
        || noun.chars().count() < 3
        || matches!(
            noun.as_str(),
            "mil"
                | "millones"
                | "billones"
                | "cientos"
                | "del"
                | "por"
                | "con"
                | "más"
                | "menos"
                | "entre"
                | "veces"
                | "cada"
                | "que"
                | "para"
                | "sin"
                | "punto"
                | "coma"
                | "año"
                | "años"
        )
    {
        return None;
    }
    if !(2..=20).contains(&count) {
        return None;
    }
    Some((count, noun))
}

fn counts(a: &str, b: &str) -> (String, String, bool) {
    if [a, b]
        .iter()
        .any(|s| s.contains(['`', '/', '@', '#', '=', ':']))
    {
        return (a.into(), b.into(), false);
    }
    if let (Some((x, k)), Some((y, j))) = (leading_count(a), leading_count(b)) {
        if k == j && k.ends_with('s') {
            let norm = |s: &str, n: u8| {
                format!(
                    "{n} {}",
                    s.split_whitespace().skip(1).collect::<Vec<_>>().join(" ")
                )
            };
            // Reject a literal count difference only for aligned claims with no other
            // sub-counts, to avoid inferring inequivalence from an enumeration.
            let direct = x != y
                && [a, b].iter().all(|s| {
                    let rest = s.split_whitespace().skip(1).collect::<Vec<_>>();
                    !rest.iter().any(|t| t.contains(char::is_numeric))
                        && !rest.iter().any(|t| {
                            matches!(
                                t.to_lowercase().as_str(),
                                "y" | "más" | "menos" | "otros" | "otras" | "de" | "por"
                            )
                        })
                });
            return (norm(a, x), norm(b, y), direct);
        }
    }
    (a.to_owned(), b.to_owned(), false)
}

fn factual_negative(review: &Value, out: &Value) -> bool {
    if out["fallback"] == true || out["exact"] == true || out["answer"] != "No" {
        return false;
    }
    let Some(c) = out["cosine"].as_f64() else {
        return false;
    };
    let number = review["review_reasons"]
        .as_array()
        .is_some_and(|x| x.iter().any(|k| k == "quantity"));
    let neg = out["negative_votes"].as_u64().unwrap_or(0);
    // Require a fact alert and independent semantic distance. This path can
    // never affirm an equivalence. Numbers with very close contexts stay open.
    c < 0.895 || (c < 0.925 && neg >= 1) || (number && c < 0.94 && out["answer"] == "No")
}

#[cfg(test)]
mod count_tests {
    use super::*;
    #[test]
    fn leading_counts_align_and_do_not_merge_distinct_quantities() {
        let (a, b, d) = counts("Dos gatos corren.", "2 gatos corren.");
        assert_eq!(a, b);
        assert!(!d);
        assert!(counts("Tres gatos corren.", "Cinco gatos corren.").2);
        assert!(!counts("Tres perros corren.", "Cinco gatos corren.").2);
        assert!(!counts("Dos mil patos.", "Tres mil patos.").2);
        assert!(!counts("Dos gatos y tres perros.", "Cinco gatos y dos perros.").2);
    }
    #[test]
    fn semantic_distance_needs_evidence() {
        let r = json!({"review_reasons":["quantity"]});
        assert!(!factual_negative(&r, &json!({"answer":"No","cosine":0.99})));
        assert!(!factual_negative(
            &r,
            &json!({"answer":"No","cosine":0.83,"fallback":true})
        ));
        assert!(factual_negative(
            &r,
            &json!({"answer":"No","cosine":0.87,"negative_votes":2})
        ));
    }
}

fn transposed(a: &str, b: &str) -> bool {
    fn triple(s: &str) -> Option<(&str, &str, &str)> {
        let w: Vec<_> = s.trim_end_matches('.').split_whitespace().collect();
        match w.as_slice() {
            [actor, verb, "a", obj]
                if matches!(
                    *verb,
                    "venció"
                        | "derrotó"
                        | "superó"
                        | "llamó"
                        | "ayudó"
                        | "enseñó"
                        | "siguió"
                        | "visitó"
                        | "invitó"
                        | "acusó"
                        | "reemplazó"
                        | "persiguió"
                        | "admiró"
                ) =>
            {
                Some((actor, verb, obj))
            }
            _ => None,
        }
    }
    matches!((triple(a),triple(b)),(Some((x,v,y)),Some((u,w,t))) if v==w&&x==t&&y==u&&x!=y)
}

fn negative(mut review: Value) -> Value {
    review["answer"] = json!("No");
    review["requires_review"] = json!(false);
    review["verified_difference"] = json!(true);
    review
}

// Only reconcile a name alert with support from both Spanish models.
// Preserve ñ. Do not use edit distance, strip digits, or merge initials.
fn aligned_names(a: &str, b: &str) -> bool {
    fn canonical(s: &str) -> String {
        let mut out = Vec::new();
        for (i, w) in s
            .split(|c: char| !c.is_alphabetic())
            .filter(|w| !w.is_empty())
            .enumerate()
        {
            let folded: String = w
                .nfc()
                .collect::<String>()
                .replace(['á', 'à', 'ä'], "a")
                .replace(['é', 'è', 'ë'], "e")
                .replace(['í', 'ì', 'ï'], "i")
                .replace(['ó', 'ò', 'ö'], "o")
                .replace(['ú', 'ù', 'ü'], "u")
                .replace('Á', "A")
                .replace('É', "E")
                .replace('Í', "I")
                .replace('Ó', "O")
                .replace('Ú', "U");
            let lower = folded.to_lowercase();
            // Type words in institution and geographical names can be
            // translated without merging the distinctive part of a name.
            let category = match lower.as_str() {
                "universidad" | "university" => "Universidad",
                "colegio" | "college" => "Colegio",
                "instituto" | "institute" => "Instituto",
                "estado" | "state" => "Estado",
                "ciudad" | "city" => "Ciudad",
                "isla" | "island" => "Isla",
                "lago" | "lake" => "Lago",
                "rio" | "river" => "Rio",
                "club" => "Club",
                "equipo" | "team" => "Equipo",
                "liga" | "league" => "Liga",
                "campeonato" | "championship" => "Campeonato",
                "nacional" | "national" => "Nacional",
                "norte" | "north" => "Norte",
                "sur" | "south" => "Sur",
                "este" | "east" => "Este",
                "oeste" | "west" => "Oeste",
                "escuela" | "school" => "Escuela",
                "estadio" | "stadium" => "Estadio",
                "condado" | "county" => "Condado",
                _ => "",
            };
            let common = i == 0
                && (matches!(
                    lower.as_str(),
                    "esto"
                        | "ello"
                        | "tanto"
                        | "nacio"
                        | "nacido"
                        | "nacida"
                        | "inicio"
                        | "durante"
                        | "the"
                        | "tras"
                        | "entonces"
                        | "actualmente"
                        | "ambos"
                        | "ambas"
                        | "ademas"
                        | "finalmente"
                        | "posteriormente"
                        | "desde"
                        | "primero"
                ) || ["aría", "ería", "iría", "aron", "ieron"]
                    .iter()
                    .any(|ending| w.chars().count() >= 6 && w.ends_with(ending)));
            out.push(if common {
                lower
            } else if !category.is_empty() && w.starts_with(char::is_uppercase) {
                category.to_string()
            } else {
                folded
            });
        }
        out.join(" ")
    }
    !name_substitution(&canonical(a), &canonical(b))
}

// Only the acute accents in a multiword name may differ. Keep ñ,
// punctuation, letter case, technical expressions and all surrounding text.
fn accent_only(a: &str, b: &str) -> bool {
    if [a, b]
        .iter()
        .any(|s| s.contains(['`', '/', '@', '#', '_', '=', ':']))
    {
        return false;
    }
    fn fold(s: &str) -> String {
        s.nfc()
            .collect::<String>()
            .replace('á', "a")
            .replace('é', "e")
            .replace('í', "i")
            .replace('ó', "o")
            .replace('ú', "u")
            .replace('Á', "A")
            .replace('É', "E")
            .replace('Í', "I")
            .replace('Ó', "O")
            .replace('Ú', "U")
    }
    if fold(a) != fold(b) {
        return false;
    }
    let words = |s: &str| {
        s.nfc()
            .collect::<String>()
            .split_whitespace()
            .map(str::to_owned)
            .collect::<Vec<_>>()
    };
    let (x, y) = (words(a), words(b));
    let proper = |w: &str| {
        let w = w.trim_matches(|c: char| matches!(c, '.' | ',' | ';'));
        w.starts_with(char::is_uppercase)
            && w.chars().count() >= 3
            && w.chars().skip(1).all(char::is_lowercase)
    };
    x.len() >= 3
        && x.len() == y.len()
        && x.iter().zip(&y).enumerate().all(|(i, (l, r))| {
            l == r
                || (proper(l)
                    && proper(r)
                    && ((i > 0 && proper(&x[i - 1])) || x.get(i + 1).is_some_and(|w| proper(w))))
        })
}

fn supported_alias(a: &str, b: &str, review: &Value, out: &Value) -> bool {
    if review["review_reasons"] != json!(["name"])
        || out["fallback"] == true
        || out["answer"] != "Sí"
    {
        return false;
    }
    let high = |k: &str| out[k].as_f64().is_some_and(|z| z > 1.0);
    let votes = ["spanish", "beto", "albert"]
        .iter()
        .filter(|k| high(k))
        .count();
    if votes >= 2 && high("margin") && accent_only(a, b) {
        return true;
    }
    high("spanish")
        && high("beto")
        && high("margin")
        && (!out["albert"].is_number() || high("albert"))
        && aligned_names(a, b)
}

// A capitalized opening verb or a title can trigger the same name alert as
// a different person. Require contextual support and keep direct substitutions
// and conflicts between competing named arguments for manual review.
fn name_in_context(a: &str, b: &str, review: &Value, out: &Value) -> bool {
    if review["review_reasons"] != json!(["name"])
        || out["answer"] != "Sí"
        || out["fallback"] == true
        || !out["cosine"].as_f64().is_some_and(|c| c >= 0.938)
        || !out["margin"].as_f64().is_some_and(|m| m > 0.85)
        || changed_slot(a, b).is_some()
    {
        return false;
    }
    let votes = ["spanish", "beto", "albert"]
        .iter()
        .filter(|k| out[**k].as_f64().is_some_and(|v| v > 1.))
        .count();
    if votes < 2 {
        return false;
    }
    fn names(s: &str, other: &str) -> (usize, usize) {
        let words: Vec<_> = s
            .split_whitespace()
            .map(|w| w.trim_matches(|c: char| !c.is_alphabetic()))
            .collect();
        let mut same = 0;
        let mut different = 0;
        for (i, w) in words.iter().enumerate() {
            if w.len() < 3 || !w.starts_with(char::is_uppercase) {
                continue;
            }
            let lower = w.to_lowercase();
            if matches!(
                lower.as_str(),
                "los"
                    | "las"
                    | "una"
                    | "del"
                    | "fue"
                    | "desde"
                    | "entre"
                    | "para"
                    | "por"
                    | "con"
                    | "sin"
                    | "tras"
                    | "sobre"
                    | "pero"
                    | "esta"
                    | "este"
                    | "cuando"
                    | "the"
                    | "según"
                    | "sus"
                    | "años"
            ) {
                continue;
            }
            if other
                .split(|c: char| !c.is_alphabetic())
                .any(|t| t.to_lowercase() == lower)
            {
                same += 1
            } else if i > 0
                || ![
                    "ió", "aba", "aron", "ieron", "ía", "ado", "ada", "ría", "ando", "mente",
                ]
                .iter()
                .any(|end| lower.ends_with(end))
            {
                different += 1
            }
        }
        (same, different)
    }
    let (left, x) = names(a, b);
    let (right, y) = names(b, a);
    (x == 0 || y == 0)
        && (left + right >= 1 || (x + y <= 1 && out["cosine"].as_f64().unwrap_or(0.) > 0.965))
}

impl Bilingual<'_> {
    pub fn infer_studio(&mut self, mut query: Value) -> Result<Value> {
        if query["review_facts"] != true
            || query["language"] != "es"
            || query["mode"] != "selective"
        {
            return self.infer(query);
        }
        if !self.has_bundle()? {
            if let Some(review) = review_conflict(&query)? {
                return Ok(review);
            }
            query["review_facts"] = json!(false);
            let mut out = self.infer(query)?;
            out["compatibility"] = json!(true);
            return Ok(out);
        }
        let a = query["a"].as_str().ok_or("a")?;
        let b = query["b"].as_str().ok_or("b")?;
        if [a, b].iter().any(|s| s.trim().is_empty() || s.len() > 4096) {
            return Err("invalid text".into());
        }
        if let Some(reason) = crate::relations::difference(a, b) {
            return Ok(negative(json!({"review_reasons":[reason],"actions":[]})));
        }
        if crate::relations::equivalent(a, b) {
            return Ok(
                json!({"answer":"Sí","actions":[],"aligned_relation":true,"diagnostic_only":true}),
            );
        }
        if transposed(a, b) {
            return Ok(negative(json!({"review_reasons":["roles"],"actions":[]})));
        }
        let (x, y, changed_count) = counts(&sports_notation(a), &sports_notation(b));
        if changed_count {
            return Ok(negative(
                json!({"review_reasons":["quantity"],"actions":[]}),
            ));
        }
        let review = review_conflict(&json!({"a":x,"b":y,"review_facts":true}))?;
        if let Some(r) = review.as_ref() {
            if hard_change(&x, &y, r)
                && !(r["review_reasons"] == json!(["name"]) && aligned_names(&x, &y))
            {
                return Ok(negative(r.clone()));
            }
        }
        if review.is_none() {
            // Equivalent orthographic variants can be compared directly after
            // the protected literal, number and role checks have passed.
            if x == y && a != b && !x.is_empty() {
                self.load_comparator()?;
                let mut out = self.panel(&x, &y, false)?;
                out["notation"] = json!(true);
                return Ok(out);
            }
            // The narrative classifier remains experimental. Only the host
            // process can opt in. No message field or model can enable it.
            let narrative = query["contrast_review"] != true
                && std::env::var_os("DEM_NX_NARRATIVE").is_some_and(|v| v == "1");
            if let Some(out) = self.symmetric(a, b, narrative, query["contrast_review"] != true)? {
                if !self.resident_models().contains(&"pair"){crate::router41::deferred();}
                return Ok(out);
            }
        }
        self.prepare_comparator(&query)?;
        let mut out = self.panel(a, b, review.is_some())?;
        if review.is_none() {
            crate::calibration25::calibrate(a, b, &mut out);
        }
        if let Some(review) = review {
            if name_in_context(a, b, &review, &out) {
                out["context_name"] = json!(true);
                return Ok(out);
            }
            if supported_alias(a, b, &review, &out) {
                out["aligned_names"] = json!(true);
                return Ok(out);
            }
            if review["review_reasons"] == json!(["name"])
                && out["answer"] == "Sí"
                && out["fallback"] != true
                && changed_slot(a, b).is_none()
                && out["cosine"].as_f64().is_some_and(|v| v > 0.955)
                && out["margin"].as_f64().is_some_and(|v| v > 1.)
                && ["spanish", "beto", "albert"]
                    .iter()
                    .filter(|&&k| out[k].as_f64().is_some_and(|v| v > 1.))
                    .count()
                    >= 2
                && self.translated_names(a, b)
            {
                out["aligned_names"] = json!(true);
                out["attempted"] = json!(true);
                return Ok(out);
            }
            if factual_negative(&review, &out) {
                out["review_reasons"] = review["review_reasons"].clone();
                out["semantic_difference"] = json!(true);
                out["panel_difference"] = json!(true);
                return Ok(out);
            }
            // Never affirm with unresolved facts. Two negative votes and a
            // sufficiently negative pooled margin are needed beyond exact changes.
            if out["fallback"] == true
                || out["negative_votes"].as_u64().unwrap_or(0) < 2
                || !out["margin"].as_f64().is_some_and(|z| z <= -0.65)
            {
                return Ok(review);
            }
            out["review_reasons"] = review["review_reasons"].clone();
            out["panel_difference"] = json!(true);
        }
        Ok(out)
    }
}
