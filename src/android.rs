//! Puente local. Los valores devueltos por el dispositivo nunca son órdenes.
use crate::{
    agenda, defense,
    memory::{now, Memory},
    presence::Presence,
    projects,
};
use anyhow::{bail, ensure, Context, Result};
use base64::{engine::general_purpose::STANDARD, Engine};
use rusqlite::OptionalExtension;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    fs,
    os::unix::fs::{OpenOptionsExt, PermissionsExt},
    path::PathBuf,
    process::Stdio,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    time::{Duration, Instant},
};
use tokio::{
    io::AsyncReadExt,
    process::Command,
    sync::{Mutex as AsyncMutex, Notify},
    time::timeout,
};

const CLIENTS: &[&str] = &[
    "battery-status",
    "camera-info",
    "sensor",
    "notification",
    "notification-remove",
    "speech-to-text",
    "tts-speak",
    "vibrate",
    "wallpaper",
];
// Discovery only: installed clients do not imply permission or execution support.
const PLANNED_CLIENTS: &[(&str, &str)] = &[
    ("camera-photo", "vision"),
    ("location", "android"),
    ("sms-list", "android"),
    ("sms-send", "android"),
];

fn client_path(name: &str) -> Option<PathBuf> {
    let base = if cfg!(target_os = "android") {
        PathBuf::from(
            std::env::var_os("PREFIX").unwrap_or_else(|| "/data/data/com.termux/files/usr".into()),
        )
        .join("bin")
    } else if cfg!(debug_assertions) {
        PathBuf::from(std::env::var_os("DEM_TEST_ANDROID_BIN")?)
    } else {
        return None;
    };
    let path = base.join(format!("termux-{name}"));
    (path.is_absolute()
        && path
            .metadata()
            .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0))
    .then_some(path)
}

fn planned_capabilities() -> Value {
    let entries: BTreeMap<_, _> = PLANNED_CLIENTS
        .iter()
        .map(|&(name, subsystem)| {
            (
                name,
                json!({"subsystem":subsystem,"installed":client_path(name).is_some(),
                       "execution_enabled":false,"permission_verified":false}),
            )
        })
        .collect();
    json!(entries)
}

const UNAVAILABLE: &str =
    "Cliente ausente. En Termux comprueba el paquete termux-api y el complemento compatible.";
const BAD_FORMAT: &str = "Respuesta del dispositivo en formato desconocido.";
const DENIED: &str = "Permiso denegado por Android. Revisa los permisos de Termux:API.";
const CANCELLED: &str = "Solicitud cancelada.";
const EMPTY: &str = "Respuesta vacía del dispositivo.";
const TIMEOUT: &str = "Tiempo de espera agotado. Comprueba el complemento de Termux:API.";

fn binary(name: &str) -> Option<PathBuf> {
    if !CLIENTS.contains(&name) {
        return None;
    }
    client_path(name)
}

fn interpret(raw: &str, err: &str, success: bool) -> Result<()> {
    let s = format!("{err} {raw}").to_lowercase();
    if [
        "permission denied",
        "permission not granted",
        "requires permission",
        "securityexception",
        "permission_denied",
        "permission has not been granted",
        "not allowed",
        "permission not requested",
    ]
    .iter()
    .any(|v| s.contains(v))
    {
        bail!(DENIED)
    }
    if s.contains("cancelled") || s.contains("canceled") {
        bail!(CANCELLED)
    }
    ensure!(
        success
            && !s.contains("\"error\"")
            && !s.trim_start().starts_with("error")
            && err.trim().is_empty(),
        "El cliente devolvió un error. Comprueba el complemento y sus permisos."
    );
    Ok(())
}
// Only elide the shell for the verified, argument-free Termux:API 0.60.1 wrapper.
#[cfg(target_os = "android")]
fn battery_helper42(path: &std::path::Path) -> Option<PathBuf> {
    use sha2::{Digest,Sha256};
    use std::os::unix::fs::PermissionsExt;
    if path != std::path::Path::new("/data/data/com.termux/files/usr/bin/termux-battery-status")
        || path.metadata().ok()?.len()!=504 {return None;}
    let digest=Sha256::digest(std::fs::read(path).ok()?);
    if format!("{digest:x}")!="00e752f35378928ca52f41a37c045dbd5fcd74b1268c4831f0c4eed5e06fb310" {return None;}
    let helper=path.parent()?.parent()?.join("libexec/termux-api");
    let meta=helper.metadata().ok()?;
    (meta.is_file() && meta.permissions().mode() & 0o111 != 0).then_some(helper)
}

