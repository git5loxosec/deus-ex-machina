//! Local semantic checks only. Translation is lazy, and never creates actions.
use super::*;
use regex::{Captures, Regex};
use std::{collections::HashMap, time::Instant};
unsafe extern "C" {
    fn nx_pair(s: *mut c_void, ids: *const i64, types: *const i64, n: i64, out: *mut f32) -> c_int;
    fn nx_marian(
        enc: *mut c_void,
        dec: *mut c_void,
        ids: *const i64,
        n: i64,
        out: *mut i32,
        cap: i32,
        head: *const c_void,
        project: unsafe extern "C" fn(*const c_void, *const f32) -> i32,
    ) -> c_int;
}
fn measured<T>(stage: &str, name: &str, f: impl FnOnce() -> Result<T>) -> Result<T> {
    if std::env::var_os("DEM_NX_PROFILE").as_deref() != Some(std::ffi::OsStr::new("1")) {
        return f();
    }
    let t = Instant::now();
    let result = f();
    // Names are fixed asset basenames. Neither text nor local directories are logged.
    eprintln!(
        "NX30 {stage} {name} {} {}",
        t.elapsed().as_micros(),
        u8::from(result.is_ok())
    );
    result
}
fn digest_for(name: &str) -> Result<&'static str> {
    static CATALOG: std::sync::OnceLock<HashMap<String, String>> = std::sync::OnceLock::new();
    let digests = CATALOG.get_or_init(|| {
        serde_json::from_str(include_str!("bilingual.json")).expect("built-in model catalog")
    });
    Ok(digests.get(name).ok_or("asset absent")?.as_str())
}
fn verified(root: &Path, name: &str) -> Result<PathBuf> {
    measured("digest", name, || {
        let path = root.join(name);
        check_sha(&path, digest_for(name)?)?;
        Ok(path)
    })
}
// Parse exactly the bytes verified here. A bounded snapshot also avoids
// another open and read between verification and decoding.
fn checked_json(root: &Path, name: &str) -> Result<Vec<u8>> {
    measured("digest", name, || {
        let expected = digest_for(name)?;
        let mut file = File::open(root.join(name))?;
        let len = file.metadata()?.len();
        if !(1..=24 * 1024 * 1024).contains(&len) {
            return Err("invalid JSON resource size".into());
        }
        let mut bytes = Vec::with_capacity(len as usize);
        Read::by_ref(&mut file).take(len + 1).read_to_end(&mut bytes)?;
        if bytes.len() != len as usize || format!("{:x}", Sha256::digest(&bytes)) != expected {
            return Err("SHA mismatch".into());
        }
        Ok(bytes)
    })
}
fn session(root: &Path, name: &str) -> Result<Session> {
    if name != graph39::DEC && graph39::enabled(name) {
        if let Some(optimized) = measured("prepared",name, || {
            graph39::open(File::open(root.join(name))?,name,digest_for(name)?)
        })? { return Ok(optimized); }
    }
    let p = verified(root, name)?;
    measured("session", name, || Session::new(&p, 1))
}
fn tokenizer(root: &Path, name: &str) -> Result<Tokenizer> {
    let bytes = checked_json(root, name)?;
    measured("tokenizer", name, || Tokenizer::from_bytes(bytes))
}
pub fn reserved(text: &str) -> bool {
    text.to_uppercase().contains("ZXQ")
}
// At most one extra worker. ORT session owners stay on the calling thread.
// A missing thread slot falls back to the exact same calculation in series.
pub(super) fn alongside<A, B: Send>(
    left: impl FnOnce() -> Result<A>,
    right: impl Fn() -> Result<B> + Sync,
) -> Result<(A, B)> {
    if eco::width() < 2 {
        return Ok((left()?, right()?));
    }
    std::thread::scope(|scope| {
        let job = std::thread::Builder::new()
            .name("dem-nx".into())
            .spawn_scoped(scope, &right);
        eco::lane(job.is_ok());
        let a = left();
        let b = match job {
            Ok(j) => j.join().map_err(|_| "nx worker")?,
            Err(_) => right(),
        };
        Ok((a?, b?))
    })
}
fn load_pair(root: &Path, model: &str, tokens: &str) -> Result<(Session, Tokenizer)> {
    alongside(|| session(root, model), || tokenizer(root, tokens))
}
// Only CPU ORT Run on immutable sessions may overlap. Each nx_pair / nx_marian call
// owns its inputs, outputs, KV cache and scratch buffers. The scoped join
// completes before a session can be closed or the next job can start.
struct CpuSession(Session, eco::Recent<f32, 32>, std::sync::Mutex<Instant>);
// SAFETY: nx_pair and nx_marian only read the handle. ORT CPU sessions support concurrent Run.
// Do not extend this guarantee to other execution providers or mutable bindings.
unsafe impl Sync for CpuSession {}
impl CpuSession {
    fn wrap(net: Session) -> Self {
        Self(
            net,
            eco::Recent::new(),
            std::sync::Mutex::new(Instant::now()),
        )
    }
    fn touch(&self) {
        *self.2.lock().unwrap_or_else(|e| e.into_inner()) = Instant::now();
    }
    fn cold(&self, age: std::time::Duration) -> bool {
        self.1.trim();
        self.2.lock().unwrap_or_else(|e| e.into_inner()).elapsed() >= age
    }
    fn ptr(&self) -> *mut c_void {
        self.0 .0.as_ptr()
    }
}
// SAFETY: A newly constructed ORT CPU decoder is transferred once,
// before any Run and with no other owners, borrowed model data or callbacks.
// ORT CPU sessions and their owned environments are not thread-affine.
// The live engine continues to belong to the Studio worker.
struct BuiltDecoder(Session, Option<head35::Head>);
unsafe impl Send for BuiltDecoder {}

// SAFETY: as for BuiltDecoder, the immutable CPU handle transfers to
// the owning Studio worker before its first use. No live Run can escape.
struct BuiltComparator(Session);
unsafe impl Send for BuiltComparator {}

