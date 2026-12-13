//! Índice incremental de símbolos. Solo se guardan nombres y líneas, nunca texto fuente.
use crate::{
    memory::{clean, clip, sensitive, Memory},
    projects,
};
use anyhow::Result;
use rusqlite::params;
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, HashSet},
    os::unix::fs::MetadataExt,
    path::Path,
};
fn symbols(src: &str) -> Vec<String> {
    let mut out = vec![];
    for (i, line) in src.lines().enumerate() {
        let t = line
            .trim_start()
            .trim_start_matches("export ")
            .trim_start_matches("pub ")
            .trim_start_matches("async ");
        if ![
            "function ",
            "fn ",
            "def ",
            "class ",
            "struct ",
            "enum ",
            "impl ",
            "const ",
            "interface ",
            "type ",
            "trait ",
            "mod ",
        ]
        .iter()
        .any(|key| t.starts_with(key))
            || sensitive(line)
        {
            continue;
        }
        if let Some(k) = t
            .split_whitespace()
            .nth(1)
            .and_then(|s| s.split(['(', '{', '<', '=', ':', ';']).next())
        {
            if k.len() > 2 && k.len() < 56 && k.chars().all(|c| c.is_alphanumeric() || c == '_') {
                out.push(format!("{}:{}", i + 1, k));
            }
        }
        if out.len() == 300 {
            break;
        }
    }
    out
}
pub fn map(dir: &Path, terms: &[&str]) -> Result<Value> {
    let files = projects::files(dir)?;
    from_files(dir, terms, &files)
}
pub fn from_files(dir: &Path, terms: &[&str], files: &[projects::Entry]) -> Result<Value> {
    let (_, mut conn) = Memory::connect(dir.to_path_buf())?;
    conn.execute_batch("CREATE TABLE IF NOT EXISTS symbols(path TEXT PRIMARY KEY,stamp TEXT NOT NULL,lines INTEGER NOT NULL, names TEXT NOT NULL)")?;
    let mut cache = BTreeMap::new();
    {
        let mut stmt = conn.prepare("SELECT path,stamp,lines,names FROM symbols")?;
        for row in stmt.query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                (
                    r.get::<_, String>(1)?,
                    r.get::<_, usize>(2)?,
                    r.get::<_, String>(3)?,
                ),
            ))
        })? {
            let (k, v) = row?;
            cache.insert(k, v);
        }
    }
    let mut next = vec![];
    let mut budget = 24 * 1024 * 1024u64;
    let mut ranked = Vec::new();
    let mut candidates = Vec::new();
    let mut paths = HashSet::new();
    for f in files {
        let path = &f.path;
        if !matches!(
            path.rsplit('.').next().unwrap_or(""),
            "html"
                | "css"
                | "js"
                | "mjs"
                | "ts"
                | "tsx"
                | "jsx"
                | "py"
                | "rs"
                | "toml"
                | "md"
                | "vue"
                | "svelte"
                | "go"
                | "json"
                | "kt"
                | "java"
                | "c"
                | "cpp"
                | "h"
                | "sh"
        ) || path.contains("vendor/")
        {
            continue;
        }
        paths.insert(path.as_str());
        let name = path.to_lowercase();
        let mut score = terms.iter().filter(|w| name.contains(**w)).count() * 15;
        let base = path.rsplit('/').next().unwrap_or("");
        if matches!(
            base,
            "index.html"
                | "main.rs"
                | "main.py"
                | "package.json"
                | "Cargo.toml"
                | "README.md"
                | "extension.js"
                | "studio.css"
                | "App.tsx"
        ) {
            score += 3
        }
        if terms.iter().any(|w| {
            matches!(
                (*w, base),
                (
                    "efecto" | "fondo" | "wallpaper" | "particulas",
                    "universe.js"
                ) | ("boton" | "control" | "funcion", "extension.js")
                    | ("memoria" | "recordar", "memory.rs")
            )
        }) {
            score += 45
        }
        candidates.push((score, f))
    }
    candidates.sort_by_key(|v| std::cmp::Reverse(v.0));
    let mut covered = 0;
    for (mut score, f) in candidates {
        let path = &f.path;
        let meta = std::fs::symlink_metadata(dir.join(path))?;
        let stamp = format!(
            "{}:{}:{}:{}",
            meta.ino(),
            meta.mtime(),
            meta.mtime_nsec(),
            meta.len()
        );
        let (lines, names) =
            if let Some((_, lines, names)) = cache.get(path).filter(|e| e.0 == stamp) {
                covered += 1;
                (*lines, names.lines().map(String::from).collect::<Vec<_>>())
            } else if f.size <= budget && f.size <= projects::MAX_TEXT as u64 {
                budget -= f.size;
                let Ok(src) = projects::read_text(dir, path) else {
                    continue;
                };
                let names = symbols(&src);
                let lines = src.lines().count();
                next.push((path, stamp, lines, names.join("\n")));
                covered += 1;
                (lines, names)
            } else {
                (0, vec![])
            };
        let mut tagged: Vec<_> = names
            .into_iter()
            .map(|name| {
                let lower = name.to_lowercase();
                (terms.iter().any(|w| lower.contains(w)), name)
            })
            .collect();
        tagged.sort_by_key(|x| !x.0);
        if tagged.first().is_some_and(|v| v.0) {
            score += 32
        }
        ranked.push((score, path, lines, tagged));
    }
    let tx = conn.transaction()?;
    for (p, stamp, num, names) in &next {
        tx.execute(
            "INSERT OR REPLACE INTO symbols VALUES(?,?,?,?)",
            params![p, stamp, num, names],
        )?;
    }
    for k in cache.keys().filter(|k| !paths.contains(k.as_str())) {
        tx.execute("DELETE FROM symbols WHERE path=?", [k])?;
    }
    tx.commit()?;
    ranked.sort_by_key(|v| std::cmp::Reverse(v.0));
    let items=ranked.into_iter().take(16).map(|(_,path,lines,names)|json!({
     "ruta":clip(&clean(path),180),"lineas":lines,"simbolos":names.into_iter().take(10).map(|x|x.1).collect::<Vec<_>>()
 })).collect::<Vec<_>>();
    Ok(
        json!({"total":files.len(),"compatibles":paths.len(),"indexados":covered,"actualizados":next.len(),"entradas":items}),
    )
}