async fn invoke(name: &str, args: &[&str], seconds: u64) -> Result<String> {
    let path = binary(name).context(UNAVAILABLE)?;
    let mut command = Command::new(&path);
    #[cfg(target_os = "android")]
    if name == "battery-status" && args.is_empty() {
        if let Some(helper) = battery_helper42(&path) {
            command = Command::new(helper);
            command.arg("BatteryStatus");
        }
    }
    let mut child = command.args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .process_group(0)
        .spawn()
        .context("No se pudo abrir el cliente local")?;
    let _group = crate::agent::ProcessGroup(child.id().context("Sin proceso local")? as i32);
    let mut out = child.stdout.take().context(EMPTY)?.take(32769);
    let mut err = child.stderr.take().context(EMPTY)?.take(4097);
    let (mut stdout, mut stderr) = (Vec::new(), Vec::new());
    let ms = if cfg!(debug_assertions)
        && !cfg!(target_os = "android")
        && std::env::var_os("DEM_TEST_SHORT").is_some()
    {
        650
    } else {
        seconds * 1000
    };
    let (_, _, status) = timeout(Duration::from_millis(ms), async {
        tokio::try_join!(
            out.read_to_end(&mut stdout),
            err.read_to_end(&mut stderr),
            child.wait()
        )
    })
    .await
    .context(TIMEOUT)??;
    ensure!(stdout.len() <= 32768 && stderr.len() <= 4096, BAD_FORMAT);
    let text = String::from_utf8(stdout).context(BAD_FORMAT)?;
    interpret(&text, &String::from_utf8_lossy(&stderr), status.success())?;
    Ok(text.trim().to_string())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Condition {
    Connected,
    Charging,
}
impl Condition {
    pub fn label(self) -> &'static str {
        match self {
            Self::Connected => "con el cargador conectado",
            Self::Charging => "mientras esté cargando",
        }
    }
}
#[derive(Clone, Serialize, Debug)]
pub struct Battery {
    at: u64,
    percent: Option<u8>,
    connected: Option<bool>,
    charging: Option<bool>,
    full: bool,
}
impl Battery {
    fn parse(text: &str) -> Result<Self> {
        ensure!(!text.is_empty(), EMPTY);
        let v: Value = serde_json::from_str(text).context(BAD_FORMAT)?;
        let percent = v["percentage"]
            .as_f64()
            .filter(|n| (0.0..=100.0).contains(n))
            .map(|n| n.round() as u8);
        let connected = match v["plugged"].as_str() {
            Some("PLUGGED_AC" | "PLUGGED_USB" | "PLUGGED_WIRELESS" | "PLUGGED_DOCK") => Some(true),
            Some("UNPLUGGED") => Some(false),
            _ => None,
        };
        let full = v["status"] == "FULL";
        let charging = match v["status"].as_str() {
            Some("CHARGING") => Some(true),
            Some("NOT_CHARGING" | "FULL" | "DISCHARGING") => Some(false),
            _ => None,
        };
        ensure!(
            percent.is_some() || connected.is_some() || charging.is_some(),
            BAD_FORMAT
        );
        ensure!(
            !(charging == Some(true) && connected == Some(false)),
            BAD_FORMAT
        );
        Ok(Self {
            at: now(),
            percent,
            connected,
            charging,
            full,
        })
    }
    pub fn satisfies(&self, c: Condition) -> bool {
        (match c {
            Condition::Connected => self.connected,
            Condition::Charging => self.charging,
        }) == Some(true)
    }
    fn summary(&self) -> String {
        let level = self
            .percent
            .map(|v| format!("{v} %"))
            .unwrap_or_else(|| "porcentaje desconocido".into());
        let power = match self.connected {
            Some(true) => "conectado",
            Some(false) => "desconectado",
            None => "conexión sin confirmar",
        };
        let status = match self.charging {
            Some(_) if self.full => "carga completa",
            Some(true) => "cargando",
            Some(false) => "sin cargar",
            None => "carga sin confirmar",
        };
        let hint = if self.percent.is_some_and(|n| n <= 20) && self.charging != Some(true) {
            " · Batería baja. Puedes aplazar compilaciones con :carga."
        } else {
            ""
        };
        format!("Batería · {level} · {power} · {status}{hint}")
    }
}

