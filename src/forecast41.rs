// Per-install demand forecast. No query, answer, key or project identifier.
use crate::nx_mobile;
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, OpenOptions},
    io::Write,
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
    time::Duration,
};
#[derive(Default, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct History {
    #[serde(default)]
    guard: [Policy; 4],
    first: [u16; 3],
    next: [[u16; 3]; 3],
    cost: [u16; 3],
}
// Compare a changing forecast with the fixed fallback before updating
// the counts. Two consecutive avoidable errors roll back to the baseline.
#[derive(Default, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Policy {
    score: i8,
    miss: u8,
    disabled: bool,
}
impl Policy {
    fn check(&mut self, candidate: usize, base: usize, observed: usize) {
        if candidate == base {
            self.miss = 0;
            return;
        }
        if candidate == observed {
            self.miss = 0;
            self.score = self.score.saturating_add(1).min(4);
            if self.score >= 2 {
                self.disabled = false;
            }
        } else if base == observed {
            self.miss = self.miss.saturating_add(1);
            self.score = self.score.saturating_sub(1).max(-4);
            if self.miss >= 2 || self.score <= -3 {
                self.disabled = true;
                self.score = 0;
                self.miss = 0;
            }
        } else {
            self.miss = 0;
        }
    }
}
const LANES: [[&str; 5]; 3] = [
    ["marian", "pair", "beto", "albert", "e5"],
    ["pair", "beto", "albert", "marian", "e5"],
    ["e5", "beto", "albert", "pair", "marian"],
];
fn vote(row: &mut [u16; 3], i: usize) {
    if row.iter().copied().max().unwrap_or(0) >= 24 {
        row.iter_mut().for_each(|x| *x /= 2);
    }
    row[i] += 1;
}
impl History {
    fn predict(&self, prev: Option<usize>) -> usize {
        if self.guard[prev.unwrap_or(3)].disabled {
            prev.unwrap_or(0)
        } else {
            self.candidate(prev)
        }
    }
    fn candidate(&self, prev: Option<usize>) -> usize {
        let row = prev.map(|p| self.next[p]).unwrap_or(self.first);
        let prior = prev.unwrap_or(0);
        if row.iter().map(|n| *n as u32).sum::<u32>() < 3 {
            return prior;
        }
        // A bounded cost bonus never makes an unobserved class a winner.
        (0..3)
            .max_by_key(|i| {
                (
                    row[*i] as u32 * (1000 + self.cost[*i].min(500) as u32),
                    *i == prior,
                )
            })
            .unwrap_or(prior)
    }
}
pub struct Forecast {
    h: History,
    path: Option<PathBuf>,
    prev: Option<usize>,
    dirty: bool,
}
impl Forecast {
    pub fn read() -> Self {
        let path = std::env::var_os("DEM_NX_PROFILE41")
            .map(PathBuf::from)
            .filter(|p| {
                p.is_absolute() && p.file_name() == Some(std::ffi::OsStr::new("dem41-stages.json"))
            });
        let h = path
            .as_ref()
            .and_then(|p| {
                let m = fs::symlink_metadata(p).ok()?;
                if !m.is_file() || m.len() > 512 {
                    return None;
                }
                let h: History = serde_json::from_slice(&fs::read(p).ok()?).ok()?;
                h.first
                    .iter()
                    .chain(h.next.iter().flatten())
                    .all(|v| *v <= 24)
                    .then_some(h)
            })
            .unwrap_or_default();
        Self {
            h,
            path,
            prev: None,
            dirty: false,
        }
    }
    pub fn observe(&mut self, class: usize, elapsed: Duration) {
        let last = self.prev.replace(class);
        let candidate = self.h.candidate(last);
        self.h.guard[last.unwrap_or(3)].check(candidate, last.unwrap_or(0), class);
        vote(
            if let Some(last) = last {
                &mut self.h.next[last]
            } else {
                &mut self.h.first
            },
            class,
        );
        let c = &mut self.h.cost[class];
        *c = ((3 * (*c as u32) + elapsed.as_millis().min(2000) as u32) / 4) as u16;
        self.dirty = true;
    }
    pub fn persist(&mut self) {
        if !self.dirty {
            return;
        }
        let Some(p) = self.path.as_ref() else { return };
        let tmp = p.with_extension(format!("{}.tmp", std::process::id()));
        let Ok(mut f) = OpenOptions::new()
            .mode(0o600)
            .write(true)
            .create_new(true)
            .open(&tmp)
        else {
            return;
        };
        if serde_json::to_writer(&mut f, &self.h).is_ok()
            && f.flush().is_ok()
            && fs::rename(&tmp, p).is_ok()
        {
            self.dirty = false
        } else {
            let _ = fs::remove_file(tmp);
        }
    }
    pub fn first(&self) -> &'static str {
        LANES[self.h.predict(None)][0]
    }
    pub fn next(&self, current: &[&str]) -> Option<&'static str> {
        let i = self.h.predict(self.prev);
        // After enough observations, leave unlikely models on demand.
        let dominant = !self.h.guard[self.prev.unwrap_or(3)].disabled
            && self.prev.is_some_and(|p| {
                let r = self.h.next[p];
                r[i] >= 6 && 4 * u32::from(r[i]) >= 3 * r.iter().map(|v| u32::from(*v)).sum::<u32>()
            });
        let count = if dominant { [1, 3, 2][i] } else { 5 };
        LANES[i][..count]
            .iter()
            .copied()
            .find(|n| !current.contains(n))
    }
    pub fn class(q: &serde_json::Value) -> usize {
        if q["mode"] == "translate" {
            0
        } else if ["a", "b"].iter().all(|k| {
            q[*k]
                .as_str()
                .is_some_and(|s| s.split_whitespace().count() >= 4)
        }) {
            2
        } else {
            1
        }
    }
}
// Linux / Android advisory reads are best effort. They never replace verification.
pub fn prefetch(root: &Path, stage: &str) {
    #[cfg(any(target_os = "android", target_os = "linux"))]
    {
        use std::os::fd::AsRawFd;
        if std::env::var_os("DEM_NX_NO_PREFETCH41").is_some() {
            return;
        }
        let names: &[&str] = match stage {
            "marian" => &[
                "decoder_model_merged_quantized.onnx",
                "encoder_model_quantized.onnx",
            ],
            "pair" => &["pair-int8.onnx"],
            "beto" => &["beto-v22-int8.onnx"],
            "albert" => &["albert-v22-int8.onnx"],
            "e5" => &["e5-model_quantized.onnx"],
            _ => return,
        };
        for n in names {
            if let Ok(f) = OpenOptions::new()
                .read(true)
                .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
                .open(root.join(n))
            {
                if f.metadata().is_ok_and(|m| m.is_file()) {
                    // SAFETY: the borrowed file descriptor stays open until the call returns.
                    if unsafe {
                        libc::posix_fadvise(
                            f.as_raw_fd(),
                            0,
                            4 * 1024 * 1024,
                            libc::POSIX_FADV_WILLNEED,
                        )
                    } == 0
                    {
                        nx_mobile::hinted41()
                    }
                }
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rolling_back() {
        let mut p = Policy::default();
        p.check(2, 0, 0);
        assert!(!p.disabled);
        p.check(2, 0, 0);
        assert!(p.disabled);
        p.check(2, 0, 2);
        assert!(p.disabled);
        p.check(2, 0, 2);
        assert!(!p.disabled);
    }
    #[test]
    fn remembers_and_forgets() {
        let mut h = History::default();
        assert_eq!(h.predict(None), 0);
        for _ in 0..80 {
            vote(&mut h.first, 2)
        }
        assert_eq!(h.predict(None), 2);
        for _ in 0..60 {
            vote(&mut h.first, 1)
        }
        assert_eq!(h.predict(None), 1);
        assert!(h.first.iter().all(|v| *v <= 24));
    }
    #[test]
    fn transition_is_conditional() {
        let mut h = History::default();
        for _ in 0..7 {
            vote(&mut h.next[0], 1);
            vote(&mut h.next[2], 0);
        }
        assert_eq!(h.predict(Some(0)), 1);
        assert_eq!(h.predict(Some(2)), 0);
    }
}