struct Translation {
    enc: CpuSession,
    dec: CpuSession,
    head: Option<head35::Head>,
    root: PathBuf,
    source: Tokenizer,
    lexicon: lexicon39::Lexicon,
    recent: eco::Recent<Box<[i32]>, 16>,
}
impl Translation {
    fn decoder(root: &Path) -> Result<BuiltDecoder> {
        const DEC: &str = "decoder_model_merged_quantized.onnx";
        if !head35::reference() && head35::backend() != "ort" {
            if let Ok((decoder, head)) = measured("session", DEC, || head35::open(&root.join(DEC)))
            {
                return Ok(BuiltDecoder(decoder, Some(head)));
            }
        }
        head35::ORIGINAL.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        Ok(BuiltDecoder(session(root, DEC)?, None))
    }
    fn load(root: &Path) -> Result<Self> {
        eco::watch(&eco::LOAD_US, || Self::load_inner(root))
    }
    fn load_inner(root: &Path) -> Result<Self> {
        // Overlap independent encoder, decoder and vocabulary work.
        // Keep validation for every resource, including the full graph fallback.
        let ((enc, BuiltDecoder(dec, head)), (lexicon, source)) = alongside(
            || {
                let encoder = || session(root, "encoder_model_quantized.onnx");
                if eco::balanced() {
                    eco::LOAD3.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    alongside(encoder, || Self::decoder(root))
                } else {
                    Ok((encoder()?, Self::decoder(root)?))
                }
            },
            || {
                // Avoid one filesystem read per input byte in serde_json::from_reader(File).
                let bytes = checked_json(root, "vocab.json")?;
                Ok((lexicon39::Lexicon(bytes), tokenizer(root, "source.json")?))
            },
        )?;
        Ok(Self {
            enc: CpuSession::wrap(enc),
            dec: CpuSession::wrap(dec),
            head,
            root: root.to_path_buf(),
            source,
            lexicon,
            recent: eco::Recent::new(),
        })
    }
    fn both(&self, a: &str, b: &str, keep: &[String]) -> Result<(String, String)> {
        if a == b {
            let x = self.translate(a, keep)?;
            return Ok((x.clone(), x));
        }
        head35::assist(self.head.as_ref(), 2, |ctx| {
            alongside(
                || self.translate_inner(a, keep, ctx, true),
                || self.translate_inner(b, keep, ctx, true),
            )
        })
    }
    fn ids(&self, input: &str) -> Result<Vec<i64>> {
        let pieces = self.source.encode(input, false)?;
        let mut ids = Vec::with_capacity(pieces.len() + 1);
        if pieces.get_tokens().len()!=pieces.get_ids().len(){return Err("missing source id".into())}
        for (word,&source) in pieces.get_tokens().iter().zip(pieces.get_ids()) {
            let id = self.lexicon.id(source,word)?;
            if id == 1 {
                return Err("token".into());
            }
            ids.push(id);
        }
        ids.push(0);
        if ids.len() > 480 {
            return Err("length".into());
        }
        Ok(ids)
    }
    fn translate(&self, text: &str, keep: &[String]) -> Result<String> {
        self.translate_inner(text, keep, None, false)
    }
    fn translate_inner(
        &self,
        text: &str,
        keep: &[String],
        shared: Option<&head35::Projection<'_>>,
        paired: bool,
    ) -> Result<String> {
        if reserved(text) {
            return Err("reserved marker".into());
        }
        self.enc.touch();
        let mut patterns = keep.iter().map(|s| regex::escape(s)).collect::<Vec<_>>();
        patterns.push(r"```[\s\S]*?```|`[^`]*`|https?://\S+|(?:[.~]?/|--)[\w./-]+|\b\w+\.\w+\b|\b[A-Z]{2,}\d*\b".into());
        static BASIC: std::sync::OnceLock<Regex> = std::sync::OnceLock::new();
        let custom;
        let mask = if keep.is_empty() {
            BASIC.get_or_init(|| Regex::new(&patterns[0]).expect("literal pattern"))
        } else {
            custom = Regex::new(&patterns.join("|"))?;
            &custom
        };
        let mut literals = Vec::new();
        let input = mask.replace_all(text, |c: &Captures| {
            let n = literals.len();
            literals.push(c[0].to_string());
            format!("ZXQ{n}XZ")
        });
        if literals.len() == 1 && literals[0] == text {
            return Ok(text.into());
        }
        let ids = self.ids(input.as_ref())?;
        // Never store protected literals. A hit bypasses only the immutable
        // graph. Token validation, marker checks and all decisions still run.
        let key =
            (eco::reuse() && keep.is_empty() && literals.is_empty()).then(|| eco::key(&[text]));
        let cached = key.and_then(|k| self.recent.get(k, &eco::MT));
        let mut out = [0i32; 500];
        let sequence = if let Some(seq) = cached.as_deref() {
            seq
        } else {
            eco::MT.run();
            let mut run = |dec: *mut c_void, head: *const c_void| unsafe {
                nx_marian(
                    self.enc.ptr(),
                    dec,
                    ids.as_ptr(),
                    ids.len() as i64,
                    out.as_mut_ptr(),
                    500.min(32 + 3 * ids.len() as i32),
                    head,
                    head35::dem_nx_project,
                )
            };
            let mut decode = |ctx: Option<&head35::Projection<'_>>| {
                let ptr = ctx.map_or(std::ptr::null(), |v| std::ptr::from_ref(v).cast());
                run(self.dec.ptr(), ptr)
            };
            let mut n = if paired {
                decode(shared)
            } else {
                head35::assist(self.head.as_ref(), 1, decode)
            };
            if n < 0 && self.head.is_some() {
                // A near tie must be resolved by the exact V34 graph. Re-run
                // from the first token with a fresh KV cache and no guessed prefix.
                static FALLBACK: std::sync::Mutex<()> = std::sync::Mutex::new(());
                let _single = FALLBACK.lock().unwrap_or_else(|p| p.into_inner());
                head35::RETRIES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let full = session(&self.root, "decoder_model_merged_quantized.onnx")?;
                n = run(full.0.as_ptr(), std::ptr::null());
            }
            if !(1..=500).contains(&n) {
                return Err("translation".into());
            }
            &out[..n as usize]
        };
        let mut s = String::new();
        for &k in sequence {
            s.push_str(&self.lexicon.word(k as usize)?);
        }
        let s = s.replace('▁', " ");
        static MARKER: std::sync::OnceLock<Regex> = std::sync::OnceLock::new();
        let marker = MARKER.get_or_init(|| Regex::new(r"ZXQ([0-9]+)XZ").expect("marker pattern"));
        let mut counts = vec![0; literals.len()];
        let mut bad = false;
        let restored = marker.replace_all(s.trim(), |c: &Captures| {
            if let Ok(i) = c[1].parse::<usize>() {
                if i < literals.len() {
                    counts[i] += 1;
                    return literals[i].clone();
                }
            }
            bad = true;
            String::new()
        });
        if bad || counts.iter().any(|n| *n != 1) || restored.is_empty() || restored.contains("ZXQ")
        {
            return Err("unsafe marker".into());
        }
        if let Some(k) = key.filter(|_| cached.is_none()) {
            self.recent.put(k, sequence.into());
        }
        Ok(restored.into_owned())
    }
}
// Optional Studio classifiers have independent tokenizers and immutable CPU sessions.
struct Expert {
    session: CpuSession,
    tokenizer: Tokenizer,
}
impl Expert {
    fn load(root: &Path, name: &str) -> Result<Self> {
        let (net, tokenizer) = load_pair(
            root,
            &format!("{name}-v22-int8.onnx"),
            &format!("{name}-v22-tokenizer.json"),
        )?;
        Ok(Self {
            session: CpuSession::wrap(net),
            tokenizer,
        })
    }
    fn score(&self, a: &str, b: &str) -> Result<f32> {
        Local::score_pair(&self.session, &self.tokenizer, a, b)
    }
}