#[derive(Default, Serialize, Deserialize, Clone, Copy)]
#[serde(default, deny_unknown_fields)]
pub struct Options {
    pub alerts: bool,
    pub haptics: bool,
    pub watch: bool,
}
impl Options {
    pub fn load(m: &Memory) -> Result<Self> {
        let p = m.dir.join(".presence/android.json");
        if !p.try_exists()? {
            return Ok(Self::default());
        }
        Ok(serde_json::from_slice(&projects::bytes(&p, 2048)?)?)
    }
    fn save(self, m: &Memory) -> Result<()> {
        projects::atomic(
            &m.dir.join(".presence/android.json"),
            &serde_json::to_vec(&self)?,
        )
    }
}
type Sample = std::result::Result<Battery, String>;
#[derive(Default)]
pub struct Device {
    preview: Mutex<Option<(String, String, Instant)>>,
    battery: AsyncMutex<Option<(Instant, Sample)>>,
    results: Mutex<BTreeMap<String, String>>,
    interactive: AsyncMutex<()>,
    cancel: Mutex<Option<(String, String, Arc<Notify>)>>,
    pub wake: Notify,
    suspended: AtomicBool,
}
impl Device {
    fn allowed(&self) -> Result<()> {
        ensure!(!self.suspended.load(Ordering::Acquire), "{CANCELLED}");
        Ok(())
    }
    // The process authority is retired; require a new session before device effects.
    pub fn stop_managed(&self) {
        self.suspended.store(true, Ordering::Release);
        if let Some((_, _, notify)) = &*self.cancel.lock().unwrap() {
            notify.notify_one();
        }
        self.preview.lock().unwrap().take();
        self.wake.notify_one();
    }
    fn record<T>(&self, name: &str, r: &Result<T>) {
        let mark = match r {
            Ok(_) => "respuesta válida".to_owned(),
            Err(e) => e.to_string(),
        };
        self.results.lock().unwrap().insert(name.into(), mark);
    }
    pub async fn read(&self, fresh: bool) -> Result<Battery> {
        let request = Instant::now();
        let mut cache = self.battery.lock().await;
        self.allowed()?;
        if let Some((at, res)) = &*cache {
            let ttl = if res.is_ok() { 30 } else { 4 };
            if *at >= request || (!fresh && at.elapsed() < Duration::from_secs(ttl)) {
                return res.clone().map_err(anyhow::Error::msg);
            }
        }
        let r = invoke("battery-status", &[], 15)
            .await
            .and_then(|s| Battery::parse(&s))
            .map_err(|error| {
                if error.to_string() == TIMEOUT {
                    error.context(
                        "Batería sin respuesta de Termux:API. Abre el complemento y prueba `termux-battery-status` en Termux.",
                    )
                } else {
                    error
                }
            });
        self.record("battery-status", &r);
        *cache = Some((
            Instant::now(),
            r.as_ref().cloned().map_err(ToString::to_string),
        ));
        r
    }
    pub fn advise(&self, r: &mut crate::memory::Run) {
        if let Some(step) = r.steps.get_mut(r.pending_at).filter(|s| {
            s.tool == "core_check"
                || (s.tool == "run_shell"
                    && [
                        "cargo build",
                        "cargo test",
                        "npm run build",
                        "gradle ",
                        "gradlew ",
                    ]
                    .iter()
                    .any(|cmd| s.label.contains(cmd)))
        }) {
            if let Ok(cache) = self.battery.try_lock() {
                if let Some((at, Ok(b))) = &*cache {
                    if at.elapsed() < Duration::from_secs(30)
                        && b.percent.is_some_and(|v| v <= 20)
                        && b.charging != Some(true)
                    {
                        step.output.push_str("\nBatería baja. Puedes continuar o descartar esta propuesta y aplazarla con :carga.");
                    }
                }
            }
        }
    }
    pub async fn check(&self, m: &Memory, id: u32) -> Result<()> {
        let Some(condition) = agenda::read(&m.db()?)?.condition(id)? else {
            return Ok(());
        };
        let result = self.read(true).await;
        save_reading(m, &result)?;
        let b = result
            .context("Paso en espera. No se pudo comprobar la energía. Reintenta con :bateria.")?;
        ensure!(
            b.satisfies(condition),
            "{} · Paso #{id} en espera. Se requiere trabajar {}. Reintenta cuando se cumpla.",
            b.summary(),
            condition.label()
        );
        Ok(())
    }
    async fn sensor_info(&self) -> Result<Value> {
        self.allowed()?;
        let result = invoke("sensor", &["-l"], 8)
            .await
            .and_then(|raw| parse_sensor_info(&raw));
        self.record("sensor", &result);
        result
    }
    async fn camera_info(&self) -> Result<Value> {
        self.allowed()?;
        let result = invoke("camera-info", &[], 8)
            .await
            .and_then(|raw| parse_camera_info(&raw));
        self.record("camera-info", &result);
        result
    }
    async fn action(&self, name: &str, args: &[&str]) -> Result<String> {
        self.allowed()?;
        let r = invoke(name, args, 7).await;
        self.record(name, &r);
        r
    }
    pub fn stop(&self, id: &str, key: &str) {
        if let Some((project, k, n)) = &*self.cancel.lock().unwrap() {
            if id == project && key == k {
                n.notify_one();
            }
        }
    }
    async fn voice(&self, id: &str, key: &str, name: &str, args: &[&str]) -> Result<String> {
        ensure!(projects::valid_id(key), "Falta el identificador de voz.");
        let _lock = self
            .interactive
            .try_lock()
            .context("Ya hay una solicitud de voz en curso.")?;
        let cancel = Arc::new(Notify::new());
        {
            let mut slot = self.cancel.lock().unwrap();
            self.allowed()?;
            *slot = Some((id.into(), key.into(), cancel.clone()));
        }
        let res = tokio::select! {
            biased;
            _=cancel.notified()=>Err(anyhow::anyhow!(CANCELLED)),
            r=invoke(name,args,45)=>r.and_then(|text|{
                if name=="tts-speak"{return Ok(String::new())}
                let line=text.lines().rev().map(str::trim).find(|l|!l.is_empty()).context(EMPTY)?;
                ensure!(line.len()<=8000 && !line.chars().any(char::is_control),BAD_FORMAT); Ok(line.into())
            })
        };
        self.cancel.lock().unwrap().take();
        self.record(name, &res);
        res
    }
}
fn save_reading(m: &Memory, result: &Result<Battery>) -> Result<()> {
    let state = json!({"at":now(),"reading":result.as_ref().ok()});
    m.db()?.execute(
        "INSERT OR REPLACE INTO prefs VALUES('android.energy',?1)",
        [state.to_string()],
    )?;
    Ok(())
}

// Registro de entrega independiente del historial que recibe el modelo.
#[derive(Serialize, Deserialize, Clone)]
struct Event {
    kind: String,
    os_id: String,
    state: String,
    at: u64,
}
type Ledger = BTreeMap<u32, Event>;
fn ledger(m: &Memory) -> Result<Ledger> {
    read_ledger(&m.db()?)
}
fn read_ledger(db: &rusqlite::Connection) -> Result<Ledger> {
    let raw: String = db
        .query_row(
            "SELECT value FROM prefs WHERE key='android.events'",
            [],
            |r| r.get(0),
        )
        .optional()?
        .unwrap_or_else(|| "{}".into());
    Ok(serde_json::from_str(&raw)?)
}
fn commit(m: &Memory, events: &Ledger) -> Result<()> {
    m.db()?.execute(
        "INSERT OR REPLACE INTO prefs VALUES('android.events',?1)",
        [serde_json::to_string(events)?],
    )?;
    Ok(())
}
fn event_lock(m: &Memory) -> Result<crate::memory::WriteGuard> {
    let f = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .custom_flags(libc::O_NOFOLLOW)
        .mode(0o600)
        .open(m.dir.join(".presence/android.lock"))?;
    crate::memory::WriteGuard::acquire(f).context("Avisos en actualización. Vuelve a intentarlo.")
}
pub fn project_code(dir: &std::path::Path) -> String {
    projects::hash(&dir.to_string_lossy())[..8].to_uppercase()
}
fn code(m: &Memory) -> String {
    project_code(&m.dir)
}
fn settings(m: &Memory, options: Options) -> Result<()> {
    let _lock = event_lock(m)?;
    ensure!(
        !options.alerts
            || (binary("notification").is_some() && binary("notification-remove").is_some()),
        UNAVAILABLE
    );
    ensure!(!options.haptics || binary("vibrate").is_some(), UNAVAILABLE);
    ensure!(
        !options.watch || binary("battery-status").is_some(),
        UNAVAILABLE
    );
    // No notificar de golpe el historial de tareas cerradas antes de la activación.
    if options.alerts && !Options::load(m)?.alerts {
        let mut prev = ledger(m)?;
        for (id, kind) in agenda::read(&m.db()?)?.events(None) {
            if kind == "Tarea terminada" {
                prev.entry(id).or_insert_with(|| Event {
                    kind: kind.into(),
                    os_id: String::new(),
                    state: "anterior".into(),
                    at: now(),
                });
            }
        }
        commit(m, &prev)?;
    }
    options.save(m)
}

