//! A short pair needs both direct votes. Once either is too weak, the full
//! panel is unavoidable. Dispatch ALBETO then, without a barrier between
//! votes. Store each result by model and direction, never by arrival order.
use super::*;
use std::{
    sync::{
        atomic::{AtomicU64, Ordering::Relaxed},
        Condvar, Mutex,
    },
    time::Instant,
};
pub static PANELS: AtomicU64 = AtomicU64::new(0);
pub static OVERLAP: AtomicU64 = AtomicU64::new(0);
#[derive(Clone, Copy)]
#[repr(usize)]
pub enum Vote {
    Direct,
    Beto,
    Back,
    Albert,
    AlbertBack,
    BetoBack,
}
use Vote::*;

pub fn strong(d: f32, b: f32, threshold: f32) -> bool {
    d * b > 0.0 && d.abs().min(b.abs()) >= threshold
}
struct State {
    assigned: [bool; 6],
    scores: [Option<f32>; 6],
    stopped: bool,
    direct_us: Option<u64>,
    overlap: bool,
    back_error: bool,
}
impl State {
    fn take(&mut self, speculate: bool) -> Option<Vote> {
        let d = self.scores[Direct as usize];
        let b = self.scores[Beto as usize];
        let full = match (d, b) {
            (Some(x), Some(y)) => !strong(x, y, 2.5),
            (Some(x), _) | (_, Some(x)) => x.abs() < 2.5,
            _ => false,
        };
        let next = [Direct, Beto, Albert, AlbertBack, Back, BetoBack]
            .into_iter()
            .find(|&v| {
                !self.assigned[v as usize]
                    && (matches!(v, Direct | Beto) || full || (speculate && matches!(v, Back)))
            })?;
        if full && self.direct_us.is_none() {
            self.overlap = true;
        }
        self.assigned[next as usize] = true;
        Some(next)
    }
}
pub struct Scores {
    pub direct: f32,
    pub beto: f32,
    pub rest: Option<((f32, f32), [f32; 2])>,
}
pub fn run(speculate: bool, score: impl Fn(Vote) -> Result<f32> + Sync) -> Result<Scores> {
    let start = Instant::now();
    let shared = Mutex::new(State {
        assigned: [false; 6],
        scores: [None; 6],
        stopped: false,
        direct_us: None,
        overlap: false,
        back_error: false,
    });
    let ready = Condvar::new();
    let lane = || -> Result<()> {
        let mut s = shared.lock().unwrap_or_else(|p| p.into_inner());
        loop {
            if s.stopped {
                return Ok(());
            }
            let Some(v) = s.take(speculate) else {
                if s.direct_us.is_some() {
                    return Ok(());
                }
                s = ready.wait(s).unwrap_or_else(|p| p.into_inner());
                continue;
            };
            drop(s);
            let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| score(v)))
                .unwrap_or_else(|_| Err("classifier worker".into()));
            s = shared.lock().unwrap_or_else(|p| p.into_inner());
            match r {
                Ok(value) if value.is_finite() => s.scores[v as usize] = Some(value),
                _ if matches!(v, Back) && speculate => s.back_error = true,
                _ => s.stopped = true,
            }
            if s.direct_us.is_none() && s.scores[0].is_some() && s.scores[1].is_some() {
                s.direct_us = Some(start.elapsed().as_micros() as u64)
            }
            ready.notify_all();
        }
    };
    // The caller also runs a lane. No fixed-size barrier: if a thread cannot
    // be started, the remaining workers can finish the entire queue.
    eco::trio();
    bilingual::alongside(|| bilingual::alongside(lane, lane), lane)?;
    let s = shared.into_inner().map_err(|_| "classifier state")?;
    if s.stopped {
        return Err("failed classifier".into());
    }
    let [Some(d), Some(b), back, left, right, bb] = s.scores else {
        return Err("direct panel".into());
    };
    let front = s.direct_us.ok_or("panel duration")?;
    eco::DIRECT_US.fetch_add(front, Relaxed);
    PANELS.fetch_add(1, Relaxed);
    if s.overlap {
        OVERLAP.fetch_add(1, Relaxed);
    }
    let rest = if strong(d, b, 2.5) {
        if speculate {
            eco::UNUSED_REVERSE.fetch_add(1, Relaxed);
        }
        None
    } else {
        eco::BALANCED.fetch_add(1, Relaxed);
        eco::PANEL_US.fetch_add(
            (start.elapsed().as_micros() as u64).saturating_sub(front),
            Relaxed,
        );
        if speculate {
            eco::EARLY_REVERSE.fetch_add(1, Relaxed);
        }
        let back = if s.back_error {
            score(Back)?
        } else {
            back.ok_or("reverse")?
        };
        Some((
            (back, bb.ok_or("beto")?),
            [left.ok_or("albert")?, right.ok_or("albert")?],
        ))
    };
    Ok(Scores {
        direct: d,
        beto: b,
        rest,
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mandatory_votes_once_and_in_order() {
        for spec in [false, true] {
            for (x, y, full) in [
                (2.5, 2.5, false),
                (-2.5, -3., false),
                (2.4999, 5., true),
                (3., -3., true),
                (0., 2., true),
            ] {
                let calls = [const { AtomicU64::new(0) }; 6];
                let r = run(spec, |i| {
                    calls[i as usize].fetch_add(1, Relaxed);
                    Ok([x, y, 2., 3., 4., 5.][i as usize])
                })
                .unwrap();
                assert_eq!((r.direct, r.beto), (x, y));
                assert_eq!(r.rest, full.then_some(((2., 5.), [3., 4.])));
                for (i, c) in calls.iter().enumerate() {
                    assert_eq!(
                        c.load(Relaxed),
                        u64::from(i < 2 || full || (i == 2 && spec))
                    )
                }
            }
        }
    }
    #[test]
    fn failure_never_becomes_a_vote() {
        for bad in 0..6 {
            assert!(run(true, |i| if i as usize == bad {
                Err("failed".into())
            } else {
                Ok(1.)
            })
            .is_err());
        }
        assert!(run(true, |i| if matches!(i, Back) {
            Err("unused".into())
        } else {
            Ok(3.)
        })
        .unwrap()
        .rest
        .is_none());
    }
}
