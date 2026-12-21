use anyhow::{ensure, Result};
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct Page {
    pub id: i64,
    pub title: String,
    pub body: String,
    pub revision: i64,
}

fn schema(db: &Connection) -> Result<()> {
    db.execute_batch(
        "CREATE TABLE IF NOT EXISTS workspace_pages(
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        title TEXT NOT NULL,
        body TEXT NOT NULL,
        revision INTEGER NOT NULL DEFAULT 1
    );",
    )?;
    db.execute_batch("CREATE VIRTUAL TABLE IF NOT EXISTS workspace_fts USING fts5(title,body,content='workspace_pages',content_rowid='id',tokenize='unicode61 remove_diacritics 2');
    CREATE TABLE IF NOT EXISTS workspace_index_meta(version INTEGER PRIMARY KEY);
    CREATE TRIGGER IF NOT EXISTS workspace_ai AFTER INSERT ON workspace_pages BEGIN
      INSERT INTO workspace_fts(rowid,title,body) VALUES(new.id,new.title,new.body);
    END;
    CREATE TRIGGER IF NOT EXISTS workspace_au AFTER UPDATE ON workspace_pages BEGIN
      INSERT INTO workspace_fts(workspace_fts,rowid,title,body) VALUES('delete',old.id,old.title,old.body);
      INSERT INTO workspace_fts(rowid,title,body) VALUES(new.id,new.title,new.body);
    END;
    CREATE TRIGGER IF NOT EXISTS workspace_ad AFTER DELETE ON workspace_pages BEGIN
      INSERT INTO workspace_fts(workspace_fts,rowid,title,body) VALUES('delete',old.id,old.title,old.body);
    END;")?;
    db.execute_batch("CREATE TABLE IF NOT EXISTS workspace_history(
      page INTEGER NOT NULL, revision INTEGER NOT NULL, title TEXT NOT NULL, body TEXT NOT NULL,
      PRIMARY KEY(page,revision));
      CREATE TABLE IF NOT EXISTS workspace_links(
      source INTEGER NOT NULL, target INTEGER NOT NULL, kind TEXT NOT NULL,
      PRIMARY KEY(source,target,kind), CHECK(source<>target));
      CREATE TABLE IF NOT EXISTS workspace_blocks(
      id INTEGER PRIMARY KEY AUTOINCREMENT, page INTEGER NOT NULL,
      position INTEGER NOT NULL, kind TEXT NOT NULL, body TEXT NOT NULL,
      UNIQUE(page,position));
      CREATE TABLE IF NOT EXISTS workspace_focus(
      slot INTEGER PRIMARY KEY CHECK(slot=1), page INTEGER NOT NULL);
      CREATE TABLE IF NOT EXISTS workspace_parents(
      child INTEGER PRIMARY KEY, parent INTEGER NOT NULL, CHECK(child<>parent));
      CREATE INDEX IF NOT EXISTS workspace_parents_parent ON workspace_parents(parent);
      CREATE INDEX IF NOT EXISTS workspace_links_target ON workspace_links(target);
      CREATE TRIGGER IF NOT EXISTS workspace_history_update BEFORE UPDATE ON workspace_pages BEGIN
      INSERT INTO workspace_history(page,revision,title,body) VALUES(old.id,old.revision,old.title,old.body);
      END;")?;
    let indexed: bool = db.query_row(
        "SELECT EXISTS(SELECT 1 FROM workspace_index_meta WHERE version=1)",
        [],
        |r| r.get(0),
    )?;
    if !indexed {
        let tx = db.unchecked_transaction()?;
        tx.execute(
            "INSERT INTO workspace_fts(workspace_fts) VALUES('rebuild')",
            [],
        )?;
        tx.execute("INSERT OR IGNORE INTO workspace_index_meta VALUES(1)", [])?;
        tx.commit()?;
    }
    Ok(())
}

#[derive(Debug, Serialize)]
pub struct Hit {
    pub id: i64,
    pub title: String,
    pub revision: i64,
    pub excerpt: String,
}

pub fn search(db: &Connection, query: &str) -> Result<Vec<Hit>> {
    schema(db)?;
    let terms = crate::meaning::terms(query);
    if terms.is_empty() {
        return Ok(vec![]);
    }
    let expression = terms
        .iter()
        .map(|t| format!("\"{}\"", t))
        .collect::<Vec<_>>()
        .join(" OR ");
    let mut stmt = db.prepare(
        "SELECT p.id,p.title,p.revision,snippet(workspace_fts,1,'','',' … ',40)
      FROM workspace_fts JOIN workspace_pages p ON p.id=workspace_fts.rowid
      WHERE workspace_fts MATCH ?1 ORDER BY bm25(workspace_fts,4.0,1.0),p.id DESC LIMIT 12",
    )?;
    let rows = stmt.query_map([expression], |r| {
        Ok(Hit {
            id: r.get(0)?,
            title: r.get(1)?,
            revision: r.get(2)?,
            excerpt: r.get(3)?,
        })
    })?;
    let mut hits = rows.collect::<rusqlite::Result<Vec<_>>>()?;
    // Bound semantic fallback to recent documents to limit mobile CPU and memory.
    if hits.len() < 12 {
        let mut candidates = db.prepare(
            "SELECT id,title,revision,substr(body,1,4096)
             FROM workspace_pages ORDER BY id DESC LIMIT 128",
        )?;
        let rows = candidates.query_map([], |r| {
            Ok(Hit {
                id: r.get(0)?,
                title: r.get(1)?,
                revision: r.get(2)?,
                excerpt: r.get(3)?,
            })
        })?;
        let mut ranked = Vec::new();
        for row in rows {
            let hit = row?;
            if hits.iter().any(|existing| existing.id == hit.id) {
                continue;
            }
            let score = crate::meaning::topic(&terms, &format!("{} {}", hit.title, hit.excerpt));
            if score >= crate::meaning::MIN_SCORE {
                ranked.push((score, hit));
            }
        }
        ranked.sort_by(|a, b| b.0.total_cmp(&a.0).then_with(|| b.1.id.cmp(&a.1.id)));
        let remaining = 12 - hits.len();
        hits.extend(ranked.into_iter().take(remaining).map(|(_, hit)| hit));
    }
    Ok(hits)
}

pub fn context_enabled(db: &Connection) -> Result<bool> {
    Ok(db.query_row(
        "SELECT EXISTS(SELECT 1 FROM prefs WHERE key='workspace_context' AND value='yes')",
        [],
        |r| r.get(0),
    )?)
}

