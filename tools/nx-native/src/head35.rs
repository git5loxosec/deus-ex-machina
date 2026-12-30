//! Marian's last layer: keep the exact same 65,000 candidates and biases.
//! A compact integer pass only excludes candidates with disjoint intervals.
//! The final decision uses original fp32 inputs. On any ambiguous ordering,
//! request the full unmodified V34 graph for the whole sentence.
use super::{graph35 as plan, *};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
const H: usize = 512;
const N: usize = 65000; // index 65000 is padding, also excluded by V34
const NORM: f64 = 2.01; // upward bound proved for every pinned row by head35.py
pub const RETRY: i32 = -2;
pub static TOKENS: AtomicU64 = AtomicU64::new(0);
pub static RETRIES: AtomicU64 = AtomicU64::new(0);
pub static ORIGINAL: AtomicU64 = AtomicU64::new(0);
pub static CHECKED: AtomicU64 = AtomicU64::new(0);
#[allow(dead_code)]
pub static TILED: AtomicU64 = AtomicU64::new(0);
pub static BOUNDED: AtomicU64 = AtomicU64::new(0);

pub fn reference() -> bool {
    std::env::var_os("DEM_NX_V35_REFERENCE").is_some_and(|v| v == "1")
}
pub fn backend() -> &'static str {
    #[cfg(target_arch = "aarch64")]
    if std::arch::is_aarch64_feature_detected!("dotprod") {
        return "arm-dotprod";
    }
    #[cfg(target_arch = "x86_64")]
    if std::arch::is_x86_feature_detected!("avx2") {
        return "avx2";
    }
    "ort"
}

pub struct Head {
    weights: Vec<i8>,
    bias: Vec<f32>,
}
unsafe extern "C" {
    fn nx_open_buffer(bytes: *const u8, len: usize) -> *mut c_void;
}

pub static DIRECT_READS: AtomicU64 = AtomicU64::new(0);

// The original model is streamed into the ORT image and SHA-256 in graph39.
// Extract the output head from that very same stream, including bias bytes
// absent from the new image. Neither result can escape before verification.
struct DecoderReader<R> {
    source: R,
    pos: usize,
    weights: Vec<i8>,
    bias: Vec<u8>,
}
fn section(bytes: &[u8], pos: usize, start: usize, len: usize) -> &[u8] {
    let first = start.saturating_sub(pos).min(bytes.len());
    let last = (start + len).saturating_sub(pos).min(bytes.len());
    &bytes[first..last]
}
impl<R: Read> Read for DecoderReader<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let n = self.source.read(buf)?;
        let b = &buf[..n];
        let weights = section(b, self.pos, plan::WEIGHTS, N * H);
        self.weights.extend(weights.iter().map(|v| (v ^ 128) as i8));
        self.bias
            .extend_from_slice(section(b, self.pos, plan::BIAS, N * 4));
        self.pos += n;
        Ok(n)
    }
}
fn direct(path: &Path) -> Result<Option<(Session, Head)>> {
    let mut reader = DecoderReader {
        source: File::open(path)?,
        pos: 0,
        weights: Vec::new(),
        bias: Vec::new(),
    };
    reader.weights.try_reserve_exact(N * H)?;
    reader.bias.try_reserve_exact(N * 4)?;
    let Some(session) = graph39::open(&mut reader, graph39::DEC, plan::INPUT)? else {
        return Ok(None);
    };
    if reader.weights.len() != N * H || reader.bias.len() != N * 4 {
        return Err("incomplete projection head".into());
    }
    let bias = reader
        .bias
        .chunks_exact(4)
        .map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
        .collect();
    DIRECT_READS.fetch_add(1, Relaxed);
    Ok(Some((
        session,
        Head {
            weights: reader.weights,
            bias,
        },
    )))
}
pub fn open(path: &Path) -> Result<(Session, Head)> {
    if graph39::enabled(graph39::DEC) {
        if let Some(result) = direct(path)? {
            return Ok(result);
        }
    }
    // Fallback on runtimes without direct ORT support. Preserve both
    // original input and compacted protobuf checks on this route.

    let mut data = std::fs::read(path)?;
    if format!("{:x}", Sha256::digest(&data)) != plan::INPUT {
        return Err("decoder SHA mismatch".into());
    }
    let weights = data[plan::WEIGHTS..plan::WEIGHTS + N * H]
        .iter()
        .map(|v| (v ^ 128) as i8)
        .collect();
    let bias = data[plan::BIAS..plan::BIAS + N * 4]
        .chunks_exact(4)
        .map(|v| f32::from_le_bytes([v[0], v[1], v[2], v[3]]))
        .collect();
    // Compact the checked ONNX in its own allocation. Every write must
    // end before the next unread range. Both SHA checks stay mandatory.
    let (mut read, mut written) = (0usize, 0usize);
    for &(start, end, replacement) in plan::EDITS {
        if read > start || start > end || end > data.len() || written > read {
            return Err("graph offset".into());
        }
        let next = written + (start - read);
        if replacement.len() > end - next {
            return Err("graph overlap".into());
        }
        data.copy_within(read..start, written);
        data[next..next + replacement.len()].copy_from_slice(replacement);
        written = next + replacement.len();
        read = end;
    }
    data.copy_within(read.., written);
    data.truncate(written + data.len() - read);
    let graph = data;
    DECODER_REUSED.fetch_add(1, Relaxed);
    if format!("{:x}", Sha256::digest(&graph)) != plan::OUTPUT {
        return Err("graph SHA mismatch".into());
    }
    // SAFETY: CPU CreateSessionFromArray parses the owned, verified protobuf
    // synchronously. No direct ORT-format buffer sharing is requested.
    let raw = unsafe { nx_open_buffer(graph.as_ptr(), graph.len()) };
    let session = Session(NonNull::new(raw).ok_or("ORT decoder initialization")?, None);
    Ok((session, Head { weights, bias }))
}