impl Device {
    // Un bloqueo corto en disco coordina el servidor y las invocaciones dem -q.
    pub async fn reconcile(&self, m: &Memory, force: bool) -> Result<()> {
        self.allowed()?;
        if !m.dir.join(".presence/android.json").is_file() {
            return Ok(());
        }
        let root = m.dir.parent().context("Proyecto no disponible")?;
        defense::status(root)?.allow()?;
        let _guard = event_lock(m)?;
        let opts = Options::load(m)?;
        if !force && !opts.alerts && !opts.watch {
            return Ok(());
        }
        let mut previous = ledger(m)?;
        let board = if opts.alerts || opts.watch {
            agenda::read(&m.db()?)?
        } else {
            agenda::Board::default()
        };
        let power = if opts.watch && board.needs_power() {
            let result = self.read(false).await;
            save_reading(m, &result)?;
            result.ok()
        } else {
            None
        };
        let wanted = if opts.alerts {
            board.events(power.as_ref())
        } else {
            BTreeMap::new()
        };
        let mut budget = 6;
        let mut cleanup = false;
        for (id, old) in previous.clone() {
            if wanted.get(&id).is_some_and(|v| *v == old.kind) {
                continue;
            }
            defense::status(root)?.allow()?;
            if old.os_id.is_empty() {
                previous.remove(&id);
                cleanup = true;
                continue;
            }
            if !force && old.state == "retirada pendiente" {
                continue;
            }
            if old.state != "retirando" {
                previous.get_mut(&id).context("Aviso ausente")?.state = "retirando".into();
                commit(m, &previous)?;
            }
            // La retirada por ID es idempotente. Un cierre entre guardar y retirar
            // no implica que Android haya eliminado el aviso.
            if let Err(e) = self.action("notification-remove", &[&old.os_id]).await {
                let entry = previous.get_mut(&id).context("Aviso ausente")?;
                entry.state = "retirada pendiente".into();
                commit(m, &previous)?;
                if force {
                    return Err(e);
                }
                budget -= 1;
                if budget == 0 {
                    return Ok(());
                }
                continue;
            }
            previous.remove(&id);
            commit(m, &previous)?;
            budget -= 1;
            if !force && budget == 0 {
                return Ok(());
            }
        }
        if cleanup {
            commit(m, &previous)?;
        }
        let mut budget = 6;
        for (id, kind) in wanted {
            if previous.contains_key(&id) {
                continue;
            }
            defense::status(root)?.allow()?;
            // Clave privada aleatoria. Una interrupción tras entregar jamás repite el envío.
            let os_id = format!("dem-{}", projects::random_id(12)?);
            let msg = format!("{} · #{id} · {kind}. Abre la agenda de DEM.", code(m));
            previous.insert(
                id,
                Event {
                    kind: kind.into(),
                    os_id: os_id.clone(),
                    state: "sin confirmar".into(),
                    at: now(),
                },
            );
            commit(m, &previous)?;
            let sent = self
                .action(
                    "notification",
                    &[
                        "--id",
                        &os_id,
                        "--alert-once",
                        "--priority",
                        "low",
                        "--title",
                        "DEM · DOT",
                        "--content",
                        &msg,
                    ],
                )
                .await;
            let state = if sent.is_ok() {
                "aceptado por el cliente"
            } else {
                "no confirmado"
            };
            previous.get_mut(&id).context("Aviso ausente")?.state = state.into();
            commit(m, &previous)?;
            if sent.is_err() {
                break;
            }
            if opts.haptics && matches!(kind, "Tarea terminada" | "Revisar propuesta") {
                defense::status(root)?.allow()?;
                let duration = if kind == "Tarea terminada" {
                    "55"
                } else {
                    "100"
                };
                let _ = self.action("vibrate", &["-d", duration]).await;
            }
            budget -= 1;
            if budget == 0 {
                break;
            }
        }
        Ok(())
    }
    pub async fn disable(&self, m: &Memory) -> Result<()> {
        if m.dir.join(".presence/android.json").is_file() {
            settings(m, Options::default())?;
            // Un complemento revocado no debe impedir que el dueño borre su memoria.
            let _ = timeout(Duration::from_secs(8), self.reconcile(m, true)).await;
        }
        Ok(())
    }
    pub fn monitor(app: &Arc<Presence>) {
        let weak = Arc::downgrade(app);
        tokio::spawn(async move {
            while let Some(app) = weak.upgrade() {
                if app.shutting_down() {
                    break;
                }
                if defense::status(&app.store.root).is_ok_and(|v| v.allow().is_ok()) {
                    // Evitar leer avatares, historial o SQLite de proyectos sin avisos.
                    if let Ok(dirs) = fs::read_dir(&app.store.root) {
                        for dir in dirs.flatten() {
                            if app.shutting_down() {
                                break;
                            }
                            let Ok(id) = dir.file_name().into_string() else {
                                continue;
                            };
                            if !projects::valid_id(&id)
                                || !dir.path().join(".presence/android.json").is_file()
                            {
                                continue;
                            }
                            let Ok(m) = app.mem(&id) else { continue };
                            if !Options::load(&m).is_ok_and(|o| o.watch || o.alerts) {
                                continue;
                            }
                            // Expira tickets huérfanos y concilia un cierre imprevisto. No repite acciones.
                            if let Ok(guard) = m.lock() {
                                drop(guard);
                            }
                            let _ = app.android.reconcile(&m, false).await;
                        }
                    }
                }
                let seconds = if cfg!(debug_assertions)
                    && !cfg!(target_os = "android")
                    && std::env::var_os("DEM_TEST_SHORT").is_some()
                {
                    1
                } else {
                    60
                };
                tokio::select! {
                    _=tokio::time::sleep(Duration::from_secs(seconds))=>(),
                    _=app.android.wake.notified()=>(),
                }
            }
        });
    }
    // Persistent agenda events are also visible without Android notification delivery.
    pub fn inbox(&self, m: &Memory) -> Result<Value> {
        let db = m.db()?;
        let tx = db.unchecked_transaction()?;
        let board = agenda::read(&tx)?;
        let previous = read_ledger(&tx)?;
        Ok(self.inbox_view(&board, &previous, Options::load(m)?))
    }
    fn inbox_view(&self, board: &agenda::Board, previous: &Ledger, opts: Options) -> Value {
        let power = if opts.watch {
            self.battery.try_lock().ok().and_then(|cache| {
                cache.as_ref().and_then(|(at, sample)| {
                    if at.elapsed() < Duration::from_secs(30) {
                        sample.as_ref().ok().cloned()
                    } else {
                        None
                    }
                })
            })
        } else {
            None
        };
        let wanted = board.events(power.as_ref());
        let items: Vec<_> = wanted
            .iter()
            .rev()
            .take(64)
            .map(|(id, kind)| {
                let state = previous
                    .get(id)
                    .filter(|e| e.kind == *kind)
                    .map(|e| e.state.as_str())
                    .unwrap_or("solo local");
                json!({"id":id,"kind":kind,"delivery":state})
            })
            .collect();
        json!({"total":wanted.len(),"items":items,"at":now(),
            "energy_observed":power.is_some(),"notification_enabled":opts.alerts})
    }
    // The counters and the inbox must agree even while a notification is dismissed.
    pub fn evidence(&self, m: &Memory) -> Result<(Value, Value)> {
        let options = Options::load(m)?;
        let results = self.results.lock().unwrap();
        let clients: BTreeMap<_, _> = CLIENTS
            .iter()
            .map(|&name| {
                let installed = binary(name).is_some();
                let observation = match (installed, results.get(name)) {
                    (false, _) => "absent",
                    (true, Some(v)) if v == "respuesta válida" => "observed_success",
                    (true, Some(_)) => "observed_error",
                    (true, None) => "unverified",
                };
                (name, observation)
            })
            .collect();
        drop(results);
        let db = m.db()?;
        let tx = db.unchecked_transaction()?;
        let board = agenda::read(&tx)?;
        let events = read_ledger(&tx)?;
        let mut confirmed = 0;
        let mut pending = 0;
        for event in events.values().filter(|e| !e.os_id.is_empty()) {
            if event.state == "aceptado por el cliente" {
                confirmed += 1;
            } else {
                pending += 1;
            }
        }
        let data = json!({"clients":clients,"alerts_enabled":options.alerts,
            "energy_watch":options.watch,"haptics_enabled":options.haptics,
            "notification_receipts":confirmed,
            "pending_or_unconfirmed":pending,"scope":"local_termux_clients"});
        Ok((data, self.inbox_view(&board, &events, options)))
    }
    fn report(&self, m: &Memory) -> Result<Value> {
        let results = self.results.lock().unwrap();
        let clients: BTreeMap<_, _> = CLIENTS
            .iter()
            .map(|&name| {
                let installed = binary(name).is_some();
                let state = if !installed {
                    "ausente"
                } else {
                    results
                        .get(name)
                        .map(String::as_str)
                        .unwrap_or("instalado sin comprobar")
                };
                (name, json!({"installed":installed,"state":state}))
            })
            .collect();
        drop(results);
        let conn = m.db()?;
        let db = conn.unchecked_transaction()?;
        let b = agenda::read(&db)?;
        let previous = read_ledger(&db)?;
        let options = Options::load(m)?;
        let inbox = self.inbox_view(&b, &previous, options);
        let mut events = previous
            .into_iter()
            .filter(|(_, e)| !e.os_id.is_empty())
            .map(|(id, e)| json!({"id":id,"kind":e.kind,"state":e.state,"at":e.at}))
            .collect::<Vec<_>>();
        events.sort_by_key(|v| std::cmp::Reverse(v["at"].as_u64()));
        let last: Option<String> = db
            .query_row(
                "SELECT value FROM prefs WHERE key='android.energy'",
                [],
                |r| r.get(0),
            )
            .optional()?;
        let wallpaper: Option<String> = db
            .query_row(
                "SELECT value FROM prefs WHERE key='android.wallpaper'",
                [],
                |r| r.get(0),
            )
            .optional()?;
        Ok(
            json!({"clients":clients,"planned_capabilities":planned_capabilities(),"code":code(m),"options":options,"events":events,"summary":b.spoken(),"waiting":b.needs_power(),"last":last.and_then(|s|serde_json::from_str::<Value>(&s).ok()),"wallpaper":wallpaper,"inbox":inbox}),
        )
    }
}