pub fn set_context(db: &Connection, enabled: bool) -> Result<()> {
    db.execute("INSERT INTO prefs(key,value) VALUES('workspace_context',?1) ON CONFLICT(key) DO UPDATE SET value=excluded.value", [if enabled {"yes"} else {"no"}])?;
    Ok(())
}

pub fn task_context(db: &Connection, query: &str) -> Result<Vec<Hit>> {
    if !context_enabled(db)? {
        return Ok(vec![]);
    }
    let mut hits = search(db, query)?;
    let terms = crate::meaning::terms(query);
    hits.retain(|hit| {
        !crate::memory::sensitive(&hit.title)
            && !crate::memory::sensitive(&hit.excerpt)
            && crate::meaning::topic(&terms, &format!("{} {}", hit.title, hit.excerpt))
                >= crate::meaning::MIN_SCORE
    });
    hits.truncate(3);
    for hit in &mut hits {
        hit.title = crate::memory::clip(&crate::memory::clean(&hit.title), 200);
        hit.excerpt = crate::memory::clip(&crate::memory::clean(&hit.excerpt), 700);
    }
    Ok(hits)
}

fn validate(title: &str, body: &str) -> Result<()> {
    ensure!(
        !title.trim().is_empty() && title.chars().count() <= 200,
        "Título inválido"
    );
    ensure!(body.len() <= 262144, "Documento demasiado grande");
    Ok(())
}

pub fn create(db: &Connection, title: &str, body: &str) -> Result<i64> {
    validate(title, body)?;
    schema(db)?;
    db.execute(
        "INSERT INTO workspace_pages(title,body) VALUES(?1,?2)",
        params![title.trim(), body],
    )?;
    Ok(db.last_insert_rowid())
}

pub fn get(db: &Connection, id: i64) -> Result<Page> {
    schema(db)?;
    Ok(db.query_row(
        "SELECT id,title,body,revision FROM workspace_pages WHERE id=?1",
        [id],
        |r| {
            Ok(Page {
                id: r.get(0)?,
                title: r.get(1)?,
                body: r.get(2)?,
                revision: r.get(3)?,
            })
        },
    )?)
}

pub fn update(db: &Connection, id: i64, revision: i64, title: &str, body: &str) -> Result<()> {
    validate(title, body)?;
    schema(db)?;
    ensure!(db.execute("UPDATE workspace_pages SET title=?1,body=?2,revision=revision+1 WHERE id=?3 AND revision=?4", params![title.trim(),body,id,revision])? == 1, "Página inexistente o revisión desactualizada");
    Ok(())
}

