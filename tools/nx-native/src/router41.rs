// Routing hint only. The teacher certificate is mandatory before a verdict.
use super::{predict28, student41::*};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
include!("weights41.rs");
static CALLS: AtomicU64 = AtomicU64::new(0);
static SINGLE: AtomicU64 = AtomicU64::new(0);
static CERT: AtomicU64 = AtomicU64::new(0);
static STARTED: AtomicU64 = AtomicU64::new(0);
static WASTE: AtomicU64 = AtomicU64::new(0);
static SAVED: AtomicU64 = AtomicU64::new(0);
pub fn metrics() -> serde_json::Value {
    serde_json::json!({"overlap":STARTED.load(Relaxed),"unused":WASTE.load(Relaxed),"scored":CALLS.load(Relaxed),"singletons":SINGLE.load(Relaxed),"certified":CERT.load(Relaxed),"deferred_pair":SAVED.load(Relaxed)})
}
pub fn deferred() {
    SAVED.fetch_add(1, Relaxed);
}
fn singleton(p: f64) -> Option<bool> {
    match (p <= Q, 1. - p <= Q) {
        (true, false) => Some(false),
        (false, true) => Some(true),
        _ => None,
    }
}
pub fn propose(v: &[f32; 20]) -> Option<bool> {
    if v.iter().any(|x| !x.is_finite()) {
        return None;
    }
    CALLS.fetch_add(1, Relaxed);
    let p = sigmoid(dot(&features(v), &WEIGHTS) / TEMP);
    let yes = singleton(p)?;
    SINGLE.fetch_add(1, Relaxed);
    Some(yes)
}
pub fn overlap(p: Option<bool>) -> bool {
    if p.is_some() || !super::eco::balanced() || std::env::var_os("DEM_NX_SERIAL41").is_some() {
        return false;
    }
    let used = STARTED.load(Relaxed);
    // Bound additional work when this device sees many early exits.
    if used >= 4 && WASTE.load(Relaxed) * 4 >= used {
        return false;
    }
    STARTED.fetch_add(1, Relaxed);
    true
}
pub fn waste() {
    WASTE.fetch_add(1, Relaxed);
}
pub fn early(v: &[f32; 20], proposal: Option<bool>) -> Option<(f64, f64)> {
    let yes = proposal?;
    let (lo, hi) = predict28::interval41(v, None)?;
    if (yes && lo >= 0.50) || (!yes && hi < -0.85) {
        CERT.fetch_add(1, Relaxed);
        Some((lo, hi))
    } else {
        None
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn uncertain_delegates() {
        assert_eq!(singleton(0.5), None);
        assert_eq!(singleton(0.01), Some(false));
        assert_eq!(singleton(0.99), Some(true));
        assert!(propose(&[f32::NAN; 20]).is_none());
    }
    #[test]
    fn verify_full_panel_envelope() {
        let rows: Vec<(Vec<f32>, f64)> =
            serde_json::from_str(include_str!("fixtures28_full.json")).unwrap();
        for (x, _) in rows {
            let f = x[..20].try_into().unwrap();
            let (lo, hi) = predict28::interval41(&f, None).unwrap();
            for a in [-100., -1., 0., 1., 100.] {
                for b in [-100., 0., 100.] {
                    let mut y = x.clone();
                    y[20..].copy_from_slice(&[a, b, a + b, b - a]);
                    let exact = predict28::margin(&y, true).unwrap();
                    assert!((lo..=hi).contains(&exact));
                }
            }
        }
    }
}
