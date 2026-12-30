//! DEM V39. Policy for the local inference thread only. Never adjust
//! Android priorities or the CPU set of Studio, the UI or other processes.
use serde::Serialize;
use std::{
    collections::BTreeMap,
    sync::{mpsc, LazyLock, Mutex},
    thread,
    time::{Duration, Instant},
};

#[derive(Default, Serialize)]
struct Counters {
    jobs: u64,
    prepared40: u64,
    hints41:u64,
    first41:Option<&'static str>,
    prep_failures40: u64,
    changes: u64,
    restricted: u64,
    denied: u64,
    pool: Vec<usize>,
    effective: Vec<usize>,
    preferred: Vec<usize>,
    pressure_releases: u64,
    idle_releases: u64,
    loaded: Vec<&'static str>,
    wake_requested: bool,
    wake_ok: bool,
    wake_failures: u64,
    samples: u64,
    temperature: Option<f64>,
    percent: Option<f64>,
    sensor_last_ms42: u64,
    sensor_failures: u64,
    plugged: Option<bool>,
    charge_counter: Option<i64>,
    non_discharge_samples: u64,
    trimmed_models: u64,
}
static STATS: LazyLock<Mutex<Counters>> = LazyLock::new(Default::default);
fn stats() -> std::sync::MutexGuard<'static, Counters> {
    STATS.lock().unwrap_or_else(|p| p.into_inner())
}
fn enabled(key: &str) -> bool {
    std::env::var_os(key).is_some_and(|v| v == "1")
}
pub fn status() -> serde_json::Value {
    let mut counters = serde_json::json!(&*stats());
    counters["inference"] = dem_nx_native::inference_metrics();
    serde_json::json!({"revision":42,"native":true,"counters":counters})
}
pub fn hinted41(){stats().hints41+=1;}
pub fn first41(name:&'static str){stats().first41=Some(name)}
pub fn record(loaded: Vec<&'static str>) {
    let mut s = stats();
    s.jobs += 1;
    s.loaded = loaded;
}
pub fn trim(engine: &mut dem_nx_native::Bilingual<'_>) {
    let pressure = cfg!(target_os = "android")
        && std::fs::read_to_string("/proc/meminfo").is_ok_and(|m| low_ram(&m));
    let conserve = {let s=stats();s.temperature.is_some_and(|t|t>=39.)||s.percent.is_some_and(|v|v<20.)};
    let retired = engine.trim(Duration::from_secs(if pressure {24} else if conserve{45}else{120}));
    if retired != 0 {
        let mut s = stats();
        s.trimmed_models += retired as u64;
        s.loaded = engine.resident_models();
    }
}
pub fn released(pressure: bool) {
    let mut s = stats();
    if pressure {
        s.pressure_releases += 1;
    } else {
        s.idle_releases += 1;
    }
    s.loaded.clear();
}
pub fn idle_budget40() -> bool {
    if !enabled("DEM_NX_IDLE40") {
        return false;
    }
    let sensor = current();
    if cfg!(target_os = "android") && (sensor.failed || sensor.hot || sensor.refresh_due()) {
        return false;
    }
    let s = stats();
    if cfg!(target_os = "android")
        && (!s.temperature.is_some_and(|t| t < 39.0) || !s.percent.is_some_and(|v| v >= 20.0))
    {
        return false;
    }
    drop(s);
    std::fs::read_to_string("/proc/meminfo").is_ok_and(|m| {
        m.lines()
            .find_map(|l| l.strip_prefix("MemAvailable:"))
            .and_then(|l| l.split_whitespace().next()?.parse::<u64>().ok())
            .is_some_and(|kb| kb >= 2097152)
    })
}
pub fn prepared40(ok: bool, loaded: Vec<&'static str>) {
    let mut s = stats();
    s.loaded = loaded;
    if ok {
        s.prepared40 += 1
    } else {
        s.prep_failures40 += 1
    }
}
fn low_ram(mem: &str) -> bool {
    let kb = |key: &str| -> Option<u64> {
        let mut words = mem
            .lines()
            .find_map(|l| l.strip_prefix(key))?
            .split_whitespace();
        let n = words.next()?.parse().ok()?;
        (words.next()? == "kB").then_some(n)
    };
    matches!((kb("MemAvailable:"),kb("MemTotal:")), (Some(a),Some(t)) if t>0 && a < (t/12).clamp(262144,786432))
}
pub fn should_release(idle: Duration) -> Option<bool> {
    if idle >= Duration::from_secs(180) {
        return Some(false);
    }
    if cfg!(target_os = "android")
        && idle >= Duration::from_secs(24)
        && std::fs::read_to_string("/proc/meminfo").is_ok_and(|m| low_ram(&m))
    {
        return Some(true);
    }
    None
}

// If capacity data is missing, or Android only allows one performance core,
// leave the full allowed pool available for the two independent CPU votes.
fn choose(pool: &[usize], capacities: &BTreeMap<usize, u32>) -> Vec<usize> {
    let top = pool
        .iter()
        .map(|i| capacities.get(i).copied().unwrap_or_default())
        .max()
        .unwrap_or(0);
    if top == 0
        || pool
            .iter()
            .any(|i| capacities.get(i).copied().unwrap_or_default() == 0)
    {
        return pool.to_vec();
    }
    let fast: Vec<_> = pool
        .iter()
        .copied()
        .filter(|i| u64::from(capacities[i]) * 100 >= u64::from(top) * 72)
        .collect();
    if fast.len() < 2 {
        pool.to_vec()
    } else {
        fast
    }
}

#[cfg(any(target_os = "android", target_os = "linux"))]
mod cpu {
    use super::*;
    use libc::{cpu_set_t, pid_t};
    const BYTES: usize = std::mem::size_of::<cpu_set_t>();
    fn get(id: pid_t) -> Option<Vec<usize>> {
        // SAFETY: this libc bitset accepts all-zero initialization, with the
        // exact storage size given to the kernel. Indices stay in bounds.
        unsafe {
            let mut set: cpu_set_t = std::mem::zeroed();
            if libc::sched_getaffinity(id, BYTES, &mut set) != 0 {
                return None;
            }
            Some(
                (0..BYTES * 8)
                    .filter(|i| libc::CPU_ISSET(*i, &set))
                    .collect(),
            )
        }
    }
    fn set(id: pid_t, cpus: &[usize]) -> bool {
        if cpus.is_empty() || cpus.iter().any(|&c| c >= BYTES * 8) {
            return false;
        }
        // SAFETY: bounded indices. The thread that owns Worker joins its
        // watcher before exiting, so the TID cannot be reused mid-operation.
        unsafe {
            let mut mask: cpu_set_t = std::mem::zeroed();
            for &c in cpus {
                libc::CPU_SET(c, &mut mask)
            }
            libc::sched_setaffinity(id, BYTES, &mask) == 0
        }
    }
    pub(super) struct Policy {
        tid: pid_t,
        capacities: BTreeMap<usize, u32>,
        retry: Option<Instant>,
    }
    impl Policy {
        pub(super) fn new() -> Self {
            // SAFETY: gettid has no arguments or preconditions.
            Self {
                tid: unsafe { libc::gettid() },
                capacities: Default::default(),
                retry: None,
            }
        }
        pub(super) fn refresh(&mut self) {
            if self.retry.is_some_and(|deadline| deadline > Instant::now()) {
                return;
            }
            // The unpinned process leader is our ceiling. Reading the pinned
            // worker alone would never detect newly available cores.
            let (Some(pool), Some(mut actual)) = (get(std::process::id() as pid_t), get(self.tid))
            else {
                dem_nx_native::update_pool(0);
                self.retry = Some(Instant::now() + Duration::from_secs(5));
                stats().denied += 1;
                return;
            };
            for &c in &pool {
                self.capacities.entry(c).or_insert_with(|| {
                    std::fs::read_to_string(format!("/sys/devices/system/cpu/cpu{c}/cpu_capacity"))
                        .ok()
                        .and_then(|s| s.trim().parse::<u32>().ok())
                        .unwrap_or(0)
                });
            }
            let target = choose(&pool, &self.capacities);
            let mut changed = false;
            if actual != target {
                if set(self.tid, &target) {
                    actual = get(self.tid).unwrap_or_default();
                    changed = actual == target;
                }
                if !changed {
                    self.retry = Some(Instant::now() + Duration::from_secs(2));
                    stats().denied += 1;
                }
            }
            let mut s = stats();
            if changed {
                s.changes += 1;
            }
            if actual != target {
                s.restricted += 1;
            }
            dem_nx_native::update_pool(actual.len());
            s.effective = actual;
            s.preferred = target;
            s.pool = pool;
        }
    }
}
#[cfg(not(any(target_os = "android", target_os = "linux")))]
mod cpu {
    pub(super) struct Policy;
    impl Policy {
        pub(super) fn new() -> Self {
            Self
        }
        pub(super) fn refresh(&mut self) {}
    }
}

// Re-evaluate before each job and during long inference. The watcher blocks
// without a timer while idle. Failed thread creation retains per-job tuning.
pub struct Worker {
    policy: Option<std::sync::Arc<Mutex<cpu::Policy>>>,
    watcher: Option<(mpsc::Sender<bool>, thread::JoinHandle<()>)>,
}
impl Worker {
    pub fn new() -> Self {
        let active =
            std::env::var_os("DEM_NX_AFFINITY").map_or(cfg!(target_os = "android"), |v| v == "1");
        if !active {
            return Self {
                policy: None,
                watcher: None,
            };
        }
        let policy = std::sync::Arc::new(Mutex::new(cpu::Policy::new()));
        let p = policy.clone();
        let (tx, rx) = mpsc::channel::<bool>();
        let task = thread::Builder::new()
            .name("dem-cpu".into())
            .spawn(move || {
                let mut busy = false;
                loop {
                    if !busy {
                        let Ok(state) = rx.recv() else { break };
                        busy = state;
                    } else {
                        match rx.recv_timeout(Duration::from_millis(400)) {
                            Ok(state) => busy = state,
                            Err(mpsc::RecvTimeoutError::Disconnected) => break,
                            Err(mpsc::RecvTimeoutError::Timeout) => {
                                if let Ok(mut policy) = p.lock() {
                                    policy.refresh()
                                }
                            }
                        }
                    }
                }
            });
        Self {
            policy: Some(policy),
            watcher: task.ok().map(|t| (tx, t)),
        }
    }
    pub fn run<T>(&self, f: impl FnOnce() -> T) -> T {
        if let Some(p) = &self.policy {
            if let Ok(mut policy) = p.lock() {
                policy.refresh()
            }
        }
        if let Some((tx, _)) = &self.watcher {
            let _ = tx.send(true);
        }
        let result = f();
        if let Some((tx, _)) = &self.watcher {
            let _ = tx.send(false);
        }
        result
    }
}
impl Drop for Worker {
    fn drop(&mut self) {
        if let Some((tx, task)) = self.watcher.take() {
            drop(tx);
            let _ = task.join();
        }
    }
}

// Termux locks are app-wide. Only an explicit environment opt-in authorizes
// acquiring one. Never call unlock for a lock we didn't request successfully.
#[derive(Default)]
struct Wake {
    owned: bool,
    closing: bool,
    next: Option<Instant>,
}
static WAKE: LazyLock<Mutex<Wake>> = LazyLock::new(Default::default);
fn toggle(on: bool) -> bool {
    use std::process::{Command, Stdio};
    let Some(path) = crate::android::wake_client(on) else {
        return false;
    };
    let Ok(mut child) = Command::new(path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
    else {
        return false;
    };
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(4) {
        match child.try_wait() {
            Ok(Some(status)) => return status.success(),
            Ok(None) => thread::sleep(Duration::from_millis(25)),
            Err(_) => break,
        }
    }
    let _ = child.kill();
    let _ = child.wait();
    false
}
pub fn wake(on: bool, shutdown: bool) {
    if !cfg!(target_os = "android") || !enabled("DEM_NX_WAKE") {
        return;
    }
    let mut w = WAKE.lock().unwrap_or_else(|e| e.into_inner());
    w.closing |= shutdown;
    if w.owned == on || (on && (w.closing || w.next.is_some_and(|t| Instant::now() < t))) {
        return;
    }
    let ok = toggle(on);
    if ok {
        w.owned = on;
    } else {
        w.next = Some(Instant::now() + Duration::from_secs(30));
    }
    let mut s = stats();
    s.wake_requested = true;
    s.wake_ok = w.owned;
    if !ok {
        s.wake_failures += 1;
    }
}
pub struct Shutdown;
impl Drop for Shutdown {
    fn drop(&mut self) {
        wake(false, true)
    }
}

// On Android use boot time including suspend. Never keep an old reading
// across an extended sleep. One refresh in flight, no periodic idle polling.
fn seconds() -> u64 {
    #[cfg(any(target_os = "android", target_os = "linux"))]
    {
        // SAFETY: writable timespec and a read-only system clock.
        unsafe {
            let mut t: libc::timespec = std::mem::zeroed();
            if libc::clock_gettime(libc::CLOCK_BOOTTIME, &mut t) == 0 {
                return t.tv_sec as u64;
            }
        }
    }
    static START: LazyLock<Instant> = LazyLock::new(Instant::now);
    START.elapsed().as_secs()
}
#[derive(Default, Copy, Clone)]
struct Sensor {
    at: Option<u64>,
    hot: bool,
    failed: bool,
}
impl Sensor {
    fn age(&self) -> u64 {
        self.at.map_or(u64::MAX, |t| seconds().saturating_sub(t))
    }
    fn refresh_due(&self) -> bool {
        self.age() >= if self.hot || self.failed { 5 } else { 12 }
    }
}
static SENSOR: LazyLock<Mutex<Sensor>> = LazyLock::new(Default::default);
static FLIGHT: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
fn current() -> Sensor {
    *SENSOR.lock().unwrap_or_else(|e| e.into_inner())
}
async fn measure() {
    let guard = FLIGHT.lock().await;
    sample42(guard).await;
}
async fn sample42(_guard: tokio::sync::MutexGuard<'static, ()>) {
    if !current().refresh_due() {
        return;
    }
    let tick = Instant::now();
    let mut sensor = Sensor::default();
    let mut value = None;
    for _ in 0..2 {
        if let Some(sample) = crate::android::nx_battery().await {
            value = Some(sample);
            break;
        }
        stats().sensor_failures += 1;
    }
    sensor.at = Some(seconds());
    sensor.failed = value.is_none();
    let mut s = stats();
    s.sensor_last_ms42=tick.elapsed().as_millis() as u64;
    if let Some(reading) = value {
        s.samples += 1;
        s.temperature = Some(reading.temperature);
        s.percent = reading.percent;
        s.plugged = reading.plugged;
        s.charge_counter = reading.charge_counter;
        if reading.plugged != Some(false) {
            s.non_discharge_samples += 1;
        }
        sensor.hot = reading.temperature >= 43.;
    } else {
        s.temperature = None;
        s.percent = None;
        s.plugged = None;
        s.charge_counter = None;
    }
    *SENSOR.lock().unwrap_or_else(|e| e.into_inner()) = sensor;
}
/// The first query joins this single-flight check if it is still running.
pub fn prepare_sensor() {
    if cfg!(target_os = "android") && enabled("DEM_NX_THERMAL") && enabled("DEM_NX_PREFLIGHT") {
        if let Ok(guard) = FLIGHT.try_lock() {
            tokio::spawn(sample42(guard));
        }
    }
}
pub async fn thermal_ready() -> anyhow::Result<()> {
    if !cfg!(target_os = "android") || !enabled("DEM_NX_THERMAL") {
        return Ok(());
    }
    let mut sensor = current();
    if sensor.age() >= 30 || (sensor.refresh_due() && (sensor.failed || sensor.hot)) {
        measure().await;
        sensor = current();
    } else if sensor.refresh_due() {
        // Reserve the flight before spawning, even for simultaneous requests.
        if let Ok(guard) = FLIGHT.try_lock() {
            tokio::spawn(sample42(guard));
        }
    }
    anyhow::ensure!(!sensor.failed, "Falta temperatura de Termux:API");
    anyhow::ensure!(!sensor.hot, "Pausa térmica de DEM");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn returns_to_big_cores_without_inventing_a_fourth() {
        let m = BTreeMap::from([
            (0, 266),
            (1, 266),
            (2, 266),
            (3, 811),
            (4, 811),
            (6, 811),
            (7, 1024),
        ]);
        assert_eq!(choose(&[0, 1, 2, 3, 4, 6], &m), [3, 4, 6]);
        assert_eq!(choose(&[0, 1, 2], &m), [0, 1, 2]);
        assert_eq!(choose(&[0, 2, 3, 4, 7], &m), [3, 4, 7]);
    }
    #[test]
    fn unknown_or_single_fast_core_keeps_the_pool() {
        let m = BTreeMap::from([(0, 200), (1, 900)]);
        assert_eq!(choose(&[0, 1, 2], &m), [0, 1, 2]);
        assert_eq!(choose(&[0, 1], &m), [0, 1]);
        assert!(choose(&[], &m).is_empty());
    }
    #[test]
    fn memory_policy_is_bounded() {
        assert!(low_ram("MemAvailable: 250000 kB\nMemTotal: 6000000 kB"));
        assert!(!low_ram("MemAvailable: 800000 kB\nMemTotal: 16000000 kB"));
        assert!(!low_ram("MemTotal: 10000 kB"));
        assert_eq!(should_release(Duration::from_secs(180)), Some(false));
        assert_eq!(should_release(Duration::from_secs(5)), None);
    }
}