// Las acciones que necesitan presencia humana abren un control local en Studio.
pub fn intent(raw: &str) -> Option<&'static str> {
    let q = raw.trim();
    if q.contains('\n') || q.len() > 300 {
        return None;
    }
    if q.starts_with(':') {
        return match q {
            ":android" => Some("status"),
            ":bateria" | ":batería" => Some("battery"),
            ":camaras" | ":cámaras" => Some("camera_info"),
            ":sensores" => Some("sensor_info"),
            ":dictar" => Some("dictate"),
            ":leer-agenda" => Some("summary"),
            ":fondo-telefono" => Some("wallpaper"),
            ":importar" => Some("import"),
            ":exportar" => Some("export"),
            _ => None,
        };
    }
    use crate::intent::{has, normalize};
    let n = normalize(q);
    let excluded="no cambies|no pongas|no quiero|explica|como hago|como puedo|no modifiques|no apliques|no uses|no leas";
    if has(&n, excluded) {
        return None;
    }
    if has(
        &n,
        "cuando conecte|cuando este cargando|al conectar|crea una tarea|anade una tarea|recuerdame",
    ) {
        return None;
    }
    if has(&n, "fondo|wallpaper")
        && has(
            &n,
            "telefono|celular|android|movil|pantalla de inicio|pantalla de bloqueo",
        )
    {
        return Some(if has(&n, "chat|studio|pantalla de bloqueo") {
            "destination"
        } else {
            "wallpaper"
        });
    }
    let questions=concat!("cuanta bateria|que bateria|nivel de bateria|estado de la bateria|cuanto de bateria|",
        "esta cargando|esta conectado el cargador|cuanta carga|como va la bateria|porcentaje de bateria|",
        "como esta la bateria|me queda de bateria|como anda la bateria");
    if has(&n, questions) || n.trim() == "bateria" {
        return Some("battery");
    }
    match n.trim() {
        "estado de android" | "diagnostico de android" | "termux api" | "abrir android" => {
            Some("status")
        }
        "quiero dictar" | "dictar" | "dictar un mensaje" | "dictar una tarea" => Some("dictate"),
        "lee mi agenda" | "leeme la agenda" | "lee el resumen en voz alta" => Some("summary"),
        "importar archivo" | "importa un archivo" => Some("import"),
        "compartir archivo" | "exportar archivo" => Some("export"),
        _ => None,
    }
}

