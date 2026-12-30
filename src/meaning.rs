//! Recuperación local. Los vectores comparan palabras, nunca conceden permisos.
use crate::{intent::normalize, memory::Pin};
use rusqlite::Connection;
use std::{collections::HashMap, fs, sync::OnceLock};

const WIDTH: usize = 256;
const RECORD: usize = 32 + WIDTH / 2;
const COUNT: usize = 177029;
const SIZE: usize = 16 + RECORD * COUNT;
type Vector = [f32; WIDTH];

fn vocabulary() -> Option<&'static [u8]> {
    static DATA: OnceLock<Option<Vec<u8>>> = OnceLock::new();
    DATA.get_or_init(|| {
        let path = std::env::current_exe()
            .ok()?
            .with_file_name("dem-idioma.dmv");
        let meta = fs::metadata(&path).ok()?;
        if !meta.is_file() || meta.len() != SIZE as u64 {
            return None;
        }
        let data = fs::read(path).ok()?;
        (data.len() == SIZE
            && &data[..8] == b"DEMVEC01"
            && data[8..12] == (COUNT as u32).to_le_bytes()
            && data[12..16] == (WIDTH as u32).to_le_bytes())
        .then_some(data)
    })
    .as_deref()
    .map(|v| &v[16..])
}

pub fn label() -> &'static str {
    if vocabulary().is_some() {
        "Model2Vec local + conceptos + FTS5"
    } else {
        "Conceptos, FTS5 y ortografía local"
    }
}

fn lookup(data: &[u8], word: &str) -> Option<Vector> {
    let mut key = [0; 32];
    key.get_mut(..word.len())?.copy_from_slice(word.as_bytes());
    let (mut left, mut right) = (0, data.len() / RECORD);
    while left < right {
        let i = (left + right) / 2;
        let row = &data[i * RECORD..(i + 1) * RECORD];
        match row[..32].cmp(&key) {
            std::cmp::Ordering::Less => left = i + 1,
            std::cmp::Ordering::Greater => right = i,
            std::cmp::Ordering::Equal => {
                let mut vector = [0.0; WIDTH];
                let mut norm = 0.0;
                for (v, packed) in vector.as_chunks_mut::<2>().0.iter_mut().zip(&row[32..]) {
                    v[0] = (packed & 15) as f32 - 8.0;
                    v[1] = (packed >> 4) as f32 - 8.0;
                    norm += v[0] * v[0] + v[1] * v[1];
                }
                if norm == 0.0 {
                    return None;
                }
                let scale = 1.0 / norm.sqrt();
                for x in &mut vector {
                    *x *= scale;
                }
                return Some(vector);
            }
        }
    }
    None
}

fn vector(word: &str) -> Option<Vector> {
    let data = vocabulary()?;
    lookup(data, word).or_else(|| {
        ["s", "es"]
            .iter()
            .filter_map(|s| word.strip_suffix(s))
            .filter(|stem| stem.len() >= 4)
            .find_map(|stem| lookup(data, stem))
    })
}

// Un solo cambio o dos teclas contiguas invertidas. No corregir rutas ni cifras.
pub fn near(a: &str, b: &str) -> bool {
    let (a, b) = if a.len() > b.len() { (b, a) } else { (a, b) };
    if a.len() < 5 || b.len() - a.len() > 1 || !letters(a) || !letters(b) {
        return false;
    }
    let (a, b) = (a.as_bytes(), b.as_bytes());
    let i = a.iter().zip(b).take_while(|(x, y)| x == y).count();
    if a.len() < b.len() {
        return a[i..] == b[i + 1..];
    }
    i < a.len()
        && (a[i + 1..] == b[i + 1..]
            || (i + 1 < a.len()
                && a[i] == b[i + 1]
                && a[i + 1] == b[i]
                && a[i + 2..] == b[i + 2..]))
}

pub fn swapped(a: &str, b: &str) -> bool {
    a.len() == b.len()
        && near(a, b)
        && a.bytes().zip(b.bytes()).filter(|(x, y)| x != y).count() == 2
}

fn letters(s: &str) -> bool {
    s.bytes().all(|b| b.is_ascii_lowercase())
}