// Optional low-overlap semantic verifier. All sessions live on the Studio
// worker. Cache only a SHA-256 and a normalized vector, never the sentence.
struct Similarity {
    net: CpuSession,
    tokenizer: Tokenizer,
    recent: eco::Recent<[f32; 384], 64>,
}
impl Similarity {
    fn load(root: &Path) -> Result<Self> {
        let (net, tokenizer) = load_pair(root, "e5-model_quantized.onnx", "e5-tokenizer.json")?;
        Ok(Self {
            net: CpuSession::wrap(net),
            tokenizer,
            recent: eco::Recent::new(),
        })
    }
    fn encode(&self, text: &str) -> Result<Option<[f32; 384]>> {
        unsafe extern "C" {
            fn nx_embed(s: *mut c_void, tokens: *const u32, length: usize, out: *mut f32) -> c_int;
        }
        self.net.touch();
        let key = eco::key(&[text]);
        // This is the same embedding reuse available to the V33 baseline.
        if let Some(v) = self.recent.get(key, &eco::E5) {
            return Ok(Some(v));
        }
        let encoding = self.tokenizer.encode(format!("query: {text}"), true)?;
        let ids = encoding.get_ids();
        if ids.len() > 128 || ids.is_empty() || !encoding.get_overflowing().is_empty() {
            return Ok(None);
        }
        let mut v = [0f32; 384];
        // CPU adapter checks input length, shape and finiteness, then pools and normalizes.
        eco::E5.run();
        if unsafe { nx_embed(self.net.ptr(), ids.as_ptr(), ids.len(), v.as_mut_ptr()) } != 1 {
            return Err("E5 inference".into());
        }
        self.recent.put(key, v);
        Ok(Some(v))
    }
    fn cosine(&self, a: &str, b: &str) -> Result<Option<f32>> {
        let (Some(x), Some(y)) = (if a == b {
            let x = self.encode(a)?;
            (x, x)
        } else {
            alongside(|| self.encode(a), || self.encode(b))?
        }) else {
            return Ok(None);
        };
        Ok(Some(
            x.iter()
                .zip(y)
                .map(|(p, q)| p * q)
                .sum::<f32>()
                .clamp(-1., 1.),
        ))
    }
}

pub struct Local<'a> {
    root: &'a Path,
    pair: Option<(CpuSession, Tokenizer)>,
    mt: Option<Translation>,
    similarity: Option<Similarity>,
    beto: Option<Expert>,
    albert: Option<Expert>,
    // Scheduling history contains just one bit, never text or answers.
    last_panel: bool,
}
fn overlap_candidate(a: &str, b: &str) -> bool {
    a.len().max(b.len()) <= 192 && a != b
        && a.split_whitespace().take(8).any(|x| {
            x.chars().count() >= 3 && b.split_whitespace().take(8).any(|y| x == y)
        })
}
#[cfg(test)]
mod v38_tests {
    use super::*;
    #[test]
    fn bounded_lookahead() {
        assert!(overlap_candidate("Una nube gris", "Una nube blanca"));
        assert!(!overlap_candidate("Azul verde", "Círculo rojo"));
        assert!(!overlap_candidate("La caja", "La caja"));
        assert!(!overlap_candidate(&"casa ".repeat(60), "mi casa"));
        assert!(!overlap_candidate("A la izquierda", "A la derecha"));
    }
    #[test]
    fn json_substitution_fails() {
        let root = std::env::temp_dir().join(format!("dem-json-{}", std::process::id()));
        std::fs::create_dir(&root).unwrap();
        std::fs::write(root.join("vocab.json"), b"{}").unwrap();
        assert!(checked_json(&root, "vocab.json").is_err());
        assert!(checked_json(&root, "../vocab.json").is_err());
        std::fs::remove_file(root.join("vocab.json")).unwrap();
        std::fs::remove_dir(root).unwrap();
    }
}