pub async fn cli(app: &Presence, id: &str, q: &str) -> Result<bool> {
    let option = q.strip_prefix(":android ");
    if option.is_none() && intent(q).is_none() {
        return Ok(false);
    }
    let m = app.mem(id)?;
    let d = &app.android;
    if let Some(v) = option {
        let mut opts = Options::load(&m)?;
        let value = v.ends_with(" si") || v.ends_with(" sí");
        match v.split_once(' ') {
            Some((key, "si" | "sí" | "no")) => match key {
                "avisos" => opts.alerts = value,
                "vibracion" => opts.haptics = value,
                "vigilar" => opts.watch = value,
                _ => bail!("Usa avisos, vibracion o vigilar."),
            },
            _ if v == "apagar" => opts = Options::default(),
            _ => bail!("Usa :android avisos si, :android vigilar si o :android apagar."),
        }
        settings(&m, opts)?;
        d.reconcile(&m, true).await?;
    }
    match intent(q).unwrap_or("status"){
        "battery"=>{let b=d.read(true).await?;println!("{}",b.summary());}
        "camera_info"=>println!("{}",d.camera_info().await?),
        "sensor_info"=>println!("{}",d.sensor_info().await?),
        "summary"=>println!("{}",agenda::read(&m.db()?)?.spoken()),
        "status"=>{
            let data=d.report(&m)?;
            println!("Android · {id} · {}",code(&m));
            for (name,v) in data["clients"].as_object().context(BAD_FORMAT)?{
                println!("termux-{name} · {}",v["state"].as_str().unwrap_or("—"));
            }
            for (name, v) in data["planned_capabilities"].as_object().context(BAD_FORMAT)? {
                println!("termux-{name} · detección: {} · ejecución no habilitada", v["installed"]);
            }
            let opts=Options::load(&m)?;
            let mark=|v:bool|if v{"sí"}else{"no"};
            println!("Avisos · {}   Vigilar carga · {}   Vibración · {}",mark(opts.alerts),mark(opts.watch),mark(opts.haptics));
            println!(":bateria · :carga tarea · :android avisos si · :android vigilar si · :android apagar");
            for v in data["events"].as_array().context(BAD_FORMAT)?.iter().take(6){
                println!("#{} · {} · {}",v["id"],v["kind"].as_str().unwrap_or(""),v["state"].as_str().unwrap_or(""));
            }
        }
        _=>println!("En Studio, abre Acciones rápidas → Android y elige la acción para revisarla en pantalla.")
    }
    Ok(true)
}

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum Request {
    Status,
    CameraInfo,
    SensorInfo,
    Dismiss {
        task: u32,
    },
    Configure {
        options: Options,
    },
    Battery {
        #[serde(default)]
        fresh: bool,
    },
    Dictate {
        key: String,
    },
    Speak {
        key: String,
    },
    ReplyText {
        run: String,
    },
    SpeakReply {
        key: String,
        run: String,
    },
    Stop {
        key: String,
    },
    Vibrate,
    Preview {
        jpeg: String,
    },
    Wallpaper {
        jpeg: String,
        confirmation: String,
    },
}
// Only speak completed, persisted replies in the selected project.
fn reply_text(m: &Memory, id: &str) -> Result<String> {
    ensure!(projects::valid_id(id), "Trabajo no válido");
    let run = m.get_run(id)?;
    ensure!(
        matches!(run.status.as_str(), "done" | "waiting"),
        "La respuesta aún no está disponible."
    );
    let clean = crate::memory::clean(&run.reply);
    let mut words = Vec::new();
    for (index, part) in clean.split("```").enumerate() {
        if index % 2 == 1 {
            words.push("Código en pantalla.");
        } else {
            for word in part.split_whitespace() {
                if word.contains("http://") || word.contains("https://") {
                    words.push("enlace en pantalla");
                } else {
                    words.push(word);
                }
            }
        }
    }
    let text: String = words.join(" ").chars().take(900).collect();
    ensure!(!text.trim().is_empty(), "No hay texto para leer.");
    Ok(text)
}