fn useful(s: &str) -> bool {
    const COMMON: &str = "acerca aclaracion acordamos ahora algo anote anteriormente antes aquel aquella aquello asi bien como con contaste conte continua cual cuales cuando cuentame datos decision del dem desde dicho dijimos dime donde done entre era esa esas ese eso esos esta estas este esto estos failed favor fue gracias guardaste habiamos hablado hablamos hacer haga han hasta hay hazlo hemos hicimos las local los mas memoria mencionaste modelo muy necesito notas objetivo para partial pedi pendiente peticion podrias por porfa proyecto puede puedes que querria quien quiero recordar recuerda recuerdame recuerdas recuerdo respecto respondida respuesta retoma saber sabes sea ser seria sigue sin sobre solo son tal tema tengo tiene todo todos una unas unos usuario vez volvamos waiting";
    matches!(s, "ui" | "pc" | "ia" | "js")
        || (3..32).contains(&s.len()) && !COMMON.split_ascii_whitespace().any(|word| word == s)
}

pub fn terms(text: &str) -> Vec<String> {
    let mut words = Vec::new();
    for w in normalize(text).split(|c: char| !c.is_alphanumeric()) {
        if useful(w) && !words.iter().any(|s| s == w) {
            words.push(w.to_owned());
            if words.len() == 14 {
                break;
            }
        }
    }
    words
}

fn similarity(a: &str, av: Option<&Vector>, b: &str, bv: Option<&Vector>) -> f32 {
    if a == b {
        return 1.0;
    }
    if near(a, b) && (av.is_none() || bv.is_none()) {
        return 0.90;
    }
    match (av, bv) {
        (Some(x), Some(y)) => x.iter().zip(y).map(|(i, j)| i * j).sum(),
        _ => 0.0,
    }
}

// El vocabulario contiene relaciones entre términos, nunca texto de conversaciones.
#[derive(Clone, Copy)]
struct Family {
    direct: &'static str,
    ambiguous: &'static str,
    cues: &'static str,
    exclude: &'static str,
}

fn families() -> &'static HashMap<&'static str, Family> {
    static FAMILIES: OnceLock<HashMap<&str, Family>> = OnceLock::new();
    FAMILIES.get_or_init(|| {
        let mut entries = HashMap::new();
        for row in include_str!("conceptos.txt").lines() {
            if row.starts_with('#') || row.trim().is_empty() {
                continue;
            }
            let mut parts = row.split('|');
            let family = Family {
                direct: parts.next().unwrap_or_default(),
                ambiguous: parts.next().unwrap_or_default(),
                cues: parts.next().unwrap_or_default(),
                exclude: parts.next().unwrap_or_default(),
            };
            for word in family
                .direct
                .split_whitespace()
                .chain(family.ambiguous.split_whitespace())
            {
                entries.insert(word, family);
            }
        }
        entries
    })
}

fn contains(list: &str, word: &str) -> bool {
    list.split_whitespace().any(|s| s == word)
}

fn overlaps(list: &str, words: &[&str]) -> bool {
    list.split_whitespace().any(|w| words.contains(&w))
}

struct Term<'a> {
    key: &'a str,
    forms: Vec<&'static str>,
    family: Option<Family>,
    weak: bool,
    has_cue: bool,
    related: Option<String>,
}

impl<'a> Term<'a> {
    fn new(key: &'a str, words: &[&str], resume: bool) -> Self {
        let family = families().get(key).copied();
        let mut forms = Vec::new();
        let mut weak = false;
        let mut has_cue = false;
        if let Some(f) = family {
            weak = contains(f.ambiguous, key);
            has_cue = overlaps(f.cues, words);
            // Una palabra ambigua suelta da pistas para recordar, no para reanudar.
            if !overlaps(f.exclude, words) && (!weak || has_cue || !resume) {
                forms.extend(f.direct.split_whitespace());
                if !resume || has_cue {
                    forms.extend(f.ambiguous.split_whitespace());
                }
                forms.retain(|w| *w != key);
            }
        }
        Self {
            key,
            forms,
            family,
            weak,
            has_cue,
            related: None,
        }
    }

    fn expression(&self) -> String {
        std::iter::once(self.key)
            .chain(self.forms.iter().copied())
            .chain(self.related.as_deref())
            .map(|s| format!("\"{s}\""))
            .collect::<Vec<_>>()
            .join(" OR ")
    }

