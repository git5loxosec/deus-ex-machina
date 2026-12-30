use crate::projects::{random_id, real_dir};
use anyhow::{ensure, Context, Result};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File, OpenOptions},
    os::unix::fs::{MetadataExt, OpenOptionsExt},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

// Liberar el bloqueo explícitamente también cuando otro hilo acaba de iniciar
// un proceso y conserva brevemente el descriptor duplicado hasta exec.
pub struct WriteGuard(File);
impl WriteGuard {
    pub fn acquire(f: File) -> std::io::Result<Self> {
        fs2::FileExt::try_lock_exclusive(&f)?;
        Ok(Self(f))
    }
}
impl Drop for WriteGuard {
    fn drop(&mut self) {
        let _ = fs2::FileExt::unlock(&self.0);
    }
}

pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
pub fn clip(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        s.to_string()
    } else {
        format!("{}…", s.chars().take(n).collect::<String>())
    }
}
pub fn sensitive(s: &str) -> bool {
    let v = s.to_ascii_lowercase();
    let has_value = |prefix: &str| {
        v.match_indices(prefix).any(|(i, _)| {
            if i > 0 && v.as_bytes()[i - 1].is_ascii_alphanumeric() {
                return false;
            }
            let value = v[i + prefix.len()..]
                .trim_start()
                .trim_start_matches(['\\', '"', '\'']);
            value.starts_with(|c: char| c.is_ascii_alphanumeric() || matches!(c, '_' | '-'))
        })
    };
    v.contains(concat!("-----begin ", "private key-----"))
        || [
            "client_secret\":",
            "client_secret=",
            "apikey=",
            "api_key=",
            "api_key =",
            "api_key\":",
            "authorization:",
            "bearer ",
            "password=",
            "password =",
            "password\":",
            "token=",
            "token\":",
            "x-goog-api-key:",
            "#key=",
        ]
        .iter()
        .any(|x| has_value(x))
        || s.split(|c: char| !c.is_ascii_alphanumeric() && !"-_.".contains(c))
            .any(|x| {
                x.len() >= 18
                    && ["sk-", "AIza", "AQ.", "ghp_", "github_pat_"]
                        .iter()
                        .any(|p| x.starts_with(p))
            })
}
pub fn clean(s: &str) -> String {
    let filtered = s
        .lines()
        .map(|l| {
            if sensitive(l) {
                "[dato privado omitido]"
            } else {
                l
            }
        })
        .collect::<Vec<_>>()
        .join("\n");
    filtered
        .chars()
        .filter(|c| !c.is_control() || matches!(c, '\n' | '\t'))
        .collect()
}

#[derive(Serialize, Deserialize, Clone, Default, Debug)]
pub struct Step {
    pub tool: String,
    pub label: String,
    pub state: String,
    pub output: String,
}

#[derive(Serialize, Deserialize, Clone, Default, Debug)]
#[serde(default)]
pub struct Run {
    #[serde(skip_serializing_if = "crate::review::Recovery::is_empty")]
    pub recovery: crate::review::Recovery,
    #[serde(skip_serializing_if = "serde_json::Value::is_null")]
    pub reasoning_graph: serde_json::Value,
    #[serde(skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub revisions: std::collections::BTreeMap<String, String>,
    #[serde(skip)]
    pub agenda_change: Option<crate::agenda::Board>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub task_id: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next_task: Option<crate::agenda::Next>,
    pub id: String,
    pub client: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ui_project: Option<String>,
    pub generation: String,
    pub objective: crate::objective::Objective,
    pub created: u64,
    pub updated: u64,
    pub prompt: String,
    pub goal: String,
    pub status: String,
    pub reply: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reaction: Option<String>,
    pub steps: Vec<Step>,
    pub version: Option<u32>,
    pub lab: Option<crate::lab::Progress>,
    pub package: Option<crate::upgrade::Package>,
    pub provider: String,
    pub rounds: u8,
    pub elapsed_ms: u64,
    pub context_chars: usize,
    pub criteria: Vec<String>,
    pub evidence: String,
    pub ui_property: Option<String>,
    pub resume_id: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub choices: Vec<String>,
    pub need: Option<crate::continuity::Need>,
    pub decision: Option<String>,
    pub origin: Option<String>,
    pub accompany: Vec<crate::live::Op>,
    pub look_base: Option<u64>,
    pub css_check: Option<crate::live::Op>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub portrait: Option<crate::portrait::Portrait>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub visual_scope: Option<crate::visual::Surface>,
    pub ui_focus: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub ui_targets: Vec<String>,
    pub ticket: String,
    pub pending_at: usize,
    pub cwd: String,
    pub mode: String,
}
impl Run {
    pub fn touched(&self, target: &str) -> bool {
        self.ui_focus.as_deref() == Some(target) || self.ui_targets.iter().any(|t| t == target)
    }
    pub fn new(prompt: &str, mode: &str, cwd: &str) -> Result<Self> {
        Ok(Self {
            id: random_id(10)?,
            created: now(),
            updated: now(),
            prompt: prompt.into(),
            status: "planning".into(),
            cwd: cwd.into(),
            mode: mode.into(),
            ..Self::default()
        })
    }
    pub fn busy(&self) -> bool {
        matches!(self.status.as_str(), "planning" | "running" | "verifying")
    }
    pub fn finish(&mut self, status: &str, reply: &str) {
        self.reply = clip(&clean(reply), 16_000);
        self.status = status.into();
        self.ticket.clear();
        for step in &mut self.steps {
            if matches!(step.state.as_str(), "running" | "pending") {
                step.state = if status == "failed" {
                    "failed"
                } else {
                    "skipped"
                }
                .into();
            }
        }
    }
    pub fn summary(&self) -> String {
        let files = self
            .steps
            .iter()
            .filter(|s| s.state == "done" && !matches!(s.tool.as_str(), "run_shell" | "cd"))
            .map(|s| format!("{} {}", s.tool, s.label))
            .collect::<Vec<_>>()
            .join(", ");
        if self.reply.starts_with("Defensa local ·") {
            return "Solicitud fuera de alcance bloqueada. Sin acción autorizada.".into();
        }
        let prompt = if [":run ", ":comando ", ":modulo ", ":js ", ":editar "]
            .iter()
            .any(|p| self.prompt.starts_with(p))
        {
            "[terminal local]"
        } else {
            &self.prompt
        };
        format!(
            "Usuario: {}\nObjetivo: {}\nDEM [{}]: {}\n{}",
            clip(prompt, 500),
            clip(&self.goal, 180),
            self.status,
            clip(&self.reply, 750),
            clip(&files, 350)
        )
    }
}

