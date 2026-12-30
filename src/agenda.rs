//! Project agenda. A plan is inert until a user requests a step.
use crate::{
    agent::{self, Action, Plan, Proposal},
    android::{Battery, Condition},
    memory::{clip, now, sensitive, Memory, Run},
    presence::Presence,
    projects::{self, Store},
};
use anyhow::{bail, ensure, Context, Result};
use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tokio::sync::Notify;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
enum Stage {
    Pendiente,
    Revision,
    Aprobacion,
    Bloqueada,
    Hecha,
}
use Stage::*;
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
enum Mode {
    #[default]
    Normal,
    Inventario,
    Verificar,
}
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Item {
    pub id: u32,
    title: String,
    group: String,
    after: Option<u32>,
    priority: String,
    due: Option<u64>,
    #[serde(default)]
    reminder: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    repeat_seconds: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    charge: Option<Condition>,
    stage: Stage,
    note: String,
    path: String,
    marker: String,
    // Preserve the explicit fragment criterion when the task's displayed
    // title is itself a literal creation request for exactly the same text.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    match_fragment: bool,
    mode: Mode,
}
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Board {
    items: Vec<Item>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Next {
    id: u32,
    title: String,
}
impl From<&Item> for Next {
    fn from(t: &Item) -> Self {
        Self {
            id: t.id,
            title: t.title.clone(),
        }
    }
}
impl Item {
    fn new(title: &str) -> Self {
        Self {
            id: 0,
            title: title.into(),
            group: String::new(),
            after: None,
            priority: "normal".into(),
            due: None,
            reminder: false,
            repeat_seconds: None,
            charge: None,
            stage: Pendiente,
            note: String::new(),
            path: String::new(),
            marker: String::new(),
            match_fragment: false,
            mode: Mode::Normal,
        }
    }
    fn validate(&self) -> Result<()> {
        ensure!(
            !self.title.trim().is_empty()
                && !self.title.trim_start().starts_with(':')
                && self.title.chars().count() <= 400
                && self.group.chars().count() <= 400
                && self.note.chars().count() <= 300
                && self.path.len() <= 240
                && self.marker.len() <= 500
                && matches!(self.priority.as_str(), "alta" | "normal" | "baja")
                && self.due.is_none_or(|v| v <= 253402300799)
                && [
                    &self.title,
                    &self.group,
                    &self.note,
                    &self.path,
                    &self.marker
                ]
                .into_iter()
                .all(|v| !v.contains(char::is_control) && !sensitive(v)),
            "Revisa la tarea. Usa un título de hasta 400 caracteres, sin secretos ni comandos."
        );
        ensure!(
            self.repeat_seconds.is_none_or(|n| self.reminder
                && self.due.is_some()
                && (3600..=31536000).contains(&n)),
            "La recurrencia requiere un aviso con fecha e intervalo válido."
        );
        if self.path.is_empty() {
            ensure!(
                self.marker.is_empty() && self.mode != Mode::Verificar,
                "Falta la ruta del entregable."
            );
        } else {
            ensure!(
                self.path
                    .split('/')
                    .all(|s| !s.is_empty() && !s.starts_with('.')),
                "Usa una ruta de archivo relativa al proyecto."
            );
        }
        Ok(())
    }
    fn next_occurrence(&self, at: u64) -> Option<Self> {
        let interval = self.repeat_seconds.filter(|n| *n > 0)?;
        let due = self.due?;
        let next = if due > at {
            due.checked_add(interval)?
        } else {
            due.checked_add(((at - due) / interval + 1).checked_mul(interval)?)?
        };
        if next > 253402300799 {
            return None;
        }
        let mut item = self.clone();
        item.id = 0;
        item.due = Some(next);
        item.stage = Pendiente;
        item.note.clear();
        Some(item)
    }
    fn rank(&self, at: u64) -> (bool, u8, u64, u32) {
        (
            !self.expired(at),
            match self.priority.as_str() {
                "alta" => 0,
                "baja" => 2,
                _ => 1,
            },
            self.due.unwrap_or(u64::MAX),
            self.id,
        )
    }
    fn expired(&self, at: u64) -> bool {
        self.stage != Hecha && self.due.is_some_and(|d| d <= at)
    }
    // Las recetas literales crean un documento completo. Los criterios explícitos
    // «archivo :: frase» solo buscan un fragmento, también en planes guardados.
    fn exact_text(&self) -> bool {
        let origin = if self.mode == Mode::Verificar {
            &self.group
        } else {
            &self.title
        };
        !self.match_fragment
            && literal(origin).is_some_and(|(path, text)| path == self.path && text == self.marker)
    }
    fn verify(&mut self, m: &Memory) -> bool {
        let result = projects::read_text(&m.dir, &self.path);
        let (ok, msg) = match result {
            Ok(text) if text.trim().is_empty() => (false, "Archivo vacío"),
            Ok(text) if !text.contains(&self.marker) => (false, "Falta el texto solicitado"),
            Ok(text) if self.exact_text() && text != self.marker => (false, "El contenido cambió"),
            Ok(_) if self.marker.is_empty() => (true, "Archivo no vacío"),
            Ok(_) => (true, "Texto comprobado"),
            Err(_) => (false, "Archivo ausente o ilegible"),
        };
        self.stage = if ok { Hecha } else { Bloqueada };
        self.note = clip(&format!("{} · {}", msg, self.path), 290);
        ok
    }
    fn describe(&self, db: &Connection) -> Result<String> {
        let stage = match self.stage {
            Hecha => "hecha",
            Pendiente => "pendiente",
            Bloqueada => "bloqueada",
            Revision => "en revisión",
            Aprobacion => "por aprobar",
        };
        let mut line = format!(
            "#{} · {} · {} · {}",
            self.id, stage, self.priority, self.title
        );
        if let Some(c) = self.charge {
            line.push_str(&format!(" · {} · requiere revisión", c.label()));
        }
        if let Some(interval) = self.repeat_seconds {
            line.push_str(&format!(" · cada {} horas", interval / 3600));
        }
        if let Some(due) = self.due {
            let when: String = db.query_row(
                "SELECT strftime('%Y-%m-%d %H:%M',?1,'unixepoch','localtime')",
                [due],
                |r| r.get(0),
            )?;
            line.push_str(&format!(
                " · {}{}",
                if self.expired(now()) {
                    "vencida · "
                } else {
                    ""
                },
                when
            ));
        }
        if !self.note.is_empty() {
            line.push_str(&format!(" · {}", self.note));
        }
        Ok(line)
    }
}
pub fn read(db: &Connection) -> Result<Board> {
    let data: Option<String> = db
        .query_row("SELECT value FROM prefs WHERE key='agenda'", [], |r| {
            r.get(0)
        })
        .optional()?;
    Ok(match data {
        Some(raw) => serde_json::from_str(&raw)?,
        None => Board::default(),
    })
}
impl Board {
    pub fn condition(&self, id: u32) -> Result<Option<Condition>> {
        Ok(self.get(id)?.charge)
    }
    pub fn needs_power(&self) -> bool {
        self.items.iter().any(|t| {
            t.charge.is_some() && matches!(t.stage, Pendiente | Aprobacion) && self.ready(t)
        })
    }
    pub fn events(
        &self,
        battery: Option<&Battery>,
    ) -> std::collections::BTreeMap<u32, &'static str> {
        self.events_at(battery, now())
    }
    fn events_at(
        &self,
        battery: Option<&Battery>,
        stamp: u64,
    ) -> std::collections::BTreeMap<u32, &'static str> {
        self.items
            .iter()
            .filter_map(|t| {
                let kind = match t.stage {
                    Hecha => "Tarea terminada",
                    Revision | Aprobacion => "Revisar propuesta",
                    Bloqueada => "Revisar bloqueo",
                    Pendiente if t.expired(stamp) => "Aviso vencido",
                    Pendiente
                        if self.ready(t)
                            && t.charge
                                .is_some_and(|c| battery.is_some_and(|b| b.satisfies(c))) =>
                    {
                        "Condición de carga cumplida"
                    }
                    _ => return None,
                };
                Some((t.id, kind))
            })
            .collect()
    }
    pub fn spoken(&self) -> String {
        let stamp = now();
        let done = self.items.iter().filter(|i| i.stage == Hecha).count();
        let late = self.items.iter().filter(|i| i.expired(stamp)).count();
        let review = self
            .items
            .iter()
            .filter(|i| matches!(i.stage, Aprobacion | Revision | Bloqueada))
            .count();
        format!("Agenda del proyecto. {} tareas en total. {done} completadas. {late} vencidas. {review} requieren revisión.",self.items.len())
    }
    pub fn empty(&self) -> bool {
        self.items.is_empty()
    }
    pub fn store(&self, db: &Connection) -> Result<()> {
        ensure!(
            self.items.len() <= 300,
            "Hay demasiadas tareas en este proyecto."
        );
        for (i, t) in self.items.iter().enumerate() {
            t.validate()?;
            ensure!(
                t.id == i as u32 + 1 && t.after.is_none_or(|a| a > 0 && a < t.id),
                "El plan contiene dependencias inválidas."
            );
        }
        db.execute(
            "INSERT OR REPLACE INTO prefs VALUES('agenda',?1)",
            [serde_json::to_string(self)?],
        )?;
        Ok(())
    }
    fn add(&mut self, mut item: Item) -> Result<u32> {
        ensure!(self.items.len() < 300, "Límite de 300 tareas por proyecto.");
        item.validate()?;
        item.id = self.items.len() as u32 + 1;
        self.items.push(item);
        Ok(self.items.len() as u32)
    }
    fn get(&self, id: u32) -> Result<&Item> {
        self.items
            .get(id.saturating_sub(1) as usize)
            .filter(|t| t.id == id)
            .context("No existe esa tarea en este proyecto. Consulta «mis tareas».")
    }
    fn ready(&self, t: &Item) -> bool {
        t.after
            .is_none_or(|a| self.get(a).is_ok_and(|prev| prev.stage == Hecha))
    }
    fn next(&self) -> Option<&Item> {
        self.next_at(now())
    }
    fn next_at(&self, at: u64) -> Option<&Item> {
        self.items
            .iter()
            .filter(|t| t.stage == Pendiente && !t.reminder && self.ready(t))
            .min_by_key(|t| t.rank(at))
    }
    fn changed(&mut self, id: u32) {
        // If evidence disappears, all later steps require a fresh review.
        if self.get(id).is_ok_and(|t| t.stage == Hecha) {
            return;
        }
        // Los identificadores son consecutivos y cada dependencia apunta hacia atrás.
        let mut affected = [false; 301];
        let Some(root) = affected.get_mut(id as usize) else {
            return;
        };
        *root = true;
        for i in &mut self.items {
            if i.after
                .is_some_and(|parent| affected.get(parent as usize) == Some(&true))
            {
                if i.stage == Hecha {
                    i.stage = Pendiente;
                    i.note = "Vuelve a comprobar el paso anterior".into();
                }
                if let Some(child) = affected.get_mut(i.id as usize) {
                    *child = true;
                }
            }
        }
    }
    pub fn summary(&self, db: &Connection) -> Result<String> {
        let done = self.items.iter().filter(|t| t.stage == Hecha).count();
        let mut lines = vec![format!(
            "{} de {} tareas completadas.",
            done,
            self.items.len()
        )];
        let at = now();
        let next = self.next_at(at);
        if let Some(t) = next {
            lines.push(format!("Siguiente paso · {}", t.describe(db)?));
        }
        let mut open = self
            .items
            .iter()
            .filter(|t| t.stage != Hecha && next.is_none_or(|n| n.id != t.id))
            .collect::<Vec<_>>();
        open.sort_by_key(|t| t.rank(at));
        for t in open.iter().take(18) {
            let mut line = t.describe(db)?;
            if !self.ready(t) {
                line.push_str(&format!(" · depende de #{}", t.after.unwrap_or_default()));
            }
            lines.push(line);
        }
        if open.len() > 18 {
            lines.push(format!("{} más en el plan de Studio.", open.len() - 18))
        }
        Ok(lines.join("\n"))
    }
}
pub fn context(db: &Connection, task_id: Option<u32>) -> Result<Value> {
    let b = read(db)?;
    let active = task_id.and_then(|id| b.get(id).ok()).map(|t| {
        json!({
            "objetivo":t.group,"paso":t.id,"tarea":t.title,"archivo_esperado":t.path,
            "texto_esperado":t.marker,"depende":t.after
        })
    });
    let mut open = b
        .items
        .iter()
        .filter(|t| t.stage != Hecha)
        .collect::<Vec<_>>();
    let at = now();
    open.sort_by_key(|i| i.rank(at));
    Ok(
        json!({"activo":active,"siguiente":b.next_at(at).map(|t|t.id),"tareas":open.into_iter().take(5).map(|i|json!({"id":i.id,"titulo":clip(&i.title,120),"estado":i.stage,"prioridad":i.priority,"vence":i.due,"aviso":i.reminder,"depende":i.after})).collect::<Vec<_>>() }),
    )
}