// Both arguments contain 512 signed bytes, each in [-127,127]. Every
// two-product sum fits i16, and the entire reduction fits i32.
// Reuse one 16-byte slice of the decoder state for four contiguous
// vocabulary rows. Each product and sum remains an exact signed integer.
// Output order is unchanged. No second copy or repacking of the weights.
// Safety: called only after dotprod detection. Full tiles guarantee that
// each load is within one row, and each four-element store is in bounds.
#[cfg(target_arch = "aarch64")]
#[target_feature(enable = "dotprod")]
unsafe fn dots4(weights: &[i8], x: &[i8; H], out: &mut [i32]) {
    use std::arch::aarch64::*;
    let tiles = (weights.len() / (4 * H)).min(out.len() / 4);
    let (w4, rest) = weights.split_at(tiles * 4 * H);
    let (o4, tail) = out.split_at_mut(tiles * 4);
    for (rows, dst) in w4.chunks_exact(4 * H).zip(o4.chunks_exact_mut(4)) {
        let mut a = vdupq_n_s32(0);
        let mut b = a;
        let mut c = a;
        let mut d = a;
        for j in (0..H).step_by(16) {
            unsafe {
                let v = vld1q_s8(x.as_ptr().add(j));
                let p = rows.as_ptr().add(j);
                a = vdotq_s32(a, vld1q_s8(p), v);
                b = vdotq_s32(b, vld1q_s8(p.add(H)), v);
                c = vdotq_s32(c, vld1q_s8(p.add(2 * H)), v);
                d = vdotq_s32(d, vld1q_s8(p.add(3 * H)), v);
            }
        }
        let sums = vpaddq_s32(vpaddq_s32(a, b), vpaddq_s32(c, d));
        unsafe {
            vst1q_s32(dst.as_mut_ptr(), sums);
        }
    }
    if !tail.is_empty() {
        unsafe {
            dots(rest, x, tail);
        }
    }
}
#[cfg(target_arch = "aarch64")]
#[target_feature(enable = "dotprod")]
unsafe fn dots(weights: &[i8], x: &[i8; H], out: &mut [i32]) {
    use std::arch::aarch64::*;
    for (w, dest) in weights.chunks_exact(H).zip(out) {
        let mut a = vdupq_n_s32(0);
        let mut b = a;
        let mut c = a;
        let mut d = a;
        for j in (0..H).step_by(64) {
            // SAFETY: four adjacent 16-byte reads inside a full H-byte row.
            unsafe {
                let p = w.as_ptr().add(j);
                let q = x.as_ptr().add(j);
                a = vdotq_s32(a, vld1q_s8(p), vld1q_s8(q));
                b = vdotq_s32(b, vld1q_s8(p.add(16)), vld1q_s8(q.add(16)));
                c = vdotq_s32(c, vld1q_s8(p.add(32)), vld1q_s8(q.add(32)));
                d = vdotq_s32(d, vld1q_s8(p.add(48)), vld1q_s8(q.add(48)));
            }
        }
        *dest = vaddvq_s32(vaddq_s32(vaddq_s32(a, b), vaddq_s32(c, d)));
    }
}
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
unsafe fn dots(weights: &[i8], x: &[i8; H], out: &mut [i32]) {
    use std::arch::x86_64::*;
    let ones = _mm256_set1_epi16(1);
    for (w, dest) in weights.chunks_exact(H).zip(out) {
        let mut sum = _mm256_setzero_si256();
        for j in (0..H).step_by(32) {
            // SAFETY: j+32 <= H. No alignment requirement on loadu.
            let a = unsafe { _mm256_loadu_si256(w.as_ptr().add(j).cast()) };
            let b = unsafe { _mm256_loadu_si256(x.as_ptr().add(j).cast()) };
            let pairs = _mm256_maddubs_epi16(_mm256_abs_epi8(a), _mm256_sign_epi8(b, a));
            sum = _mm256_add_epi32(sum, _mm256_madd_epi16(pairs, ones));
        }
        let mut lanes = [0i32; 8];
        unsafe {
            _mm256_storeu_si256(lanes.as_mut_ptr().cast(), sum);
        }
        *dest = lanes.iter().sum();
    }
}
fn project(weights: &[i8], x: &[i8; H], out: &mut [i32]) {
    #[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
    if backend() != "ort" {
        // SAFETY: runtime feature detection, full rows and bounded values above.
        #[cfg(target_arch = "aarch64")]
        if std::env::var_os("DEM_NX_DOT4").is_some_and(|v| v == "1") {
            TILED.fetch_add(1, Relaxed);
            return unsafe { dots4(weights, x, out) };
        }
        // Use the contiguous scan on little cores by default. The previous
        // four-row kernel remains available for isolated A/B testing.
        ORIGINAL_DOT.fetch_add(1, Relaxed);
        return unsafe { dots(weights, x, out) };
    }
    for (w, r) in weights.chunks_exact(H).zip(out) {
        *r = w
            .iter()
            .zip(x)
            .map(|(&a, &b)| i32::from(a) * i32::from(b))
            .sum();
    }
}