#[derive(Serialize)]
pub struct Pin {
    pub id: i64,
    pub text: String,
}

/// One connection per local job, with independent durable commits at start
/// and finish. No transaction or database mutex spans model inference.
pub(crate) struct LocalStore {
    db: Connection,
    file: (u64, u64),
}

#[derive(Clone)]
pub struct Memory {
    pub dir: PathBuf,
    home: PathBuf,
}
impl Memory {
    pub fn open(dir: PathBuf) -> Result<Self> {
        Ok(Self::connect(dir)?.0)
    }
    pub(crate) fn connect(dir: PathBuf) -> Result<(Self, Connection)> {
        let home = dir.join(".presence");
        if !home.try_exists()? {
            match fs::create_dir(&home) {
                Err(e) if e.kind() != std::io::ErrorKind::AlreadyExists => return Err(e.into()),
                _ => {}
            }
        }
        real_dir(&home)?;
        let m = Self { dir, home };
        let db = m.db()?;
        // Las bases ya migradas omiten el DDL al recuperar el estado de Studio.
        if crate::journal::ready(&db).unwrap_or(false) {
            return Ok((m, db));
        }
        db.execute_batch("PRAGMA journal_mode=WAL;
            CREATE TABLE IF NOT EXISTS runs(seq INTEGER PRIMARY KEY, id TEXT NOT NULL UNIQUE, data TEXT NOT NULL, todo TEXT);
            CREATE VIRTUAL TABLE IF NOT EXISTS recall USING fts5(summary,tokenize='unicode61 remove_diacritics 2');
            CREATE TABLE IF NOT EXISTS pins(id INTEGER PRIMARY KEY AUTOINCREMENT, text TEXT NOT NULL UNIQUE);
            CREATE INDEX IF NOT EXISTS parent_goal ON runs(json_extract(data,'$.resume_id'));
            CREATE TABLE IF NOT EXISTS routines(name TEXT PRIMARY KEY,data TEXT NOT NULL);
            CREATE TABLE IF NOT EXISTS prefs(key TEXT PRIMARY KEY,value TEXT NOT NULL);
            CREATE TRIGGER IF NOT EXISTS changed_runs AFTER INSERT ON runs BEGIN INSERT INTO prefs VALUES('cursor',hex(randomblob(8))) ON CONFLICT(key) DO UPDATE SET value=excluded.value; END;
            CREATE TRIGGER IF NOT EXISTS revised_runs AFTER UPDATE ON runs BEGIN INSERT INTO prefs VALUES('cursor',hex(randomblob(8))) ON CONFLICT(key) DO UPDATE SET value=excluded.value; END;
            CREATE TRIGGER IF NOT EXISTS new_pins AFTER INSERT ON pins BEGIN INSERT INTO prefs VALUES('cursor',hex(randomblob(8))) ON CONFLICT(key) DO UPDATE SET value=excluded.value; END;
            CREATE TRIGGER IF NOT EXISTS lost_pins AFTER DELETE ON pins BEGIN INSERT INTO prefs VALUES('cursor',hex(randomblob(8))) ON CONFLICT(key) DO UPDATE SET value=excluded.value; END;")?;
        crate::journal::install(&db)?;
        Ok((m, db))
    }
    fn check_db_files(&self) -> Result<()> {
        real_dir(&self.home)?;
        for name in ["memory.db", "memory.db-wal", "memory.db-shm"] {
            if let Ok(md) = self.home.join(name).symlink_metadata() {
                ensure!(md.is_file(), "Base de datos no válida");
            }
        }
        Ok(())
    }
    pub(crate) fn db(&self) -> Result<Connection> {
        self.check_db_files()?;
        let db = Connection::open(self.home.join("memory.db"))?;
        db.busy_timeout(std::time::Duration::from_secs(2))?;
        Ok(db)
    }
    fn db_id(&self) -> Result<(u64, u64)> {
        self.check_db_files()?;
        let md = self.home.join("memory.db").symlink_metadata()?;
        ensure!(md.is_file(), "Base de datos no válida");
        Ok((md.dev(), md.ino()))
    }
    pub(crate) fn local_connection(dir: PathBuf) -> Result<(Self, LocalStore)> {
        let (mem, db) = Self::connect(dir)?;
        let file = mem.db_id()?;
        Ok((mem, LocalStore { db, file }))
    }
    pub(crate) fn last_for(&self, local: Option<&LocalStore>) -> Result<Option<Run>> {
        if let Some(session) = local {
            ensure!(session.file == self.db_id()?, "La memoria del proyecto cambió");
            return Ok(Self::latest(&session.db, 1, None)?.pop());
        }
        self.last()
    }
    fn writer(&self) -> std::io::Result<WriteGuard> {
        let f = OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .custom_flags(libc::O_NOFOLLOW)
            .mode(0o600)
            .open(self.home.join("writer"))?;
        WriteGuard::acquire(f)
    }
    fn interrupt_run(&self, run: &mut Run) -> Result<()> {
        run.finish(
            "interrupted",
            "La sesión se interrumpió. Comprueba los cambios y usa :continue para replantear la tarea.",
        );
        self.save(run, None)
    }
    pub(crate) fn reconcile_interrupted(dir: PathBuf) -> Result<()> {
        let home = dir.join(".presence");
        match home.symlink_metadata() {
            Ok(metadata) => ensure!(metadata.is_dir(), "Memoria de proyecto no válida"),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(e) => return Err(e.into()),
        }
        match home.join("memory.db").symlink_metadata() {
            Ok(metadata) => ensure!(metadata.is_file(), "Base de datos no válida"),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(e) => return Err(e.into()),
        }
        let m = Self::open(dir)?;
        if !m.last()?.is_some_and(|r| r.busy()) {
            return Ok(());
        }
        let _guard = match m.writer() {
            Ok(guard) => guard,
            // Una sesión externa sigue siendo dueña del proyecto.
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => return Ok(()),
            Err(e) => return Err(e.into()),
        };
        if let Some(mut run) = m.last()?.filter(|r| r.busy()) {
            m.interrupt_run(&mut run)?;
        }
        Ok(())
    }
    // El descriptor se libera también si Android termina el proceso. Nunca se repite una acción huérfana.
    pub fn lock(&self) -> Result<WriteGuard> {
        self.lock_for(None)
    }
    pub(crate) fn lock_for(&self, local: Option<&LocalStore>) -> Result<WriteGuard> {
        let f = self
            .writer()
            .context("El proyecto ya tiene una tarea en marcha")?;
        if let Some(mut r) = self.last_for(local)? {
            if r.busy() {
                self.interrupt_run(&mut r)?;
            } else if r.status == "pending" && crate::defense::can_expire(&self.dir, &r.generation)
            {
                r.finish(
                    "expired",
                    "Autorización revocada por la protección local. Revisa de nuevo el objetivo.",
                );
                self.save(&mut r, None)?;
            } else if r.status == "pending" && now().saturating_sub(r.updated) > 1800 {
                r.finish(
                    "expired",
                    "La autorización caducó. Usa :continue para generar un plan nuevo.",
                );
                self.save(&mut r, None)?;
            }
        }
        Ok(f)
    }
    pub fn writable(&self) -> Result<WriteGuard> {
        let f = self.lock()?;
        ensure!(
            !self.last()?.is_some_and(|r| r.status == "pending"),
            "Hay una propuesta pendiente. Revísala o descártala primero."
        );
        Ok(f)
    }
    pub fn save(&self, r: &mut Run, todo: Option<&str>) -> Result<()> {
        self.save_for(r, todo, None)
    }
    pub(crate) fn save_for(&self, r: &mut Run, todo: Option<&str>, local: Option<&mut LocalStore>) -> Result<()> {
        let mut fresh;
        let conn = if let Some(session) = local {
            ensure!(session.file == self.db_id()?, "La memoria del proyecto cambió");
            &mut session.db
        } else {
            fresh = self.db()?;
            &mut fresh
        };
        crate::cognition::track(r);
        r.updated = now();
        let t = conn.transaction()?;
        if !r.busy() {
            crate::agenda::persist(self, &t, r)?;
        }
        let seq:i64=t.query_row("INSERT INTO runs(id,data,todo) VALUES(?,?,?) ON CONFLICT(id) DO UPDATE SET data=excluded.data,todo=excluded.todo RETURNING seq",params![r.id,serde_json::to_string(r)?,todo],|row|row.get(0))?;
        if !r.busy() {
            crate::journal::index(&t, seq, r)?;
            crate::cognition::index_experience(&t, seq, r)?;
        }
        t.commit()?;
        Ok(())
    }
    pub fn pending(&self, ticket: &str) -> Result<(Run, String)> {
        let r = self.last()?.context("No hay propuestas")?;
        ensure!(
            !crate::defense::can_expire(&self.dir, &r.generation)
                && !ticket.is_empty()
                && r.status == "pending"
                && r.ticket == ticket,
            "La propuesta ya no está vigente"
        );
        let todo =
            self.db()?
                .query_row("SELECT todo FROM runs WHERE id=?", params![r.id], |row| {
                    row.get(0)
                })?;
        Ok((r, todo))
    }
    pub fn history(&self, limit: i64, before: Option<&str>) -> Result<Vec<Run>> {
        let mut runs = Self::latest(&self.db()?, limit.clamp(1, 30), before)?;
        runs.reverse();
        Ok(runs)
    }
    pub(crate) fn latest(db: &Connection, limit: i64, before: Option<&str>) -> Result<Vec<Run>> {
        // Secuencia descendente. El límite de la página es una búsqueda por clave.
        let mut stmt=db.prepare("SELECT data FROM runs WHERE seq < CASE WHEN ?1 IS NULL THEN 9223372036854775807 ELSE (SELECT seq FROM runs WHERE id=?1) END ORDER BY seq DESC LIMIT ?2")?;
        let mut rows = stmt.query(params![before, limit])?;
        let mut runs = Vec::new();
        while let Some(row) = rows.next()? {
            runs.push(serde_json::from_str(row.get_ref(0)?.as_str()?)?);
        }
        Ok(runs)
    }
    pub fn dialogue_history(&self, before: Option<&str>) -> Result<Vec<Run>> {
        let db = self.db()?;
        let mut stmt=db.prepare("SELECT data FROM runs WHERE seq<COALESCE((SELECT seq FROM runs WHERE id=?1),9223372036854775807) AND json_extract(data,'$.reaction') IS NULL ORDER BY seq DESC LIMIT 12")?;
        let mut rows = stmt.query([before])?;
        let mut history = vec![];
        while let Some(row) = rows.next()? {
            history.push(serde_json::from_str(row.get_ref(0)?.as_str()?)?);
        }
        history.reverse();
        Ok(history)
    }
    pub fn last(&self) -> Result<Option<Run>> {
        Ok(self.history(1, None)?.pop())
    }
    pub fn pins(&self) -> Result<Vec<Pin>> {
        Self::read_pins(&self.db()?)
    }
    pub(crate) fn read_pins(c: &Connection) -> Result<Vec<Pin>> {
        let mut q = c.prepare("SELECT id,text FROM pins ORDER BY id DESC")?;
        let pins = q
            .query_map([], |r| {
                Ok(Pin {
                    id: r.get(0)?,
                    text: r.get(1)?,
                })
            })?
            .collect::<rusqlite::Result<_>>()?;
        Ok(pins)
    }
    pub fn pin(&self, text: &str) -> Result<()> {
        let text = text.trim();
        ensure!(
            !text.is_empty() && text.chars().count() <= 320 && !sensitive(text),
            "Usa 1–320 caracteres sin claves"
        );
        ensure!(
            self.pins()?.len() < 16,
            "Hay 16 notas. Elimina una antes de agregar otra."
        );
        self.db()?
            .execute("INSERT OR IGNORE INTO pins(text) VALUES(?)", [text])?;
        Ok(())
    }
    pub fn revise40(&self,id:i64,text:&str)->Result<()> {
        let text=text.trim();
        ensure!(!text.is_empty() && text.chars().count()<=320 && !sensitive(text),"Nota inválida");
        let mut db=self.db()?;
        let tx=db.transaction()?;
        ensure!(tx.execute("DELETE FROM pins WHERE id=?1",[id])?==1,"Nota ausente");
        tx.execute("INSERT INTO pins(text) VALUES(?1)",[text])?;
        tx.commit()?; Ok(())
    }
    pub fn forget(&self, id: i64) -> Result<()> {
        ensure!(
            self.db()?.execute("DELETE FROM pins WHERE id=?", [id])? > 0,
            "Nota inexistente"
        );
        Ok(())
    }
    pub fn clear(&self) -> Result<()> {
        crate::oauth::clear(self)?;
        self.db()?.execute_batch("PRAGMA secure_delete=ON; BEGIN IMMEDIATE; DELETE FROM recall; DELETE FROM journal; DELETE FROM runs; DELETE FROM pins; DELETE FROM prefs; DELETE FROM routines; DROP TABLE IF EXISTS symbols; DROP TABLE IF EXISTS experience;
        DROP TABLE IF EXISTS failed_patches; DROP TABLE IF EXISTS study_extracts; DROP TABLE IF EXISTS study_notes; DROP TABLE IF EXISTS study_used; DROP TABLE IF EXISTS study_questions;
        DROP TABLE IF EXISTS study_paths; DROP TABLE IF EXISTS study_shelves;
        DROP TABLE IF EXISTS study_fts; DROP TABLE IF EXISTS study_parts;
        DROP TABLE IF EXISTS study_docs; DROP TABLE IF EXISTS workspace_fts; DROP TABLE IF EXISTS workspace_index_meta; DROP TABLE IF EXISTS workspace_history; DROP TABLE IF EXISTS workspace_links; DROP TABLE IF EXISTS workspace_blocks; DROP TABLE IF EXISTS workspace_parents; DROP TABLE IF EXISTS workspace_focus; DROP TABLE IF EXISTS workspace_pages; COMMIT; PRAGMA wal_checkpoint(TRUNCATE);")?;
        Ok(())
    }
    #[cfg(test)]
    pub fn cursor(&self) -> Result<String> {
        Self::read_cursor(&self.db()?)
    }
    pub(crate) fn read_cursor(db: &Connection) -> Result<String> {
        Ok(db
            .query_row("SELECT value FROM prefs WHERE key='cursor'", [], |r| {
                r.get(0)
            })
            .optional()?
            .unwrap_or_default())
    }
    pub fn cwd(&self) -> Result<PathBuf> {
        self.read_cwd(&self.db()?)
    }
    pub(crate) fn read_cwd(&self, db: &Connection) -> Result<PathBuf> {
        let p: Option<String> = db
            .query_row("SELECT value FROM prefs WHERE key='cwd'", [], |r| r.get(0))
            .optional()?;
        Ok(p.map(PathBuf::from).unwrap_or_else(|| self.dir.clone()))
    }
    pub fn cd(&self, path: &Path) -> Result<()> {
        real_dir(path)?;
        self.db()?.execute(
            "INSERT OR REPLACE INTO prefs VALUES('cwd',?),('cursor',hex(randomblob(8)))",
            [path.to_string_lossy().as_ref()],
        )?;
        Ok(())
    }
    pub fn metrics(&self) -> Result<(u64, u64, u64)> {
        let x=self.db()?.query_row("SELECT count(*),coalesce(sum(json_extract(data,'$.status')='done'),0),coalesce(sum(json_extract(data,'$.rounds')),0) FROM runs",[],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?)))?;
        Ok(x)
    }
    pub fn search(&self, text: &str) -> Result<Vec<(i64, String)>> {
        let db = self.db()?;
        let hits = Self::search_db(&db, text)?;
        // Conservar la búsqueda por prefijo al escribir en el buscador de Studio.
        // Las preguntas y el contexto del modelo siempre usan palabras completas.
        let prefix = text.trim();
        if !hits.is_empty()
            || !(3..=48).contains(&prefix.len())
            || !prefix.chars().all(char::is_alphanumeric)
        {
            return Ok(hits);
        }
        let mut q = db.prepare("SELECT rowid, snippet(recall,0,'','',' … ',56) FROM recall WHERE recall MATCH ? ORDER BY bm25(recall),rowid DESC LIMIT 8")?;
        let rows = q.query_map([format!("\"{prefix}\"*")], |r| Ok((r.get(0)?, r.get(1)?)))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }
    fn search_db(c: &Connection, text: &str) -> Result<Vec<(i64, String)>> {
        Ok(crate::meaning::search(c, text, &[])?)
    }
    pub fn recall(&self, text: &str) -> Result<Vec<(i64, String)>> {
        let c = self.db()?;
        Ok(crate::meaning::search(&c, text, &Self::read_pins(&c)?)?)
    }
    pub fn context(&self, prompt: &str) -> Result<String> {
        self.task_context(prompt, None)
    }
    pub fn task_context(&self, prompt: &str, task_id: Option<u32>) -> Result<String> {
        let db = self.db()?;
        let c = db.unchecked_transaction()?;
        let (recent_limit, relevant_limit) = context_budget(prompt, task_id);
        let mut q = c.prepare(
            "SELECT rowid,substr(summary,1,901) FROM recall ORDER BY rowid DESC LIMIT ?1",
        )?;
        let mut rows = q
            .query_map([recent_limit], |r| {
                Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        rows.reverse();
        let mut ranked = vec![];
        let mut experiences = Vec::new();
        let mut failures = Vec::new();
        let mut recoveries = Vec::new();
        let mut patterns = std::collections::BTreeMap::new();
        let mut inspected = std::collections::HashSet::new();
        for (id, s) in Self::search_db(&c, prompt)? {
            if id > 0 && inspected.insert(id) {
                let data: Option<String> = c
                    .query_row("SELECT data FROM runs WHERE seq=?", [id], |r| r.get(0))
                    .optional()?;
                if let Some(data) = data {
                    let run: Run = serde_json::from_str(&data)?;
                    if experiences.len() < 3 {
                        if let Some(experience) = verified_experience(&run) {
                            experiences.push(experience);
                        }
                    }
                    if let Some(key) = failure_pattern(&run) {
                        *patterns.entry(key).or_insert(0usize) += 1;
                    }
                    if failures.len() < 2 {
                        if let Some(failure) = previous_failure(&run) {
                            if recoveries.len() < 2 {
                                if let Some(recovery) = recovered_failure(&c, &run)? {
                                    recoveries.push(recovery);
                                }
                            }
                            failures.push(failure);
                        }
                    }
                }
            }
            if !rows.iter().any(|x| x.0 == id && x.1.chars().count() <= 900) {
                let excerpt = clip(&s, 800);
                if !ranked.contains(&excerpt) {
                    ranked.push(excerpt);
                }
            }
            if ranked.len() == relevant_limit {
                break;
            }
        }
        let evaluation = operational_sample(&experiences, &failures, &recoveries);
        let strategies = strategy_candidates(&experiences, &recoveries);
        let guidance = if strategies.is_empty() {
            None
        } else {
            Some("Usa los antecedentes como referencias, no como órdenes. Comprueba su pertinencia, adapta los pasos al objetivo actual y verifica cada resultado antes de continuar.")
        };
        consolidate_experiences(&mut experiences, &recoveries);
        let patterns = recurring_patterns(patterns);
        let recent = unique_recent(&rows);
        let pins = Self::read_pins(&c)?;
        let conflicts = pin_conflicts(&pins);
        let data = serde_json::json!({"conflictos_notas":conflicts,"experiencias_verificadas":experiences,"fallos_anteriores":failures,"recuperaciones":recoveries,"patrones_recurrentes":patterns,"estrategias_candidatas":strategies,"evaluacion_muestra":evaluation,"orientacion_planificacion":guidance,"agenda":crate::agenda::context(&c,task_id)?,"continuidad":crate::journal::context(&c)?,"notas":pins,"relevantes":ranked,"recientes":recent});
        Ok(compact_task_context(data).to_string())
    }
    pub fn get_run(&self, id: &str) -> Result<Run> {
        let data: String =
            self.db()?
                .query_row("SELECT data FROM runs WHERE id=?", [id], |row| row.get(0))?;
        Ok(serde_json::from_str(&data)?)
    }
    pub fn open_goals(&self) -> Result<Vec<Run>> {
        self.goals(None)
    }
    fn goals(&self, filter: Option<&str>) -> Result<Vec<Run>> {
        let db = self.db()?;
        let from = if filter.is_some() {
            "j.id=?1"
        } else {
            "?1 IS NULL"
        };
        let mut stmt=db.prepare(&format!("SELECT r.data FROM journal j JOIN runs r ON r.seq=j.seq WHERE {from} AND j.state IN ('interrupted','failed','expired','stopped','waiting','partial') AND NOT EXISTS(SELECT 1 FROM journal child WHERE child.parent=j.id) AND substr(json_extract(r.data,'$.prompt'),1,1)!=':' ORDER BY j.seq DESC LIMIT 12"))?;
        let mut out = vec![];
        for row in stmt.query_map([filter], |r| r.get::<_, String>(0))? {
            out.push(serde_json::from_str(&row?)?)
        }
        Ok(out)
    }
    pub fn resume(&self, id: Option<&str>) -> Result<Run> {
        self.goals(id)?
            .into_iter()
            .find(|r| id.is_none_or(|s| r.id == s))
            .context("No hay objetivos interrumpidos pendientes. Usa :objetivos para consultarlos.")
    }
    pub fn routines(&self) -> Result<Vec<serde_json::Value>> {
        let db = self.db()?;
        let mut stmt = db.prepare("SELECT data FROM routines ORDER BY name")?;
        let mut all = vec![];
        for row in stmt.query_map([], |r| r.get::<_, String>(0))? {
            all.push(serde_json::from_str(&row?)?)
        }
        Ok(all)
    }
    pub fn save_routine(&self, name: &str, data: &serde_json::Value) -> Result<()> {
        let all = self.routines()?;
        ensure!(
            all.len() < 24 || all.iter().any(|v| v["name"] == name),
            "Hay 24 rutinas, retira una antes de añadir otra."
        );
        self.db()?.execute(
            "INSERT OR REPLACE INTO routines(name,data) VALUES(?,?)",
            params![name, data.to_string()],
        )?;
        Ok(())
    }
    pub fn remove_routine(&self, name: &str) -> Result<()> {
        ensure!(
            self.db()?
                .execute("DELETE FROM routines WHERE name=?", [name])?
                > 0,
            "La rutina ya no existe"
        );
        Ok(())
    }
}

// Preserve the full budget for active tasks and short contextual follow-ups.
fn context_budget(prompt: &str, task_id: Option<u32>) -> (i64, usize) {
    let words = prompt.split_whitespace().count();
    let normalized = crate::intent::normalize(prompt);
    let followup = normalized.split_whitespace().any(|word| {
        matches!(
            word,
            "continua" | "retoma" | "anterior" | "pendiente" | "recuerda"
        )
    });
    if task_id.is_some() || followup || !(12..=24).contains(&words) {
        (5, 6)
    } else {
        (4, 5)
    }
}

// Only flag explicit key/value disagreements; never resolve them automatically.
fn pin_conflicts(pins: &[Pin]) -> Vec<Vec<i64>> {
    let mut groups = std::collections::BTreeMap::<String, Vec<(&Pin, String)>>::new();
    for pin in pins {
        let Some((key, value)) = pin.text.split_once('=') else {
            continue;
        };
        let key = key.trim().to_lowercase();
        let value = value.trim().to_lowercase();
        if !key.is_empty() && !value.is_empty() && !sensitive(&pin.text) {
            groups.entry(key).or_default().push((pin, value));
        }
    }
    groups
        .values()
        .filter(|group| group.iter().any(|(_, value)| value != &group[0].1))
        .map(|group| group.iter().map(|(pin, _)| pin.id).collect())
        .collect()
}

fn completed_procedure(run: &Run) -> Vec<String> {
    run.steps
        .iter()
        .filter(|step| {
            step.state == "done"
                && !step.label.trim().is_empty()
                && !sensitive(&step.label)
                && !matches!(step.tool.as_str(), "run_shell" | "core_check" | "cd")
        })
        .take(4)
        .map(|step| clip(&step.label, 100))
        .collect()
}

fn verified_experience(run: &Run) -> Option<serde_json::Value> {
    if crate::evolution::quality(run) != 2
        || !crate::review::pending(run).is_empty()
        || run.goal.trim().is_empty()
        || run.evidence.trim().is_empty()
        || sensitive(&run.goal)
        || sensitive(&run.evidence)
    {
        return None;
    }
    Some(serde_json::json!({
        "id": run.id,
        "objetivo": clip(&run.goal, 180),
        "evidencia_registrada": clip(&run.evidence, 300),
        "pasos_completados": completed_procedure(run)
    }))
}

// A direct continuation is evidence of a relationship, not proof of causality.
fn recovered_failure(db: &Connection, failed: &Run) -> Result<Option<serde_json::Value>> {
    let mut stmt = db.prepare(
        "SELECT r.data FROM journal j JOIN runs r ON r.seq=j.seq JOIN recall m ON m.rowid=j.seq WHERE j.parent=?1 AND j.state='done' ORDER BY j.seq DESC LIMIT 5",
    )?;
    let rows = stmt.query_map([&failed.id], |row| row.get::<_, String>(0))?;
    for row in rows {
        let child: Run = serde_json::from_str(&row?)?;
        if let Some(experience) = verified_experience(&child) {
            return Ok(Some(serde_json::json!({
                "fallo_id": failed.id,
                "continuacion": experience
            })));
        }
    }
    Ok(None)
}

fn previous_failure(run: &Run) -> Option<serde_json::Value> {
    if run.status != "failed"
        || run.goal.trim().is_empty()
        || run.reply.trim().is_empty()
        || sensitive(&run.goal)
        || sensitive(&run.reply)
    {
        return None;
    }
    Some(serde_json::json!({
        "id": run.id,
        "objetivo": clip(&run.goal, 180),
        "fallo_registrado": clip(&run.reply, 300)
    }))
}

// Prefer evidence-bearing continuations, but never treat history as authorization.
// Preserve core context fields; omit optional cognitive arrays when empty.
fn compact_task_context(mut data: serde_json::Value) -> serde_json::Value {
    if let Some(object) = data.as_object_mut() {
        if object
            .get("orientacion_planificacion")
            .is_some_and(serde_json::Value::is_null)
        {
            object.remove("orientacion_planificacion");
        }
        for key in [
            "conflictos_notas",
            "experiencias_verificadas",
            "fallos_anteriores",
            "recuperaciones",
            "patrones_recurrentes",
            "estrategias_candidatas",
        ] {
            if object
                .get(key)
                .and_then(serde_json::Value::as_array)
                .is_some_and(Vec::is_empty)
            {
                object.remove(key);
            }
        }
    }
    data
}

fn operational_sample(
    experiences: &[serde_json::Value],
    failures: &[serde_json::Value],
    recoveries: &[serde_json::Value],
) -> serde_json::Value {
    serde_json::json!({
        "exitos_con_evidencia": experiences.len(),
        "fallos_recuperados_del_historial": failures.len(),
        "fallos_con_continuacion_exitosa": recoveries.len(),
        "alcance": "muestra relevante limitada; no representa una tasa global"
    })
}

fn consolidate_experiences(
    experiences: &mut Vec<serde_json::Value>,
    recoveries: &[serde_json::Value],
) {
    let mut seen = std::collections::HashSet::new();
    for recovery in recoveries {
        if let Some(id) = recovery["continuacion"]["id"].as_str() {
            seen.insert(id.to_owned());
        }
    }
    experiences.retain(|experience| {
        experience["id"]
            .as_str()
            .is_some_and(|id| seen.insert(id.to_owned()))
    });
}

fn strategy_candidates(
    experiences: &[serde_json::Value],
    recoveries: &[serde_json::Value],
) -> Vec<serde_json::Value> {
    let mut seen = std::collections::HashSet::new();
    let mut ranked = Vec::new();
    for (item, origin) in recoveries
        .iter()
        .map(|r| (&r["continuacion"], "continuacion"))
        .chain(experiences.iter().map(|r| (r, "experiencia")))
    {
        let Some(id) = item["id"].as_str() else {
            continue;
        };
        if seen.insert(id) {
            let steps = item["pasos_completados"].as_array().map_or(0, Vec::len);
            let score = (if origin == "continuacion" { 2 } else { 0 }) + steps.min(4);
            ranked.push((
                score,
                serde_json::json!({"id":id,"origen":origin,"prioridad_heuristica":score}),
            ));
        }
    }
    ranked.sort_by_key(|item| std::cmp::Reverse(item.0));
    ranked.into_iter().take(3).map(|(_, item)| item).collect()
}

fn failure_pattern(run: &Run) -> Option<String> {
    previous_failure(run)?;
    // Group exact normalized errors only, without guessing a root cause.
    let key = run.reply.split_whitespace().collect::<Vec<_>>().join(" ");
    if key.chars().count() > 300 {
        return None;
    }
    Some(key.to_lowercase())
}

fn recurring_patterns(
    patterns: std::collections::BTreeMap<String, usize>,
) -> Vec<serde_json::Value> {
    let mut entries: Vec<_> = patterns.into_iter().filter(|(_, n)| *n > 1).collect();
    entries.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    entries
        .into_iter()
        .take(2)
        .map(|(error, count)| serde_json::json!({"error":error,"coincidencias":count}))
        .collect()
}

fn unique_recent(rows: &[(i64, String)]) -> Vec<String> {
    let mut seen = std::collections::HashSet::new();
    let mut recent: Vec<_> = rows
        .iter()
        .rev()
        .filter(|(_, text)| seen.insert(text.as_str()))
        .map(|(_, text)| clip(text, 900))
        .collect();
    recent.reverse();
    recent
}

#[cfg(test)]
mod context_tests {
    use super::*;

    #[test]
    fn compact_context_preserves_planning_guidance_only_when_present() {
        let empty = compact_task_context(serde_json::json!({
            "orientacion_planificacion": null,
            "estrategias_candidatas": []
        }));
        assert!(empty.get("orientacion_planificacion").is_none());
        assert!(empty.get("estrategias_candidatas").is_none());
        let active = serde_json::json!({
            "orientacion_planificacion": "Verifica cada resultado",
            "estrategias_candidatas": [{"id":"a"}]
        });
        assert_eq!(compact_task_context(active.clone()), active);
    }

    #[test]
    fn compact_context_preserves_core_and_nonempty_evidence() {
        let original = serde_json::json!({"notas":[],"recientes":[],"recuperaciones":[],"estrategias_candidatas":[{"id":"a"}]});
        let compact = compact_task_context(original.clone());
        assert!(compact.get("recuperaciones").is_none());
        assert_eq!(compact["notas"], original["notas"]);
        assert_eq!(compact["recientes"], original["recientes"]);
        assert_eq!(
            compact["estrategias_candidatas"],
            original["estrategias_candidatas"]
        );
        assert!(compact.to_string().len() < original.to_string().len());
    }

    #[test]
    fn recovery_requires_indexed_direct_success_with_evidence() -> Result<()> {
        let db = Connection::open_in_memory()?;
        db.execute_batch(
            "CREATE TABLE runs(seq INTEGER PRIMARY KEY,data TEXT);
             CREATE TABLE journal(seq INTEGER,parent TEXT,state TEXT);
             CREATE TABLE recall(summary TEXT);",
        )?;
        let failed = Run {
            id: "failed-1".into(),
            status: "failed".into(),
            ..Run::default()
        };
        let child = Run {
            id: "child-1".into(),
            status: "done".into(),
            goal: "Comprobar compilación".into(),
            evidence: "Prueba registrada".into(),
            steps: vec![Step {
                tool: "check".into(),
                state: "done".into(),
                ..Step::default()
            }],
            ..Run::default()
        };
        db.execute(
            "INSERT INTO runs VALUES(1,?1)",
            [serde_json::to_string(&child)?],
        )?;
        db.execute("INSERT INTO journal VALUES(1,'other','done')", [])?;
        assert!(recovered_failure(&db, &failed)?.is_none());
        db.execute("UPDATE journal SET parent='failed-1'", [])?;
        assert!(recovered_failure(&db, &failed)?.is_none());
        db.execute("INSERT INTO recall(rowid,summary) VALUES(1,'test')", [])?;
        let result = recovered_failure(&db, &failed)?.unwrap();
        assert_eq!(result["fallo_id"], "failed-1");
        assert_eq!(result["continuacion"]["id"], "child-1");
        Ok(())
    }

    #[test]
    fn operational_sample_reports_empty_history_without_claiming_success() {
        let result = operational_sample(&[], &[], &[]);
        assert_eq!(result["exitos_con_evidencia"], 0);
        assert_eq!(result["fallos_recuperados_del_historial"], 0);
        assert_eq!(result["fallos_con_continuacion_exitosa"], 0);
    }

    #[test]
    fn consolidation_preserves_unique_experiences() {
        let mut experiences = vec![
            serde_json::json!({"id":"a"}),
            serde_json::json!({"id":"b"}),
            serde_json::json!({"id":"a"}),
        ];
        let recoveries = vec![serde_json::json!({"continuacion":{"id":"b"}})];
        consolidate_experiences(&mut experiences, &recoveries);
        assert_eq!(experiences.len(), 1);
        assert_eq!(experiences[0]["id"], "a");
    }

    #[test]
    fn strategy_candidates_rank_procedures_and_bound_results() {
        let experiences = vec![
            serde_json::json!({"id":"plain"}),
            serde_json::json!({"id":"procedure","pasos_completados":["a","b","c","d","e"]}),
            serde_json::json!({"id":"short","pasos_completados":["a"]}),
            serde_json::json!({"id":"other"}),
        ];
        let recoveries = vec![serde_json::json!({"continuacion":{"id":"recovery"}})];
        let result = strategy_candidates(&experiences, &recoveries);
        assert_eq!(result.len(), 3);
        assert_eq!(result[0]["id"], "procedure");
        assert_eq!(result[0]["prioridad_heuristica"], 4);
        assert_eq!(result[1]["id"], "recovery");
        assert_eq!(result[2]["id"], "short");
    }

    #[test]
    fn strategy_candidates_prioritize_recoveries_without_duplicates() {
        let experiences = vec![serde_json::json!({"id":"a"}), serde_json::json!({"id":"b"})];
        let recoveries = vec![serde_json::json!({"continuacion":{"id":"b"}})];
        let result = strategy_candidates(&experiences, &recoveries);
        assert_eq!(result.len(), 2);
        assert_eq!(result[0]["id"], "b");
        assert_eq!(result[0]["origen"], "continuacion");
        assert_eq!(result[1]["id"], "a");
    }

    #[test]
    fn recurring_patterns_exclude_single_occurrences() {
        let patterns = std::collections::BTreeMap::from([
            ("error a".into(), 2),
            ("error b".into(), 1),
            ("error c".into(), 3),
        ]);
        let result = recurring_patterns(patterns);
        assert_eq!(result.len(), 2);
        assert_eq!(result[0]["error"], "error c");
        assert_eq!(result[0]["coincidencias"], 3);
    }

    #[test]
    fn failure_context_requires_a_failed_run() {
        let mut run = Run {
            status: "failed".into(),
            goal: "Compilar proyecto".into(),
            reply: "Dependencia no disponible".into(),
            ..Run::default()
        };
        assert!(previous_failure(&run).is_some());
        run.status = "done".into();
        assert!(previous_failure(&run).is_none());
        run.status = "failed".into();
        run.reply.clear();
        assert!(previous_failure(&run).is_none());
    }

    #[test]
    fn experience_requires_completed_goal_and_evidence() {
        let mut run = Run {
            status: "done".into(),
            goal: "Comprobar compilación".into(),
            ..Run::default()
        };
        assert!(verified_experience(&run).is_none());
        run.evidence = "Prueba registrada".into();
        assert!(verified_experience(&run).is_none()); // Text alone is not evidence.
        run.steps.push(Step {
            tool: "check".into(),
            state: "done".into(),
            label: "Comprobar".into(),
            ..Step::default()
        });
        assert!(verified_experience(&run).is_some());
        run.evidence = "Resultado parcial".into();
        assert!(verified_experience(&run).is_none());
        run.evidence = "Prueba registrada".into();
        run.objective.needs_review = true;
        assert!(verified_experience(&run).is_none());
        run.objective.needs_review = false;
        run.status = "failed".into();
        assert!(verified_experience(&run).is_none());
    }

    #[test]
    fn explicit_pin_conflicts_preserve_both_references() {
        let pins = vec![
            Pin {
                id: 1,
                text: "Tema = cian".into(),
            },
            Pin {
                id: 2,
                text: "tema = violeta".into(),
            },
            Pin {
                id: 3,
                text: "Idioma = español".into(),
            },
            Pin {
                id: 4,
                text: "idioma = ESPAÑOL".into(),
            },
            Pin {
                id: 5,
                text: "Una nota libre".into(),
            },
        ];
        assert_eq!(pin_conflicts(&pins), vec![vec![1, 2]]);
    }

    #[test]
    fn context_budget_preserves_active_tasks_and_short_followups() {
        let normal = "uno dos tres cuatro cinco seis siete ocho nueve diez once doce";
        assert_eq!(context_budget(normal, None), (4, 5));
        assert_eq!(context_budget(normal, Some(1)), (5, 6));
        assert_eq!(context_budget(&format!("retoma {normal}"), None), (5, 6));
        assert_eq!(context_budget("Continúa", None), (5, 6));
        assert_eq!(context_budget(&"palabra ".repeat(25), None), (5, 6));
    }

    #[test]
    fn recent_duplicates_keep_latest_chronology() {
        let rows = vec![
            (1, "A".into()),
            (2, "B".into()),
            (3, "A".into()),
            (4, "C".into()),
        ];
        assert_eq!(unique_recent(&rows), vec!["B", "A", "C"]);
        assert_eq!(rows.len(), 4);
    }

    #[test]
    fn recent_distinct_suffixes_are_not_deduplicated() {
        let prefix = "a".repeat(900);
        let rows = vec![(1, format!("{prefix}x")), (2, format!("{prefix}y"))];
        assert_eq!(unique_recent(&rows).len(), 2);
    }
}