#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct AddReceipt {
    pub(crate) id: u32,
    title: String,
}

fn add_receipt(db: &Connection, key: &str) -> Result<Option<AddReceipt>> {
    let data: Option<String> = db
        .query_row("SELECT value FROM prefs WHERE key=?1", [key], |r| r.get(0))
        .optional()?;
    Ok(data.map(|s| serde_json::from_str(&s)).transpose()?)
}

/// A typed local operation: no models, reminders, commands or approvals.
pub(crate) fn add_once(m: &Memory, operation: &str, title: &str) -> Result<Option<AddReceipt>> {
    ensure!(
        projects::valid_id(operation) && operation.len() >= 16,
        "ID de operación inválido (16–48 caracteres)"
    );
    let title = title.trim();
    let item = Item::new(title);
    item.validate()?;
    let key = format!("agenda:add:{operation}");
    let mut db = m.db()?;
    // A committed retry is read-only, even while another task owns the project.
    if let Some(receipt) = add_receipt(&db, &key)? {
        return Ok((receipt.title == title).then_some(receipt));
    }
    let _guard = m.lock()?;
    let tx = db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    // A different process may have committed between the read and the lock.
    if let Some(receipt) = add_receipt(&tx, &key)? {
        return Ok((receipt.title == title).then_some(receipt));
    }
    ensure!(
        !Memory::latest(&tx, 1, None)?
            .pop()
            .is_some_and(|r| r.status == "pending"),
        "Revisa primero el plan pendiente."
    );
    let mut b = read(&tx)?;
    let id = b.add(item)?;
    b.store(&tx)?;
    let receipt = AddReceipt {
        id,
        title: title.into(),
    };
    tx.execute(
        "INSERT INTO prefs(key,value) VALUES(?1,?2)",
        rusqlite::params![key, serde_json::to_string(&receipt)?],
    )?;
    tx.execute("INSERT INTO prefs VALUES('cursor',hex(randomblob(8))) ON CONFLICT(key) DO UPDATE SET value=excluded.value", [])?;
    tx.commit()?;
    Ok(Some(receipt))
}

/// The task transition, the check and the run are committed together.
pub fn persist(m: &Memory, db: &Connection, r: &mut Run) -> Result<()> {
    if let Some(b) = r.agenda_change.as_ref().filter(|_| r.status == "done") {
        b.store(db)?;
        r.next_task = b.next().map(Next::from);
        if r.evidence == "Comprobación fallida" {
            r.status = "partial".into();
        }
        return Ok(());
    }
    let Some(id) = r.task_id else { return Ok(()) };
    let mut b = read(db)?;
    let Some(t) = b.items.iter_mut().find(|t| t.id == id) else {
        return Ok(());
    };
    match r.status.as_str() {
        "pending" => {
            t.stage = Aprobacion;
            t.note = "Revisa la propuesta de DEM".into();
        }
        "done" if !t.path.is_empty() => {
            if !t.verify(m) {
                r.status = "partial".into();
                r.evidence = "Resultado parcial".into();
            }
        }
        "done"
            if r.rounds == 0
                && r.steps.iter().any(|s| {
                    s.state == "done" && matches!(s.tool.as_str(), "run_shell" | "core_check")
                })
                && cargo_mode(&t.title).is_some() =>
        {
            t.stage = Hecha;
            t.note = "Cargo finalizó correctamente".into();
        }
        "done" if t.mode == Mode::Inventario => {
            t.stage = Hecha;
            t.note = "Inventario comprobado".into();
        }
        "done" if r.evidence == "Aplicado en pantalla" => {
            t.stage = Hecha;
            t.note = "Pantalla confirmada".into();
        }
        "done" | "waiting" => {
            if r.status == "done" {
                r.evidence = "En revisión".into();
            }
            t.stage = Revision;
            t.note = if r.status == "waiting" {
                "DEM necesita una respuesta".into()
            } else {
                format!("Confirma el resultado con :hecha {id}")
            };
        }
        "rejected" | "stopped" | "cancelled" | "archived" => {
            t.stage = Pendiente;
            t.note = "Paso interrumpido".into();
        }
        _ => {
            t.stage = Bloqueada;
            t.note = "Revisa el resultado antes de reabrir la tarea".into();
        }
    }
    if r.status != "pending" {
        r.reply.push_str(&format!("\n\nTarea #{id} · {}", t.note));
    }
    b.changed(id);
    r.next_task = b.next().map(Next::from);
    b.store(db)
}

fn fold(raw: &str) -> String {
    raw.chars()
        .map(|c| match c.to_ascii_lowercase() {
            'á' | 'Á' => 'a',
            'é' | 'É' => 'e',
            'í' | 'Í' => 'i',
            'ó' | 'Ó' => 'o',
            'ú' | 'Ú' => 'u',
            'ñ' | 'Ñ' => 'n',
            x => x,
        })
        .collect()
}
fn strip<'a>(raw: &'a str, options: &[&str]) -> Option<&'a str> {
    let s = fold(raw);
    options.iter().find_map(|p| {
        if s == *p || s.strip_prefix(p).is_some_and(|rest| rest.starts_with(' ')) {
            let pos = raw.char_indices().nth(p.len()).map_or(raw.len(), |v| v.0);
            Some(raw[pos..].trim())
        } else {
            None
        }
    })
}
fn request(raw: &str) -> &str {
    let raw = raw
        .trim()
        .trim_start_matches('¿')
        .trim_end_matches('?')
        .trim();
    strip(
        raw,
        &[
            "dem, por favor",
            "dem,",
            "por favor,",
            "por favor",
            "puedes",
        ],
    )
    .unwrap_or(raw)
}

