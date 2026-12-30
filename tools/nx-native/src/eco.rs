//! Per-process worker budget, exact, per-session intermediate reuse, and
//! low-cost diagnostics. No prompts, answers or model state go to disk.
use sha2::{Digest, Sha256};
use std::{
    collections::VecDeque,
    sync::{
        atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed},
        Mutex,
    },
    time::{Duration, Instant},
};

// Per-process aggregates. A delta over one serialized Studio request
// counts the enclosing operation once, including any parallel subtasks.
pub(crate) static EARLY_REVERSE: AtomicU64 = AtomicU64::new(0);
pub(crate) static UNUSED_REVERSE: AtomicU64 = AtomicU64::new(0);
pub(crate) static COLD_THREE: AtomicU64 = AtomicU64::new(0);
pub(crate) static BALANCED: AtomicU64 = AtomicU64::new(0);
pub(crate) static LOAD3: AtomicU64 = AtomicU64::new(0);
pub(crate) static LOAD_US: AtomicU64 = AtomicU64::new(0);
pub(crate) static DIRECT_US: AtomicU64 = AtomicU64::new(0);
pub(crate) static PANEL_US: AtomicU64 = AtomicU64::new(0);
pub(crate) static TRANSLATE_US: AtomicU64 = AtomicU64::new(0);
pub(crate) static ENGLISH_US: AtomicU64 = AtomicU64::new(0);

pub(crate) fn watch<T>(counter: &AtomicU64, op: impl FnOnce() -> T) -> T {
    let begin = Instant::now();
    let out = op();
    counter.fetch_add(begin.elapsed().as_micros() as u64, Relaxed);
    out
}
pub(crate) fn reference36() -> bool {
    std::env::var_os("DEM_NX_V36_REFERENCE").is_some_and(|v| v == "1")
}
pub(crate) fn balanced() -> bool {
    width() >= 3 && !reference36()
}

static EFFECTIVE: AtomicUsize = AtomicUsize::new(0);
static THREE: AtomicU64 = AtomicU64::new(0);
static TWO: AtomicU64 = AtomicU64::new(0);
static FALLBACK: AtomicU64 = AtomicU64::new(0);

/// Studio has one inference queue. Its watcher updates the permitted mask
/// on transitions, including while a long inference is in progress.
#[allow(dead_code)]
pub fn update_pool(n: usize) {
    EFFECTIVE.store(n, Relaxed);
}
fn plan(allowed: usize, serial: bool) -> usize {
    if serial {
        1
    } else {
        allowed.clamp(1, 3)
    }
}
pub(crate) fn width() -> usize {
    let n = EFFECTIVE.load(Relaxed);
    let cores = if n == 0 {
        std::thread::available_parallelism().map_or(1, |n| n.get())
    } else {
        n
    };
    plan(
        cores,
        std::env::var_os("DEM_NX_SERIAL").is_some_and(|v| v == "1"),
    )
}
pub(crate) fn lane(ok: bool) {
    if ok { &TWO } else { &FALLBACK }.fetch_add(1, Relaxed);
}
pub(crate) fn trio() {
    THREE.fetch_add(1, Relaxed);
}

