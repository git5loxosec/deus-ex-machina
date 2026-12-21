//! Biblioteca privada por proyecto. Consultas reproducibles sin herramientas de ejecución.
use crate::{
    defense,
    intent::normalize,
    memory::{clean, clip, now, sensitive, Memory},
    presence::Presence,
    study_rust::{self as rust, Chapter},
};
use anyhow::{ensure, Context, Result};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

pub fn open(m: &Memory) -> Result<Connection> {
    let c = m.db()?;
    c.execute_batch("
    CREATE TABLE IF NOT EXISTS study_docs(
        id INTEGER PRIMARY KEY AUTOINCREMENT,title TEXT NOT NULL,kind TEXT NOT NULL,sha TEXT NOT NULL,
        pages INTEGER NOT NULL,parts INTEGER NOT NULL,checked INTEGER NOT NULL,url TEXT UNIQUE,
        etag TEXT NOT NULL,saved INTEGER NOT NULL DEFAULT 0);
    CREATE UNIQUE INDEX IF NOT EXISTS study_hash ON study_docs(sha) WHERE url IS NULL;
    CREATE TABLE IF NOT EXISTS study_parts(id INTEGER PRIMARY KEY,doc INTEGER NOT NULL,page INTEGER NOT NULL,body TEXT NOT NULL);
    CREATE INDEX IF NOT EXISTS study_by_doc ON study_parts(doc);
    CREATE VIRTUAL TABLE IF NOT EXISTS study_fts USING fts5(body,content='study_parts',content_rowid='id',tokenize='unicode61 remove_diacritics 2');
    CREATE TABLE IF NOT EXISTS study_shelves(id INTEGER PRIMARY KEY AUTOINCREMENT,root TEXT NOT NULL UNIQUE);
    CREATE TABLE IF NOT EXISTS study_paths(shelf INTEGER NOT NULL,path TEXT NOT NULL,size INTEGER NOT NULL,stamp TEXT NOT NULL,doc INTEGER NOT NULL,PRIMARY KEY(shelf,path));
    CREATE INDEX IF NOT EXISTS study_location ON study_paths(doc);
    CREATE TABLE IF NOT EXISTS study_questions(q TEXT PRIMARY KEY,checked INTEGER NOT NULL,pending INTEGER NOT NULL,reason TEXT NOT NULL);
    CREATE TABLE IF NOT EXISTS study_used(q TEXT NOT NULL,doc INTEGER NOT NULL,PRIMARY KEY(q,doc));
    CREATE INDEX IF NOT EXISTS study_used_docs ON study_used(doc);
    CREATE TABLE IF NOT EXISTS study_extracts(q TEXT PRIMARY KEY,digest TEXT NOT NULL,body TEXT NOT NULL);
    CREATE TRIGGER IF NOT EXISTS expire_extract AFTER DELETE ON study_used BEGIN
        DELETE FROM study_extracts WHERE q=old.q AND NOT EXISTS(SELECT 1 FROM study_docs WHERE id=old.doc); END;
    CREATE TABLE IF NOT EXISTS study_notes(q TEXT PRIMARY KEY,digest TEXT NOT NULL,answer TEXT NOT NULL);
    CREATE TRIGGER IF NOT EXISTS part_in AFTER INSERT ON study_parts BEGIN
        INSERT INTO study_fts(rowid,body) VALUES(new.id,new.body); END;
    CREATE TRIGGER IF NOT EXISTS part_out AFTER DELETE ON study_parts BEGIN
        INSERT INTO study_fts(study_fts,rowid,body) VALUES('delete',old.id,old.body); END;
    CREATE TRIGGER IF NOT EXISTS docs_out AFTER DELETE ON study_docs BEGIN
        DELETE FROM study_parts WHERE doc=old.id;
        DELETE FROM study_paths WHERE doc=old.id;
        DELETE FROM study_notes WHERE q IN(SELECT q FROM study_used WHERE doc=old.id);
        UPDATE study_questions SET pending=1,reason='Volver a contrastar tras retirar o actualizar una fuente' WHERE q IN(SELECT q FROM study_used WHERE doc=old.id);
        DELETE FROM study_used WHERE doc=old.id; END;
    CREATE TRIGGER IF NOT EXISTS shelf_out AFTER DELETE ON study_shelves BEGIN
        UPDATE study_docs SET saved=1 WHERE id IN(SELECT doc FROM study_paths WHERE shelf=old.id);
        DELETE FROM study_paths WHERE shelf=old.id; END;")?;
    Ok(c)
}

pub fn store(
    tx: &Connection,
    title: &str,
    kind: &str,
    digest: &str,
    body: &str,
    official: Option<(&str, &str)>,
) -> Result<(i64, usize, usize)> {
    ensure!(!body.contains('\0'), "Texto binario no compatible.");
    let (url, etag) = official.map_or((None, ""), |(url, e)| (Some(url), e));
    tx.execute("INSERT INTO study_docs(title,kind,sha,pages,parts,checked,url,etag) VALUES(?,?,?,0,0,?,?,?)",params![title,kind,digest,now(),url,etag])?;
    let doc = tx.last_insert_rowid();
    let mut insert = tx.prepare("INSERT INTO study_parts(doc,page,body) VALUES(?,?,?)")?;
    let (mut pages, mut parts) = (0, 0);
    for (index, raw) in body.split_terminator('\x0c').enumerate() {
        let page = index + 1;
        ensure!(
            page <= 10000,
            "Divide el libro en volúmenes de hasta 10 000 páginas."
        );
        let raw = raw.trim();
        let mut start = 0;
        while start < raw.len() {
            let bound = raw.floor_char_boundary((start + 1450).min(raw.len()));
            let mut end = bound;
            if bound < raw.len() {
                let window = &raw[start..bound];
                if let Some(i) = window
                    .rfind('\n')
                    .filter(|i| *i > 760)
                    .or_else(|| window.rfind(char::is_whitespace).filter(|i| *i > 720))
                {
                    end = start + i
                }
            }
            let part = clean(&raw[start..end])
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ");
            if part.chars().any(char::is_alphanumeric) {
                parts += 1;
                ensure!(parts <= 25000, "Demasiados fragmentos. Divide el libro.");
                let location = if matches!(kind, "pdf" | "epub") {
                    page
                } else {
                    parts
                };
                insert.execute(params![doc, location, part])?;
            }
            if end == raw.len() {
                break;
            }
            // Solapamiento para encontrar expresiones cortadas entre dos pasajes.
            let tail = raw.ceil_char_boundary(end.saturating_sub(135));
            start = raw[tail..end]
                .find(char::is_whitespace)
                .map_or(end, |i| tail + i);
        }
        pages = page;
    }
    ensure!(
        parts > 0,
        "No encontré texto legible. Un PDF escaneado requiere OCR antes de estudiarlo."
    );
    if !matches!(kind, "pdf" | "epub") {
        pages = parts
    }
    tx.execute(
        "UPDATE study_docs SET pages=?,parts=? WHERE id=?",
        params![pages, parts, doc],
    )?;
    Ok((doc, pages, parts))
}

pub fn remove(m: &Memory, id: i64) -> Result<()> {
    let db = open(m)?;
    db.execute_batch("PRAGMA secure_delete=ON;")?;
    ensure!(
        db.execute("DELETE FROM study_docs WHERE id=?", [id])? > 0,
        "No se encontró la fuente."
    );
    Ok(())
}
pub fn set_online(m: &Memory, enabled: bool) -> Result<()> {
    m.db()?.execute(
        "INSERT OR REPLACE INTO prefs(key,value) VALUES('study_online',?)",
        [if enabled { "yes" } else { "no" }],
    )?;
    Ok(())
}
fn online(db: &Connection) -> Result<bool> {
    if crate::router::local_only() {
        return Ok(false);
    }
    Ok(db.query_row(
        "SELECT COALESCE((SELECT value FROM prefs WHERE key='study_online'),'yes') != 'no'",
        [],
        |r| r.get(0),
    )?)
}
pub fn set_context(m: &Memory, enabled: bool) -> Result<()> {
    open(m)?.execute(
        "INSERT OR REPLACE INTO prefs(key,value) VALUES('study_context',?)",
        [if enabled { "yes" } else { "no" }],
    )?;
    Ok(())
}
fn connected(db: &Connection) -> Result<bool> {
    Ok(db.query_row(
        "SELECT EXISTS(SELECT 1 FROM prefs WHERE key='study_context' AND value='yes')",
        [],
        |r| r.get(0),
    )?)
}

// El planificador recibe solo lecturas con citas cotejadas si el usuario ha activado la opción.
pub fn task_context(m: &Memory, task: &str) -> Result<Vec<Value>> {
    let db = m.db()?;
    if !connected(&db)? {
        return Ok(vec![]);
    }
    let mut st = db.prepare(
        "SELECT n.q,n.answer FROM study_notes n JOIN study_questions qs USING(q)
        WHERE qs.pending=0 AND NOT EXISTS(SELECT 1 FROM study_used u JOIN study_docs d ON d.id=u.doc
          WHERE u.q=n.q AND d.url IS NOT NULL AND d.checked NOT BETWEEN ? AND ?)
        ORDER BY qs.checked DESC LIMIT 300",
    )?;
    let mut ranked = vec![];
    let normalized = normalize(task);
    let terms: std::collections::HashSet<_> = normalized.split_whitespace().collect();
    for row in st.query_map(params![now().saturating_sub(rust::TTL), now()], |r| {
        Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
    })? {
        let (q, answer) = row?;
        let groups = groups(&q);
        let hits = groups
            .iter()
            .filter(|g| g.iter().any(|t| t.len() > 2 && terms.contains(t.as_str())))
            .count();
        if hits == 0 || hits * 2 < groups.len() {
            continue;
        }
        let sources = db
            .prepare(
                "SELECT title,url FROM study_used JOIN study_docs ON doc=id WHERE q=? ORDER BY id",
            )?
            .query_map([&q], |r| {
                Ok(json!({"titulo":r.get::<_,String>(0)?,"url":r.get::<_,Option<String>>(1)?}))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        ranked.push((
            hits,
            json!({"pregunta":q,"lectura":clip(&answer,1200),"fuentes":sources}),
        ));
    }
    ranked.sort_by_key(|(hits, _)| std::cmp::Reverse(*hits));
    Ok(ranked.into_iter().take(2).map(|(_, v)| v).collect())
}
pub fn catalog(m: &Memory) -> Result<Value> {
    let db = open(m)?;
    let docs=db.prepare("SELECT id,title,kind,pages,parts,checked,url,substr(sha,1,12) FROM study_docs ORDER BY id DESC")?.query_map([],|row|{
        Ok(json!({"id":row.get::<_,i64>(0)?,"title":row.get::<_,String>(1)?,"kind":row.get::<_,String>(2)?,"pages":row.get::<_,i64>(3)?,"parts":row.get::<_,i64>(4)?,"checked":row.get::<_,u64>(5)?,"url":row.get::<_,Option<String>>(6)?,"hash":row.get::<_,String>(7)?}))
    })?.collect::<rusqlite::Result<Vec<_>>>()?;
    let questions=db.prepare("SELECT q,pending,reason FROM study_questions ORDER BY pending DESC,checked DESC,rowid DESC LIMIT 60")?.query_map([],|r|Ok(json!({"q":r.get::<_,String>(0)?,"pending":r.get::<_,bool>(1)?,"reason":r.get::<_,String>(2)?})))?.collect::<rusqlite::Result<Vec<_>>>()?;
    let gaps = db.query_row(
        "SELECT COUNT(*) FROM study_questions WHERE pending=1",
        [],
        |r| r.get::<_, i64>(0),
    )?;
    Ok(
        json!({"docs":docs,"questions":questions,"online":online(&db)?,"context":connected(&db)?,"pending":gaps}),
    )
}
pub fn catalog_text(m: &Memory) -> Result<String> {
    let v = catalog(m)?;
    let mut out = vec![format!(
        "Biblioteca · {} pendientes · consulta oficial {}",
        v["pending"],
        if v["online"] == true {
            "activa"
        } else {
            "desactivada"
        }
    )];
    out.push(format!(
        "Lecturas en tareas de IA · {}",
        if v["context"] == true {
            "activadas"
        } else {
            "desactivadas"
        }
    ));
    for d in v["docs"].as_array().into_iter().flatten() {
        out.push(format!(
            "#{} · {} · {} · {} fragmentos",
            d["id"],
            d["title"].as_str().unwrap_or(""),
            d["kind"].as_str().unwrap_or(""),
            d["parts"]
        ));
    }
    for q in v["questions"].as_array().into_iter().flatten().take(12) {
        out.push(format!(
            "{} · {}",
            q["q"].as_str().unwrap_or(""),
            q["reason"].as_str().unwrap_or("")
        ));
    }
    Ok(out.join("\n"))
}

fn scoped_consultation(raw: &str) -> Option<&str> {
    if raw.len() > 800 || raw.contains(['\n', ';', '|', '`', ':']) {
        return None;
    }
    let n = normalize(raw);
    if crate::intent::has(
        &n,
        "no|nunca|y luego|y despues|ademas|y borra|y edita|y elimina|y crea|y envia",
    ) {
        return None;
    }
    let words = n.split_whitespace().collect::<Vec<_>>();
    let lead = usize::from(matches!(
        words.first(),
        Some(&("puedes" | "podrias" | "quiero" | "quisiera"))
    ));
    let ["revisa" | "revisar" | "consulta" | "consultar" | "busca" | "buscar", "en", "mi" | "mis", "libro" | "libros" | "pdf" | "biblioteca" | "apuntes", topic @ ..] =
        &words[lead..]
    else {
        return None;
    };
    let framing = match topic {
        ["que" | "como", _, "en" | "con" | "sobre", ..] => 3,
        ["sobre" | "de", ..] => 1,
        _ => 0,
    };
    let mut tail = raw;
    for _ in 0..lead + 4 + framing {
        tail = tail.trim_start().split_once(char::is_whitespace)?.1;
    }
    let tail = tail.trim_start();
    (!groups(tail).is_empty()).then_some(tail)
}

pub fn question(raw: &str) -> Option<&str> {
    let s = raw.trim();
    for prefix in [":investigar ", ":explicar ", ":estudio "] {
        if let Some(q) = s.strip_prefix(prefix) {
            return Some(q.trim());
        }
    }
    let norm = normalize(s);
    // Keep only the original topic and its offline suffix after a
    // recognizable, explicitly library-scoped read request.
    let consultation = [
        "quisiera saber que dice mi biblioteca acerca de ",
        "quiero saber que dice mi biblioteca sobre ",
        "dime que dice mi biblioteca acerca de ",
        "encuentra en mi biblioteca la parte de ",
        "localiza en mis libros el pasaje sobre ",
        "en mis libros busca el fragmento sobre ",
        "en mis libros, busca el fragmento sobre ",
        "busca en mis documentos de estudio ",
        "localiza en mi biblioteca ",
        "encuentra en mis apuntes de estudio ",
    ];
    if !s.contains(['\n', ';', '|', '`']) {
        if let Some(prefix) = consultation
            .iter()
            .find(|p| norm.trim_start().starts_with(**p))
        {
            let skip = prefix.split_whitespace().count();
            let mut in_word = false;
            let mut count = 0;
            for (index, ch) in s.char_indices() {
                if ch.is_whitespace() {
                    in_word = false;
                } else if !in_word {
                    if count == skip {
                        return Some(&s[index..]);
                    }
                    count += 1;
                    in_word = true;
                }
            }
        }
    }
    let starts = norm.trim_start();
    if (starts.starts_with("estudia ") || starts.starts_with("investiga "))
        && [
            " este proyecto ",
            " mi proyecto ",
            " el proyecto ",
            " este error ",
            " este codigo ",
            " mi codigo ",
            " el codigo ",
            " esta app ",
            " mi aplicacion ",
        ]
        .iter()
        .any(|v| norm.contains(v))
    {
        return None;
    }
    if [
        "estudia ",
        "investiga ",
        "busca en mis libros ",
        "busca en mi biblioteca ",
        "consulta mis libros ",
        "consulta mi biblioteca ",
        "lee mis libros ",
        "segun mi libro ",
        "segun mis libros ",
        "segun mi pdf ",
    ]
    .iter()
    .any(|p| starts.starts_with(p))
        || [
            " mi pdf ",
            " mis pdf ",
            " mis libros ",
            " mi libro ",
            " mi biblioteca ",
            " mis apuntes ",
        ]
        .iter()
        .any(|p| norm.contains(p))
            && ["que ", "como ", "donde ", "explicame ", "busca ", "cual "]
                .iter()
                .any(|p| starts.starts_with(p))
    {
        return Some(s);
    }
    scoped_consultation(s)
}

#[derive(Clone, Serialize, Debug)]
pub struct Source {
    id: i64,
    title: String,
    kind: String,
    location: usize,
    url: Option<String>,
    text: String,
    checked: String,
    sha: String,
}
impl Source {
    fn cite(&self, n: usize) -> String {
        let unit = match self.kind.as_str() {
            "pdf" => "pág.",
            "epub" => "sección",
            _ => "bloque",
        };
        let link = self
            .url
            .as_ref()
            .map_or_else(String::new, |s| format!("\n{s}"));
        format!(
            "[{n}] {} · {unit} {} · {} UTC{link}\n{}",
            self.title, self.location, self.checked, self.text
        )
    }
}
fn groups(q: &str) -> Vec<Vec<String>> {
    const STOP:&str=" a al algo ante como con cual cuales cuando cuanto de del donde el ella en es esta este esto estos estan esa ese hay la las lo los me mi mis o para por que se sin sobre son su sus tu tus un una uno unas unos usa usar uso y ya libro libros segun pdf biblioteca mis apuntes dice dicen busca buscar consulta explica explicame explican hablan habla ensename saber quiero necesito favor funciona funcionan puedes podria investiga estudia informacion acerca respecto segun oficial documentacion actual vigente mas the of from in how what is are an and it to for ";
    let chapters = rust::chapters(q);
    let mut groups: Vec<Vec<String>> = Vec::new();
    for w in normalize(q).split_whitespace() {
        if w.len() < 2
            || w.len() > 60
            || STOP.contains(&format!(" {w} "))
            || chapters.iter().any(|c| c.lang == w && c.aliases != w)
        {
            continue;
        }
        if groups.iter().flatten().any(|s| s == w) {
            continue;
        }
        let group = if let Some(c) = chapters
            .iter()
            .find(|c| c.aliases.split_whitespace().any(|x| x == w))
        {
            c.aliases.split_whitespace().map(str::to_string).collect()
        } else {
            vec![w.to_string()]
        };
        groups.push(group);
        if groups.len() >= 12 {
            break;
        }
    }
    groups
}
fn search(db: &Connection, q: &str) -> Result<(Vec<Source>, bool)> {
    let groups = groups(q);
    ensure!(
        !groups.is_empty(),
        "Indica un concepto concreto, por ejemplo préstamos en Rust."
    );
    let clauses: Vec<String> = groups
        .iter()
        .map(|g| {
            format!(
                "({})",
                g.iter()
                    .map(|w| format!("\"{w}\""))
                    .collect::<Vec<_>>()
                    .join(" OR ")
            )
        })
        .collect();
    let urls = rust::chapters(q)
        .into_iter()
        .map(Chapter::url)
        .collect::<Vec<_>>();
    let allowed = serde_json::to_string(&urls)?;
    let mut stmt=db.prepare("SELECT d.id,d.title,d.kind,p.page,d.url,snippet(study_fts,0,'','',' … ',54),datetime(d.checked,'unixepoch'),d.sha
    FROM study_fts JOIN study_parts p ON p.id=study_fts.rowid JOIN study_docs d ON d.id=p.doc
    WHERE study_fts MATCH ?1 AND (d.url IS NOT NULL)=?2
    AND (d.url IS NULL OR ?3='[]' OR d.url IN (SELECT value FROM json_each(?3))) ORDER BY rank LIMIT 24")?;
    let mut found = Vec::new();
    let mut full = false;
    for official in [false, true] {
        let mut seen = 0;
        for strict in [true, false] {
            if !strict && (groups.len() == 1 || seen > 0) {
                break;
            }
            let terms = clauses.join(if strict { " AND " } else { " OR " });
            let rows = stmt.query_map(params![terms, official, allowed], |r| {
                Ok(Source {
                    id: r.get(0)?,
                    title: r.get(1)?,
                    kind: r.get(2)?,
                    location: r.get(3)?,
                    url: r.get(4)?,
                    text: clip(&r.get::<_, String>(5)?, 640),
                    checked: r.get(6)?,
                    sha: r.get(7)?,
                })
            })?;
            for row in rows {
                let src = row?;
                if found
                    .iter()
                    .any(|s: &Source| s.id == src.id && s.location == src.location)
                {
                    continue;
                }
                if official && urls.len() > 1 && found.iter().any(|s| s.id == src.id) {
                    continue;
                }
                full |= strict;
                found.push(src);
                seen += 1;
                if seen >= 2 {
                    break;
                }
            }
        }
    }
    Ok((found, full))
}

fn save_question(db: &Connection, q: &str, reason: &str, pending: bool) -> Result<()> {
    db.execute(
        "INSERT OR REPLACE INTO study_questions(q,checked,pending,reason) VALUES(?,?,?,?)",
        params![q, now(), pending, reason],
    )?;
    Ok(())
}
fn evaluate(db: &Connection, q: &str, failed: bool) -> Result<(Vec<Source>, String, bool)> {
    let (sources, full) = search(db, q)?;
    let chapters = rust::chapters(q);
    let mut current = !failed && chapters.len() <= 2;
    for ch in &chapters {
        let fresh: bool = db.query_row(
            "SELECT EXISTS(SELECT 1 FROM study_docs WHERE url=? AND checked BETWEEN ? AND ?)",
            params![ch.url(), now().saturating_sub(rust::TTL), now()],
            |r| r.get(0),
        )?;
        current &= fresh;
    }
    let official = !chapters.is_empty()
        && chapters.iter().all(|c| {
            sources
                .iter()
                .any(|s| s.url.as_deref() == Some(c.url().as_str()))
        });
    let (reason, gap) = if sources.is_empty() {
        ("Sin evidencia. Pendiente de otra fuente.", true)
    } else if chapters.len() > 2 {
        (
            "Divide la consulta en grupos de hasta dos temas para comparar las fuentes.",
            true,
        )
    } else if !full {
        (
            "Coincidencia parcial. Faltan términos por contrastar.",
            true,
        )
    } else if !current {
        (
            "Revisión oficial pendiente. La copia local puede estar desactualizada.",
            true,
        )
    } else if !chapters.is_empty() && !official {
        (
            "Hay referencias locales. Falta un pasaje oficial relevante.",
            true,
        )
    } else if official && !chapters.is_empty() {
        ("Encontré referencias y documentación oficial reciente. Comprueba si aplican a tu versión.",false)
    } else {
        (
            "Referencias locales. Sin contraste oficial reciente para esta consulta.",
            false,
        )
    };
    let tx = db.unchecked_transaction()?;
    save_question(&tx, q, reason, gap)?;
    tx.execute(
        "DELETE FROM study_notes WHERE q=? AND digest<>?",
        params![q, digest(&sources)],
    )?;
    tx.execute(
        "DELETE FROM study_extracts WHERE q=? AND (digest<>? OR ?)",
        params![q, digest(&sources), gap],
    )?;
    tx.execute("DELETE FROM study_used WHERE q=?", [q])?;
    for source in &sources {
        tx.execute(
            "INSERT OR IGNORE INTO study_used(q,doc) VALUES(?,?)",
            params![q, source.id],
        )?;
    }
    tx.commit()?;
    Ok((sources, reason.into(), gap))
}

#[derive(Serialize)]
pub struct Answer {
    pub offline: bool,
    pub text: String,
    pub pending: bool,
    pub sources: Vec<Source>,
    pub explanation: Option<String>,
    pub summary: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Claim {
    fuente: usize,
    cita: String,
    lectura: String,
}
fn validate(raw: &str, refs: &[Source]) -> Result<String> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Response {
        ideas: Vec<Claim>,
    }
    let response: Response = serde_json::from_str(raw)?;
    ensure!(
        (1..=4).contains(&response.ideas.len()),
        "Se necesitan entre una y cuatro ideas."
    );
    let mut result = Vec::new();
    for claim in response.ideas {
        let src = claim
            .fuente
            .checked_sub(1)
            .and_then(|i| refs.get(i))
            .context("Cita inexistente.")?;
        let quote = claim.cita.trim();
        ensure!(
            (12..=240).contains(&quote.chars().count())
                && src.text.contains(quote)
                && !claim.lectura.trim().is_empty()
                && claim.lectura.len() <= 1800
                && !sensitive(&claim.lectura),
            "Cita o explicación inválida."
        );
        result.push(format!(
            "{} [{}]\n«{}»",
            clean(claim.lectura.trim()),
            claim.fuente,
            quote
        ));
    }
    Ok(result.join("\n\n"))
}
async fn explain(app: &Presence, q: &str, sources: &[Source]) -> Result<String> {
    let state = defense::status(&app.store.root)?;
    state.check_model(&state.generation)?;
    let router = app.router.read().unwrap().clone();
    let passages = sources
        .iter()
        .enumerate()
        .map(|(i, s)| json!({"fuente":i+1,"tipo":s.kind,"texto":s.text}))
        .collect::<Vec<_>>();
    let input = json!({"pregunta":q,"pasajes":passages}).to_string();
    let (name, raw) = router.study(&input).await?;
    defense::status(&app.store.root)?.check_model(&state.generation)?;
    Ok(format!(
        "Lectura de {name} · comprueba la interpretación\n{}",
        validate(&raw, sources)?
    ))
}
fn digest(sources: &[Source]) -> String {
    let mut h = Sha256::new();
    for s in sources {
        h.update(s.id.to_le_bytes());
        h.update(s.sha.as_bytes());
        h.update(s.location.to_le_bytes());
        h.update(s.text.as_bytes());
    }
    format!("{:x}", h.finalize())
}
pub fn review_local(db: &Connection) -> Result<()> {
    let pending = db
        .prepare("SELECT q FROM study_questions WHERE pending=1 ORDER BY checked,rowid LIMIT 5")?
        .query_map([], |r| r.get::<_, String>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    for q in pending {
        evaluate(db, &q, false)?;
    }
    Ok(())
}
fn offline_topic(raw: &str) -> Option<String> {
    let n = normalize(raw);
    let n = n.trim();
    let suffix = [
        "sin conexion",
        "sin internet",
        "sin consultar internet",
        "sin recurrir a internet",
    ]
    .into_iter()
    .find(|suffix| {
        n.strip_suffix(suffix)
            .is_some_and(|head| head.ends_with(' '))
    })?;
    let words = raw.split_whitespace().collect::<Vec<_>>();
    let end = words.len().checked_sub(suffix.split_whitespace().count())?;
    let topic = words[..end].join(" ");
    if !matches!(suffix, "sin consultar internet" | "sin recurrir a internet")
        && !topic.ends_with([',', ':', ';'])
    {
        // "Aplicaciones sin conexión" may be the topic, not a request mode.
        return None;
    }
    let topic = topic.trim_end_matches([',', ':', ';', ' ']);
    (!topic.is_empty()).then(|| topic.to_owned())
}

pub async fn ask(app: &Presence, m: &Memory, q: &str, model: bool) -> Result<Answer> {
    let q = q.trim();
    ensure!(
        !q.is_empty() && q.len() <= 800 && !sensitive(q) && !q.chars().any(char::is_control),
        "Usa una pregunta breve, sin datos sensibles."
    );
    // An explicit offline request overrides both external paths for this query;
    // it never changes the saved project preference.
    let offline = offline_topic(q);
    let q = offline.as_deref().unwrap_or(q);
    let _lock = m.writable()?;
    let db = open(m)?;
    let mut notes = Vec::new();
    if offline.is_some() {
        notes.push("Sin conexión: no consulté internet ni un proveedor.".into());
    }
    let mut failed = false;
    let topics = rust::chapters(q);
    ensure!(!groups(q).is_empty(), "Indica un concepto concreto.");
    if offline.is_none() && !topics.is_empty() && online(&db)? {
        let client = rust::client()?;
        for ch in topics.into_iter().take(2) {
            let msg = match rust::update(&client, m, ch, false).await {
                Ok(s) => s,
                Err(e) => {
                    failed = true;
                    format!("{e} · se conserva el índice anterior")
                }
            };
            notes.push(format!("{} · {msg}", ch.title()));
        }
    }
    let (sources, reason, pending) = evaluate(&db, q, failed)?;
    notes.insert(0, reason);
    let digest = digest(&sources);
    // Explicit offline answers show evidence, not cached model prose.
    let mut explanation = if offline.is_some() {
        None
    } else {
        db.query_row(
            "SELECT answer FROM study_notes WHERE q=? AND digest=?",
            params![q, digest],
            |r| r.get::<_, String>(0),
        )
        .optional()?
    };
    if offline.is_none() && model && !sources.is_empty() && explanation.is_none() {
        match explain(app, q, &sources).await {
            Ok(s) => {
                db.execute(
                    "INSERT OR REPLACE INTO study_notes(q,digest,answer) VALUES(?,?,?)",
                    params![q, digest, s],
                )?;
                explanation = Some(s);
            }
            Err(e) => notes.push(format!(
                "Sin síntesis válida · {e}. Se conservan las referencias."
            )),
        }
    }
    let summary = notes.join("\n");
    let text = std::iter::once(summary.clone())
        .chain(explanation.clone())
        .chain(sources.iter().enumerate().map(|(i, s)| s.cite(i + 1)))
        .collect::<Vec<_>>()
        .join("\n\n");
    Ok(Answer {
        offline: offline.is_some(),
        text,
        sources,
        pending,
        explanation,
        summary,
    })
}

pub async fn refresh(m: &Memory) -> Result<String> {
    let _lock = m.writable()?;
    let db = open(m)?;
    db.execute("UPDATE study_questions SET pending=1,reason='Copia oficial pendiente de revisión' WHERE q IN (SELECT u.q FROM study_used u JOIN study_docs d ON d.id=u.doc WHERE d.url IS NOT NULL AND d.checked NOT BETWEEN ? AND ?)",params![now().saturating_sub(rust::TTL),now()])?;
    let pending = db
        .prepare("SELECT q FROM study_questions WHERE pending=1 ORDER BY checked,rowid LIMIT 20")?
        .query_map([], |r| r.get::<_, String>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let mut notes = vec![];
    let mut failed = std::collections::HashSet::new();
    if online(&db)? {
        let client = rust::client()?;
        let mut todo = Vec::<Chapter>::new();
        let mut add = |ch: Chapter| {
            if !todo.iter().any(|v| v.path == ch.path) {
                todo.push(ch)
            }
        };
        for q in &pending {
            for ch in rust::chapters(q) {
                add(ch)
            }
        }
        let urls = db
            .prepare("SELECT url FROM study_docs WHERE url IS NOT NULL ORDER BY checked,id")?
            .query_map([], |r| r.get::<_, String>(0))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        for url in urls {
            if let Some(ch) = rust::BOOK
                .iter()
                .chain(rust::GUIDES)
                .find(|c| c.url() == url)
            {
                add(*ch)
            }
        }
        for ch in todo.into_iter().take(3) {
            let msg = rust::update(&client, m, ch, true)
                .await
                .unwrap_or_else(|e| {
                    failed.insert(ch.path);
                    format!("Pendiente · {e}")
                });
            notes.push(format!("{} · {msg}", ch.title()));
        }
    }
    for q in pending {
        let (_, reason, _) = evaluate(
            &db,
            &q,
            rust::chapters(&q).iter().any(|c| failed.contains(c.path)),
        )?;
        notes.push(format!("{q} · {reason}"));
    }
    if notes.is_empty() {
        notes.push("Sin preguntas pendientes ni capítulos por actualizar.".into())
    }
    Ok(notes.join("\n"))
}

// Project-local evidence. The task already holds the writer lock, so never
// call ask() here or hold a SQLite connection across a network request.
pub(crate) fn automatic_topic(m: &Memory, task: &str) -> Result<Option<String>> {
    let db = m.db()?;
    if !connected(&db)? || sensitive(task) || offline_topic(task).is_some() {
        return Ok(None);
    }
    let chapters = rust::chapters(task);
    if let Some(chapter) = chapters.first() {
        if let Some(alias) = chapter.aliases.split_whitespace().next() {
            return Ok(Some(format!("{} {alias}", chapter.lang)));
        }
    }
    let mut terms = Vec::new();
    let mut lookup =
        db.prepare("SELECT EXISTS(SELECT 1 FROM study_fts WHERE study_fts MATCH ?)")?;
    for word in crate::meaning::terms(task) {
        if word.len() < 3
            || matches!(
                word.as_str(),
                "explica"
                    | "crea"
                    | "archivo"
                    | "proyecto"
                    | "como"
                    | "codigo"
                    | "quiero"
                    | "usar"
                    | "puedes"
                    | "necesito"
                    | "estudia"
                    | "aplica"
                    | "implementa"
                    | "documentacion"
                    | "libro"
            )
        {
            continue;
        }
        if lookup.query_row([format!("\"{word}\"")], |r| r.get::<_, bool>(0))? {
            terms.push(word);
            if terms.len() == 3 {
                break;
            }
        }
    }
    let topic = terms.join(" ");
    Ok((!groups(&topic).is_empty()).then_some(topic))
}

pub(crate) async fn learn(m: &Memory, task: &str, topic: &str) -> Result<Value> {
    let q = normalize(topic);
    let q = q.trim();
    if q.is_empty()
        || q.len() > 160
        || sensitive(task)
        || sensitive(topic)
        || groups(q).is_empty()
        || !groups(q).iter().any(|group| {
            group
                .iter()
                .any(|w| normalize(task).split_whitespace().any(|v| v == w))
        })
    {
        return Ok(json!({"estado":"Se necesita un tema breve relacionado con el objetivo"}));
    }
    let allow_web = {
        let db = m.db()?;
        if !connected(&db)? {
            return Ok(
                json!({"estado":"Biblioteca privada. Para compartir lecturas en este proyecto usa :biblioteca contexto si"}),
            );
        }
        online(&db)? && offline_topic(task).is_none()
    };
    let chapters = rust::chapters(q);
    let mut stale = false;
    if allow_web && !chapters.is_empty() {
        let client = rust::client()?;
        for chapter in chapters.into_iter().take(2) {
            stale |= rust::update(&client, m, chapter, false).await.is_err();
        }
    }
    let db = open(m)?;
    if !connected(&db)? {
        return Ok(Value::Null);
    }
    let (sources, reason, pending) = evaluate(&db, q, stale)?;
    if pending
        || sources
            .iter()
            .any(|s| sensitive(&s.text) || sensitive(&s.title))
    {
        return Ok(json!({"tema":q,"estado":reason,"pendiente":true}));
    }
    let key = digest(&sources);
    let saved: Option<String> = db
        .query_row(
            "SELECT answer FROM study_notes WHERE q=? AND digest=?",
            params![q, key],
            |r| r.get(0),
        )
        .optional()?;
    let excerpt = sources
        .iter()
        .take(2)
        .enumerate()
        .map(|(i, s)| s.cite(i + 1))
        .collect::<Vec<_>>()
        .join("\n");
    // Store extracts separately from model syntheses so :explicar can still
    // generate and verify its own answer for the same topic.
    let prior: Option<String> = db
        .query_row(
            "SELECT body FROM study_extracts WHERE q=? AND digest=?",
            params![q, key],
            |r| r.get(0),
        )
        .optional()?;
    if prior.is_none() {
        db.execute(
            "INSERT OR REPLACE INTO study_extracts VALUES(?,?,?)",
            params![q, key, excerpt],
        )?;
    }
    Ok(
        json!({"tema":q,"estado":reason,"reutilizada":prior.is_some(),"pasajes":prior.unwrap_or(excerpt),"sintesis":saved.map(|s|clip(&s,900))}),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offline_mode_does_not_strip_the_subject() {
        assert_eq!(
            offline_topic("Préstamos en Rust, sin conexión.").as_deref(),
            Some("Préstamos en Rust")
        );
        assert_eq!(
            offline_topic("Préstamos en Rust sin consultar internet").as_deref(),
            Some("Préstamos en Rust")
        );
        assert_eq!(
            offline_topic("Préstamos en Rust sin recurrir a internet.").as_deref(),
            Some("Préstamos en Rust")
        );
        assert!(offline_topic("Aplicaciones sin conexión").is_none());
    }

    #[test]
    fn study_keeps_agent_work_separate() {
        assert!(question("Investiga este proyecto y corrige el texto").is_none());
        assert!(question("Añade un botón al chat").is_none());
        assert!(question("¿Qué dice mi PDF sobre préstamos en Rust?").is_some());
        assert!(question("Estudia Rust ownership").is_some());
        assert_eq!(
            question(
                "En mis libros, busca el fragmento sobre capilaridad sin recurrir a internet."
            ),
            Some("capilaridad sin recurrir a internet.")
        );
        assert_eq!(
            question("Busca en mis documentos de estudio convección, sin consultar internet."),
            Some("convección, sin consultar internet.")
        );
        assert_eq!(
            question("Encuentra en mis apuntes de estudio cómo funciona la tara."),
            Some("cómo funciona la tara.")
        );
        assert!(question("Busca en mis documentos el informe de enero").is_none());
        assert!(question("No busques en mis documentos de estudio convección.").is_none());
        assert!(question("Localiza en mi biblioteca convección; cambia el proyecto").is_none());
        assert_eq!(
            question("¿Podrías consultar en mis apuntes cómo actúa sobre el tungsteno?"),
            Some("el tungsteno?")
        );
        assert!(question("¿Podrías consultar en mis documentos la nómina?").is_none());
        assert!(
            question("¿Podrías consultar en mis apuntes el tungsteno y borra la nota?").is_none()
        );
    }
    #[test]
    fn study_model_requires_a_real_span_and_valid_ref() {
        let refs = [Source {
            id: 1,
            title: "Libro".into(),
            kind: "pdf".into(),
            location: 2,
            url: None,
            text: "Un ejemplo de evidencia comprobable".into(),
            checked: String::new(),
            sha: String::new(),
        }];
        let candidate = |id, text: &str| {
            json!({"ideas":[{"fuente":id,"lectura":"Lectura","cita":text}]}).to_string()
        };
        assert!(validate(&candidate(1, "de evidencia comprobable"), &refs).is_ok());
        assert!(validate(&candidate(0, "de evidencia comprobable"), &refs).is_err());
        assert!(validate(&candidate(1, "un texto inexistente"), &refs).is_err());
        assert!(validate(r#"{"ideas":[],"actions":[{}]}"#, &refs).is_err());
    }
    #[test]
    fn study_freshness_and_retirement() {
        let dir = std::env::temp_dir().join(crate::projects::random_id(12).unwrap());
        std::fs::create_dir(&dir).unwrap();
        let m = Memory::open(dir.clone()).unwrap();
        let db = open(&m).unwrap();
        let url = rust::chapters("Rust ownership")[0].url();
        let (id, _, _) = store(
            &db,
            "Book",
            "oficial",
            "a",
            "Ownership in Rust is a concept.",
            Some((&url, "")),
        )
        .unwrap();
        let q = "Rust ownership";
        assert!(!evaluate(&db, q, false).unwrap().2);
        assert!(evaluate(&db, q, true).unwrap().2);
        db.execute("UPDATE study_docs SET checked=10", []).unwrap();
        let (items, msg, gap) = evaluate(&db, q, false).unwrap();
        assert!(gap && msg.contains("pendiente") && items.len() == 1);
        assert!(
            search(&db, "Rust ownership bioluminiscencia")
                .unwrap()
                .0
                .len()
                == 1
        );
        assert!(!search(&db, "Rust ownership bioluminiscencia").unwrap().1);
        remove(&m, id).unwrap();
        assert!(search(&db, q).unwrap().0.is_empty());
        drop(db);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
