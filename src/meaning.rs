//! Recuperación local. Los vectores comparan palabras, nunca conceden permisos.
use crate::intent::normalize;
use rusqlite::Connection;
use std::{fs, sync::OnceLock};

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
        "Model2Vec local + FTS5"
    } else {
        "FTS5 y ortografía local"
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
    const COMMON: &str = "dem del los las por para con una unos unas este esta eso ese esa esos esas esto estos estas algo que cual cuales cuando donde como quien desde hasta sobre entre hay mas muy sin son era fue sea ser han hemos todo todos tengo tiene dicho haga tal vez bien gracias antes favor porfa quiero querria necesito puedes puede podrias seria dime cuentame saber sabes recuerdas recordar recuerda recuerdame hablamos habiamos acerca respecto tema retoma volvamos continua sigue ahora hacer hazlo solo usuario objetivo respuesta respondida memoria proyecto decision anote notas datos local done waiting partial failed modelo anteriormente peticion aclaracion";
    (3..32).contains(&s.len()) && !COMMON.split_ascii_whitespace().any(|word| word == s)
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

pub fn topic(query: &[String], goal: &str) -> f32 {
    let words = terms(goal);
    let candidates: Vec<_> = words.iter().map(|w| (w, vector(w))).collect();
    let mut score = 0.0;
    for q in query {
        let v = vector(q);
        let best = candidates
            .iter()
            .map(|(w, u)| similarity(q, v.as_ref(), w, u.as_ref()))
            .fold(0.0f32, f32::max);
        score += best;
    }
    score / query.len().max(1) as f32
}

// SQLite solo expone términos del índice depurado del proyecto abierto.
// No se guarda otro historial. El límite acota el coste en teléfonos.
pub fn expand(c: &Connection, words: &[String]) -> rusqlite::Result<Vec<String>> {
    let mut query: Vec<_> = words
        .iter()
        .filter(|s| letters(s))
        .take(5)
        .map(|s| (s, vector(s), 0.0, String::new()))
        .collect();
    if query.is_empty() {
        return Ok(Vec::new());
    }
    c.execute_batch(
        "CREATE VIRTUAL TABLE IF NOT EXISTS temp.term_vocab USING fts5vocab(main, recall, 'row')",
    )?;
    let mut stmt = c.prepare("SELECT term FROM temp.term_vocab LIMIT 8192")?;
    let mut rows = stmt.query([])?;
    while let Some(row) = rows.next()? {
        let candidate: String = row.get(0)?;
        if !letters(&candidate) || !useful(&candidate) {
            continue;
        }
        let vec = vector(&candidate);
        for (q, v, best, found) in &mut query {
            let score = similarity(q, v.as_ref(), &candidate, vec.as_ref());
            if score >= 0.415 && score > *best {
                *best = score;
                found.clone_from(&candidate);
            }
        }
    }
    Ok(query
        .into_iter()
        .filter(|(_, _, _, s)| !s.is_empty() && !words.contains(s))
        .map(|(_, _, _, s)| s)
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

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
