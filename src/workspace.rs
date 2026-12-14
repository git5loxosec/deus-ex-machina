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
    Ok(())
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
        Ok(())
    }
}