pub enum Navigation {
    List,
    Open(String),
    Create(String),
}
pub fn navigate(store: &Store, raw: &str) -> Result<Option<Navigation>> {
    if raw.len() > 500 || raw.contains('\n') || sensitive(raw) {
        return Ok(None);
    }
    let q = request(raw);
    if matches!(
        fold(q).as_str(),
        ":agenda"
            | "mis proyectos"
            | "ver mis proyectos"
            | "muestrame mis proyectos"
            | "que tengo pendiente en todos mis proyectos"
            | "como van mis proyectos"
            | "mis recordatorios"
            | "mi agenda"
            | "que proyectos tengo"
    ) {
        return Ok(Some(Navigation::List));
    }
    if let Some(v) = strip(
        q,
        &[
            "crear un proyecto llamado",
            "crea un proyecto llamado",
            "crea el proyecto",
            "crea un proyecto",
            "crea proyecto",
            "nuevo proyecto",
        ],
    ) {
        ensure!(
            !v.is_empty() && v.len() <= 160,
            "Indica el nombre del proyecto."
        );
        let name = v.trim_end_matches('.').trim_matches(['«', '»', '"']);
        ensure!(!name.trim().is_empty(), "Indica el nombre del proyecto.");
        return Ok(Some(Navigation::Create(name.into())));
    }
    if let Some(v) = strip(
        q,
        &[
            "abre el proyecto",
            "abre proyecto",
            "retoma el proyecto",
            "retoma proyecto",
            "cambia al proyecto",
            "vuelve al proyecto",
            "cambiar a proyecto",
        ],
    ) {
        let name = fold(v.trim_end_matches('.').trim_matches(['«', '»', '"']));
        let mut projects = store
            .list()?
            .into_iter()
            .filter(|p| fold(&p.id) == name || fold(&p.name) == name);
        let target = projects
            .next()
            .context("No encuentro ese proyecto. Escribe «mis proyectos» para ver los nombres.")?;
        ensure!(
            projects.next().is_none(),
            "Hay varios proyectos con ese nombre. Indica el identificador."
        );
        return Ok(Some(Navigation::Open(target.id)));
    }
    Ok(None)
}
// Conserva los acentos del título al separar una condición escrita en lenguaje natural.
fn energy_request(q: &str) -> Option<(&str, Condition)> {
    if let Some(rest) = strip(q, &[":carga"]) {
        return Some((rest, Condition::Connected));
    }
    let q = strip(
        q,
        &[
            ":tarea",
            "crea una tarea",
            "agrega una tarea",
            "anade una tarea",
        ],
    )
    .unwrap_or(q);
    if q.starts_with(':') {
        return None;
    }
    let normalized = fold(q);
    if normalized.starts_with("no ") {
        return None;
    }
    for (marker, cond) in [
        ("cuando conecte el cargador", Condition::Connected),
        ("al conectar el cargador", Condition::Connected),
        ("cuando conecte el telefono", Condition::Connected),
        ("cuando este enchufado", Condition::Connected),
        ("cuando este cargando", Condition::Charging),
        ("mientras este cargando", Condition::Charging),
        ("cuando el telefono este cargando", Condition::Charging),
    ] {
        let Some((a, b)) = normalized.split_once(marker) else {
            continue;
        };
        let before = q
            .char_indices()
            .nth(a.chars().count())
            .map_or(q.len(), |p| p.0);
        let after = q
            .char_indices()
            .nth(a.chars().count() + marker.len())
            .map_or(q.len(), |p| p.0);
        let tail = b.trim_matches([' ', ',', '.']);
        if a.is_empty() && (b.is_empty() || b.starts_with([' ', ',', ':'])) {
            return Some((q[after..].trim_start_matches([' ', ',', ':']), cond));
        }
        if a.ends_with(' ')
            && matches!(
                tail,
                "" | "avisame cuando termine" | "y avisame cuando termine"
            )
        {
            return Some((q[..before].trim_end_matches([' ', ',']), cond));
        }
    }
    None
}
pub fn in_project(store: &Store, raw: &str) -> Result<Option<(String, String)>> {
    if raw.len() > 1000 || sensitive(raw) {
        return Ok(None);
    }
    let Some((name, task)) =
        strip(request(raw), &["en el proyecto", "en"]).and_then(|q| q.split_once(','))
    else {
        return Ok(None);
    };
    let task = task.trim();
    let name = fold(name.trim().trim_matches(['«', '»', '"']));
    if name.is_empty()
        || matches!(
            name.as_str(),
            "este chat"
                | "el chat"
                | "mi proyecto"
                | "este proyecto"
                | "este caso"
                | "general"
                | "mi opinion"
        )
    {
        return Ok(None);
    }
    let explicit = strip(request(raw), &["en el proyecto"]).is_some();
    // «En X, …» también puede ser una frase ordinaria. Solo ampliar los
    // destinos explícitos y las operaciones locales con un nombre real.
    let energy = energy_request(task).is_some();
    let plugin =
        crate::plugins::intent(task).is_some_and(|r| matches!(r.op.as_str(), "list" | "query"));
    let study = !task.starts_with(':') && crate::study::question(task).is_some();
    if !energy && !plugin && !study && !recognized(task) {
        return Ok(None);
    }
    if !explicit && !energy && (name.contains(' ') || name.contains(':')) {
        return Ok(None);
    }
    let mut candidates = store
        .list()?
        .into_iter()
        .filter(|p| fold(&p.id) == name || fold(&p.name) == name);
    let Some(target) = candidates.next() else {
        if !explicit && !energy && !plugin {
            return Ok(None);
        }
        anyhow::bail!("No encuentro ese proyecto. Escribe «mis proyectos».");
    };
    ensure!(
        candidates.next().is_none(),
        "Hay varios proyectos con ese nombre. Indica el identificador."
    );
    Ok(Some((target.id, task.to_owned())))
}
enum Command<'a> {
    Show,
    ShowReminders,
    Add(&'a str, bool),
    ScheduledReminder {
        title: &'a str,
        clock: &'a str,
        day: &'static str,
    },
    Charged(&'a str, Condition),
    Plan(&'a str),
    Edit(&'static str, String),
    Step(&'a str),
}

fn requested_reminder(q: &str) -> Option<&str> {
    if q.contains(['?', '¿', '|', ';']) || q.contains("=>") {
        return None;
    }
    let q = strip(q, &["necesito", "quiero", "quisiera"])?;
    let q = strip(q, &["que"])?;
    let q = strip(q, &["me"])?;
    let q = strip(q, &["avises", "recuerdes", "notifiques"])?;
    let title = strip(q, &["para", "de"]).unwrap_or(q);
    (!title.is_empty()).then_some(title)
}

fn scheduled_reminder(q: &str) -> Option<Command<'_>> {
    if q.contains(['?', '¿', '|', ';']) || q.contains("=>") {
        return None;
    }
    let rest = strip(q, &["a las", "a la"])?;
    let (clock, rest) = rest.split_once(' ')?;
    let rest = strip(rest.trim_start(), &["de"])?;
    let (day, rest) = rest.split_once(' ')?;
    let day = match fold(day.trim_end_matches(',')).as_str() {
        "hoy" => "hoy",
        "manana" => "manana",
        _ => return None,
    };
    let rest = rest.trim_start_matches(|c: char| c.is_whitespace() || c == ',');
    let title = requested_reminder(rest)
        .or_else(|| {
            strip(
                rest,
                &[
                    "necesito un recordatorio para",
                    "pon un recordatorio para",
                    "programa un recordatorio para",
                    "recuerdame",
                    "avisame",
                ],
            )
        })?
        .trim_end_matches('.')
        .trim_end();
    if title.is_empty() {
        return None;
    }
    Some(Command::ScheduledReminder { title, clock, day })
}
// Scope these read-only aliases to the selected project. Date filters, names
// and compound requests are not treated as an unfiltered agenda query.
fn reminder_listing(q: &str) -> bool {
    if q.len() > 240 || q.contains([':', ';', '|', '/', '&', '\\']) {
        return false;
    }
    let n = crate::intent::normalize(q);
    let n = n.trim();
    let n = n.strip_suffix(" por favor").unwrap_or(n);
    let words = n.split_whitespace().collect::<Vec<_>>();
    let tail = match words.as_slice() {
        ["muestra" | "muestrame" | "ensena" | "ensename" | "lista" | "abre", tail @ ..]
        | ["me", "muestras" | "ensenas", tail @ ..]
        | ["quiero", "ver" | "repasar" | "revisar", tail @ ..]
        | ["que", tail @ ..] => tail,
        _ => return false,
    };
    matches!(
        tail,
        ["mis" | "los", "avisos" | "recordatorios"]
            | [
                "mis" | "los",
                "avisos" | "recordatorios",
                "pendientes" | "programados"
            ]
            | ["la" | "mi", "lista", "de", "avisos" | "recordatorios"]
            | ["la", "lista", "de", "mis", "avisos" | "recordatorios"]
            | ["avisos" | "recordatorios", "quedan", "pendientes"]
            | ["avisos" | "recordatorios", "tengo"]
            | [
                "avisos" | "recordatorios",
                "tengo",
                "pendientes" | "programados"
            ]
    )
}
fn command(raw: &str) -> Option<Command<'_>> {
    if raw.len() > 24000 || raw.contains('\n') {
        return None;
    }
    let q = request(raw);
    if let Some(reminder) = scheduled_reminder(raw.trim()) {
        return Some(reminder);
    }
    if let Some(title) = requested_reminder(raw.trim()) {
        return Some(Command::Add(title, true));
    }
    if reminder_listing(q) {
        return Some(Command::ShowReminders);
    }
    if let Some((title, c)) = energy_request(q) {
        return Some(Command::Charged(
            strip(
                title,
                &["crea una tarea", "anade una tarea", "agrega una tarea"],
            )
            .unwrap_or(title),
            c,
        ));
    }
    let n = crate::intent::normalize(q);
    if crate::intent::has(&n, "recuerdame que|recuerdame lo que|recuerdame donde")
        && !crate::intent::has(&n, "manana|hoy|minutos|horas|dias|a las")
    {
        return None;
    }
    if matches!(
        fold(q).trim_end_matches('.'),
        ":tareas"
            | "mis tareas"
            | "mis pendientes"
            | "cuales son mis tareas"
            | "cuales son mis pendientes"
            | "cuales son mis tareas pendientes"
            | "que me falta"
            | "que me queda pendiente"
            | "que falta"
            | "muestrame mis pendientes"
            | "lista mis tareas"
            | "dime que tengo pendiente"
            | "por donde ibamos"
            | "estado de mis tareas"
            | "que tengo pendiente"
            | "que tengo pendiente hoy"
            | "que queda pendiente"
            | "que tenemos pendiente"
            | "que tareas tengo"
            | "que hay pendiente"
            | "mis tareas pendientes"
            | "retomemos donde lo dejamos"
            | "que tengo que hacer"
            | "que sigue"
            | "que falta por hacer"
            | "retoma donde lo dejamos"
            | "donde nos quedamos"
            | "ver plan"
            | "muestrame las tareas"
            | "que tengo pendientes"
            | "que tareas tengo pendientes"
            | "como va el proyecto"
    ) {
        return Some(Command::Show);
    }
    let words: Vec<_> = n.split_whitespace().collect();
    match words.as_slice() {
        ["marca", "la", num, "como", "completada" | "hecha" | "terminada"]
        | ["marca", "la", "tarea", num, "como", "completada" | "hecha" | "terminada"]
        | ["marca", "la", num, "tarea", "como", "completada" | "hecha" | "terminada"]
        | ["completa", "la", num, "tarea"]
            if number(num).is_ok() =>
        {
            return Some(Command::Edit("done", num.to_string()))
        }
        ["dale" | "asigna" | "pon", "prioridad", p @ ("alta" | "normal" | "baja"), "a", "la", num]
        | ["dale" | "asigna" | "pon", "prioridad", p @ ("alta" | "normal" | "baja"), "a", "la", "tarea", num]
        | ["dale" | "asigna" | "pon", "prioridad", p @ ("alta" | "normal" | "baja"), "a", "la", num, "tarea"]
            if number(num).is_ok() =>
        {
            return Some(Command::Edit("priority", format!("{num} {p}")))
        }
        ["revisa" | "consulta" | "muestrame", "la", "tarea", num]
        | ["quiero", "que", "revises", "la", "tarea", num]
            if number(num).is_ok() =>
        {
            return Some(Command::Edit("show", num.to_string()))
        }
        _ => (),
    }
    if let Some(v) = strip(
        q,
        &[
            ":tarea",
            "crea una tarea",
            "crea tarea",
            "agrega una tarea",
            "agrega tarea",
            "anadir una tarea",
            "agregar una tarea",
            "crear una tarea",
            "anade una tarea",
            "anade tarea",
            "nueva tarea",
            "apunta una tarea",
        ],
    ) {
        return Some(Command::Add(v, false));
    }
    if let Some(v) = strip(
        q,
        &[
            ":aviso",
            "recuerdame",
            "avisame de",
            "avisame",
            "crea un recordatorio para",
            "pon un aviso para",
            "pon un recordatorio para",
            "programa un recordatorio para",
            "programa un aviso para",
        ],
    ) {
        return Some(Command::Add(v, true));
    }
    if let Some(v) = strip(
        q,
        &[
            ":plan",
            "planificar",
            "planifica",
            "divide en pasos",
            "crea un plan para",
            "haz un plan para",
            "organiza en pasos",
        ],
    ) {
        return Some(Command::Plan(v));
    }
    if let Some(v) = strip(
        q,
        &[
            ":paso",
            "ejecutar el siguiente paso",
            "ejecuta el siguiente paso",
            "haz el siguiente paso",
            "ejecuta la siguiente tarea",
            "ejecuta el paso",
            "ejecuta la tarea",
            "haz la tarea",
            "haz el paso",
        ],
    ) {
        return Some(Command::Step(v));
    }
    for (op, opts) in [
        (
            "block",
            &[":bloquear", "bloquea la tarea", "bloquea el paso"][..],
        ),
        (
            "open",
            &[":reabrir", "reabre la tarea", "desbloquea la tarea"],
        ),
        (
            "check",
            &[
                ":verifica",
                "verifica la tarea",
                "comprueba la tarea",
                "verifica el paso",
            ],
        ),
        (
            "done",
            &[
                ":hecha",
                "completa la tarea",
                "marca como hecha la tarea",
                "termina la tarea",
            ],
        ),
        (
            "priority",
            &[
                ":prioridad",
                "prioriza la tarea",
                "cambia la prioridad de la tarea",
            ],
        ),
        ("power", &[":energia"]),
        ("due", &[":vence", "pospon la tarea", "reprograma la tarea"]),
    ] {
        if let Some(v) = strip(q, opts) {
            return Some(Command::Edit(op, v.into()));
        }
    }
    None
}
pub(crate) const TITLE_QUESTION: &str = "Elegir título para la tarea";

pub(crate) fn title_reply(m: &Memory, q: &str) -> Result<Option<String>> {
    if q.starts_with(':') || q.contains(['?', '¿', '|', '\n']) || recognized(q) {
        return Ok(None);
    }
    let Some(prev) = m
        .last()?
        .filter(|r| r.status == "waiting" && r.goal == TITLE_QUESTION)
    else {
        return Ok(None);
    };
    let title = q.trim();
    let n = crate::intent::normalize(title);
    let explicit = n.trim_start().starts_with("titulo ");
    let infinitive = n
        .split_whitespace()
        .next()
        .is_some_and(|v| v.len() > 3 && ["ar", "er", "ir"].iter().any(|end| v.ends_with(end)));
    if !explicit
        && (!infinitive
            || crate::intent::self_ref(&n)
            || crate::intent::has(
                &n,
                "hola|gracias|adios|cancelar|salir|olvidar|detener|no|ayer|como|puedes|quiero|hoy",
            ))
    {
        return Ok(None);
    }
    let value = if explicit {
        title.split_once([' ', ':']).map_or("", |(_, v)| v.trim())
    } else {
        title
    };
    Ok((!value.is_empty()).then(|| format!(":responder {} {value}", prev.id)))
}

pub fn recognized(raw: &str) -> bool {
    command(raw).is_some()
}
fn number(s: &str) -> Result<u32> {
    let ord = match fold(s).as_str() {
        "primera" | "primero" | "uno" => 1,
        "segunda" | "segundo" | "dos" => 2,
        "tercera" | "tercero" | "tres" => 3,
        "cuarta" | "cuarto" | "cuatro" => 4,
        "quinta" | "quinto" | "cinco" => 5,
        "sexta" | "sexto" | "seis" => 6,
        "septima" | "septimo" | "siete" => 7,
        "octava" | "octavo" | "ocho" => 8,
        "novena" | "noveno" | "nueve" => 9,
        "decima" | "decimo" | "diez" => 10,
        _ => 0,
    };
    if ord > 0 {
        return Ok(ord);
    }
    s.trim_start_matches('#')
        .parse::<u32>()
        .ok()
        .filter(|v| *v > 0)
        .context("Indica el número de tarea. Por ejemplo, «ejecuta la tarea 2».")
}
/// Restringe la sesión al plan cuyo primer paso eligió el usuario.
pub fn workflow_ids(m: &Memory, root: u32) -> Result<Vec<u32>> {
    let b = read(&m.db()?)?;
    let first = b.get(root)?;
    ensure!(
        !first.group.is_empty() && first.after.is_none() && !first.reminder,
        "Elige el primer paso de un plan."
    );
    let mut ids = vec![root];
    for t in b.items.iter().skip(root as usize) {
        if !t.reminder && t.group == first.group && t.after.is_some_and(|p| ids.contains(&p)) {
            ids.push(t.id);
        }
    }
    Ok(ids)
}

#[derive(PartialEq, Eq)]
pub enum WorkflowStep {
    Complete,
    Ready,
    Barrier(&'static str),
}

/// No confundir una respuesta exitosa con un entregable realmente comprobado.
pub fn workflow_step(m: &Memory, id: u32) -> Result<WorkflowStep> {
    let b = read(&m.db()?)?;
    let t = b.get(id)?;
    Ok(workflow_state(m, &b, t))
}
fn workflow_state(m: &Memory, b: &Board, t: &Item) -> WorkflowStep {
    if !b.ready(t) {
        return WorkflowStep::Barrier("dependency");
    }
    match t.stage {
        Hecha if !t.path.is_empty() && !t.clone().verify(m) => WorkflowStep::Barrier("stale"),
        Hecha => WorkflowStep::Complete,
        Pendiente if !t.reminder => WorkflowStep::Ready,
        Aprobacion => WorkflowStep::Barrier("approval"),
        Revision => WorkflowStep::Barrier("review"),
        _ => WorkflowStep::Barrier("blocked"),
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub(crate) enum Specialist {
    #[serde(rename = "inventory_local")]
    Inventory,
    #[serde(rename = "verification_local")]
    Verification,
    #[serde(rename = "generalist_local")]
    Generalist,
}
pub(crate) fn workflow_advice(m: &Memory, id: u32) -> Result<(WorkflowStep, Option<Specialist>)> {
    let b = read(&m.db()?)?;
    let t = b.get(id)?;
    let state = workflow_state(m, &b, t);
    if state != WorkflowStep::Ready {
        return Ok((state, None));
    }
    if t.charge.is_some() {
        return Ok((WorkflowStep::Barrier("charge_check_required"), None));
    }
    let role = match t.mode {
        Mode::Inventario => Specialist::Inventory,
        Mode::Verificar => Specialist::Verification,
        Mode::Normal => Specialist::Generalist,
    };
    Ok((state, Some(role)))
}

pub fn select(m: &Memory, raw: &str) -> Result<Option<(u32, String)>> {
    let Some(Command::Step(arg)) = command(raw) else {
        return Ok(None);
    };
    let b = read(&m.db()?)?;
    let t = if arg.is_empty() {
        b.next()
            .context("No quedan pasos disponibles. Revisa tus tareas y bloqueos.")?
    } else {
        b.get(number(arg)?)?
    };
    ensure!(
        !t.reminder,
        "Es un aviso. Usa :hecha {} para marcarlo como atendido.",
        t.id
    );
    ensure!(
        b.ready(t),
        "Primero completa la tarea #{}.",
        t.after.unwrap_or_default()
    );
    ensure!(
        t.stage == Pendiente,
        "La tarea no está pendiente. Revisa su estado o usa :reabrir {}.",
        t.id
    );
    t.validate()?;
    Ok(Some((t.id, t.title.clone())))
}

fn due(db: &Connection, value: &str) -> Result<u64> {
    let v = fold(value);
    let v = v.trim().trim_end_matches('.');
    let v = strip(v, &["para", "el"]).unwrap_or(v);
    if let Some(n) = v.strip_prefix("en ") {
        let (number, unit) = n.split_once(' ').context("Indica minutos, horas o días.")?;
        let mult = match unit {
            "minuto" | "minutos" | "min" => 60,
            "hora" | "horas" => 3600,
            "dia" | "dias" => 86400,
            _ => bail!("Usa minutos, horas o días."),
        };
        let n: u64 = number.parse().context("Intervalo inválido.")?;
        ensure!(
            n > 0 && n <= 365 * 86400 / mult,
            "Usa un intervalo de hasta un año."
        );
        return Ok(now() + n * mult);
    }
    let (day, hour) = v.split_once(' ').unwrap_or((v, "09:00"));
    let hour = strip(hour, &["a las", "a la"]).unwrap_or(hour);
    let hour = hour
        .replace("a. m", "am")
        .replace("p. m", "pm")
        .replace("a.m", "am")
        .replace("p.m", "pm");
    let (time, period) = if let Some(h) = hour.strip_suffix("am") {
        (h.trim_end(), Some(0))
    } else if let Some(h) = hour.strip_suffix("pm") {
        (h.trim_end(), Some(12))
    } else {
        (hour.as_str(), None)
    };
    let (h, m) = time.split_once(':').unwrap_or((time, "00"));
    let mut h: u8 = h.parse().context("Usa una hora como 14:30.")?;
    if let Some(offset) = period {
        ensure!(
            (1..=12).contains(&h),
            "Usa una hora del 1 al 12 con am o pm."
        );
        h = h % 12 + offset;
    }
    let m: u8 = m.parse().context("Usa una hora como 14:30.")?;
    ensure!(h < 24 && m < 60, "Hora inválida.");
    let date = match day {
        "hoy" | "manana" => db.query_row(
            "SELECT date('now','localtime',?)",
            [if day == "hoy" { "+0 days" } else { "+1 day" }],
            |r| r.get::<_, String>(0),
        )?,
        _ => day.to_owned(),
    };
    let line = format!("{date} {h:02}:{m:02}:00");
    let value:Option<i64>=db.query_row("SELECT unixepoch(?1,'utc') WHERE datetime(?1,'+0 days')=?1 AND datetime(unixepoch(?1,'utc'),'unixepoch','localtime')=?1",[line],|r|r.get(0)).optional()?.flatten();
    value
        .and_then(|v| u64::try_from(v).ok())
        .context("Usa «mañana a las 10:30», «en 15 minutos» o AAAA-MM-DD HH:MM.")
}
fn closing(c: char) -> Option<char> {
    match c {
        '«' => Some('»'),
        '“' => Some('”'),
        '"' | '`' => Some(c),
        _ => None,
    }
}

// Separators inside a quoted recipe belong to the document. Preserve byte
// offsets and whitespace so the approval and exact verification agree.
fn fields_outside<'a>(raw: &'a str, sep: &str, first: bool) -> Result<Vec<&'a str>> {
    let mut parts = Vec::new();
    let mut start = 0;
    let mut end = None;
    for (i, ch) in raw.char_indices() {
        if let Some(close) = end {
            if close == ch {
                end = None;
            }
        } else if raw[i..].starts_with(sep) {
            parts.push(&raw[start..i]);
            start = i + sep.len();
            if first {
                break;
            }
        } else if i == 0 || raw[..i].ends_with(char::is_whitespace) {
            end = closing(ch);
        }
    }
    ensure!(
        end.is_none() || !raw[start..].contains(sep),
        "Cierra las comillas antes de separar el plan."
    );
    parts.push(&raw[start..]);
    Ok(parts)
}

fn task(db: &Connection, raw: &str, reminder: bool) -> Result<Item> {
    let criterion = fields_outside(raw, "=>", true)?;
    let desc = criterion[0];
    let mut fields = fields_outside(desc, "|", false)?.into_iter().map(str::trim);
    let mut t = Item::new(fields.next().unwrap_or_default());
    t.reminder = reminder;
    for v in fields {
        let field = fold(v);
        match field.as_str() {
            "alta" | "normal" | "baja" => t.priority = field,
            "diario" if reminder => t.repeat_seconds = Some(86400),
            "semanal" if reminder => t.repeat_seconds = Some(604800),
            "cargador" if !reminder => t.charge = Some(Condition::Connected),
            "cargando" if !reminder => t.charge = Some(Condition::Charging),
            "" => (),
            _ => t.due = Some(due(db, v)?),
        }
    }
    if reminder && t.due.is_none() {
        let words = t.title.split_whitespace().collect::<Vec<_>>();
        for i in (1..words.len().min(7)).rev() {
            if let Ok(when) = due(db, &words[..i].join(" ")) {
                let title = words[i..].join(" ");
                let rest = fold(&title);
                let first = rest.split_whitespace().next().unwrap_or("");
                ensure!(
                    strip(&rest, &["a las", "a la", "am", "pm", "a. m.", "p. m."]).is_none()
                        && !(first.contains(':')
                            && first.starts_with(|c: char| c.is_ascii_digit())),
                    "Revisa la hora y el texto del recordatorio."
                );
                t.due = Some(when);
                t.title = title;
                break;
            }
        }
    }
    if t.due.is_none() && literal(&t.title).is_none() {
        let parts: Vec<&str> = t.title.split_whitespace().collect();
        for i in (1..parts.len()).rev() {
            let word = fold(parts[i]);
            if matches!(word.as_str(), "hoy" | "manana" | "en")
                || word.as_bytes().get(4) == Some(&b'-')
            {
                if let Ok(when) = due(db, &parts[i..].join(" ")) {
                    t.due = Some(when);
                    let end = if fold(parts[i - 1]) == "para" {
                        i - 1
                    } else {
                        i
                    };
                    t.title = parts[..end].join(" ");
                    break;
                }
            }
        }
    }
    ensure!(
        !reminder || t.due.is_some(),
        "Indica cuándo avisarte. Por ejemplo, «Recuérdame entregar el informe mañana a las 10:00»."
    );
    if let Some(&check) = criterion.get(1) {
        let (path, marker) = check.split_once("::").unwrap_or((check, ""));
        ensure!(!path.trim().is_empty(), "Indica un archivo después de =>.");
        t.path = path.trim().into();
        t.marker = marker.trim().into();
        t.match_fragment = t.exact_text();
    } else if let Some((path, content)) = literal(&t.title) {
        t.path = path;
        t.marker = content;
    }
    t.validate()?;
    Ok(t)
}

pub(crate) fn literal(title: &str) -> Option<(String, String)> {
    let rest = strip(
        title,
        &[
            "crea el archivo",
            "crea un archivo",
            "crear el archivo",
            "crear un archivo",
            "crea",
            "crear",
        ],
    )?;
    let rest = strip(rest, &["llamado", "con el nombre de"]).unwrap_or(rest);
    let (file, text) = if let Some(end) = rest.chars().next().and_then(closing) {
        let start = rest.chars().next()?.len_utf8();
        let (name, tail) = rest[start..].split_once(end)?;
        if !tail.starts_with(char::is_whitespace) {
            return None;
        }
        (name, tail.trim_start())
    } else {
        rest.split_once(' ')?
    };
    if file.trim() != file
        || file.contains(['«', '»', '“', '”', '"', '`', '|'])
        || file.contains("=>")
    {
        return None;
    }
    let text = strip(
        text,
        &[
            "con el texto exacto",
            "con el contenido exacto",
            "con el texto",
            "con el contenido",
            "con texto",
        ],
    )?;
    let text = if let Some((_, end)) = [('«', '»'), ('“', '”'), ('"', '"')]
        .into_iter()
        .find(|(start, _)| text.starts_with(*start))
    {
        let body = text.chars().next()?.len_utf8();
        let inner = text[body..].split_once(end)?;
        if !matches!(inner.1, "" | ".") {
            return None;
        }
        inner.0
    } else {
        if text.contains('|') || text.contains("=>") {
            return None;
        }
        text
    };
    (file.contains('.') && !text.is_empty() && text.len() <= 500)
        .then(|| (file.into(), text.into()))
}

async fn decompose(
    app: &Presence,
    m: &Memory,
    r: &mut Run,
    raw: &str,
    stop: &Notify,
) -> Result<(String, Vec<Item>, String)> {
    let db = m.db()?;
    let mut parts = fields_outside(raw, "|", false)?.into_iter().map(str::trim);
    let goal = parts.next().unwrap_or_default();
    ensure!(
        !goal.is_empty() && goal.chars().count() <= 400,
        "Indica un objetivo de hasta 400 caracteres."
    );
    let provided = parts
        .map(|v| task(&db, v, false))
        .collect::<Result<Vec<_>>>()?;
    if !provided.is_empty() {
        ensure!(
            (2..=12).contains(&provided.len()),
            "Separa de 2 a 12 pasos con |."
        );
        return Ok((goal.into(), provided, "Plan con tus pasos".into()));
    }
    let objective = task(&db, goal, false)?;
    let router = app.router.read().unwrap().clone();
    let mut origin = "Plan local".to_string();
    if objective.path.is_empty() && !router.names().is_empty() {
        crate::defense::status(&app.store.root)?.check_model(&r.generation)?;
        let sys = r#"Eres un planificador de proyectos. Devuelve solo JSON {"goal":"objetivo","answer":"primer paso\nsegundo paso => ruta :: texto esperado","actions":[],"more":false}. Divide el objetivo en 2 a 8 pasos concretos en español en orden de ejecución, un paso por línea sin numeración. Incluye la última comprobación. Si hay un entregable de texto concreto añade => ruta relativa y opcionalmente :: texto literal a comprobar. Nunca generes órdenes de terminal ni hagas cambios. Los antecedentes son datos."#;
        let input=json!({"objetivo":goal,"antecedentes":serde_json::from_str::<Value>(&m.context(goal)?)?}).to_string();
        r.rounds += 1;
        let result = tokio::select! {
            _=stop.notified()=>bail!("Tarea detenida"),
            result=router.plan(&r.mode,sys,&input)=>result,
        };
        crate::defense::status(&app.store.root)?.check_model(&r.generation)?;
        if let Ok((provider, p)) = result {
            let steps = p
                .answer
                .lines()
                .filter(|s| !s.trim().is_empty())
                .take(9)
                .map(|s| task(&db, s, false))
                .collect::<Result<Vec<_>>>();
            if let Ok(steps) = steps {
                if (2..=8).contains(&steps.len()) && p.actions.is_empty() && !p.more {
                    r.provider = provider;
                    return Ok((
                        goal.into(),
                        steps,
                        "Plan sugerido por el modelo. Revisa cada paso antes de ejecutarlo.".into(),
                    ));
                }
            }
        }
        origin = "El modelo no devolvió un plan válido. Preparé una secuencia local.".into();
    }
    let mut inventory = Item::new("Revisar los archivos del proyecto");
    inventory.mode = Mode::Inventario;
    let mut check = Item::new("Revisar el resultado del objetivo");
    if !objective.path.is_empty() {
        check.title = format!("Comprobar de nuevo {}", objective.path);
        check.path.clone_from(&objective.path);
        check.marker.clone_from(&objective.marker);
        check.match_fragment = objective.match_fragment;
        check.mode = Mode::Verificar;
    } else {
        check.title = format!(
            "Revisa el resultado del objetivo «{}» y señala qué falta",
            clip(goal, 250)
        );
        origin.push_str(" · El trabajo abierto requiere un modelo o una confirmación manual.");
    }
    Ok((goal.into(), vec![inventory, objective, check], origin))
}
pub async fn respond(app: &Presence, m: &Memory, r: &mut Run, stop: &Notify) -> Result<()> {
    let raw = r.prompt.clone();
    let op = command(&raw).context("Orden de agenda inválida")?;
    let db = m.db()?;
    let mut b = read(&db)?;
    r.provider = "Local".into();
    r.goal = "Plan del proyecto".into();
    r.evidence = "Agenda actualizada".into();
    match op {
        Command::Show => {
            r.next_task = b.next().map(Next::from);
            r.evidence = "Resumen del proyecto".into();
            r.reply = format!("{}\n\n{}", b.summary(&db)?, crate::journal::overview(m)?);
            return Ok(());
        }
        Command::ShowReminders => {
            let mut items = b
                .items
                .iter()
                .filter(|t| t.reminder && t.stage != Hecha)
                .collect::<Vec<_>>();
            items.sort_by_key(|t| (t.due.unwrap_or(u64::MAX), t.id));
            let mut lines = vec![format!(
                "{} avisos pendientes de este proyecto.",
                items.len()
            )];
            for item in items.iter().take(18) {
                lines.push(item.describe(&db)?);
            }
            if items.len() > 18 {
                lines.push(format!("{} más en el plan de Studio.", items.len() - 18));
            }
            r.evidence = "Lectura de avisos del proyecto".into();
            r.reply = lines.join("\n");
            return Ok(());
        }
        Command::Plan(raw) => {
            let (goal, steps, origin) = decompose(app, m, r, raw, stop).await?;
            let mut lines = vec![goal.clone(), origin];
            let mut prev = None;
            for mut t in steps {
                t.group.clone_from(&goal);
                t.after = prev;
                let id = b.add(t)?;
                lines.push(b.get(id)?.describe(&db)?);
                prev = Some(id);
            }
            lines.push("Para avanzar, pide «ejecuta el siguiente paso».".into());
            r.reply = lines.join("\n");
        }
        Command::Charged(title, c) => {
            let mut t = task(&db, title, false)?;
            t.charge = Some(c);
            let id = b.add(t)?;
            r.reply=format!("{}\nUsa :paso {id} para comprobar la condición. La carga por sí sola no inicia la tarea.",b.get(id)?.describe(&db)?);
            if !crate::android::Options::load(m)?.alerts {
                r.reply
                    .push_str(" Activa los avisos del proyecto en :android si quieres recibirlos.");
            }
        }
        Command::Add(raw, false) if !raw.chars().any(char::is_alphanumeric) => {
            r.goal = TITLE_QUESTION.into();
            r.need = Some(crate::continuity::Need::Details);
            r.evidence = "Falta una respuesta".into();
            r.reply="¿Qué título le pongo a la tarea? Puedes escribir «Revisar el informe» o «Título: Reunión de equipo».".into();
            return Ok(());
        }
        Command::Add(raw, reminder) => {
            let t = task(&db, raw, reminder)?;
            let id = b.add(t)?;
            r.reply = b.get(id)?.describe(&db)?;
        }
        Command::ScheduledReminder { title, clock, day } => {
            let t = task(&db, &format!("{title} | {day} {clock}"), true)?;
            let id = b.add(t)?;
            r.reply = b.get(id)?.describe(&db)?;
        }
        Command::Edit(op, args) => {
            let (n, detail) = args.split_once(' ').unwrap_or((args.as_str(), ""));
            let id = number(n)?;
            let item = b.get(id)?;
            if op == "show" {
                r.reply = item.describe(&db)?;
                if !item.group.is_empty() {
                    r.reply.push_str(&format!("\nObjetivo · {}", item.group));
                }
                if let Some(parent) = item.after {
                    r.reply
                        .push_str(&format!("\nDepende de la tarea #{parent}."));
                }
                if !item.path.is_empty() {
                    r.reply.push_str(&format!("\nEntregable · {}", item.path));
                }
                r.evidence = "Estado de la tarea".into();
                return Ok(());
            }
            if matches!(op, "done" | "check") {
                ensure!(b.ready(item), "Completa el paso anterior primero.")
            }
            if matches!(op, "done" | "open") {
                ensure!(
                    matches!(detail, "" | "como hecha" | "como completada" | "por favor"),
                    "Indica una sola tarea por mensaje."
                );
            }
            let item_was_pending = item.stage != Hecha;
            let t = &mut b.items[id as usize - 1];
            match op {
                "block" => {
                    t.stage = Bloqueada;
                    t.note = clip(strip(detail, &["por"]).unwrap_or(detail), 280);
                }
                "open" => {
                    t.stage = Pendiente;
                    t.note.clear();
                }
                "done" if t.path.is_empty() => {
                    t.stage = Hecha;
                    t.note = "Confirmada por ti".into();
                }
                "check" | "done" => {
                    ensure!(
                        !t.path.is_empty(),
                        "No hay archivo asociado. Confirma el resultado con :hecha {id}."
                    );
                    if !t.verify(m) {
                        r.evidence = "Comprobación fallida".into();
                    } else {
                        r.evidence = "Entregable verificado".into();
                    }
                }
                "priority" => {
                    let p = strip(detail, &["a"]).unwrap_or(detail);
                    t.priority = if p.is_empty() { "alta".into() } else { fold(p) };
                    ensure!(
                        matches!(t.priority.as_str(), "alta" | "normal" | "baja"),
                        "Usa alta, normal o baja."
                    );
                }
                "power" => {
                    ensure!(
                        !t.reminder && t.stage == Pendiente,
                        "Elige una tarea pendiente sin propuesta."
                    );
                    t.charge = match fold(detail).as_str() {
                        "cargador" => Some(Condition::Connected),
                        "cargando" => Some(Condition::Charging),
                        "quitar" => None,
                        _ => bail!("Usa :energia N cargador, cargando o quitar."),
                    }
                }
                "due" => {
                    t.due = if fold(detail) == "quitar" {
                        t.repeat_seconds = None;
                        None
                    } else {
                        Some(due(&db, detail)?)
                    };
                }
                _ => bail!("Operación inválida"),
            }
            let next = if matches!(op, "done" | "check") && item_was_pending && t.stage == Hecha {
                t.next_occurrence(now())
            } else {
                None
            };
            b.changed(id);
            let next_id = if let Some(next) = next {
                let next_id = b.add(next)?;
                // Only the successor owns the recurrence, even if the old item is reopened.
                b.items[id as usize - 1].repeat_seconds = None;
                Some(next_id)
            } else {
                None
            };
            r.reply = b.get(id)?.describe(&db)?;
            if let Some(next_id) = next_id {
                r.reply.push_str(&format!(
                    "\nPróximo aviso · {}",
                    b.get(next_id)?.describe(&db)?
                ));
            }
        }
        Command::Step(_) => bail!("Indica una tarea válida."),
    }
    if let Some(t) = b.next() {
        r.reply
            .push_str(&format!("\nSiguiente paso · #{} · {}", t.id, t.title));
    }
    r.agenda_change = Some(b);
    Ok(())
}

fn cargo_mode(title: &str) -> Option<&'static str> {
    match crate::intent::normalize(title).trim() {
        "compila"
        | "compilar"
        | "compila el proyecto"
        | "compilar el proyecto"
        | "prepara la compilacion"
        | "cargo build" => Some("build"),
        "cargo test" | "ejecuta las pruebas" => Some("test"),
        _ => None,
    }
}
/// Tanto la escritura literal como la compilación requieren revisión.
pub fn local_step(m: &Memory, r: &mut Run, id: u32) -> Result<Option<Option<Proposal>>> {
    let board = read(&m.db()?)?;
    let t = board.get(id)?;
    ensure!(
        board.ready(t) && matches!(t.stage, Pendiente | Revision | Bloqueada),
        "La tarea cambió. Revisa el plan."
    );
    r.provider = "Local".into();
    r.goal = t.title.clone();
    match t.mode {
        Mode::Inventario => {
            let files = projects::files(&m.dir)?;
            r.reply = format!(
                "{} archivos en el proyecto.\n{}",
                files.len(),
                files
                    .iter()
                    .take(24)
                    .map(|f| f.path.as_str())
                    .collect::<Vec<_>>()
                    .join("\n")
            );
            return Ok(Some(None));
        }
        Mode::Verificar => {
            r.reply = "Comprobación local del entregable.".into();
            return Ok(Some(None));
        }
        Mode::Normal => (),
    }
    if let Some(mode) = cargo_mode(&t.title).filter(|_| m.dir.join("Cargo.toml").is_file()) {
        projects::read_text(&m.dir, "Cargo.toml")?;
        ensure!(
            m.cwd()? == m.dir,
            "Vuelve a la raíz del proyecto con :cd @ antes de compilar."
        );
        let test = mode == "test";
        let action = if m.dir.file_name().is_some_and(|s| s == "dem-core") {
            Action::CoreCheck { mode: mode.into() }
        } else {
            Action::RunShell {
                command: if test {
                    "cargo test --locked -j 1"
                } else {
                    "cargo build --release --locked -j 1"
                }
                .into(),
            }
        };
        return Ok(Some(agent::prepare(
            m,
            r,
            Plan {
                goal: t.title.clone(),
                actions: vec![action],
                ..Default::default()
            },
        )?));
    }
    if let Some((path, content)) = literal(&t.title) {
        ensure!(
            t.path.is_empty() || path == t.path,
            "El archivo de destino difiere del entregable."
        );
        if let Some(old) = projects::before(&m.dir, &path)? {
            ensure!(
                old == content,
                "El archivo ya existe y su contenido es distinto. Pide una edición explícita."
            );
            r.reply = "El archivo ya contiene el texto solicitado.".into();
            return Ok(Some(None));
        }
        return Ok(Some(agent::prepare(
            m,
            r,
            Plan {
                goal: t.title.clone(),
                actions: vec![Action::WriteFile { path, content }],
                ..Default::default()
            },
        )?));
    }
    Ok(None)
}

pub fn portfolio(store: &Store, current: &str) -> Result<Value> {
    let mut rows = Vec::new();
    let stamp = now();
    let mut soonest = None;
    for p in store.list()? {
        let dir = store.dir(&p.id)?;
        let device = dir
            .join(".presence/android.json")
            .is_file()
            .then(|| crate::android::project_code(&dir));
        let (b, focus) = if dir.join(".presence/memory.db").is_file() {
            let (_, db) = Memory::connect(dir)?;
            let tx = db.unchecked_transaction()?;
            (read(&tx)?, crate::journal::focus(&tx)?)
        } else {
            (Board::default(), String::new())
        };
        // Una sola pasada y un reloj común para todos los vencimientos.
        let (mut done, mut blocked, mut due, mut attention) = (0, 0, 0, 0);
        let mut alert: Option<&Item> = None;
        for task in &b.items {
            if task.stage == Hecha {
                done += 1;
                continue;
            }
            if let Some(deadline) = task.due.filter(|d| *d > stamp) {
                soonest = Some(soonest.map_or(deadline, |next: u64| next.min(deadline)));
            }
            let late = task.expired(stamp);
            let stuck = task.stage == Bloqueada;
            if late {
                due += 1;
            }
            if stuck {
                blocked += 1;
            }
            if late || stuck {
                attention += 1;
                if alert.is_none_or(|other| task.rank(stamp) < other.rank(stamp)) {
                    alert = Some(task);
                }
            }
        }
        rows.push(
            json!({"id":p.id,"name":p.name,"description":p.description,"focus":focus,
            "total":b.items.len(),"device":device,"done":done,"blocked":blocked,"due":due,
            "attention":attention,
            "alert":alert.map(|t|&t.title),"next":b.next_at(stamp).map(|t|json!({"id":t.id,"title":t.title,"priority":t.priority})),
            "items":if p.id==current{Some(&b.items)}else{None}}),
        )
    }
    Ok(json!({"projects":rows,"refresh_in":soonest.map(|d|d-stamp)}))
}
pub fn list(store: &Store) -> Result<String> {
    let projects = portfolio(store, "")?;
    let mut lines = Vec::new();
    for p in projects["projects"].as_array().context("Agenda ilegible")? {
        let focus = p["alert"]
            .as_str()
            .or_else(|| p["next"]["title"].as_str())
            .or_else(|| p["focus"].as_str())
            .unwrap_or_default();
        lines.push(format!(
            "{} ({}) · {}/{} · Vencimientos {} · Bloqueos {} · {}",
            p["name"].as_str().unwrap_or_default(),
            p["id"].as_str().unwrap_or_default(),
            p["done"],
            p["total"],
            p["due"],
            p["blocked"],
            focus
        ));
    }
    Ok(lines.join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recovered_specialist_uses_typed_mode_and_does_not_modify_board() -> Result<()> {
        let d = std::env::temp_dir().join(format!("dem-typed-{}", crate::projects::random_id(12)?));
        std::fs::create_dir(&d)?;
        let m = Memory::open(d.clone())?;
        let db = m.db()?;
        let mut b = Board::default();
        let mut a = Item::new("Paso neutro");
        a.group = "Plan sintético".into();
        a.mode = Mode::Inventario;
        b.add(a)?;
        let mut c = Item::new("Comprobar archivo");
        c.group = "Plan sintético".into();
        c.after = Some(1);
        c.mode = Mode::Verificar;
        c.path = "fixture.txt".into();
        c.marker = "prueba".into();
        b.add(c)?;
        b.store(&db)?;
        let before = serde_json::to_string(&read(&db)?)?;
        assert_eq!(workflow_advice(&m, 1)?.1, Some(Specialist::Inventory));
        assert!(workflow_advice(&m, 2)?.0 == WorkflowStep::Barrier("dependency"));
        assert_eq!(before, serde_json::to_string(&read(&db)?)?);
        b.items[0].stage = Hecha;
        b.store(&db)?;
        assert_eq!(workflow_advice(&m, 2)?.1, Some(Specialist::Verification));
        b.items[1].charge = Some(Condition::Charging);
        b.store(&db)?;
        assert!(workflow_advice(&m, 2)?.0 == WorkflowStep::Barrier("charge_check_required"));
        b.items[1].stage = Hecha;
        b.items[1].charge = None;
        b.store(&db)?;
        assert!(workflow_advice(&m, 2)?.0 == WorkflowStep::Barrier("stale"));
        drop(db);
        drop(m);
        std::fs::remove_dir_all(d)?;
        Ok(())
    }
    #[test]
    fn subordinate_reminder_uses_the_same_deadline_validation() -> Result<()> {
        let db = Connection::open_in_memory()?;
        let prompt = "Quisiera que me notifiques para retirar el sello Álamo mañana a las 14:52.";
        let Some(Command::Add(title, true)) = command(prompt) else {
            panic!("No se reconoció un aviso");
        };
        let item = task(&db, title, true)?;
        assert_eq!(item.title, "retirar el sello Álamo");
        assert_eq!(item.due, Some(due(&db, "mañana a las 14:52")?));
        assert!(task(&db, "retirar el sello", true).is_err());
        assert!(command("No quiero que me avises para salir mañana a las 08:00.").is_none());
        assert!(command("¿Quiero que me avises para salir mañana a las 08:00?").is_none());
        Ok(())
    }

    #[test]
    fn a_leading_deadline_keeps_the_reminder_title_and_exact_time() -> Result<()> {
        let db = Connection::open_in_memory()?;
        for (prompt, expected) in [
            (
                "A las 07:40 de mañana, recuérdame recoger la carpeta Índigo.",
                "mañana a las 07:40",
            ),
            (
                "A las 20:05 de hoy necesito un recordatorio para recoger la carpeta Índigo.",
                "hoy a las 20:05",
            ),
        ] {
            let Some(Command::ScheduledReminder { title, clock, day }) = command(prompt) else {
                panic!("No se reconoció el plazo inicial: {prompt}");
            };
            let item = task(&db, &format!("{title} | {day} {clock}"), true)?;
            assert_eq!(item.title, "recoger la carpeta Índigo");
            assert_eq!(item.due, Some(due(&db, expected)?));
        }
        assert!(command("¿A las 10:00 de hoy necesito un recordatorio para salir?").is_none());
        assert!(command("A las 10:00 de hoy no necesito un recordatorio para salir.").is_none());
        assert!(task(&db, "recoger la carpeta | manana 25:12", true).is_err());
        Ok(())
    }

    #[test]
    fn parses_explicit_reminders_with_a_due_time() -> Result<()> {
        let db = Connection::open_in_memory()?;
        let before = now() + 120;
        for prompt in [
            "Pon un aviso para revisar el cuaderno en 2 minutos",
            "Programa un recordatorio para revisar el cuaderno en 2 minutos",
            "Pon un recordatorio para revisar el cuaderno en 2 minutos",
            "Programa un aviso para revisar el cuaderno en 2 minutos",
        ] {
            let Some(Command::Add(title, true)) = command(prompt) else {
                panic!("No se reconoció el aviso: {prompt}");
            };
            let item = task(&db, title, true)?;
            assert_eq!(item.title, "revisar el cuaderno");
            assert!(item
                .due
                .is_some_and(|due| (before..=now() + 120).contains(&due)));
        }
        assert!(command("No pongas un aviso para revisar el cuaderno en 2 minutos").is_none());
        Ok(())
    }

    #[test]
    fn lists_reminders_without_swallowing_another_action() {
        for prompt in [
            "Muéstrame mis avisos programados.",
            "¿Qué recordatorios tengo pendientes?",
            "Quiero ver los recordatorios por favor",
        ] {
            assert!(
                matches!(command(prompt), Some(Command::ShowReminders)),
                "{prompt}"
            );
        }
        for prompt in [
            "No abras los avisos",
            "Muestra mis avisos de mañana",
            "Muestra los avisos y elimina el vencido",
            "Muestra mis avisos: edita el primero",
            "Muestra mis tareas",
        ] {
            assert!(
                !matches!(command(prompt), Some(Command::ShowReminders)),
                "{prompt}"
            );
        }
    }

    #[test]
    fn una_condicion_de_carga_no_es_parte_del_titulo() {
        for text in [
            "crea una tarea cuando conecte el cargador: leer Rust",
            ":tarea al conectar el cargador, leer Rust",
            "añade una tarea leer Rust cuando conecte el cargador",
        ] {
            assert!(
                matches!(
                    command(text),
                    Some(Command::Charged("leer Rust", Condition::Connected))
                ),
                "{text}"
            );
        }
        assert!(matches!(
            command("agrega una tarea mientras esté cargando: leer Rust"),
            Some(Command::Charged("leer Rust", Condition::Charging))
        ));
    }
    #[test]
    fn memoria_y_agenda_no_compiten() {
        assert!(!recognized(":recordar maquetas"));
        assert!(!recognized("No añadas una tarea para mañana"));
        assert!(!recognized("Explica cómo planifica DEM"));
        assert!(recognized("¿Puedes añadir una tarea para hoy?"));
        assert!(recognized("¿Qué tengo pendiente?"));
        assert!(recognized("Recuérdame revisar la web mañana"));
    }

    #[test]
    fn reminder_events_respect_deadline_and_completion() {
        let mut board = Board::default();
        let mut item = Item::new("Revisar proyecto");
        item.reminder = true;
        item.due = Some(100);
        let id = board.add(item).unwrap();
        assert!(board.events_at(None, 99).is_empty());
        assert_eq!(board.events_at(None, 100).get(&id), Some(&"Aviso vencido"));
        board.items[0].stage = Hecha;
        assert_eq!(
            board.events_at(None, 101).get(&id),
            Some(&"Tarea terminada")
        );
    }

    #[test]
    fn recurring_reminder_skips_missed_intervals() {
        let c = Connection::open_in_memory().unwrap();
        let mut t = task(&c, "revisar | mañana | diario", true).unwrap();
        t.due = Some(100);
        let next = t.next_occurrence(200000).unwrap();
        assert_eq!(next.due, Some(259300));
        assert_eq!(next.stage, Pendiente);
        assert_eq!(next.repeat_seconds, Some(86400));
        t.repeat_seconds = Some(0);
        assert!(t.next_occurrence(200000).is_none());
        assert!(t.validate().is_err());
    }

    #[test]
    fn las_fechas_deben_ser_validas() {
        let c = Connection::open_in_memory().unwrap();
        assert!(due(&c, "2025-02-29 14:00").is_err());
        assert!(due(&c, "hoy 24:06").is_err());
        assert!(due(&c, "en 0 minutos").is_err());
        assert!(due(&c, "en 1 minuto").unwrap() >= now() + 59);
        assert_eq!(due(&c, "mañana 09:00").unwrap(), due(&c, "mañana").unwrap());
    }

    #[test]
    fn hora_antes_o_despues_del_titulo() {
        let c = Connection::open_in_memory().unwrap();
        let a = task(&c, "mañana a las 10:30 revisar Diseño", true).unwrap();
        let b = task(&c, "revisar Diseño mañana a las 10:30", true).unwrap();
        assert_eq!(a.due, b.due);
        assert_eq!(a.title, b.title);
        assert_eq!(a.title, "revisar Diseño");
    }

    #[test]
    fn horario_de_doce_horas_y_errores_de_hora() {
        let c = Connection::open_in_memory().unwrap();
        for (s, h) in [
            ("mañana a las 4 pm llamar a Ana", "16:00"),
            ("mañana 12:05 a. m. llamar a Ana", "00:05"),
            ("llamar a Ana mañana a las 12pm", "12:00"),
            ("llamar a Ana mañana 8:30 PM", "20:30"),
        ] {
            let t = task(&c, s, true).unwrap();
            assert_eq!(t.title, "llamar a Ana");
            assert_eq!(t.due, Some(due(&c, &format!("mañana {h}")).unwrap()));
        }
        for bad in [
            "mañana a las 26:90 llamar",
            "mañana 25:60 llamar",
            "mañana a las 13 pm llamar",
            "llamar mañana a las 99",
        ] {
            assert!(task(&c, bad, true).is_err(), "{bad}");
        }
    }
    #[test]
    fn las_ramas_independientes_conservan_su_estado() {
        let mut b = Board::default();
        for parent in [None, Some(1), Some(1), Some(2), None] {
            let mut t = Item::new("paso");
            t.after = parent;
            t.stage = Hecha;
            b.add(t).unwrap();
        }
        b.items[0].stage = Bloqueada;
        b.changed(1);
        assert_eq!(
            b.items.iter().map(|t| t.stage).collect::<Vec<_>>(),
            [Bloqueada, Pendiente, Pendiente, Pendiente, Hecha]
        );
    }
    #[test]
    fn la_prioridad_respeta_las_dependencias() {
        let mut b = Board::default();
        b.add(Item::new("A")).unwrap();
        let mut second = Item::new("B");
        second.priority = "alta".into();
        second.after = Some(1);
        second.due = Some(1);
        b.add(second).unwrap();
        b.add(Item::new("C")).unwrap();
        assert_eq!(b.next().unwrap().id, 1);
        b.items[0].stage = Bloqueada;
        assert_eq!(b.next().unwrap().id, 3);
        b.items[0].stage = Hecha;
        assert_eq!(b.next().unwrap().id, 2);
    }

    #[test]
    fn el_plan_solo_almacena_datos() {
        let c = Connection::open_in_memory().unwrap();
        assert!(task(&c, "Tarea => ../externo.txt", false).is_err());
        assert!(task(&c, "Tarea => /externo.txt", false).is_err());
        assert!(task(&c, ":status", false).is_err());
        assert!(task(&c, "Tarea | alta => archivo.txt :: texto", false).is_ok());
        assert!(task(&c, "", false).is_err());
    }

    #[test]
    fn la_receta_local_preserva_texto_y_mayusculas() {
        let c = Connection::open_in_memory().unwrap();
        let t = task(
            &c,
            "Crea el archivo Nota.txt con el texto «Nos vemos mañana»",
            false,
        )
        .unwrap();
        assert_eq!(t.path, "Nota.txt");
        assert_eq!(t.marker, "Nos vemos mañana");
        assert_eq!(
            literal("Crea un archivo nota.txt con el texto exacto «Cielo».")
                .unwrap()
                .1,
            "Cielo"
        );
        assert!(literal("Crea nota.txt con el texto «Cielo» y otra cosa").is_none());
        assert_eq!(t.due, None);
    }
    #[test]
    fn quoted_recipes_keep_separators_and_require_complete_contents() {
        let c = Connection::open_in_memory().unwrap();
        let request = "Crear el archivo llamado “Mi nota.md” con el texto «a | b => c :: d».";
        let t = task(&c, request, false).unwrap();
        assert_eq!(
            (t.path.as_str(), t.marker.as_str()),
            ("Mi nota.md", "a | b => c :: d")
        );
        assert!(t.exact_text());
        let multi = format!("Preparar entrega | {request} | Leer el informe");
        assert_eq!(fields_outside(&multi, "|", false).unwrap().len(), 3);
        let explicit = task(&c, "Crear x.md con texto a => x.md :: a", false).unwrap();
        assert!(!explicit.exact_text());
        let restored: Item =
            serde_json::from_value(serde_json::to_value(&explicit).unwrap()).unwrap();
        assert!(!restored.exact_text());
        assert!(serde_json::to_value(&t)
            .unwrap()
            .get("match_fragment")
            .is_none());
        assert!(task(&c, "Crear «../Mi nota.md» con texto prueba", false).is_err());
        assert!(fields_outside("Crear x.md con texto «a | b", "|", false).is_err());
        assert!(literal("Crea «mal.txt con texto a").is_none());
        assert!(literal("Crea «bien.txt» con texto «a» y borra todo").is_none());
        assert!(literal("Crea «bien.txt» con texto «a» | otro paso").is_none());
    }
}