fn parse_sensor_info(raw: &str) -> Result<Value> {
    let value: Value = serde_json::from_str(raw).context(BAD_FORMAT)?;
    let sensors = value["sensors"].as_array().context(BAD_FORMAT)?;
    ensure!(sensors.len() <= 256, BAD_FORMAT);
    let mut names = Vec::new();
    for sensor in sensors {
        let name = sensor.as_str().context(BAD_FORMAT)?;
        ensure!(
            !name.is_empty() && name.len() <= 256 && !name.chars().any(char::is_control),
            BAD_FORMAT
        );
        if !names.contains(&name) {
            names.push(name);
        }
    }
    Ok(json!({"sensors":names,"sampling_enabled":false}))
}

fn parse_camera_info(raw: &str) -> Result<Value> {
    let value: Value = serde_json::from_str(raw).context(BAD_FORMAT)?;
    let cameras = value.as_array().context(BAD_FORMAT)?;
    ensure!(cameras.len() <= 32, BAD_FORMAT);
    let mut result = Vec::new();
    for camera in cameras {
        let id = camera["id"].as_str().context(BAD_FORMAT)?;
        ensure!(
            !id.is_empty() && id.len() <= 64 && !id.chars().any(char::is_control),
            BAD_FORMAT
        );
        let facing = match camera["facing"].as_str() {
            Some("front") => "front",
            Some("back") => "back",
            Some("external") => "external",
            _ => "unknown",
        };
        result.push(json!({"id":id,"facing":facing}));
    }
    Ok(json!({"cameras":result,"capture_enabled":false}))
}