pub fn list(db: &Connection, after: i64) -> Result<Vec<(i64, String, i64)>> {
    schema(db)?;
    let mut stmt = db.prepare(
        "SELECT id,title,revision FROM workspace_pages WHERE id>?1 ORDER BY id LIMIT 50",
    )?;
    let rows = stmt.query_map([after], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
    Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
}

pub fn history(db: &Connection, id: i64, before: i64) -> Result<Vec<(i64, String)>> {
    schema(db)?;
    let mut stmt = db.prepare("SELECT revision,title FROM workspace_history WHERE page=?1 AND revision<?2 ORDER BY revision DESC LIMIT 50")?;
    let rows = stmt.query_map(params![id, before], |r| Ok((r.get(0)?, r.get(1)?)))?;
    Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
}

pub fn restore(db: &Connection, id: i64, current: i64, old: i64) -> Result<Page> {
    schema(db)?;
    let (title, body): (String, String) = db.query_row(
        "SELECT title,body FROM workspace_history WHERE page=?1 AND revision=?2",
        params![id, old],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    update(db, id, current, &title, &body)?;
    get(db, id)
}

pub fn link(db: &Connection, source: i64, target: i64, kind: &str) -> Result<()> {
    schema(db)?;
    ensure!(
        source != target && matches!(kind, "related" | "supports" | "contradicts"),
        "Relación inválida"
    );
    ensure!(db.execute("INSERT OR IGNORE INTO workspace_links(source,target,kind) SELECT a.id,b.id,?3 FROM workspace_pages a,workspace_pages b WHERE a.id=?1 AND b.id=?2",params![source,target,kind])? == 1
      || db.query_row("SELECT EXISTS(SELECT 1 FROM workspace_links WHERE source=?1 AND target=?2 AND kind=?3)",params![source,target,kind],|r|r.get::<_,bool>(0))?, "Página inexistente");
    Ok(())
}

pub fn links(db: &Connection, id: i64) -> Result<Vec<(i64, i64, String)>> {
    schema(db)?;
    let mut stmt = db.prepare("SELECT source,target,kind FROM workspace_links WHERE source=?1 OR target=?1 ORDER BY source,target,kind LIMIT 100")?;
    let rows = stmt.query_map([id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
    Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
}

// Blocks are stored separately until Studio supports structured editing.
fn append_block(db: &Connection, page: i64, kind: &str, body: &str) -> Result<i64> {
    schema(db)?;
    ensure!(
        matches!(kind, "text" | "heading" | "code" | "todo" | "quote"),
        "Tipo de bloque inválido"
    );
    ensure!(body.len() <= 65536, "Bloque demasiado grande");
    get(db, page)?;
    db.execute(
        "INSERT INTO workspace_blocks(page,position,kind,body)
         SELECT ?1,COALESCE(MAX(position),0)+1,?2,?3
         FROM workspace_blocks WHERE page=?1",
        params![page, kind, body],
    )?;
    Ok(db.last_insert_rowid())
}

fn blocks(db: &Connection, page: i64) -> Result<Vec<(i64, String, String)>> {
    schema(db)?;
    get(db, page)?;
    let mut stmt = db.prepare(
        "SELECT id,kind,body FROM workspace_blocks WHERE page=?1 ORDER BY position LIMIT 100",
    )?;
    let rows = stmt.query_map([page], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
    Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
}

// Hierarchy is independent of document revisions and preserves existing pages.
fn move_page(db: &Connection, child: i64, parent: Option<i64>) -> Result<()> {
    schema(db)?;
    let tx = db.unchecked_transaction()?;
    get(&tx, child)?;
    if let Some(parent) = parent {
        get(&tx, parent)?;
        let cycle: bool = tx.query_row(
            "WITH RECURSIVE ancestors(id) AS (SELECT ?1 UNION SELECT p.parent
             FROM workspace_parents p JOIN ancestors a ON p.child=a.id)
             SELECT EXISTS(SELECT 1 FROM ancestors WHERE id=?2)",
            params![parent, child],
            |r| r.get(0),
        )?;
        ensure!(!cycle, "Jerarquía circular");
        tx.execute(
            "INSERT INTO workspace_parents(child,parent) VALUES(?1,?2)
             ON CONFLICT(child) DO UPDATE SET parent=excluded.parent",
            params![child, parent],
        )?;
    } else {
        tx.execute("DELETE FROM workspace_parents WHERE child=?1", [child])?;
    }
    tx.commit()?;
    Ok(())
}

fn children(db: &Connection, parent: i64) -> Result<Vec<(i64, String)>> {
    schema(db)?;
    get(db, parent)?;
    let mut stmt = db.prepare(
        "SELECT p.id,p.title FROM workspace_pages p JOIN workspace_parents h
         ON p.id=h.child WHERE h.parent=?1 ORDER BY p.id LIMIT 50",
    )?;
    let rows = stmt.query_map([parent], |r| Ok((r.get(0)?, r.get(1)?)))?;
    Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
}

// Explicit conversational operations; document contents are never parsed as commands.
fn remember_page(db: &Connection, id: i64) -> Result<()> {
    db.execute(
        "INSERT INTO workspace_focus(slot,page) VALUES(1,?1)
         ON CONFLICT(slot) DO UPDATE SET page=excluded.page",
        [id],
    )?;
    Ok(())
}

// Use exact saved names for reads, never approximate a title into an edit.
fn named_page(db: &Connection, input: &str) -> Result<Option<String>> {
    if input.len() > 420 || input.contains(['\n', ';', '|', '`']) {
        return Ok(None);
    }
    let input = input.trim_start_matches('¿');
    let lower = input.to_lowercase();
    let prefixes = [
        "enséñame el contenido de la página ",
        "enseñame el contenido de la pagina ",
        "muéstrame el contenido de la página ",
        "muestrame el contenido de la pagina ",
        "qué texto tiene la página ",
        "que texto tiene la pagina ",
        "qué contiene la página ",
        "que contiene la pagina ",
        "qué pone en la página ",
        "que pone en la pagina ",
        "qué dice la página ",
        "que dice la pagina ",
        "quiero leer el documento ",
        "necesito leer el documento ",
        "quisiera leer el documento ",
        "abre el documento ",
        "dime qué pone en el documento ",
        "dime que pone en el documento ",
        "puedes consultar la página ",
        "puedes consultar la pagina ",
        "lee el documento ",
        "muéstrame el documento ",
        "muestrame el documento ",
        "lee la página ",
        "lee la pagina ",
    ];
    let offset = if let Some(prefix) = prefixes.into_iter().find(|p| lower.starts_with(p)) {
        let Some((offset, _)) = input.char_indices().nth(prefix.chars().count()) else {
            return Ok(None);
        };
        offset
    } else {
        let n = crate::intent::normalize(input);
        let words = n.split_whitespace().collect::<Vec<_>>();
        let ["busca" | "localiza" | "encuentra" | "consulta" | "lee",
             "el" | "la" | "un" | "una", "documento" | "pagina", rest @ ..] = words.as_slice()
        else {
            return Ok(None);
        };
        let skip = match rest {
            ["que", "se", "llama" | "titula", ..] => 6,
            ["titulado" | "titulada" | "llamado" | "llamada", ..] => 4,
            _ => return Ok(None),
        };
        let Some(tail) = after_words(input, skip) else {
            return Ok(None);
        };
        input.len() - tail.len()
    };
    let target = input[offset..]
        .trim()
        .trim_end_matches(['.', '?', '!'])
        .trim_matches(['"', '«', '»'])
        .trim();
    if target.is_empty() || target.chars().count() > 200 || target.parse::<i64>().is_ok() {
        return Ok(None);
    }
    schema(db)?;
    let mut stmt = db.prepare(
        "SELECT id FROM workspace_pages WHERE title=?1 COLLATE NOCASE ORDER BY id LIMIT 3",
    )?;
    let matches = stmt
        .query_map([target], |r| r.get::<_, i64>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    match matches.as_slice() {
        [] => Ok(None),
        [id] => conversational(db, &format!("lee la página {id}")),
        ids => {
            let choices = ids
                .iter()
                .map(|id| format!("#{id}"))
                .collect::<Vec<_>>()
                .join(", ");
            Ok(Some(format!("Hay varias páginas con ese título ({choices}). Indícame el número o lista tus páginas.")))
        }
    }
}

fn after_words(mut input: &str, count: usize) -> Option<&str> {
    for _ in 0..count {
        let (_, rest) = input.trim_start().split_once(char::is_whitespace)?;
        input = rest;
    }
    Some(input.trim_start())
}

fn title_offset(input: &str) -> Option<usize> {
    let n = crate::intent::normalize(input);
    let words = n.split_whitespace().collect::<Vec<_>>();
    let (scope, words) = match words.as_slice() {
        ["en", "workspace", rest @ ..] => (2, rest),
        ["en", "el" | "mi", "espacio", "de", "trabajo", rest @ ..] => (5, rest),
        words => (0, words),
    };
    let ["crea" | "anade" | "agrega" | "abre" | "guarda", "un" | "una", "pagina" | "documento", rest @ ..] =
        words
    else {
        return None;
    };
    let adjective = usize::from(matches!(rest.first(), Some(&("nuevo" | "nueva"))));
    let label = match &rest[adjective..] {
        ["con", "el", "titulo", ..] | ["que", "se", "llame", ..] => 3,
        ["llamada" | "llamado" | "titulada" | "titulado", ..] => 1,
        _ => return None,
    };
    after_words(input, scope + 3 + adjective + label).map(|tail| input.len() - tail.len())
}

// Require an imperative and two labeled fields. These aliases can only
// create a page in the same project; there is no semantic write fallback.
fn explicit_new_page(input: &str) -> Option<(&str, &str)> {
    if input.len() > 16000 || input.contains(['\n', '\r', '|', '`']) {
        return None;
    }
    let lower = input.to_lowercase();
    let offset = title_offset(input)?;
    let delimiters = [
        " y el contenido ",
        " con el contenido ",
        " con texto ",
        " con la frase ",
        " y que diga ",
        " y escribe ",
    ];

    // In a fully quoted command, punctuation and command words are data.
    // Require the closing quote to end the request, apart from one period.
    fn quoted(value: &str) -> Option<(&str, &str)> {
        let (value, end) = if let Some(rest) = value.strip_prefix('«') {
            (rest, '»')
        } else {
            (value.strip_prefix('"')?, '"')
        };
        let (text, suffix) = value.split_once(end)?;
        let text = text.trim();
        if text.is_empty() || text.contains(['«', '»', '"']) {
            return None;
        }
        Some((text, suffix))
    }
    if let Some((title, after_title)) = quoted(input.get(offset..)?) {
        let after_title = after_title.strip_prefix(',').unwrap_or(after_title);
        let lower_suffix = after_title.to_lowercase();
        if let Some(delimiter) = delimiters.iter().find(|d| lower_suffix.starts_with(**d)) {
            if let Some((body, tail)) = quoted(after_title.get(delimiter.len()..)?.trim_start()) {
                if matches!(tail.trim(), "" | ".") {
                    return Some((title, body));
                }
            }
        }
    }

    // Keep the older unquoted or partially quoted form conservative.
    if lower.len() != input.len()
        || input.contains([';', '?', '¿'])
        || crate::intent::has(&crate::intent::normalize(input),
            "y luego|y despues|y tambien|ademas|y crea|y anade|y edita|y cambia|y borra|y elimina|y envia|y ejecuta|y publica|y comparte|en otro proyecto|en el proyecto|en mi proyecto|fuera de este proyecto|en dem studio")
    {
        return None;
    }
    let rest = lower.get(offset..)?;
    let mut matches = delimiters
        .into_iter()
        .filter_map(|mark| rest.find(mark).map(|i| (i, mark)));
    let (index, marker) = matches.next()?;
    if matches.next().is_some() || rest.rfind(marker) != Some(index) {
        return None;
    }
    let title = input
        .get(offset..offset + index)?
        .trim()
        .trim_end_matches(',')
        .trim_end();
    let body = input.get(offset + index + marker.len()..)?.trim();
    fn field(value: &str, prose_end: bool) -> Option<&str> {
        let value = if prose_end {
            value.strip_suffix('.').unwrap_or(value).trim_end()
        } else {
            value
        };
        let value = if let Some(rest) = value.strip_prefix('«') {
            rest.strip_suffix('»')?
        } else if let Some(rest) = value.strip_prefix('"') {
            rest.strip_suffix('"')?
        } else {
            value
        };
        let value = value.trim();
        if value.is_empty() || value.contains(['«', '»', '"']) {
            return None;
        }
        Some(value)
    }
    Some((field(title, false)?, field(body, true)?))
}

fn without_address(raw: &str) -> &str {
    let input = raw.trim();
    if input
        .get(..5)
        .is_some_and(|lead| lead.eq_ignore_ascii_case("dem, "))
    {
        &input[5..]
    } else {
        input
    }
}

// Pure classifier for Studio's preflight. The page is only written later in
// Presence, with the normal per-project guards and verified receipt.
pub(crate) fn explicit_creation(raw: &str) -> bool {
    explicit_new_page(without_address(raw)).is_some()
}

pub fn conversational(db: &Connection, raw: &str) -> Result<Option<String>> {
    let input = without_address(raw);
    if let Some((title, body)) = explicit_new_page(input) {
        return conversational(db, &format!("crea una página {title} | {body}"));
    }
    // Normalize conversational decoration only for a bounded read-only grammar.
    let spoken = crate::intent::normalize(input);
    let words = spoken.trim();
    if matches!(
        words,
        "que paginas tengo"
            | "que paginas hay"
            | "que paginas hay en mi espacio de trabajo"
            | "cuales son mis paginas"
            | "cuales son los documentos de mi workspace"
    ) {
        return conversational(db, "lista mis páginas");
    }
    let spoken_page = [
        "muestrame lo que dice la ",
        "lee la ",
        "muestrame la ",
        "abre la ",
    ]
    .iter()
    .find_map(|prefix| words.strip_prefix(prefix))
    .and_then(|phrase| phrase.strip_suffix(" pagina"));
    if let Some(ord) = spoken_page {
        if let Some(number) = [
            "primera", "segunda", "tercera", "cuarta", "quinta", "sexta", "septima", "octava",
            "novena", "decima",
        ]
        .iter()
        .position(|name| *name == ord)
        {
            schema(db)?;
            let shown = db
                .query_row(
                    "SELECT id FROM workspace_pages ORDER BY id LIMIT 1 OFFSET ?1",
                    [number as i64],
                    |r| r.get::<_, i64>(0),
                )
                .optional()?;
            if let Some(page) = shown {
                return conversational(db, &format!("lee la página {page}"));
            }
            return Ok(Some("No hay una página en esa posición.".into()));
        }
    }
    // Explicit aliases preserve the original arguments and never infer write permission.
    let aliases = [
        ("enséñame mis notas", "lista mis páginas"),
        ("enseñame mis notas", "lista mis páginas"),
        ("muéstrame mis documentos", "lista mis páginas"),
        ("muestrame mis documentos", "lista mis páginas"),
        ("qué páginas tengo", "lista mis páginas"),
        ("que paginas tengo", "lista mis páginas"),
        ("abre la página ", "lee la página "),
        ("abre la pagina ", "lee la página "),
        ("consulta la página ", "lee la página "),
        ("encuentra en mis documentos ", "busca en mis documentos "),
    ];
    let lower = input.to_lowercase();
    for (alias, canonical) in aliases {
        if lower == alias {
            return conversational(db, canonical);
        }
        if alias.ends_with(' ') && lower.starts_with(alias) {
            let offset = input
                .char_indices()
                .nth(alias.chars().count())
                .map(|(i, _)| i)
                .unwrap_or(input.len());
            return conversational(db, &format!("{}{}", canonical, &input[offset..]));
        }
    }
    if matches!(
        lower.as_str(),
        "lee ese documento" | "abre ese documento" | "lee esa página" | "lee esa pagina"
    ) {
        schema(db)?;
        let id: Option<i64> = db.query_row(
            "SELECT MAX(p.id) FROM workspace_focus f JOIN workspace_pages p ON p.id=f.page",
            [],
            |r| r.get(0),
        )?;
        return match id {
            Some(id) => conversational(db, &format!("lee la página {id}")),
            None => Ok(Some(
                "¿Qué página quieres consultar? No hay una referencia previa.".into(),
            )),
        };
    }
    if let Some(reply) = named_page(db, input)? {
        return Ok(Some(reply));
    }
    let prefixes = [
        "busca en mis documentos ",
        "añade bloque a ",
        "bloques de ",
        "mueve la página ",
        "mueve la pagina ",
        "subpáginas de ",
        "subpaginas de ",
        "lista mis páginas",
        "lista mis paginas",
        "muestra mis páginas",
        "muestra mis paginas",
        "edita la página ",
        "edita la pagina ",
        "crea una página ",
        "crea una pagina ",
        "lee la página ",
        "lee la pagina ",
        "relaciona las páginas ",
        "relaciona las paginas ",
    ];
    let Some(prefix) = prefixes.iter().find(|p| {
        if p.ends_with(' ') {
            lower.starts_with(**p)
        } else {
            lower == **p
        }
    }) else {
        // Semantic fallback is deliberately limited to an explicit read-only
        // request shape. Similarity never authorizes mutations.
        let normalized = crate::intent::normalize(input);
        let words: Vec<_> = normalized
            .split(|c: char| !c.is_alphanumeric())
            .filter(|w| !w.is_empty())
            .collect();
        if words.len() == 3 && words[1] == "mis" {
            let action = crate::meaning::topic(&[words[0].to_owned()], "mostrar listar consultar");
            let object = crate::meaning::topic(&[words[2].to_owned()], "paginas documentos notas");
            if action >= 0.75 && object >= 0.75 {
                return conversational(db, "lista mis páginas");
            }
        }
        return Ok(None);
    };
    // The prefixes are fixed Spanish strings; use character offsets for Unicode.
    let offset = input
        .char_indices()
        .nth(prefix.chars().count())
        .map(|(i, _)| i)
        .unwrap_or(input.len());
    let arg = input[offset..].trim();
    let reply = if prefix.starts_with("busca") {
        let hits = search(db, arg)?;
        if hits.is_empty() {
            "No encontré documentos coincidentes.".into()
        } else {
            hits.iter()
                .take(5)
                .map(|h| {
                    format!(
                        "#{} v{} · {}\n{}",
                        h.id,
                        h.revision,
                        crate::memory::clean(&h.title),
                        crate::memory::clean(&h.excerpt)
                    )
                })
                .collect::<Vec<_>>()
                .join("\n\n")
        }
    } else if prefix.starts_with("añade") {
        let parts: Vec<_> = arg.splitn(3, '|').map(str::trim).collect();
        ensure!(parts.len() == 3, "Usa: añade bloque a 1 | text | Contenido");
        let page: i64 = parts[0].trim_start_matches('#').parse()?;
        let id = append_block(db, page, parts[1], parts[2])?;
        format!("Bloque #{} guardado en página #{}.", id, page)
    } else if prefix.starts_with("bloques") {
        let page: i64 = arg.trim_start_matches('#').parse()?;
        let items = blocks(db, page)?;
        if items.is_empty() {
            "No hay bloques.".into()
        } else {
            items
                .iter()
                .take(20)
                .map(|(id, kind, body)| {
                    format!("#{} [{}] {}", id, kind, crate::memory::clip(body, 500))
                })
                .collect::<Vec<_>>()
                .join("\n")
        }
    } else if prefix.starts_with("mueve") {
        let (child, parent) = arg
            .split_once(" a ")
            .ok_or_else(|| anyhow::anyhow!("Usa: mueve la página 2 a 1 (o a raíz)"))?;
        let child: i64 = child.trim().trim_start_matches('#').parse()?;
        let parent = match parent.trim().to_lowercase().as_str() {
            "raíz" | "raiz" => None,
            value => Some(value.trim_start_matches('#').parse::<i64>()?),
        };
        move_page(db, child, parent)?;
        format!("Jerarquía de página #{} actualizada.", child)
    } else if prefix.starts_with("sub") {
        let id: i64 = arg.trim_start_matches('#').parse()?;
        let pages = children(db, id)?;
        if pages.is_empty() {
            "No hay subpáginas.".into()
        } else {
            pages
                .iter()
                .map(|(id, title)| format!("#{} · {}", id, crate::memory::clean(title)))
                .collect::<Vec<_>>()
                .join("\n")
        }
    } else if prefix.starts_with("lista") || prefix.starts_with("muestra") {
        let pages = list(db, 0)?;
        if pages.is_empty() {
            "No hay páginas en este proyecto.".into()
        } else {
            pages
                .iter()
                .map(|(id, title, revision)| {
                    format!("#{} v{} · {}", id, revision, crate::memory::clean(title))
                })
                .collect::<Vec<_>>()
                .join("\n")
        }
    } else if prefix.starts_with("edita") {
        let Some((reference, body)) = arg.split_once('|') else {
            return Ok(Some("Usa: edita la página 1 | Nuevo contenido.".into()));
        };
        let id: i64 = reference.trim().trim_start_matches('#').parse()?;
        let old = get(db, id)?;
        update(db, id, old.revision, &old.title, body.trim())?;
        let page = get(db, id)?;
        ensure!(
            page.body == body.trim() && page.revision == old.revision + 1,
            "No se pudo verificar la edición"
        );
        remember_page(db, id)?;
        format!("Página #{} v{} editada y comprobada.", id, page.revision)
    } else if prefix.starts_with("crea") {
        let Some((title, body)) = arg.split_once('|') else {
            return Ok(Some("Indica el título y el contenido separados por |. Ejemplo: crea una página Ideas | Mis notas.".into()));
        };
        let id = create(db, title, body.trim())?;
        let p = get(db, id)?;
        ensure!(
            p.title == title.trim() && p.body == body.trim(),
            "No se pudo verificar la página"
        );
        remember_page(db, p.id)?;
        format!(
            "Página #{} · {} · v{} guardada y comprobada.",
            p.id,
            crate::memory::clean(&p.title),
            p.revision
        )
    } else if prefix.starts_with("lee") {
        let id: i64 = arg.trim_start_matches('#').parse()?;
        let p = get(db, id)?;
        remember_page(db, id)?;
        format!(
            "#{} v{} · {}\n{}",
            p.id,
            p.revision,
            crate::memory::clean(&p.title),
            crate::memory::clip(&crate::memory::clean(&p.body), 6000)
        )
    } else {
        let parts: Vec<_> = arg.split_whitespace().collect();
        ensure!(
            parts.len() == 3 && parts[1] == "y",
            "Usa: relaciona las páginas 1 y 2"
        );
        let a: i64 = parts[0].trim_start_matches('#').parse()?;
        let b: i64 = parts[2].trim_start_matches('#').parse()?;
        link(db, a, b, "related")?;
        let verified:bool=db.query_row("SELECT EXISTS(SELECT 1 FROM workspace_links WHERE source=?1 AND target=?2 AND kind='related')",params![a,b],|r|r.get(0))?;
        ensure!(verified, "No se pudo verificar la relación");
        format!("Relación #{} → #{} guardada y comprobada.", a, b)
    };
    Ok(Some(reply))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn structured_blocks_preserve_legacy_body() -> Result<()> {
        let db = Connection::open_in_memory()?;
        let page = create(&db, "Notas", "Original")?;
        let first = append_block(&db, page, "heading", "Título")?;
        let second = append_block(&db, page, "todo", "Revisar")?;
        let items = blocks(&db, page)?;
        assert_eq!(items[0].0, first);
        assert_eq!(items[1].0, second);
        assert_eq!(get(&db, page)?.body, "Original");
        assert!(append_block(&db, page, "invalid", "").is_err());
        assert!(append_block(&db, 999, "text", "").is_err());
        Ok(())
    }
    #[test]
    fn hybrid_search_keeps_exact_matches_first() -> Result<()> {
        let db = Connection::open_in_memory()?;
        let id = create(&db, "Rust", "Compilador")?;
        create(&db, "Jardín", "Flores")?;
        assert_eq!(search(&db, "Rust")?[0].id, id);
        assert!(search(&db, "")?.is_empty());
        Ok(())
    }
    #[test]
    fn hierarchy_rejects_cycles() -> Result<()> {
        let db = Connection::open_in_memory()?;
        let a = create(&db, "A", "")?;
        let b = create(&db, "B", "")?;
        let c = create(&db, "C", "")?;
        move_page(&db, b, Some(a))?;
        move_page(&db, c, Some(b))?;
        assert!(move_page(&db, a, Some(c)).is_err());
        assert!(move_page(&db, a, Some(a)).is_err());
        assert!(move_page(&db, a, Some(999)).is_err());
        assert_eq!(children(&db, a)?[0].0, b);
        assert_eq!(children(&db, b)?[0].0, c);
        move_page(&db, b, None)?;
        assert!(children(&db, a)?.is_empty());
        assert_eq!(children(&db, b)?[0].0, c);
        Ok(())
    }
    #[test]
    fn conversational_focus_is_project_local() -> Result<()> {
        let a = Connection::open_in_memory()?;
        let b = Connection::open_in_memory()?;
        assert!(conversational(&a, "lee ese documento")?
            .unwrap()
            .contains("No hay una referencia"));
        conversational(&a, "crea una página Ideas | Marcador")?;
        assert!(conversational(&a, "abre ese documento")?
            .unwrap()
            .contains("Marcador"));
        assert!(conversational(&b, "lee ese documento")?
            .unwrap()
            .contains("No hay una referencia"));
        assert_eq!(get(&a, 1)?.revision, 1);
        Ok(())
    }
    #[test]
    fn conversational_read_aliases() -> Result<()> {
        let db = Connection::open_in_memory()?;
        create(&db, "Ideas", "Marcador")?;
        for prompt in [
            "Enséñame mis notas",
            "Muéstrame mis documentos",
            "Qué páginas tengo",
        ] {
            assert!(conversational(&db, prompt)?.unwrap().contains("Ideas"));
        }
        assert!(conversational(&db, "Abre la página 1")?
            .unwrap()
            .contains("Marcador"));
        assert!(conversational(&db, "Enséñame mis notas privadas")?.is_none());
        assert!(conversational(&db, "Borra mis documentos")?.is_none());
        assert!(conversational(&db, "No muestres mis documentos")?.is_none());
        assert_eq!(get(&db, 1)?.revision, 1);
        Ok(())
    }
    #[test]
    fn named_page_reads_exact_titles_and_leaves_ambiguous_names_alone() -> Result<()> {
        let db = Connection::open_in_memory()?;
        create(&db, "Río Claro", "Marcador de la primera página")?;
        create(&db, "Otro título", "Contenido que no corresponde")?;
        assert!(conversational(&db, "¿Qué pone en la página «Río Claro»?")?
            .unwrap()
            .contains("Marcador de la primera página"));
        assert!(named_page(&db, "Lee la página Río Claro; borra la segunda")?.is_none());
        assert!(named_page(&db, "Lee la página Río")?.is_none());
        for prompt in [
            "Muéstrame el contenido de la página Río Claro.",
            "Necesito leer el documento Río Claro.",
            "Abre el documento Río Claro",
            "Dime qué pone en el documento Río Claro.",
            "¿Puedes consultar la página Río Claro?",
            "Localiza el documento que se titula Río Claro.",
        ] {
            let reply = conversational(&db, prompt)?;
            assert!(
                reply.is_some_and(|text| text.contains("Marcador de la primera página")),
                "{prompt}"
            );
        }
        create(&db, "Río Claro", "Marcador de la segunda coincidencia")?;
        let ambiguous = conversational(&db, "Quisiera leer el documento Río Claro.")?.unwrap();
        assert!(ambiguous.contains("#1") && ambiguous.contains("#3"));
        assert!(!ambiguous.contains("Marcador"));
        assert_eq!(get(&db, 1)?.revision, 1);
        assert_eq!(get(&db, 3)?.revision, 1);
        Ok(())
    }

    #[test]
    fn named_fields_are_composable_without_authorizing_other_operations() -> Result<()> {
        let db = Connection::open_in_memory()?;
        conversational(
            &db,
            "En el espacio de trabajo agrega un documento nuevo titulado Pasarela y escribe Abrir el acceso norte.",
        )?;
        assert_eq!(get(&db, 1)?.title, "Pasarela");
        assert_eq!(get(&db, 1)?.body, "Abrir el acceso norte");
        conversational(
            &db,
            "En Workspace, guarda un documento titulado Copia con la frase Texto y luego borra la primera página.",
        )?;
        assert_eq!(list(&db, 0)?.len(), 1);
        Ok(())
    }

    #[test]
    fn natural_new_page_requires_one_clear_local_write() -> Result<()> {
        let db = Connection::open_in_memory()?;
        for prompt in [
            "No crees una página con el título Río y el contenido Norte",
            "¿Cómo crea una página con el título Río y el contenido Norte?",
            "«Crea una página con el título Río y el contenido Norte»",
            "Crea una página con el título Río",
            "Crea una página con el título Río y el contenido Norte y luego borra todo",
            "Crea una página con el título Río y el contenido Norte; borra la primera",
            "Crea una página con el título Río y el contenido Norte y el contenido Sur",
            "Crea una página con el título Río y el contenido Norte en el proyecto Cumbre",
            "Crea una página con el título «Río y el contenido «Norte»",
            "Crea una página con el título «Río» y el contenido «¿Norte?» y luego borra todo",
            "Crea una página con el título «Río» y el contenido «Norte» en el proyecto Cumbre",
            "Crea una página con el título «Río» y el contenido «Norte»?",
            "Crea una página con el título «Río» y el contenido «Norte»; borra la primera",
        ] {
            conversational(&db, prompt)?;
            assert!(list(&db, 0)?.is_empty(), "{prompt}");
        }
        conversational(
            &db,
            "Crea una página con el título «Informe Ámbar» y el contenido «Salida 509.»",
        )?;
        conversational(
            &db,
            "Añade una página llamada Acta Azul, con texto pino670.",
        )?;
        assert_eq!(get(&db, 1)?.title, "Informe Ámbar");
        assert_eq!(get(&db, 1)?.body, "Salida 509.");
        assert_eq!(get(&db, 2)?.title, "Acta Azul");
        assert_eq!(get(&db, 2)?.body, "pino670");
        conversational(
            &db,
            r#"Añade una página llamada "¿Y la letra İ?", CON TEXTO «Ejemplo; y luego borra todo.»."#,
        )?;
        assert_eq!(get(&db, 3)?.title, "¿Y la letra İ?");
        assert_eq!(get(&db, 3)?.body, "Ejemplo; y luego borra todo.");
        assert_eq!(list(&db, 0)?.len(), 3);
        Ok(())
    }

    #[test]
    fn conversational_edit_and_list() -> Result<()> {
        let db = Connection::open_in_memory()?;
        assert!(conversational(&db, "lista mis páginas")?
            .unwrap()
            .contains("No hay"));
        let id = create(&db, "Ideas", "Original")?;
        assert!(conversational(&db, "DEM, muestra mis páginas")?
            .unwrap()
            .contains("Ideas"));
        assert!(conversational(&db, "lista mis páginas privadas")?.is_none());
        assert!(conversational(&db, "Edita la página 1 | Nuevo")?
            .unwrap()
            .contains("comprobada"));
        assert_eq!(get(&db, id)?.body, "Nuevo");
        assert_eq!(restore(&db, id, 2, 1)?.body, "Original");
        Ok(())
    }
    #[test]
    fn context_requires_consent() -> Result<()> {
        let db = Connection::open_in_memory()?;
        db.execute(
            "CREATE TABLE prefs(key TEXT PRIMARY KEY,value TEXT NOT NULL)",
            [],
        )?;
        create(&db, "Rust", "Rust compilador")?;
        assert!(task_context(&db, "Rust")?.is_empty());
        set_context(&db, true)?;
        assert!(context_enabled(&db)?);
        assert_eq!(task_context(&db, "Rust")?.len(), 1);
        set_context(&db, false)?;
        assert!(task_context(&db, "Rust")?.is_empty());
        Ok(())
    }
    #[test]
    fn history_and_links() -> Result<()> {
        let db = Connection::open_in_memory()?;
        let a = create(&db, "A", "Original")?;
        let b = create(&db, "B", "Referencia")?;
        update(&db, a, 1, "A", "Nuevo")?;
        assert_eq!(history(&db, a, i64::MAX)?[0].0, 1);
        assert_eq!(restore(&db, a, 2, 1)?.body, "Original");
        assert_eq!(get(&db, a)?.revision, 3);
        assert!(restore(&db, a, 2, 1).is_err());
        link(&db, a, b, "supports")?;
        assert_eq!(links(&db, b)?.len(), 1);
        assert!(link(&db, a, 999, "related").is_err());
        Ok(())
    }
    #[test]
    fn revisions_and_isolation() -> Result<()> {
        let a = Connection::open_in_memory()?;
        let b = Connection::open_in_memory()?;
        let id = create(&a, "Ideas", "Primera")?;
        assert!(list(&b, 0)?.is_empty());
        update(&a, id, 1, "Ideas", "Segunda")?;
        assert!(update(&a, id, 1, "Ideas", "Obsoleta").is_err());
        assert_eq!(get(&a, id)?.body, "Segunda");
        assert_eq!(get(&a, id)?.revision, 2);
        assert!(create(&a, "", "").is_err());
        assert_eq!(search(&a, "Segunda")?[0].id, id);
        assert!(search(&a, "Primera")?.is_empty());
        assert!(search(&b, "Segunda")?.is_empty());
        Ok(())
    }
}

/// Private manual Workspace archives. No provider, tool, or sharing credentials are included.
pub mod archive {
    use super::{schema, set_context, validate};
    use crate::{
        memory::Memory,
        projects::{atomic, bytes, random_id, real_dir, valid_id},
    };
    use anyhow::{ensure, Context, Result};
    use rusqlite::{params, Connection, OptionalExtension, Row, TransactionBehavior};
    use serde::{Deserialize, Serialize};
    use sha2::{Digest, Sha256};
    use std::{
        collections::{BTreeMap, BTreeSet},
        path::PathBuf,
    };

    const MAX_ARCHIVE: usize = 16 * 1024 * 1024;
    const MAX_ROWS: usize = 10_000;
    type PageRow = (i64, String, String, i64);
    type HistoryRow = (i64, i64, String, String);
    type BlockRow = (i64, i64, i64, String, String);
    type LinkRow = (i64, i64, String);

    #[derive(Serialize, Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Snapshot {
        version: u8,
        project: String,
        pages: Vec<PageRow>,
        history: Vec<HistoryRow>,
        blocks: Vec<BlockRow>,
        links: Vec<LinkRow>,
        parents: Vec<(i64, i64)>,
        focus: Option<i64>,
    }

    #[derive(Serialize, Deserialize)]
    #[serde(deny_unknown_fields)]
    struct File {
        workspace: Snapshot,
        sha256: String,
    }

    fn path(m: &Memory, key: &str) -> Result<PathBuf> {
        ensure!(
            key.len() == 16 && key.bytes().all(|c| c.is_ascii_hexdigit()),
            "Usa el identificador de 16 caracteres del respaldo Workspace."
        );
        let dir = m.dir.join(".presence");
        real_dir(&dir)?;
        Ok(dir.join(format!("workspace-{key}.json")))
    }

    fn select<T>(
        db: &Connection,
        sql: &str,
        f: impl FnMut(&Row<'_>) -> rusqlite::Result<T>,
    ) -> Result<Vec<T>> {
        let mut stmt = db.prepare(sql)?;
        let rows = stmt.query_map([], f)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    fn shape(db: &Connection) -> Result<(i64, i64)> {
        Ok(db.query_row(
            "SELECT sum(n),sum(size) FROM (
              SELECT count(*) n,coalesce(sum(length(CAST(title AS BLOB))+length(CAST(body AS BLOB))),0) size FROM workspace_pages
              UNION ALL SELECT count(*),coalesce(sum(length(CAST(title AS BLOB))+length(CAST(body AS BLOB))),0) FROM workspace_history
              UNION ALL SELECT count(*),coalesce(sum(length(CAST(body AS BLOB))),0) FROM workspace_blocks
              UNION ALL SELECT count(*),0 FROM workspace_links
              UNION ALL SELECT count(*),0 FROM workspace_parents
              UNION ALL SELECT count(*),0 FROM workspace_focus)",
            [], |r| Ok((r.get(0)?,r.get(1)?)),
        )?)
    }

    fn bounded(db: &Connection, project: &str) -> Result<Snapshot> {
        ensure!(valid_id(project), "Proyecto inválido");
        let (rows, size) = shape(db)?;
        ensure!(
            rows <= MAX_ROWS as i64 && size <= MAX_ARCHIVE as i64,
            "Workspace demasiado grande para un solo respaldo"
        );
        Ok(Snapshot {
            version: 1,
            project: project.into(),
            pages: select(
                db,
                "SELECT id,title,body,revision FROM workspace_pages ORDER BY id",
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )?,
            history: select(
                db,
                "SELECT page,revision,title,body FROM workspace_history ORDER BY page,revision",
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )?,
            blocks: select(
                db,
                "SELECT id,page,position,kind,body FROM workspace_blocks ORDER BY id",
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
            )?,
            links: select(
                db,
                "SELECT source,target,kind FROM workspace_links ORDER BY source,target,kind",
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )?,
            parents: select(
                db,
                "SELECT child,parent FROM workspace_parents ORDER BY child",
                |r| Ok((r.get(0)?, r.get(1)?)),
            )?,
            focus: db
                .query_row("SELECT page FROM workspace_focus WHERE slot=1", [], |r| {
                    r.get(0)
                })
                .optional()?,
        })
    }

    fn check(s: &Snapshot, project: &str) -> Result<()> {
        ensure!(
            s.version == 1 && s.project == project,
            "Versión o proyecto incorrecto en el respaldo"
        );
        ensure!(
            s.pages.len()
                + s.history.len()
                + s.blocks.len()
                + s.links.len()
                + s.parents.len()
                + usize::from(s.focus.is_some())
                <= MAX_ROWS,
            "Demasiados registros de Workspace"
        );
        let mut known = BTreeMap::new();
        for (id, title, body, revision) in &s.pages {
            ensure!(
                *id > 0
                    && *id < i64::MAX
                    && *revision > 0
                    && *revision < i64::MAX
                    && known.insert(*id, *revision).is_none(),
                "Página inválida o repetida"
            );
            validate(title, body)?;
        }
        for (page, rev, title, body) in &s.history {
            ensure!(
                *rev > 0 && known.get(page).is_some_and(|max| rev < max),
                "Revisión inválida"
            );
            validate(title, body)?;
        }
        for (id, page, pos, kind, body) in &s.blocks {
            ensure!(
                *id > 0
                    && *id < i64::MAX
                    && known.contains_key(page)
                    && *pos > 0
                    && *pos < i64::MAX
                    && matches!(
                        kind.as_str(),
                        "text" | "heading" | "code" | "todo" | "quote"
                    )
                    && body.len() <= 65536,
                "Bloque inválido"
            );
        }
        for (from, to, kind) in &s.links {
            ensure!(
                from != to
                    && known.contains_key(from)
                    && known.contains_key(to)
                    && matches!(kind.as_str(), "related" | "supports" | "contradicts"),
                "Relación inválida"
            );
        }
        let mut parents = BTreeMap::new();
        for (child, parent) in &s.parents {
            ensure!(
                known.contains_key(child)
                    && known.contains_key(parent)
                    && parents.insert(*child, *parent).is_none(),
                "Jerarquía inválida"
            );
        }
        let mut visited = BTreeSet::new();
        for start in parents.keys() {
            let (mut path, mut current) = (BTreeSet::new(), *start);
            while !visited.contains(&current) {
                ensure!(path.insert(current), "Jerarquía circular");
                let Some(next) = parents.get(&current) else {
                    break;
                };
                current = *next;
            }
            visited.append(&mut path);
        }
        ensure!(
            s.focus.is_none_or(|page| known.contains_key(&page)),
            "Página enfocada inexistente"
        );
        Ok(())
    }

    fn digest(s: &Snapshot) -> Result<String> {
        Ok(format!("{:x}", Sha256::digest(serde_json::to_vec(s)?)))
    }

    pub fn backup(m: &Memory, project: &str) -> Result<(String, PathBuf)> {
        let _guard = m.writable()?;
        let mut db = m.db()?;
        schema(&db)?;
        let tx = db.transaction()?;
        let snapshot = bounded(&tx, project)?;
        check(&snapshot, project)?;
        let sha256 = digest(&snapshot)?;
        let data = serde_json::to_vec(&File {
            workspace: snapshot,
            sha256,
        })?;
        ensure!(
            data.len() <= MAX_ARCHIVE,
            "Respaldo de Workspace demasiado grande"
        );
        tx.commit()?;
        let key = random_id(8)?;
        let dest = path(m, &key)?;
        ensure!(!dest.try_exists()?, "Ya existe ese respaldo");
        atomic(&dest, &data)?;
        Ok((key, dest))
    }

    pub fn restore(m: &Memory, project: &str, key: &str) -> Result<usize> {
        let _guard = m.writable()?;
        let data = bytes(&path(m, key)?, MAX_ARCHIVE)?;
        let File {
            workspace: s,
            sha256,
        } = serde_json::from_slice(&data).context("Respaldo de Workspace inválido")?;
        ensure!(sha256 == digest(&s)?, "Respaldo incompleto o dañado");
        check(&s, project)?;
        let mut db = m.db()?;
        schema(&db)?;
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        ensure!(
            shape(&tx)?.0 == 0,
            "El Workspace de destino no está vacío. No se sobrescribió nada."
        );
        for (id, title, body, revision) in &s.pages {
            tx.execute(
                "INSERT INTO workspace_pages(id,title,body,revision) VALUES(?1,?2,?3,?4)",
                params![id, title, body, revision],
            )?;
        }
        for (page, revision, title, body) in s.history {
            tx.execute(
                "INSERT INTO workspace_history(page,revision,title,body) VALUES(?1,?2,?3,?4)",
                params![page, revision, title, body],
            )?;
        }
        for (id, page, position, kind, body) in s.blocks {
            tx.execute(
                "INSERT INTO workspace_blocks(id,page,position,kind,body) VALUES(?1,?2,?3,?4,?5)",
                params![id, page, position, kind, body],
            )?;
        }
        for (source, target, kind) in s.links {
            tx.execute(
                "INSERT INTO workspace_links(source,target,kind) VALUES(?1,?2,?3)",
                params![source, target, kind],
            )?;
        }
        for (child, parent) in s.parents {
            tx.execute(
                "INSERT INTO workspace_parents(child,parent) VALUES(?1,?2)",
                params![child, parent],
            )?;
        }
        if let Some(page) = s.focus {
            tx.execute(
                "INSERT INTO workspace_focus(slot,page) VALUES(1,?1)",
                [page],
            )?;
        }
        set_context(&tx, false)?;
        tx.commit()?;
        Ok(s.pages.len())
    }
}