impl<'a> Local<'a> {
    pub fn open(root: &'a Path) -> Result<Self> {
        let mut engine = Self::deferred(root);
        engine.load_comparator()?;
        Ok(engine)
    }
    pub fn deferred(root: &'a Path) -> Self {
        Self {
            root,
            pair: None,
            mt: None,
            similarity: None,
            beto: None,
            albert: None,
            last_panel: false,
        }
    }
    /// Prime the two models used together for short local comparisons.
    /// This runs once per cold pair. Compatibility, literal and translation
    /// routes keep their normal lazy loading. A failure of an optional model
    /// cannot authorize a new decision: panel() will verify it again if used.
    pub fn prepare_comparator(&mut self, q: &Value) -> Result<()> {
        if self.pair.is_some() {
            return Ok(());
        }
        if self.beto.is_none()
            && eco::balanced()
            && q["language"] == "es"
            && q["mode"] == "selective"
            && q["review_facts"] == true
            && !std::env::var_os("DEM_NX_COLD_SERIAL").is_some_and(|v| v == "1")
        {
            if let (Some(a), Some(b)) = (q["a"].as_str(), q["b"].as_str()) {
                let short = a
                    .split_whitespace()
                    .count()
                    .min(b.split_whitespace().count())
                    < 4;
                if short
                    && a != b
                    && !a.trim().is_empty()
                    && !b.trim().is_empty()
                    && head35::plain(a, b)
                    && self.has_bundle()?
                    && crate::relations::difference(a, b).is_none()
                    && !crate::relations::equivalent(a, b)
                {
                    let root = self.root;
                    // If likely useful, prime ALBETO in the tokenizer lane.
                    // A missing optional model is still verified on demand.
                    let prime = self.albert.is_none() && overlap_candidate(a, b);
                    let ((net, bt), (tok, t, al)) = alongside(
                        || {
                            alongside(
                                || session(root, "pair-int8.onnx"),
                                || {
                                    Ok(session(root, "beto-v22-int8.onnx")
                                        .ok()
                                        .map(BuiltComparator))
                                },
                            )
                        },
                        || {
                            Ok((
                                tokenizer(root, "tokenizer.json")?,
                                tokenizer(root, "beto-v22-tokenizer.json").ok(),
                                if prime {
                                    session(root, "albert-v22-int8.onnx")
                                        .ok()
                                        .map(BuiltComparator)
                                        .zip(tokenizer(root, "albert-v22-tokenizer.json").ok())
                                } else {
                                    None
                                },
                            ))
                        },
                    )?;
                    if let Some((BuiltComparator(net), tokenizer)) = al {
                        self.albert = Some(Expert { session: CpuSession::wrap(net), tokenizer });
                        eco::COLD_THREE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    }
                    self.pair = Some((CpuSession::wrap(net), tok));
                    if let (Some(BuiltComparator(beto)), Some(tokenizer)) = (bt, t) {
                        self.beto = Some(Expert {
                            session: CpuSession::wrap(beto),
                            tokenizer,
                        });
                        head35::COLD_PAIR.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    }
                    return Ok(());
                }
            }
        }
        self.load_comparator()
    }
    pub fn prepare_stage41(&mut self,name:&str)->Result<()> {
        match name {
           "pair"=>self.load_comparator()?,
           "marian"=>self.prepare_language()?,
           "beto"|"albert"=>{
                let slot=if name=="beto"{&mut self.beto}else{&mut self.albert};
                if slot.is_none(){*slot=Some(Expert::load(self.root,name)?);}
           },
           "e5"=>if self.similarity.is_none(){self.similarity=Some(Similarity::load(self.root)?);},
           _=>return Err("unknown stage".into())
        }
        Ok(())
    }
    /// One verified independent stage between jobs. No hidden inference.
    pub fn prepare_next40(&mut self)->Result<bool>{
        if self.pair.is_none(){self.load_comparator()?;}
        else if self.beto.is_none(){self.beto=Some(Expert::load(self.root,"beto")?);}
        else if self.albert.is_none(){self.albert=Some(Expert::load(self.root,"albert")?);}
        else if self.similarity.is_none(){self.similarity=Some(Similarity::load(self.root)?);}
        Ok(self.resident_models().len()<5)
    }
    pub fn load_comparator(&mut self) -> Result<()> {
        if self.pair.is_none() {
            let (net, tok) = load_pair(self.root, "pair-int8.onnx", "tokenizer.json")?;
            self.pair = Some((CpuSession::wrap(net), tok));
        }
        Ok(())
    }
    #[allow(dead_code)]
    pub fn resident_models(&self) -> Vec<&'static str> {
        [
            (self.pair.is_some(), "pair"),
            (self.mt.is_some(), "marian"),
            (self.similarity.is_some(), "e5"),
            (self.beto.is_some(), "beto"),
            (self.albert.is_some(), "albert"),
        ]
        .into_iter()
        .filter_map(|(loaded, name)| loaded.then_some(name))
        .collect()
    }
    /// Age out models that haven't participated in recent jobs, even if
    /// other models are busy. Only the queue owner may retire a session.
    #[allow(dead_code)]
    pub fn trim(&mut self, age: std::time::Duration) -> usize {
        let mut dropped = 0;
        if self.mt.as_ref().is_some_and(|m| {
            m.recent.trim();
            m.enc.cold(age)
        }) {
            self.mt = None;
            dropped += 1;
        }
        if self.similarity.as_ref().is_some_and(|m| {
            m.recent.trim();
            m.net.cold(age)
        }) {
            self.similarity = None;
            dropped += 1;
        }
        for m in [&mut self.beto, &mut self.albert] {
            if m.as_ref().is_some_and(|x| x.session.cold(age)) {
                *m = None;
                dropped += 1;
            }
        }
        if self.pair.as_ref().is_some_and(|m| m.0.cold(age)) {
            self.pair = None;
            dropped += 1;
        }
        dropped
    }
    fn pair_parts(&self) -> Result<&(CpuSession, Tokenizer)> {
        self.pair
            .as_ref()
            .ok_or_else(|| "comparison model not loaded".into())
    }
    fn paired(&self, a: &str, b: &str) -> Result<[f32; 2]> {
        let (pair, tok) = self.pair_parts()?;
        Self::both_orders(pair, tok, a, b)
    }
    pub fn infer(&mut self, v: Value) -> Result<Value> {
        if v["mode"] != "translate" {
            self.load_comparator()?;
        }
        let mut result = self.request(v.clone())?;
        if result.get("direct").is_some() {
            review(&v, &mut result)?;
        }
        Ok(result)
    }

    fn score(&self, a: &str, b: &str) -> Result<f32> {
        let (pair, tok) = self.pair_parts()?;
        Self::score_pair(pair, tok, a, b)
    }
    // Owned inputs and outputs per call. No second model copy or unbounded
    // thread pool. Fall back to sequential calls if spawning is unavailable.
    fn both_orders(pair: &CpuSession, tok: &Tokenizer, a: &str, b: &str) -> Result<[f32; 2]> {
        let score = |l: &str, r: &str| Self::score_pair(pair, tok, l, r);
        let (ab, ba) = alongside(|| score(a, b), || score(b, a))?;
        Ok([ab, ba])
    }

    fn score_pair(pair: &CpuSession, tok: &Tokenizer, a: &str, b: &str) -> Result<f32> {
        pair.touch();
        let key = eco::reuse().then(|| eco::key(&[a, b]));
        if let Some(margin) = key.and_then(|k| pair.1.get(k, &eco::PAIR)) {
            return Ok(margin);
        }
        let e = tok.encode((a, b), true)?;
        if e.len() > 510 || e.is_empty() || !e.get_overflowing().is_empty() {
            return Err("length".into());
        }
        let ids = e.get_ids().iter().map(|&x| x as i64).collect::<Vec<_>>();
        let types = e
            .get_type_ids()
            .iter()
            .map(|&x| x as i64)
            .collect::<Vec<_>>();
        if ids.len() != types.len() {
            return Err("types".into());
        }
        eco::PAIR.run();
        let mut margin = 0.0;
        if unsafe {
            nx_pair(
                pair.ptr(),
                ids.as_ptr(),
                types.as_ptr(),
                ids.len() as i64,
                &mut margin,
            )
        } != 1
        {
            return Err("pair".into());
        }
        if let Some(k) = key {
            pair.1.put(k, margin);
        }
        Ok(margin)
    }
    pub(crate) fn has_bundle(&self) -> Result<bool> {
        let mut found = 0;
        for n in ["beto", "albert"] {
            for f in ["int8.onnx", "tokenizer.json"] {
                if self.root.join(format!("{n}-v22-{f}")).try_exists()? {
                    found += 1;
                }
            }
        }
        let e = self.root.join("e5-model_quantized.onnx").try_exists()?;
        let t = self.root.join("e5-tokenizer.json").try_exists()?;
        if e != t || (e && found != 4) {
            return Err("incomplete E5 bundle".into());
        }
        match found {
            0 => Ok(false),
            4 => Ok(true),
            _ => Err("incomplete Studio bundle".into()),
        }
    }

    // This route is available only to the Studio library. The public
    // bilingual command retains its strict review contract.
    pub(crate) fn symmetric(
        &mut self,
        a: &str,
        b: &str,
        allow_narrative: bool,
        allow_bound: bool,
    ) -> Result<Option<Value>> {
        use crate::{align28, predict28};
        if !self.root.join("e5-model_quantized.onnx").try_exists()? {
            return Ok(None);
        }
        let n = a
            .split_whitespace()
            .count()
            .min(b.split_whitespace().count());
        if n < 4 || a == b {
            return Ok(None);
        }
        // A stable input order also keeps the translation fallback symmetric.
        let (left, right) = if a <= b { (a, b) } else { (b, a) };
        if self.similarity.is_none() {
            self.similarity = Some(Similarity::load(self.root)?);
        }
        let Some(c) = self
            .similarity
            .as_mut()
            .ok_or("similarity")?
            .cosine(left, right)?
        else {
            return Ok(None);
        };
        // Preserve the original fast dismissal before BETO for the default comparator.
        if !allow_narrative
            && n >= 22
            && c > 0.89
            && align28::features(left, right, c, [0.; 2])[3] < 0.46
        {
            return Ok(None);
        }
        if self.beto.is_none() {
            self.beto = Some(Expert::load(self.root, "beto")?);
        }
        let bt = self.beto.as_ref().ok_or("beto")?;
        let bet = Self::both_orders(&bt.session, &bt.tokenizer, left, right)?;
        let fs = align28::features(left, right, c, bet);
        // Studio enters here only after the checks for actors, quantities,
        // names and literals. Never accept an unresolved factual alert.
        if let Some(margin) = allow_narrative.then(|| predict28::narrative(&fs)).flatten() {
            return Ok(Some(
                json!({"answer":if margin>=0.{"Sí"}else{"No"},"actions":[],
                "diagnostic_only":true,"symmetric":true,"semantic":true,"narrative":true,
                "cosine":c,"margin":margin,"beto":fs[1],"attempted":false,"fallback":false}),
            ));
        }
        if n >= 22 && c > 0.89 && fs[3] < 0.46 {
            return Ok(None);
        }
        let Some(fast) = predict28::margin(&fs, false) else {
            return Ok(None);
        };
        let light = fast.abs() >= 1.90 && (bet[0] * bet[1] >= 0. || fast.abs() >= 3.0);
        let mut panel = None;
        let mut es = None;
        let mut al = None;
        if !light {
            let proposal=crate::router41::propose(&fs);
            if allow_bound {
                if let Some((lo,hi))=crate::router41::early(&fs,proposal){
                    return Ok(Some(json!({"answer":if lo>=0.5{"Sí"}else{"No"},"actions":[],
                      "diagnostic_only":true,"symmetric":true,"bounded":true,"router41":true,"cosine":c,
                      "beto":fs[1],"margin_min":lo,"margin_max":hi,"attempted":false,"fallback":false})));
                }
            }
            if self.albert.is_none() {
                self.albert = Some(Expert::load(self.root, "albert")?);
            }
            let net = self.albert.as_ref().ok_or("albert")?;
            let small=||Self::both_orders(&net.session,&net.tokenizer,left,right);
            // At most three simultaneous CPU calls. A speculative score is
            // disposable and cannot change which teacher checks must pass.
            let (smaller,front)=if let Some((pair,tok))=self.pair.as_ref().filter(|_|crate::router41::overlap(proposal)){
                alongside(small,||Ok(Self::score_pair(pair,tok,left,right).ok()))?
            }else{(small()?,None)};
            if let Some((lo, hi)) = predict28::bounds(&fs, smaller) {
                if lo >= 0.5 || hi < -0.85 {
                    if front.is_some(){crate::router41::waste();}
                    return Ok(Some(
                        json!({"answer":if lo>=0.5{"Sí"}else{"No"},"actions":[],
                        "diagnostic_only":true,"symmetric":true,"bounded":true,"cosine":c,"beto":fs[1],
                        "albert":(smaller[0]+smaller[1])*0.5,"margin_min":lo,"margin_max":hi,
                        "attempted":false,"fallback":false}),
                    ));
                }
            }
            self.load_comparator()?;
            let multi = if let Some(u)=front{[u,self.score(right,left)?]}else{self.paired(left,right)?};
            let inputs = align28::extend(fs.to_vec(), &[multi, smaller]);
            let Some(z) = predict28::margin(&inputs, true) else {
                return Ok(None);
            };
            es = Some(inputs[20]);
            al = Some(inputs[22]);
            panel = Some(z);
        }
        let z = panel.unwrap_or(fast);
        let attempt = !light && z.abs() < 0.50;
        if attempt && allow_bound && head35::locked(z, 0.42) && self.bound_ready(left, right) {
            head35::BOUNDED.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            return Ok(Some(json!({"answer":if z<0.{"No"}else{"Sí"},"actions":[],
                "diagnostic_only":true,"symmetric":true,"cosine":c,"beto":fs[1],
                "spanish":es,"albert":al,"attempted":false,"fallback":false,
                "translation_bound":true,"margin_min":z-0.420001,"margin_max":z+0.420001})));
        }
        let translated = if attempt {
            (|| -> Result<f32> {
                let (a, b) = eco::watch(&eco::TRANSLATE_US, || {
                    self.translator()?.both(left, right, &[])
                })?;
                let [x, y] = eco::watch(&eco::ENGLISH_US, || self.paired(&a, &b))?;
                Ok((x + y) * 0.5)
            })()
            .ok()
        } else {
            None
        };
        let margin = z + 0.105 * f64::from(translated.unwrap_or(0.).clamp(-4., 4.));
        let neg = [Some(fs[1]), es, al]
            .into_iter()
            .flatten()
            .filter(|v| *v < -1.)
            .count();
        Ok(Some(
            json!({"answer":if margin>=0.{"Sí"}else{"No"},"actions":[],"diagnostic_only":true,
            "symmetric":true,"semantic":light,"cosine":c,"margin":margin,"beto":fs[1],"spanish":es,"albert":al,
            "negative_votes":neg,"attempted":attempt,"translated":translated,"fallback":attempt && translated.is_none()}),
        ))
    }

    /// Studio only. Preserve the public bilingual CLI and its review_facts policy.
    pub(crate) fn panel(&mut self, a: &str, b: &str, flagged: bool) -> Result<Value> {
        if [a, b].iter().any(|s| s.trim().is_empty() || s.len() > 4096) {
            return Err("invalid text".into());
        }
        if a == b {
            let d = self.score(a, b)?;
            return Ok(json!({"answer":"Sí","direct":d,"actions":[],"exact":true}));
        }
        if self.beto.is_none() {
            self.beto = Some(Expert::load(self.root, "beto")?);
        }
        let beto = self.beto.as_ref().ok_or("beto")?;

        // Limit the one-model shortcut to longer unflagged input. The
        // second Spanish vote is mandatory for resolving any fact alert.
        let short = a
            .split_whitespace()
            .count()
            .min(b.split_whitespace().count())
            < 8;
        let enabled = self.root.join("e5-model_quantized.onnx").try_exists()?;
        let use_semantics = a
            .split_whitespace()
            .count()
            .min(b.split_whitespace().count())
            >= 5;
        // In this branch both first votes are mandatory. Do not speculate
        // on a pair model when the semantic route may skip it.
        let need_cos = enabled && (use_semantics || flagged);
        if need_cos && self.similarity.is_none() {
            self.similarity = Some(Similarity::load(self.root)?);
        }
        let cos_job = || -> Result<Option<f32>> {
            if need_cos {
                self.similarity.as_ref().ok_or("similarity")?.cosine(a, b)
            } else {
                Ok(None)
            }
        };
        let mut early_reverse = None;
        let mut scheduled = None;
        let (b1, direct, cos) = if short && !use_semantics {
            let (pair, tok) = self.pair_parts()?;
            let pipeline = self.last_panel && eco::balanced() && !need_cos && !flagged
                && self.albert.is_some() && overlap_candidate(a, b)
                && !std::env::var_os("DEM_NX_V38_SERIAL_PANEL").is_some_and(|v| v == "1");
            let (v,u) = if let Some(al) = self.albert.as_ref().filter(|_| {
                eco::balanced() && !need_cos && !flagged
                && !std::env::var_os("DEM_NX_V39_SERIAL_PANEL").is_some_and(|v|v=="1")
            }) {
                use panel39::Vote::*;
                let votes=panel39::run(pipeline, |vote|match vote{
                    Direct=>Self::score_pair(pair,tok,a,b),
                    Beto=>beto.score(a,b),
                    Back=>Self::score_pair(pair,tok,b,a),
                    BetoBack=>beto.score(b,a),
                    Albert=>al.score(a,b),
                    AlbertBack=>al.score(b,a),
                })?;
                scheduled=votes.rest;
                (votes.beto,votes.direct)
            }else{
                eco::watch(&eco::DIRECT_US, || {
                let direct = || alongside(|| beto.score(a, b), || Self::score_pair(pair, tok, a, b));
                if pipeline {
                    eco::trio();
                    let (front, back) = alongside(direct, || Ok(Self::score_pair(pair, tok, b, a).ok()))?;
                    early_reverse = back;
                    Ok(front)
                } else {
                    direct()
                }
                })?
            };
            (v, Some(u), cos_job()?)
        } else if need_cos && eco::width() >= 3 {
            // Two independent E5 encodings plus one mandatory Spanish vote.
            eco::trio();
            let (cos, v) = alongside(cos_job, || beto.score(a, b))?;
            (v, None, cos)
        } else {
            (beto.score(a, b)?, None, cos_job()?)
        };
        let mut verify = false;
        let mut lexical = None;
        if let Some(c) = cos.filter(|_| use_semantics) {
            let route = crate::calibration25::route(a, b, c, b1);
            lexical = Some(route.overlap);
            verify = route.panel;
            let g = route.score;
            let dissent = (g > 0.) != (b1 > 0.);
            // No positive shortcut on unresolved names, numbers or literals.
            // For a short, unflagged statement, let a positive Spanish reading
            // challenge a marginal negative distance prediction. Use the panel
            // for the challenge, never turn it directly into an affirmative.
            if !flagged && !route.broad && g < 0. && g > -1.65 && c >= 0.92 && b1 > 0.15 {
                verify = true;
            }
            let clear = (!flagged
                && (!dissent || g.abs() >= if route.broad { 0.25 } else { 0.40 }))
                || (g < -0.8 && b1 < -1.);
            if !verify && clear {
                return Ok(json!({"answer":if g<0.{"No"}else{"Sí"},"semantic":true,
                    "initial_beto":b1,"broad":route.broad,"cosine":c,"overlap":route.overlap,"margin":g,"beto":b1,
                    "negative_votes":if g< -0.8&&b1< -1.{2}else{0},
                    "actions":[],"diagnostic_only":true}));
            }
            if dissent {
                verify = true;
            }
        }
        if !verify && !short && !flagged && b1.abs() >= 4.0 {
            return Ok(
                json!({"answer":if b1<0.{"No"}else{"Sí"},"beto":b1,"single":true,"diagnostic_only":true,"actions":[]}),
            );
        }
        let d = match direct {
            Some(d) => d,
            None => self.score(a, b)?,
        };
        let min_direct = if short || flagged { 2.5 } else { 1.5 };
        // Two strong independent votes save four further evaluations.
        let fast = panel39::strong(d,b1,min_direct);
        if short && !need_cos && !flagged {
            self.last_panel = !fast;
        }
        let (es, bs, als) = if fast {
            if early_reverse.is_some() {
                eco::UNUSED_REVERSE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            }
            (d, b1, None)
        } else {
            if self.albert.is_none() {
                self.albert = Some(Expert::load(self.root, "albert")?);
            }
            let al = self.albert.as_ref().ok_or("albert")?;
            let ((es2, bs2), [l, r]) = if let Some(votes)=scheduled { votes }else{ eco::watch(&eco::PANEL_US, || {
                // Only reuse the speculative reverse when the original rule
                // requires the full panel. All mandatory votes still count.
                if let Some(rev) = early_reverse {
                    eco::EARLY_REVERSE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    eco::BALANCED.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    let (both, bs) = if eco::balanced() {
                        eco::trio();
                        alongside(
                            || alongside(|| al.score(a, b), || al.score(b, a)),
                            || beto.score(b, a),
                        )?
                    } else {
                        (alongside(|| al.score(a, b), || al.score(b, a))?, beto.score(b, a)?)
                    };
                    return Ok(((rev, bs), [both.0, both.1]));
                }
                let inverse = || alongside(|| self.score(b, a), || beto.score(b, a));
                if eco::balanced() {
                    // All four remaining votes are mandatory here. Overlap
                    // the two heavy ALBETO passes. Run the two lighter
                    // integer models in sequence in the third lane.
                    eco::trio();
                    eco::BALANCED.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    let ((fwd, rev), back) = alongside(
                        || alongside(|| al.score(a, b), || al.score(b, a)),
                        || Ok((self.score(b, a)?, beto.score(b, a)?)),
                    )?;
                    Ok((back, [fwd, rev]))
                } else if eco::width() >= 3 {
                    eco::trio();
                    alongside(inverse, || Ok([al.score(a, b)?, al.score(b, a)?]))
                } else {
                    Ok((
                        inverse()?,
                        Self::both_orders(&al.session, &al.tokenizer, a, b)?,
                    ))
                }
            })? };
            ((d + es2) * 0.5, (b1 + bs2) * 0.5, Some((l + r) * 0.5))
        };
        // Approximate weights from development, not calibrated probabilities.
        let z = if let Some(al) = als {
            0.20 * es + 0.28 * bs + 0.36 * al - 0.22
        } else {
            0.20 * es + 0.28 * bs - 0.10
        };
        let attempt = !fast && (z.abs() < 0.65 || (short && (es.abs() < 1.5 || d.abs() < 1.5)));
        // For short plain-text pairs without a review or calibration,
        // the clipped English vote lies in [-0.64,+0.64]. Return a range,
        // never invent a translation score or attribute a vote to English.
        if attempt
            && !flagged
            && !use_semantics
            && cos.is_none()
            && head35::locked(f64::from(z), 0.64)
            && self.bound_ready(a, b)
        {
            head35::BOUNDED.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            return Ok(json!({"direct":d,"initial_beto":b1,"beto":bs,"albert":als,
                "spanish":es,"answer":if z<0.{"No"}else{"Sí"},"attempted":false,
                "fallback":false,"translation_bound":true,"margin_min":z-0.640001,
                "margin_max":z+0.640001,"actions":[],"diagnostic_only":true}));
        }
        let translated = if attempt {
            (|| -> Result<f32> {
                let (x, y) = eco::watch(&eco::TRANSLATE_US, || self.translator()?.both(a, b, &[]))?;
                let [l, r] = eco::watch(&eco::ENGLISH_US, || self.paired(&x, &y))?;
                Ok((l + r) * 0.5)
            })()
            .ok()
        } else {
            None
        };
        // Limit a translation's contribution to 0.64 logit units.
        let margin = z + 0.16 * translated.unwrap_or(0.).clamp(-4., 4.);
        let negative_votes = [Some(es), Some(bs), als]
            .into_iter()
            .flatten()
            .filter(|v| *v < -1.0)
            .count();
        Ok(
            json!({"direct":d,"initial_beto":b1,"beto":bs,"albert":als,"spanish":es,"margin":margin,
            "cosine":cos,"overlap":lexical,"fast":fast,"negative_votes":negative_votes,"attempted":attempt,
            "translated":translated,"fallback":attempt && translated.is_none(),
            "answer":if margin<0. {"No"}else{"Sí"},"actions":[],"diagnostic_only":true}),
        )
    }

    // A translation alone is insufficient. Check both original directions,
    // preserve the shared name and require exact agreement on translated names.
    pub(super) fn translated_names(&mut self, a: &str, b: &str) -> bool {
        fn keys(s: &str) -> std::collections::BTreeSet<String> {
            s.split(|c: char| !c.is_alphabetic())
                .filter(|w| !w.is_empty())
                .skip(1)
                .filter(|w| w.starts_with(char::is_uppercase) && w.chars().count() > 2)
                .map(str::to_lowercase)
                .collect()
        }
        if [a, b].iter().any(|s| {
            s.contains(['`', '/', '@', '#', '=', 'ñ', 'Ñ']) || s.split_whitespace().count() < 8
        }) {
            return false;
        }
        let left = keys(a);
        let right = keys(b);
        if left.intersection(&right).next().is_none() {
            return false;
        }
        let Ok((x, y)) = self.translator().and_then(|mt| mt.both(a, b, &[])) else {
            return false;
        };
        let l = keys(&x);
        if l.len() < 2 || l != keys(&y) {
            return false;
        }
        if !left.intersection(&right).any(|k| l.contains(k)) {
            return false;
        }
        matches!(self.paired(&x,&y),Ok([s,t]) if s>1.0 && t>1.0)
    }

    fn bound_ready(&self, a: &str, b: &str) -> bool {
        // Do not suppress an unavailable model, tokenization failure, fact
        // review, protected marker or the first verification on a cold load.
        !head35::reference()
            && head35::plain(a, b)
            && self
                .mt
                .as_ref()
                .is_some_and(|mt| mt.ids(a).is_ok() && mt.ids(b).is_ok())
    }

    /// Only loads the verified translator. No input or synthetic inference.
    pub fn prepare_language(&mut self) -> Result<()> {
        self.translator().map(|_|())
    }
    fn translator(&mut self) -> Result<&Translation> {
        if self.mt.is_none() {
            self.mt = Some(Translation::load(self.root)?)
        }
        self.mt.as_ref().ok_or_else(|| "translation".into())
    }
    fn request(&mut self, v: Value) -> Result<Value> {
        let start = Instant::now();
        let field = |k: &str| {
            v[k].as_str()
                .filter(|s| !s.trim().is_empty() && s.len() <= 4096)
                .ok_or("string required")
        };
        let lang = field("language")?;
        if !matches!(lang, "es" | "en") {
            return Err("language".into());
        }
        let mut keep: Vec<String> = if v.get("keep").is_some() {
            serde_json::from_value(v["keep"].clone())?
        } else {
            vec![]
        };
        if keep.len() > 64 || keep.iter().any(|k| k.is_empty() || k.len() > 128) {
            return Err("keep".into());
        }
        keep.sort_by_key(|s| std::cmp::Reverse(s.len()));
        if v["mode"] == "translate" {
            let text = field("text")?;
            let t = if lang == "es" {
                if reserved(text) {
                    return Err("reserved marker".into());
                }
                self.translator()?.translate(text, &keep)?
            } else {
                text.into()
            };
            return Ok(json!({"english":t,"language":lang,"diagnostic_only":true,"actions":[]}));
        }
        if v.get("mode").is_some() && v["mode"] != "selective" && v["mode"] != "direct" {
            return Err("mode".into());
        }
        let (a, b) = (field("a")?, field("b")?);
        let d = self.score(a, b)?;
        let direct_ms = start.elapsed().as_secs_f64() * 1000.;
        // Recheck only uncertain Spanish pairs. Retain both signed margins for auditing.
        let reverse = if lang == "es" && v["mode"] != "direct" && d.abs() < 2.5 {
            Some(self.score(b, a)?)
        } else {
            None
        };
        let attempt =
            reverse.is_some_and(|r| d.abs() < 1.5 || r.abs() < 1.5 || (d < 0.) != (r < 0.));
        let e = if attempt {
            (move |this: &mut Self| -> Result<f32> {
                let (x, y) = this.translator()?.both(a, b, &keep)?;
                this.score(&x, &y)
            })(self)
            .ok()
        } else {
            None
        };
        let es = reverse.map_or(d, |r| (d + r) * 0.5);
        let margin = e.map_or(if attempt { d } else { es }, |m| (m + es) * 0.5);
        let ans = if margin < 0. {
            "No"
        } else if lang == "es" {
            "Sí"
        } else {
            "Yes"
        };
        Ok(
            json!({"answer":ans,"direct":d,"reverse":reverse,"attempted":attempt,"translated":e,"fallback":attempt&&e.is_none(),"margin":margin,"direct_ms":direct_ms,"ms":start.elapsed().as_secs_f64()*1000.,"actions":[],"diagnostic_only":true}),
        )
    }
}
pub(super) fn run(root: &Path) -> Result<()> {
    let mut engine = Local::open(root)?;
    let mut input = io::stdin().lock();
    let mut out = io::stdout().lock();
    loop {
        let mut line = Vec::new();
        let n = (&mut input)
            .take((LIMIT + 1) as u64)
            .read_until(b'\n', &mut line)?;
        if n == 0 {
            break;
        }
        if n > LIMIT {
            return Err("request too long".into());
        }
        let result=serde_json::from_slice::<Value>(&line).ok()
            .and_then(|v| engine.infer(v).ok())
            .unwrap_or_else(||json!({"error":"invalid request or inference failure","answer":null,"actions":[]}));
        writeln!(out, "{result}")?;
        out.flush()?;
    }
    Ok(())
}
pub(super) fn review(v: &Value, result: &mut Value) -> Result<()> {
    if v.get("review_facts").is_none() || v["review_facts"] == false {
        return Ok(());
    }
    if v["review_facts"] != true {
        return Err("review_facts".into());
    }
    let a = v["a"].as_str().ok_or("a")?.nfc().collect::<String>();
    let b = v["b"].as_str().ok_or("b")?.nfc().collect::<String>();
    let mut why = Vec::new();
    type Rules = Vec<(&'static str, Regex)>;
    static RULES: std::sync::OnceLock<std::result::Result<Rules, regex::Error>> =
        std::sync::OnceLock::new();
    let rules = RULES.get_or_init(|| {
        [
            ("quantity", r"[+−-]?\d+(?:[.,:]\d+)*%?"),
            ("name", r"\b\p{Lu}\p{L}*\b"),
            (
                "literal",
                r"`[^`]+`|https?://\S+|(?:[.~]?/|--)[\w./-]+|\b\w+\.\w+\b",
            ),
        ]
        .into_iter()
        .map(|(key, rule)| Regex::new(rule).map(|re| (key, re)))
        .collect()
    });
    for &(name, ref re) in rules.as_ref().map_err(|_| "invalid review pattern")? {
        let values = |s: &str| {
            let mut xs = re
                .find_iter(s)
                .filter(|m| {
                    name != "name" || m.start() != 0 || m.as_str().chars().all(char::is_uppercase)
                })
                .map(|m| m.as_str().to_owned())
                .collect::<Vec<_>>();
            xs.sort();
            xs
        };
        if values(&a) != values(&b) {
            why.push(name);
        }
    }
    if let Some(keep) = v["keep"].as_array() {
        for x in keep {
            let k = x.as_str().ok_or("literal")?;
            if a.matches(k).count() != b.matches(k).count() {
                why.push("literal");
                break;
            }
        }
    }
    result["requires_review"] = json!(!why.is_empty());
    if !why.is_empty() {
        result["unverified_answer"] = result["answer"].clone();
        result["answer"] = Value::Null;
    }
    result["review_reasons"] = json!(why);
    Ok(())
}

#[cfg(test)]
mod nx30_tests {
    use super::*;
    #[test]
    fn reserved_marker_matches_translation() {
        for s in ["ZXQ0XZ", "texto zxq", "ZxQ9"] {
            assert!(reserved(s));
        }
        assert!(!reserved("pieza ZX-1"));
    }
    #[test]
    fn deferred_does_not_require_an_unrelated_model() {
        let mut m = Local::deferred(Path::new("/nonexistent-v33"));
        assert!(m.resident_models().is_empty());
        assert_eq!(
            m.infer(json!({"mode":"translate","language":"en","text":"red"}))
                .unwrap()["english"],
            "red"
        );
        assert!(m.load_comparator().is_err());
        assert!(m.resident_models().is_empty());
    }
    #[test]
    fn paired_work_preserves_errors_and_order() {
        assert_eq!(alongside(|| Ok(1), || Ok(2)).unwrap(), (1, 2));
        assert!(alongside(|| Err::<(), _>("bad".into()), || Ok(2)).is_err());
        assert!(alongside(|| Ok(1), || Err::<(), _>("bad".into())).is_err());
    }
}