fn decode(jpeg: &str) -> Result<Vec<u8>> {
    let data = jpeg
        .strip_prefix("data:image/jpeg;base64,")
        .context("Elige una foto JPEG.")?;
    ensure!(data.len() <= 2_500_000, "La imagen supera el límite.");
    let bytes = STANDARD.decode(data).context(BAD_FORMAT)?;
    ensure!(
        bytes.len() > 100 && bytes.starts_with(&[255, 216, 255]) && bytes.ends_with(&[255, 217]),
        "Foto JPEG dañada."
    );
    Ok(bytes)
}
struct Temporary(PathBuf);
impl Drop for Temporary {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}
fn wallpaper_record(m: &Memory, state: &str) -> Result<()> {
    let db = m.db()?;
    db.execute(
        "INSERT OR REPLACE INTO prefs VALUES('android.wallpaper',?1)",
        [format!("{} · {state}", now())],
    )?;
    Ok(())
}
impl Device {
    pub async fn handle(&self, m: Memory, id: &str, req: Request) -> Result<Value> {
        use Request::*;
        self.allowed()?;
        match req {
            Status => self.report(&m),
            CameraInfo => self.camera_info().await,
            SensorInfo => self.sensor_info().await,
            Dismiss { task } => {
                let _guard = event_lock(&m)?;
                let mut events = ledger(&m)?;
                let row = events
                    .get_mut(&task)
                    .filter(|row| !row.os_id.is_empty())
                    .context("Este aviso ya se retiró.")?;
                self.action("notification-remove", &[&row.os_id]).await?;
                row.os_id.clear();
                row.state = "retirado".into();
                commit(&m, &events)?;
                Ok(json!({"ok":true}))
            }
            Configure { options } => {
                settings(&m, options)?;
                self.reconcile(&m, true).await?;
                self.report(&m)
            }
            Battery { fresh } => {
                let result = self.read(fresh).await;
                if Options::load(&m)?.watch {
                    save_reading(&m, &result)?
                }
                let b = result?;
                Ok(json!({"battery":b,"summary":b.summary()}))
            }
            Dictate { key } => Ok(json!({"text":self.voice(id,&key,"speech-to-text",&[]).await?})),
            Speak { key } => {
                let text = agenda::read(&m.db()?)?.spoken();
                self.voice(id, &key, "tts-speak", &["-l", "es", &text])
                    .await?;
                Ok(json!({"ok":true}))
            }
            ReplyText { run } => Ok(json!({"text":reply_text(&m, &run)?})),
            SpeakReply { key, run } => {
                let text = reply_text(&m, &run)?;
                self.voice(id, &key, "tts-speak", &["-l", "es", &text])
                    .await?;
                Ok(json!({"ok":true}))
            }
            Stop { key } => {
                self.stop(id, &key);
                Ok(json!({"ok":true}))
            }
            Vibrate => {
                ensure!(
                    Options::load(&m)?.haptics,
                    "Activa la vibración en este proyecto."
                );
                self.action("vibrate", &["-d", "55"]).await?;
                Ok(json!({"ok":true}))
            }
            Preview { jpeg } => {
                ensure!(binary("wallpaper").is_some(), UNAVAILABLE);
                let size = decode(&jpeg)?.len();
                let key = projects::random_id(16)?;
                let mut slot = self.preview.lock().unwrap();
                self.allowed()?;
                slot.replace((format!("{id}/{key}"), projects::hash(&jpeg), Instant::now()));
                Ok(json!({"confirmation":key,"bytes":size}))
            }
            Wallpaper { jpeg, confirmation } => {
                let data = decode(&jpeg)?;
                {
                    let mut slot = self.preview.lock().unwrap();
                    ensure!(
                        slot.as_ref().is_some_and(|(key, digest, stamp)| key
                            == &format!("{id}/{confirmation}")
                            && digest == &projects::hash(&jpeg)
                            && stamp.elapsed() < Duration::from_secs(120)),
                        "Revisa otra vez la foto y el proyecto antes de confirmar."
                    );
                    slot.take();
                }
                let _lock = self
                    .interactive
                    .try_lock()
                    .context("El dispositivo está ocupado.")?;
                let tmp = Temporary(
                    m.dir
                        .join(".presence")
                        .join(format!("fondo-{}.jpg", projects::random_id(12)?)),
                );
                projects::atomic(&tmp.0, &data)?;
                wallpaper_record(&m, "envío sin confirmar")?;
                self.action(
                    "wallpaper",
                    &["-f", tmp.0.to_str().context("Ruta no disponible")?],
                )
                .await?;
                wallpaper_record(&m, "aceptado por el cliente")?;
                Ok(json!({"ok":true}))
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn states() {
        assert!(Battery::parse("").is_err());
        assert!(Battery::parse(r#"{"percentage":101}"#).is_err());
        let zero = Battery::parse(r#"{"percentage":0}"#).unwrap();
        assert_eq!(zero.percent, Some(0));
        assert!(!zero.satisfies(Condition::Connected));
        for status in ["NOT_CHARGING", "FULL", "CHARGING"] {
            let b = Battery::parse(&json!({"plugged":"PLUGGED_USB","status":status}).to_string())
                .unwrap();
            assert!(b.satisfies(Condition::Connected));
            assert_eq!(b.satisfies(Condition::Charging), status == "CHARGING");
        }
        assert!(Battery::parse(r#"{"plugged":"UNPLUGGED","status":"CHARGING"}"#).is_err());
    }
    #[tokio::test]
    async fn retired_authority_cancels_device_effects() {
        let device = Device::default();
        let cancel = Arc::new(Notify::new());
        *device.cancel.lock().unwrap() = Some(("project".into(), "voice".into(), cancel.clone()));
        *device.preview.lock().unwrap() =
            Some(("project/photo".into(), "digest".into(), Instant::now()));
        device.stop_managed();
        assert!(timeout(Duration::from_secs(1), cancel.notified())
            .await
            .is_ok());
        assert!(device.preview.lock().unwrap().is_none());
        assert!(device.allowed().is_err());
        assert!(device.action("vibrate", &[]).await.is_err());
    }
    #[tokio::test]
    async fn stale_reading_is_not_reused() {
        let device = Device::default();
        let old = Battery::parse(r#"{"percentage":12,"plugged":"UNPLUGGED"}"#).unwrap();
        *device.battery.lock().await = Some((Instant::now() - Duration::from_secs(31), Ok(old)));
        if binary("battery-status").is_none() {
            assert!(device.read(false).await.is_err());
            assert!(device.battery.lock().await.as_ref().unwrap().1.is_err());
        }
    }
    #[test]
    fn inputs() {
        assert_eq!(intent(":sensores"), Some("sensor_info"));
        assert!(parse_sensor_info("{}").is_err());
        assert!(parse_sensor_info(r#"{"sensors":[42]}"#).is_err());
        let sensors =
            parse_sensor_info(r#"{"sensors":["Accelerometer","Accelerometer"]}"#).unwrap();
        assert_eq!(sensors["sensors"], json!(["Accelerometer"]));
        assert_eq!(sensors["sampling_enabled"], false);
        assert_eq!(intent(":camaras"), Some("camera_info"));
        assert!(parse_camera_info("{}").is_err());
        assert!(parse_camera_info(r#"[{}]"#).is_err());
        let info = parse_camera_info(r#"[{"id":"0","facing":"back","extra":"ignored"}]"#).unwrap();
        assert_eq!(info["cameras"][0], json!({"id":"0","facing":"back"}));
        assert_eq!(info["capture_enabled"], false);
        for &(name, _) in PLANNED_CLIENTS {
            assert!(binary(name).is_none());
            assert_eq!(planned_capabilities()[name]["execution_enabled"], false);
        }
        assert_eq!(intent("¿Cuánta batería me queda?"), Some("battery"));
        assert_eq!(
            intent("Pon esa foto como fondo del móvil"),
            Some("wallpaper")
        );
        assert_eq!(intent("Pon una aurora en el chat"), None);
        assert_eq!(intent("No cambies el fondo del teléfono"), None);
        assert_eq!(intent(":run echo bateria"), None);
        assert!(serde_json::from_str::<Request>(r#"{"op":"shell"}"#).is_err());
        assert!(interpret("", "Permission denied", false).is_err());
    }
}

#[cfg(feature="nx-bilingual")]
pub(crate) fn wake_client(on:bool)->Option<PathBuf>{
    let lock=client_path("wake-lock")?;
    let unlock=client_path("wake-unlock")?;
    Some(if on{lock}else{unlock})
}
#[cfg(feature="nx-bilingual")]
pub(crate) struct NxSample {
    pub temperature: f64,
    pub percent: Option<f64>,
    pub plugged: Option<bool>,
    pub charge_counter: Option<i64>,
}
#[cfg(feature="nx-bilingual")]
fn nx_sample(b:&Value)->Option<NxSample>{
    let t = b["temperature"].as_f64().filter(|v|(-50.0..=120.0).contains(v))?;
    let plugged = match b["plugged"].as_str() {
        Some("UNPLUGGED") if b["status"] != "CHARGING" => Some(false),
        Some("PLUGGED_AC" | "PLUGGED_USB" | "PLUGGED_WIRELESS" | "PLUGGED_DOCK") => Some(true),
        _ => None,
    };
    Some(NxSample {
        temperature:t,
        percent:b["percentage"].as_f64().filter(|v|(0.0..=100.0).contains(v)),
        plugged,
        charge_counter:b["charge_counter"].as_i64().filter(|v| *v>0 && *v<i32::MAX as i64),
    })
}
#[cfg(feature="nx-bilingual")]
pub(crate) async fn nx_battery()->Option<NxSample>{
    let s=invoke("battery-status",&[],7).await.ok()?;
    nx_sample(&serde_json::from_str(&s).ok()?)
}
#[cfg(all(test,feature="nx-bilingual"))]
#[test]
fn nx_rejects_missing_or_contradictory_readings() {
    assert!(nx_sample(&json!({"percentage":42})).is_none());
    let s=nx_sample(&json!({"temperature":37,"plugged":"UNPLUGGED","status":"CHARGING","charge_counter":-1})).unwrap();
    assert_eq!((s.plugged,s.charge_counter),(None,None));
    let s=nx_sample(&json!({"temperature":34,"plugged":"UNPLUGGED","charge_counter":2100000})).unwrap();
    assert_eq!((s.plugged,s.charge_counter),(Some(false),Some(2100000)));
}