    fn weight(&self, words: &[&str]) -> usize {
        if words.contains(&self.key) {
            return 100;
        }
        if let Some(f) = self.family {
            if overlaps(f.exclude, words) {
                return 0;
            }
            if self.forms.iter().any(|w| words.contains(w)) {
                return if self.weak || overlaps(f.ambiguous, words) {
                    72
                } else {
                    88
                };
            }
        }
        if self.related.as_deref().is_some_and(|w| words.contains(&w)) {
            return 60;
        }
        0
    }
}

fn build(words: &[String], resume: bool) -> Vec<Term<'_>> {
    let parts: Vec<&str> = words.iter().map(String::as_str).collect();
    parts.iter().map(|w| Term::new(w, &parts, resume)).collect()
}

pub const MIN_SCORE: f32 = 0.415;

pub fn topic(query: &[String], goal: &str) -> f32 {
    let words = terms(goal);
    let parts: Vec<_> = words.iter().map(String::as_str).collect();
    let mut score = 0.0;
    for term in build(query, true) {
        let weight = term.weight(&parts);
        if weight > 0 {
            score += weight as f32 / 100.0;
            continue;
        }
        if term.weak || term.family.is_some_and(|f| overlaps(f.exclude, &parts)) {
            return 0.0;
        }
        let v = vector(term.key);
        let best = parts
            .iter()
            .filter(|w| {
                !families()
                    .get(**w)
                    .is_some_and(|f| contains(f.ambiguous, w))
            })
            .map(|w| similarity(term.key, v.as_ref(), w, vector(w).as_ref()))
            .fold(0.0f32, f32::max);
        // Un sustantivo coincidente no debe anular otro dato contradictorio.
        if best < MIN_SCORE {
            return 0.0;
        }
        score += best;
    }
    score / query.len().max(1) as f32
}

