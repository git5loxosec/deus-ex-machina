use anyhow::{ensure, Result};
use rusqlite::{params, Connection};
use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct Page {
    pub id: i64,
    pub title: String,
    pub body: String,
    pub revision: i64,
}

fn schema(db: &Connection) -> Result<()> {
    db.execute_batch("CREATE TABLE IF NOT EXISTS workspace_pages(
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        title TEXT NOT NULL,
        body TEXT NOT NULL,
        revision INTEGER NOT NULL DEFAULT 1
    );")?;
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
    let indexed: bool = db.query_row("SELECT EXISTS(SELECT 1 FROM workspace_index_meta WHERE version=1)", [], |r| r.get(0))?;
    if !indexed {
        let tx = db.unchecked_transaction()?;
        tx.execute("INSERT INTO workspace_fts(workspace_fts) VALUES('rebuild')", [])?;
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
    if terms.is_empty() { return Ok(vec![]); }
    let expression = terms.iter().map(|t| format!("\"{}\"",t)).collect::<Vec<_>>().join(" OR ");
    let mut stmt = db.prepare("SELECT p.id,p.title,p.revision,snippet(workspace_fts,1,'','',' … ',40)
      FROM workspace_fts JOIN workspace_pages p ON p.id=workspace_fts.rowid
      WHERE workspace_fts MATCH ?1 ORDER BY bm25(workspace_fts,4.0,1.0),p.id DESC LIMIT 12")?;
    let rows = stmt.query_map([expression], |r| Ok(Hit { id:r.get(0)?,title:r.get(1)?,revision:r.get(2)?,excerpt:r.get(3)? }))?;
    Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
}

pub fn context_enabled(db: &Connection) -> Result<bool> {
    Ok(db.query_row("SELECT EXISTS(SELECT 1 FROM prefs WHERE key='workspace_context' AND value='yes')", [], |r| r.get(0))?)
}

pub fn set_context(db: &Connection, enabled: bool) -> Result<()> {
    db.execute("INSERT INTO prefs(key,value) VALUES('workspace_context',?1) ON CONFLICT(key) DO UPDATE SET value=excluded.value", [if enabled {"yes"} else {"no"}])?;
    Ok(())
}

pub fn task_context(db: &Connection, query: &str) -> Result<Vec<Hit>> {
    if !context_enabled(db)? { return Ok(vec![]); }
    let mut hits = search(db, query)?;
    let terms = crate::meaning::terms(query);
    hits.retain(|hit| {
        !crate::memory::sensitive(&hit.title) && !crate::memory::sensitive(&hit.excerpt)
        && crate::meaning::topic(&terms, &format!("{} {}",hit.title,hit.excerpt)) >= crate::meaning::MIN_SCORE
    });
    hits.truncate(3);
    for hit in &mut hits {
        hit.title = crate::memory::clip(&crate::memory::clean(&hit.title),200);
        hit.excerpt = crate::memory::clip(&crate::memory::clean(&hit.excerpt),700);
    }
    Ok(hits)
}

fn validate(title: &str, body: &str) -> Result<()> {
    ensure!(!title.trim().is_empty() && title.chars().count() <= 200, "Título inválido");
    ensure!(body.len() <= 262144, "Documento demasiado grande");
    Ok(())
}

pub fn create(db: &Connection, title: &str, body: &str) -> Result<i64> {
    validate(title, body)?;
    schema(db)?;
    db.execute("INSERT INTO workspace_pages(title,body) VALUES(?1,?2)", params![title.trim(),body])?;
    Ok(db.last_insert_rowid())
}

pub fn get(db: &Connection, id: i64) -> Result<Page> {
    schema(db)?;
    Ok(db.query_row("SELECT id,title,body,revision FROM workspace_pages WHERE id=?1", [id], |r| {
        Ok(Page { id:r.get(0)?, title:r.get(1)?, body:r.get(2)?, revision:r.get(3)? })
    })?)
}

pub fn update(db: &Connection, id: i64, revision: i64, title: &str, body: &str) -> Result<()> {
    validate(title, body)?;
    schema(db)?;
    ensure!(db.execute("UPDATE workspace_pages SET title=?1,body=?2,revision=revision+1 WHERE id=?3 AND revision=?4", params![title.trim(),body,id,revision])? == 1, "Página inexistente o revisión desactualizada");
    Ok(())
}

pub fn list(db: &Connection, after: i64) -> Result<Vec<(i64,String,i64)>> {
    schema(db)?;
    let mut stmt = db.prepare("SELECT id,title,revision FROM workspace_pages WHERE id>?1 ORDER BY id LIMIT 50")?;
    let rows = stmt.query_map([after], |r| Ok((r.get(0)?,r.get(1)?,r.get(2)?)))?;
    Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn context_requires_consent() -> Result<()> {
        let db = Connection::open_in_memory()?;
        db.execute("CREATE TABLE prefs(key TEXT PRIMARY KEY,value TEXT NOT NULL)", [])?;
        create(&db,"Rust","Rust compilador")?;
        assert!(task_context(&db,"Rust")?.is_empty());
        set_context(&db,true)?;
        assert!(context_enabled(&db)?);
        assert_eq!(task_context(&db,"Rust")?.len(),1);
        set_context(&db,false)?;
        assert!(task_context(&db,"Rust")?.is_empty());
        Ok(())
    }
    #[test]
    fn revisions_and_isolation() -> Result<()> {
        let a = Connection::open_in_memory()?;
        let b = Connection::open_in_memory()?;
        let id = create(&a, "Ideas", "Primera")?;
        assert!(list(&b,0)?.is_empty());
        update(&a,id,1,"Ideas","Segunda")?;
        assert!(update(&a,id,1,"Ideas","Obsoleta").is_err());
        assert_eq!(get(&a,id)?.body,"Segunda");
        assert_eq!(get(&a,id)?.revision,2);
        assert!(create(&a,"","").is_err());
        assert_eq!(search(&a,"Segunda")?[0].id,id);
        assert!(search(&a,"Primera")?.is_empty());
        assert!(search(&b,"Segunda")?.is_empty());
        Ok(())
    }
}