pub(crate) struct Counts {
    pub runs: AtomicU64,
    pub hits: AtomicU64,
}
impl Counts {
    const fn new() -> Self {
        Self {
            runs: AtomicU64::new(0),
            hits: AtomicU64::new(0),
        }
    }
    pub fn run(&self) {
        self.runs.fetch_add(1, Relaxed);
    }
}
pub(crate) static PAIR: Counts = Counts::new();
pub(crate) static MT: Counts = Counts::new();
pub(crate) static E5: Counts = Counts::new();
pub(crate) fn reuse() -> bool {
    !std::env::var_os("DEM_NX_REUSE").is_some_and(|v| v == "0")
}
#[allow(dead_code)]
pub fn metrics() -> serde_json::Value {
    serde_json::json!({
        "router41":super::router41::metrics(),
        "early_reverse":EARLY_REVERSE.load(Relaxed),
        "unused_reverse":UNUSED_REVERSE.load(Relaxed),
        "cold_three":COLD_THREE.load(Relaxed),
        "split_projections":super::head35::SPLIT.load(Relaxed),
        "projection_us":super::head35::PROJECTION_US.load(Relaxed),
        "serial_projections":super::head35::SERIAL.load(Relaxed),
        "max_assistants":super::head35::MAX_ASSIST.load(Relaxed),
        "contiguous_blocks":super::head35::ORIGINAL_DOT.load(Relaxed),
        "schedule39":super::panel39::PANELS.load(Relaxed),
        "overlap39":super::panel39::OVERLAP.load(Relaxed),
        "graphs39":super::graph39::BUILT.load(Relaxed),
        "graph_fallbacks39":super::graph39::FALLBACK.load(Relaxed),
        "graph_map_us":super::graph39::MAP_US.load(Relaxed),
        "graph_open_us":super::graph39::ORT_US.load(Relaxed),
        "parallel_comparators":super::head35::COLD_PAIR.load(Relaxed),
        "decoder_direct39b":super::head35::DIRECT_READS.load(Relaxed),
        "in_place_decoder":super::head35::DECODER_REUSED.load(Relaxed),
        "reference36":reference36(),
        "balanced_panels":BALANCED.load(Relaxed),"parallel_loads":LOAD3.load(Relaxed),
        "load_us":LOAD_US.load(Relaxed),"direct_us":DIRECT_US.load(Relaxed),
        "panel_us":PANEL_US.load(Relaxed),"translations_us":TRANSLATE_US.load(Relaxed),
        "english_us":ENGLISH_US.load(Relaxed),
        "tiled_projections":super::head35::TILED.load(Relaxed),
        "projection_device":super::head35::backend(),
        "verified_tokens":super::head35::TOKENS.load(Relaxed),
        "refined_rows":super::head35::CHECKED.load(Relaxed),
        "full_retries":super::head35::RETRIES.load(Relaxed),
        "original_sessions":super::head35::ORIGINAL.load(Relaxed),
        "bounded_pairs":super::head35::BOUNDED.load(Relaxed),
        "lanes":width(),"reuse":reuse(),"parallel":TWO.load(Relaxed),
        "three_way":THREE.load(Relaxed),"serial_fallbacks":FALLBACK.load(Relaxed),
        "pair_runs":PAIR.runs.load(Relaxed),"pair_hits":PAIR.hits.load(Relaxed),
        "mt_runs":MT.runs.load(Relaxed),"mt_hits":MT.hits.load(Relaxed),
        "e5_runs":E5.runs.load(Relaxed),"e5_hits":E5.hits.load(Relaxed)
    })
}

type Key = [u8; 32];
// Length framing preserves order and separators even for arbitrary Unicode.
// Each cache belongs to a single immutable model + tokenizer.
pub(crate) fn key(parts: &[&str]) -> Key {
    let mut h = Sha256::new();
    for s in parts {
        h.update((s.len() as u64).to_le_bytes());
        h.update(s.as_bytes());
    }
    h.finalize().into()
}

const TTL: Duration = Duration::from_secs(60);
type Entry<T> = (Key, Instant, T);
pub(crate) struct Recent<T, const N: usize>(Mutex<VecDeque<Entry<T>>>);
impl<T: Clone, const N: usize> Recent<T, N> {
    pub fn new() -> Self {
        Self(Mutex::new(VecDeque::new()))
    }
    fn lock(&self) -> std::sync::MutexGuard<'_, VecDeque<Entry<T>>> {
        let mut q = self.0.lock().unwrap_or_else(|p| p.into_inner());
        q.retain(|(_, t, _)| t.elapsed() < TTL);
        q
    }
    pub fn get(&self, k: Key, counts: &Counts) -> Option<T> {
        let mut q = self.lock();
        let i = q.iter().position(|(h, _, _)| *h == k)?;
        let item = q.remove(i)?;
        counts.hits.fetch_add(1, Relaxed);
        let out = item.2.clone();
        q.push_back(item); // recency does not extend the lifetime
        Some(out)
    }
    pub fn put(&self, k: Key, v: T) {
        let mut q = self.lock();
        q.retain(|(h, _, _)| *h != k);
        if q.len() >= N {
            q.pop_front();
        }
        q.push_back((k, Instant::now(), v));
    }
    pub fn trim(&self) {
        drop(self.lock());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn scheduler_respects_tiny_pools() {
        assert_eq!(
            [0, 1, 2, 3, 4, 8].map(|n| plan(n, false)),
            [1, 1, 2, 3, 3, 3]
        );
        assert_eq!(plan(3, true), 1);
    }
    #[test]
    fn ordering_and_framing() {
        assert_ne!(key(&["ab", "c"]), key(&["a", "bc"]));
        assert_ne!(key(&["α", "b"]), key(&["b", "α"]));
    }
    #[test]
    fn bounded_per_model_expiry() {
        let a = Recent::<u32, 2>::new();
        let b = Recent::<u32, 2>::new();
        let c = Counts::new();
        a.put([1; 32], 2);
        a.put([2; 32], 3);
        assert_eq!(b.get([1; 32], &c), None);
        assert_eq!(a.get([1; 32], &c), Some(2));
        a.put([3; 32], 4);
        assert_eq!(a.get([2; 32], &c), None);
        a.put([1; 32], 5);
        assert_eq!(a.get([1; 32], &c), Some(5));
        a.lock().back_mut().unwrap().1 = Instant::now() - TTL;
        assert_eq!(a.get([1; 32], &c), None);
        assert_eq!(c.hits.load(Relaxed), 2);
    }
}