// A sentence borrows the immutable head. Its assistants live only for the
// synchronous decoder call. Two simultaneous sentences share one assistant
// on three CPUs. No permanent pool or copies of the weight matrix.
pub static SPLIT: AtomicU64 = AtomicU64::new(0);
pub static PROJECTION_US: AtomicU64 = AtomicU64::new(0);
pub static SERIAL: AtomicU64 = AtomicU64::new(0);
pub static MAX_ASSIST: AtomicU64 = AtomicU64::new(0);
pub static ORIGINAL_DOT: AtomicU64 = AtomicU64::new(0);
pub static COLD_PAIR: AtomicU64 = AtomicU64::new(0);
pub static DECODER_REUSED: AtomicU64 = AtomicU64::new(0);
use std::sync::mpsc::{channel, Sender};
struct Block {
    start: usize,
    largest: f64,
    survivors: Vec<(usize, f64)>,
}
struct Job {
    begin: usize,
    end: usize,
    x: [i8; H],
    multiplier: f64,
    radius: f64,
    reply: Sender<Block>,
}
pub(super) struct Projection<'a> {
    head: &'a Head,
    jobs: Vec<Sender<Job>>,
    clients: usize,
}
pub(super) fn assist<T>(
    head: Option<&Head>,
    clients: usize,
    run: impl FnOnce(Option<&Projection<'_>>) -> T,
) -> T {
    let Some(head) = head else { return run(None) };
    let workers = if std::env::var_os("DEM_NX_PROJECTION_SERIAL").is_some_and(|x| x == "1") {
        0
    } else {
        super::eco::width().saturating_sub(clients)
    };
    team(head, clients, workers, |ctx| run(Some(ctx)))
}
fn team<T>(
    head: &Head,
    clients: usize,
    workers: usize,
    run: impl FnOnce(&Projection<'_>) -> T,
) -> T {
    std::thread::scope(|scope| {
        let mut ctx = Projection {
            head,
            clients,
            jobs: Vec::new(),
        };
        for _ in 0..workers {
            let (tx, rx) = channel::<Job>();
            let task = std::thread::Builder::new()
                .name("dem-vocab".into())
                .spawn_scoped(scope, move || {
                    while let Ok(j) = rx.recv() {
                        let b = head.block(&j.x, j.begin, j.end, j.multiplier, j.radius);
                        let _ = j.reply.send(b);
                    }
                });
            if task.is_err() {
                break;
            }
            ctx.jobs.push(tx);
        }
        MAX_ASSIST.fetch_max(ctx.jobs.len() as u64, Relaxed);
        run(&ctx)
        // Dropping ctx closes all senders before the scope joins its threads.
    })
}
thread_local! {
    // Only integer scratch, never used as a result cache. The entire slice
    // is overwritten before scoring. It is released with its worker.
    static RAW:std::cell::RefCell<Vec<i32>>=const{std::cell::RefCell::new(Vec::new())};
}
impl Head {
    fn block(&self, x: &[i8; H], start: usize, end: usize, multiplier: f64, radius: f64) -> Block {
        RAW.with_borrow_mut(|raw| {
            raw.resize(end - start, 0);
            project(&self.weights[start * H..end * H], x, raw);
            let approx =
                |i: usize| f64::from(raw[i - start]) * multiplier + f64::from(self.bias[i]);
            let mut largest = f64::NEG_INFINITY;
            // Four independent chains shorten the dependency on the previous
            // maximum while preserving all original f64 calculations.
            let mut max4 = [f64::NEG_INFINITY; 4];
            for i in start..end {
                max4[i & 3] = max4[i & 3].max(approx(i));
            }
            for value in max4 {
                largest = largest.max(value)
            }
            let lower = largest - 2.0 * radius;
            let mut survivors = Vec::new();
            for i in start..end {
                let v = approx(i);
                if v >= lower {
                    survivors.push((i, v))
                }
            }
            Block {
                start,
                largest,
                survivors,
            }
        })
    }
    #[cfg(test)]
    fn best(&self, h: &[f32; H]) -> i32 {
        Projection {
            head: self,
            jobs: Vec::new(),
            clients: 1,
        }
        .best(h)
    }
}
impl Projection<'_> {
    fn partitions(&self, x: &[i8; H], multiplier: f64, radius: f64) -> Vec<Block> {
        let n = self.head.bias.len();
        let helpers = if super::eco::width() >= self.jobs.len() + self.clients {
            self.jobs.len()
        } else {
            0
        };
        let span = n / (self.clients + helpers);
        let serial = || {
            SERIAL.fetch_add(1, Relaxed);
            vec![self.head.block(x, 0, n, multiplier, radius)]
        };
        if helpers == 0 || span < 32 {
            return serial();
        }
        let (tx, rx) = channel();
        for (k, sender) in self.jobs.iter().enumerate() {
            let j = Job {
                begin: k * span,
                end: (k + 1) * span,
                x: *x,
                multiplier,
                radius,
                reply: tx.clone(),
            };
            if sender.send(j).is_err() {
                return serial();
            }
        }
        drop(tx);
        let mut blocks = Vec::with_capacity(helpers + 1);
        blocks.push(self.head.block(x, span * helpers, n, multiplier, radius));
        for _ in 0..helpers {
            let Ok(b) = rx.recv() else { return serial() };
            blocks.push(b);
        }
        // Global maximum >= every block maximum. Local filtering can only
        // keep extra candidates. Apply the original global threshold again
        // in stable row order before evaluating any original-precision dot.
        blocks.sort_unstable_by_key(|b| b.start);
        SPLIT.fetch_add(1, Relaxed);
        blocks
    }
    fn best(&self, h: &[f32; H]) -> i32 {
        let mut peak = 0f64;
        let mut norm = 0f64;
        for &v in h {
            if !v.is_finite() || v.abs() > 1.0e4 {
                return RETRY;
            }
            let v = f64::from(v);
            peak = peak.max(v.abs());
            norm += v * v;
        }
        if peak < 1e-20 {
            return RETRY;
        }
        let step = peak / 127.;
        let mut x = [0i8; H];
        let mut loss = 0.;
        for (&v, k) in h.iter().zip(&mut x) {
            let v = f64::from(v);
            *k = (v / step).round().clamp(-127., 127.) as i8;
            let e = v - f64::from(*k) * step;
            loss += e * e;
        }
        let scale = f32::from_bits(plan::SCALE);
        let multiplier = step * f64::from(scale);
        // Roundoff for dequantize + products, any fp32 sum order (at most
        // 512 additions) and the final bias. 8e-5 exceeds gamma(1028) at
        // u=2^-24. The tiny absolute floor also covers flushed subnormals.
        let fp_error = 8e-5 * (NORM * norm.sqrt() + 6.) + 1e-8;
        // Cauchy-Schwarz on the measured residual and preverified row norm.
        let radius = NORM * loss.sqrt() + fp_error;
        let blocks = self.partitions(&x, multiplier, radius);
        let largest = blocks
            .iter()
            .map(|b| b.largest)
            .fold(f64::NEG_INFINITY, f64::max);
        let floor = largest - 2. * radius;
        let (mut top, mut next, mut index) = (f64::NEG_INFINITY, f64::NEG_INFINITY, RETRY);
        let mut top_lower = f64::NEG_INFINITY;
        let mut top_upper = f64::NEG_INFINITY;
        let mut candidates = 0;
        for (i, approx) in blocks.into_iter().flat_map(|b| b.survivors) {
            if approx < floor {
                continue;
            }
            candidates += 1;
            let w = &self.head.weights[i * H..i * H + H];
            // Re-evaluate every remaining candidate with the unrounded input.
            let mut z = f64::from(self.head.bias[i]);
            let mut total = z.abs();
            for (&a, &b) in w.iter().zip(h) {
                let product = f64::from(f32::from(a) * scale) * f64::from(b);
                total += product.abs();
                z += product;
            }
            // Tighter bound on surviving rows, using the sum of absolute
            // products. The longest rounding path for one term goes through
            // dequantization, multiplication, <= 512 sums and the bias.
            // 3.2e-5 exceeds gamma(515) with room for binary64 accumulation.
            let err = 3.2e-5 * total + 1e-8;
            if z > top {
                next = next.max(top_upper);
                top = z;
                top_lower = z - err;
                top_upper = z + err;
                index = i as i32;
            } else {
                next = next.max(z + err);
            }
        }
        CHECKED.fetch_add(candidates, Relaxed);
        if top_lower <= next {
            return RETRY;
        }
        TOKENS.fetch_add(1, Relaxed);
        index
    }
}
/// # Safety
/// A live immutable Projection borrowed for one synchronous ORT call. The adapter
/// has checked the output type and length before passing its 512 elements.
pub(crate) unsafe extern "C" fn dem_nx_project(head: *const c_void, h: *const f32) -> i32 {
    if head.is_null() || h.is_null() {
        return RETRY;
    }
    super::eco::watch(&PROJECTION_US, || unsafe {
        (&*head.cast::<Projection>()).best(&*h.cast::<[f32; H]>())
    })
}

/// Guard against bypassing validation on names, technical terms or literals.
/// Plain short inputs are eligible only after all Studio fact and role checks.
pub fn plain(a: &str, b: &str) -> bool {
    [a, b].into_iter().all(|s| {
        s.len() <= 192
            && s.split_whitespace().count() <= 16
            && s.split_whitespace().all(|word| {
                !word
                    .chars()
                    .any(|c| !c.is_alphabetic() && !matches!(c, '.' | ',' | '¡' | '!' | '¿' | '?'))
                    && word.chars().filter(|c| c.is_uppercase()).count() <= 1
                    && !word.contains('。')
                    && !word.trim_end_matches('.').contains('.')
            })
            && !s.to_uppercase().contains("ZXQ")
    })
}
pub fn locked(z: f64, cap: f64) -> bool {
    z.is_finite() && z.abs() > cap + 1.0e-6
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn gates_are_strict() {
        for z in [-0.6400001, 0., 0.60, 0.64, f64::NAN] {
            assert!(!locked(z, 0.64))
        }
        for z in [-1., -0.641, 0.641, 1.5] {
            assert!(locked(z, 0.64));
            for k in -400..=400 {
                assert_eq!(z < 0., z + 0.16 * (k as f64 / 100.) < 0.)
            }
        }
        assert!(!plain("ZXQ4XZ", "algo"));
        assert!(!plain("datos.txt", "otro"));
        assert!(!plain("el año 2026", "un año"));
    }
    #[test]
    fn signed_dot_matches_scalar() {
        let mut x = [0i8; H];
        for (i, v) in x.iter_mut().enumerate() {
            *v = ((i * 41 % 255) as i16 - 127) as i8;
        }
        let w: Vec<_> = (0..37 * H)
            .map(|i| ((i * 89 % 255) as i16 - 127) as i8)
            .collect();
        let mut out = vec![0; 37];
        project(&w, &x, &mut out);
        for (a, &y) in w.chunks_exact(H).zip(&out) {
            assert_eq!(
                a.iter()
                    .zip(x)
                    .map(|(&i, j)| i32::from(i) * i32::from(j))
                    .sum::<i32>(),
                y
            )
        }
        project(&[127; H], &[127; H], &mut out[..1]);
        assert_eq!(out[0], 127 * 127 * 512);
    }
    #[cfg(target_arch = "aarch64")]
    #[test]
    fn tiled_dot_matches_reference() {
        if !std::arch::is_aarch64_feature_detected!("dotprod") {
            return;
        }
        let mut seed = 73u32;
        let mut val = || {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            (((seed >> 16) % 255) as i16 - 127) as i8
        };
        for n in [0, 1, 2, 3, 4, 5, 6, 7, 8, 37, 256, 65000] {
            let x = std::array::from_fn(|_| val());
            let w: Vec<i8> = (0..n * H).map(|_| val()).collect();
            let mut old = vec![0; n];
            let mut new = vec![0; n];
            unsafe {
                dots(&w, &x, &mut old);
                dots4(&w, &x, &mut new);
            }
            assert_eq!(old, new);
            for (row, score) in w.chunks_exact(H).zip(new) {
                assert_eq!(
                    row.iter()
                        .zip(x)
                        .map(|(&a, b)| i32::from(a) * i32::from(b))
                        .sum::<i32>(),
                    score
                );
            }
        }
    }
    #[test]
    fn partitions_preserve_candidates_and_order() {
        let mut seed = 1u32;
        let mut gen = || {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            ((((seed >> 16) % 201) as i16) - 100) as i8
        };
        for n in [1, 95, 96, 101, 1024, 65000] {
            let h = Head {
                weights: (0..n * H).map(|_| gen()).collect(),
                bias: (0..n).map(|_| f32::from(gen()) / 113.).collect(),
            };
            let x = std::array::from_fn(|_| gen());
            for (clients, workers) in [(1, 0), (1, 1), (1, 2), (2, 1)] {
                team(&h, clients, workers, |ctx| {
                    let cmp = |radius| {
                        let blocks = ctx.partitions(&x, 0.00013, radius);
                        let max = blocks
                            .iter()
                            .map(|b| b.largest)
                            .fold(f64::NEG_INFINITY, f64::max);
                        let entries = blocks
                            .into_iter()
                            .flat_map(|b| b.survivors)
                            .filter(|(_, v)| *v >= max - 2. * radius)
                            .collect::<Vec<_>>();
                        let full = h.block(&x, 0, n, 0.00013, radius);
                        assert_eq!(max, full.largest);
                        assert_eq!(entries, full.survivors);
                    };
                    cmp(0.0);
                    cmp(0.31);
                    let state = std::array::from_fn(|i| f32::from(x[i]) / 100.);
                    assert_eq!(ctx.best(&state), h.best(&state));
                });
            }
        }
    }
    #[test]
    fn ambiguous_or_invalid_returns_to_full_graph() {
        let head = Head {
            weights: vec![1; H * 2],
            bias: vec![0.; 2],
        };
        let mut h = [0.2; H];
        assert_eq!(head.best(&h), RETRY);
        h[7] = f32::NAN;
        assert_eq!(head.best(&h), RETRY);
    }
}

#[cfg(test)]
mod direct_tests {
    use super::*;
    #[test]
    fn fragment_boundaries() {
        let b = b"0123456789";
        for i in 0..=b.len() {
            let mut out = section(&b[..i], 0, 3, 4).to_vec();
            out.extend_from_slice(section(&b[i..], i, 3, 4));
            assert_eq!(out, b"3456");
        }
    }
    #[test]
    #[ignore = "requires original model"]
    fn projection_identical() {
        let root = std::env::var_os("DEM_NX_ASSETS").unwrap();
        let path = Path::new(&root).join(graph39::DEC);
        let (_s, head) = direct(&path).unwrap().unwrap();
        let bytes = std::fs::read(path).unwrap();
        assert_eq!(head.weights.len(), N * H);
        for (i, &w) in head.weights.iter().enumerate() {
            assert_eq!(w, (bytes[plan::WEIGHTS + i] ^ 128) as i8);
        }
        assert_eq!(head.bias.len(), N);
        for (i, b) in head.bias.iter().enumerate() {
            let p = plan::BIAS + i * 4;
            assert_eq!(b.to_le_bytes(), bytes[p..p + 4]);
        }
    }
}