// Solo los términos sin coincidencias necesitan recorrer el léxico del proyecto.
// Las búsquedas directas y el vocabulario se resuelven en todo el índice FTS.
fn expand(c: &Connection, terms: &mut [Term<'_>], pins: &[Pin]) -> rusqlite::Result<()> {
    let mut exists =
        c.prepare("SELECT EXISTS(SELECT 1 FROM recall WHERE recall MATCH ? LIMIT 1)")?;
    let mut missing = Vec::new();
    for term in terms {
        if !letters(term.key) || term.weak || term.family.is_some() && term.forms.is_empty() {
            continue;
        }
        if !exists.query_row([term.expression()], |r| r.get::<_, bool>(0))? {
            let v = vector(term.key);
            missing.push((term, v, 0.0));
        }
        if missing.len() == 5 {
            break;
        }
    }
    if missing.is_empty() {
        return Ok(());
    }
    let mut consider = |candidate: &str| {
        if !letters(candidate) || !useful(candidate) {
            return;
        }
        let v = vector(candidate);
        for (term, av, best) in &mut missing {
            let score = similarity(term.key, av.as_ref(), candidate, v.as_ref());
            if score >= MIN_SCORE && score > *best {
                *best = score;
                term.related = Some(candidate.to_owned());
            }
        }
    };
    for pin in pins {
        for word in normalize(&pin.text).split_whitespace() {
            consider(word);
        }
    }
    c.execute_batch(
        "CREATE VIRTUAL TABLE IF NOT EXISTS temp.term_vocab USING fts5vocab(main, recall, 'row')",
    )?;
    let mut stmt = c.prepare("SELECT term FROM temp.term_vocab LIMIT 8192")?;
    let mut rows = stmt.query([])?;
    while let Some(row) = rows.next()? {
        let candidate: String = row.get(0)?;
        consider(&candidate);
    }
    Ok(())
}

fn rank(query: &[Term<'_>], text: &str) -> usize {
    let normalized = normalize(text);
    let words: Vec<_> = normalized.split(|c: char| !c.is_alphanumeric()).collect();
    let weights: Vec<_> = query.iter().map(|t| t.weight(&words)).collect();
    let matched = weights.iter().filter(|w| **w > 0).count();
    // «Clave de acceso» permite encontrar «contraseña», pero compartir
    // únicamente la palabra «clave» con «clave de sol» no basta.
    let uncertain = query
        .iter()
        .zip(&weights)
        .any(|(t, w)| t.weak && *w > 0 && (!t.has_cue || *w == 100));
    if query.len() > 1 && matched == 1 && uncertain {
        return 0;
    }
    matched * 2000 + weights.iter().sum::<usize>()
}

pub fn search(c: &Connection, text: &str, pins: &[Pin]) -> rusqlite::Result<Vec<(i64, String)>> {
    let mut words = terms(text);
    if words.is_empty() {
        words = normalize(text)
            .split(|c: char| !c.is_alphanumeric())
            .filter(|w| (3..=48).contains(&w.len()))
            .take(14)
            .map(str::to_owned)
            .collect();
    }
    if words.is_empty() {
        return Ok(Vec::new());
    }
    let mut query = build(&words, false);
    // Incluso si SQLite no ofrece fts5vocab, la búsqueda literal sigue disponible.
    let _ = expand(c, &mut query, pins);
    let mut results = Vec::new();
    for pin in pins {
        results.push((rank(&query, &pin.text), -pin.id, pin.text.clone()));
    }
    let clauses: Vec<_> = query
        .iter()
        .map(|term| format!("({})", term.expression()))
        .collect();
    let mut q = c.prepare("SELECT rowid, snippet(recall,0,'','',' … ',56) FROM recall WHERE recall MATCH ? ORDER BY bm25(recall),rowid DESC LIMIT 32")?;
    // La consulta conjunta rescata combinaciones raras aunque un término sea muy común.
    let mut seen = std::collections::HashSet::new();
    for op in if clauses.len() > 1 {
        &[" AND ", " OR "][..]
    } else {
        &[" OR "][..]
    } {
        let mut rows = q.query([clauses.join(op)])?;
        while let Some(row) = rows.next()? {
            let id = row.get(0)?;
            if seen.insert(id) {
                let snippet: String = row.get(1)?;
                results.push((rank(&query, &snippet), id, snippet));
            }
        }
    }
    let complete = query.len() * 2000;
    let cutoff = if results.iter().any(|(score, _, _)| *score >= complete) {
        complete
    } else {
        1
    };
    results.retain(|(score, _, _)| *score >= cutoff);
    results.sort_by_key(|(score, _, _)| std::cmp::Reverse(*score));
    Ok(results
        .into_iter()
        .take(8)
        .map(|(_, id, text)| (id, text))
        .collect())
}

// Stable concept identifiers use the same ambiguity rules as task resumption.
pub(crate) fn concepts(prompt: &str) -> std::collections::BTreeSet<String> {
    let words = terms(prompt);
    build(&words, true)
        .iter()
        .filter(|t| !t.weak || t.has_cue)
        .map(|t| crate::projects::hash(t.forms.first().copied().unwrap_or(t.key)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn glossary_is_unambiguous() {
        let mut seen = std::collections::HashSet::new();
        for line in include_str!("conceptos.txt")
            .lines()
            .filter(|line| !line.starts_with('#'))
        {
            let parts: Vec<_> = line.split('|').collect();
            assert!(matches!(parts.len(), 1 | 4));
            for key in parts.iter().take(2).flat_map(|s| s.split_whitespace()) {
                assert!(letters(key) && seen.insert(key), "{key}");
            }
        }
        assert_eq!(seen.len(), families().len());
    }

    #[test]
    fn context_beats_word_overlap() {
        let q = terms("control de gastos");
        assert_eq!(rank(&build(&q, false), "botón de volumen"), 0);
        let access = terms("clave de acceso");
        assert!(rank(&build(&access, false), "contraseña") > 0);
        assert_eq!(rank(&build(&access, false), "clave de sol"), 0);
        assert_eq!(topic(&terms("control"), "cambiar un botón"), 0.0);
        assert_eq!(topic(&terms("clave de sol"), "contraseña olvidada"), 0.0);
        assert!(topic(&terms("directorio azul"), "carpeta azul") > 0.7);
        assert_eq!(topic(&terms("directorio azul"), "carpeta roja"), 0.0);
        assert_eq!(rank(&build(&terms("mar"), false), "martes"), 0);
    }

    #[test]
    fn spelling_is_bounded() {
        assert!(near("presupuetso", "presupuesto"));
        assert!(swapped("adelatne", "adelante"));
        assert!(!swapped("adelanto", "adelante"));
        assert!(near("adelante", "adelane"));
        assert!(!near("maria1", "maria2"));
        assert!(!near("hola", "ola"));
        assert!(!near("paleta", "pelota"));
    }

    #[test]
    fn words_and_vectors() {
        assert_eq!(terms("¿Qué recuerdas sobre el MÉDICO?"), vec!["medico"]);
        let mut data = [0; RECORD];
        data[..3].copy_from_slice(b"sol");
        data[32..].fill(0x88);
        data[32] = 0x4b;
        let v = lookup(&data, "sol").unwrap();
        assert!((v[0] - 0.6).abs() < 0.0001 && (v[1] + 0.8).abs() < 0.0001);
        assert!(lookup(&data, "otra").is_none());
    }
}

// Time window applies before truncation. Only live FTS entries joined to
// their source record are eligible; stale pins are never reconstructed.
pub fn timeline41(db:&Connection,topic:&str,now:u64,days:u32)->rusqlite::Result<serde_json::Value>{
 use serde_json::json;
 let since=now.saturating_sub(u64::from(days)*86400);
 let tokens=terms(topic);
 if tokens.is_empty(){return Ok(json!({"events":[],"abstain":true}))}
 let mut q=build(&tokens,false);
 let _=expand(db,&mut q,&[]);
 let clause=q.iter().map(|t|format!("({})",t.expression())).collect::<Vec<_>>().join(" OR ");
 let mut stmt=db.prepare("SELECT recall.rowid, snippet(recall,0,'','',' … ',48),json_extract(r.data,'$.created'),json_extract(r.data,'$.status')
 FROM recall JOIN runs r ON r.seq=recall.rowid WHERE recall MATCH ?1 AND json_extract(r.data,'$.created') BETWEEN ?2 AND ?3 ORDER BY bm25(recall),recall.rowid DESC LIMIT 96")?;
 let mut rows=stmt.query(rusqlite::params![clause,since,now])?;
 let mut items=Vec::new();
 while let Some(row)=rows.next()? {
   let (id,s,t,status):(i64,String,u64,String)=(row.get(0)?,row.get(1)?,row.get(2)?,row.get(3)?);
   let quality=rank(&q,&s);
   if quality>0 && !crate::memory::sensitive(&s){items.push((id,s,t,status,quality,items.len()));}
 }
 // Reciprocal-rank fusion over lexical, semantic and temporal ranks.
 items.sort_by_key(|r|std::cmp::Reverse((r.4,r.2,r.0)));
 let mut fused=items.iter().enumerate().map(|(i,r)|{
    let age=items.iter().filter(|v|(v.2,v.0)>(r.2,r.0)).count();
    let score=1./(60.+r.5 as f64)+1./(60.+i as f64)+1./(60.+age as f64);
    (score,r)
 }).collect::<Vec<_>>();
 fused.sort_by(|a,b|b.0.total_cmp(&a.0));fused.truncate(8);
 fused.sort_by_key(|(_,r)|(r.2,r.0));
 let events=fused.iter().map(|(_,r)|json!({"seq":r.0,"created":r.2,"status":r.3,"summary":r.1})).collect::<Vec<_>>();
 Ok(json!({"from":since,"through":now,"abstain":events.is_empty(),"events":events}))
}
#[cfg(test)]
mod temporal_tests{
 use super::*;
 #[test] fn filters_before_ranking(){
 let c=Connection::open_in_memory().unwrap();
 c.execute_batch("CREATE TABLE runs(seq INTEGER PRIMARY KEY,data TEXT);CREATE VIRTUAL TABLE recall USING fts5(summary);").unwrap();
 for (i,t) in [1,120000,150000,300000].iter().enumerate(){
 c.execute("INSERT INTO runs VALUES (?,?)",rusqlite::params![i+1,serde_json::json!({"created":t,"status":"done"}).to_string()]).unwrap();
 c.execute("INSERT INTO recall(rowid,summary) VALUES (?,'proyecto violeta')",[i+1]).unwrap();
 }
 let v=timeline41(&c,"violeta",200000,1).unwrap();
 assert_eq!(v["events"].as_array().unwrap().len(),2);
 assert_eq!(v["events"][0]["seq"],2);assert_eq!(v["events"][1]["seq"],3);
 assert_eq!(timeline41(&c,"inexistente",200000,1).unwrap()["abstain"],true);
 }
}
