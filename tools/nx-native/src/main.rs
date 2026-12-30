#![recursion_limit = "256"]
// Pull the library build script native link metadata into the standalone CLI too.
use dem_nx_native as _;
include!("shared.rs");
use regex::RegexSet;
use std::{env, path::PathBuf};
unsafe extern "C" {
    fn nx_embed(s: *mut c_void, tokens: *const u32, length: usize, embedding: *mut f32) -> c_int;
}
const MODEL_SHA: &str = "f80102d3f2a1229f387d3c81909990d8945513e347b0eab049f7de3c6f98c193";
const TOKENIZER_SHA: &str = "0b44a9d7b51c3c62626640cda0e2c2f70fdacdc25bbbd68038369d14ebdf4c39";
impl Session {
    fn embed(&mut self, ids: &[u32]) -> Result<[f32; 384]> {
        let mut out = [0f32; 384];
        if unsafe { nx_embed(self.0.as_ptr(), ids.as_ptr(), ids.len(), out.as_mut_ptr()) } != 1 {
            return Err("ORT inference failed".into());
        }
        Ok(out)
    }
}
struct Head {
    coef: Vec<f64>,
    bias: f64,
    cal: [f64; 2],
}
impl Head {
    fn read(path: &Path) -> Result<Self> {
        let d: Value = serde_json::from_reader(File::open(path)?.take(65537))?;
        if d["schema"] != 1
            || d["qualified"] != false
            || d["model_sha256"] != MODEL_SHA
            || d["tokenizer_sha256"] != TOKENIZER_SHA
        {
            return Err("invalid shadow head identity".into());
        }
        fn floats(v: &Value, n: usize) -> Result<Vec<f64>> {
            let a = v.as_array().ok_or("not an array")?;
            if a.len() != n {
                return Err("invalid head shape".into());
            }
            a.iter()
                .map(|x| {
                    x.as_f64()
                        .filter(|x| x.is_finite())
                        .ok_or_else(|| "nonfinite head".into())
                })
                .collect()
        }
        let coef = floats(&d["coef"], 384)?;
        let c = floats(&d["calibration"], 2)?;
        let bias = d["intercept"]
            .as_f64()
            .filter(|x| x.is_finite())
            .ok_or("invalid bias")?;
        Ok(Self {
            coef,
            bias,
            cal: [c[0], c[1]],
        })
    }
    fn p(&self, emb: &[f32; 384]) -> Result<f64> {
        let logit = self
            .coef
            .iter()
            .zip(emb)
            .map(|(a, b)| a * f64::from(*b))
            .sum::<f64>()
            + self.bias;
        let score = self.cal[0] * logit + self.cal[1];
        if !score.is_finite() {
            return Err("nonfinite logit".into());
        }
        Ok(1. / (1. + (-score.clamp(-80., 80.)).exp()))
    }
}
struct Engine {
    tok: Tokenizer,
    session: Session,
    head: Head,
    gate: RegexSet,
}
impl Engine {
    fn new(assets: &Path, head: &Path, threads: i32) -> Result<Self> {
        let graph = assets.join("model_quantized.onnx");
        let tokenizer = assets.join("tokenizer.json");
        check_sha(&graph, MODEL_SHA)?;
        check_sha(&tokenizer, TOKENIZER_SHA)?;
        let mut tok = Tokenizer::from_file(&tokenizer)?;
        // Never silently truncate; reject at 128 like the Python shadow.
        tok.with_truncation(None)?;
        tok.with_padding(None);
        let patterns: Vec<String> = serde_json::from_str(include_str!("context.json"))?;
        let gate = regex::RegexSetBuilder::new(patterns)
            .case_insensitive(true)
            .build()?;
        Ok(Self {
            tok,
            session: Session::new(&graph, threads)?,
            head: Head::read(head)?,
            gate,
        })
    }
    fn query(&mut self, request: &Value, debug: bool) -> Result<Value> {
        let query = request
            .get("state")
            .and_then(Value::as_str)
            .ok_or("invalid state")?;
        if query.trim().is_empty() || query.chars().count() > 2048 {
            return Err("invalid task".into());
        }
        let e = self.tok.encode(format!("query: {query}"), true)?;
        let ids = e.get_ids();
        if ids.len() >= 128 {
            return Ok(json!({"truncated":true,"diagnostic_only":true,"answers":{}}));
        }
        let embedding = self.session.embed(ids)?;
        let p = self.head.p(&embedding)?;
        let normalized = query.nfkc().collect::<String>();
        let veto = self
            .gate
            .is_match(normalized.trim().trim_start_matches(['¿', '¡']));
        let mut response = json!({"truncated":true,"diagnostic_only":true,"context_veto":veto,"answers":{"route":{"type":"choice","choice":if p>=0.5{"routine"}else{"deep"},"probabilities":{"routine":p,"deep":1.-p}}}});
        if debug {
            response["embedding"] = json!(embedding.as_slice());
            response["token_ids"] = json!(ids);
        }
        Ok(response)
    }
}
fn main() -> Result<()> {
    let a: Vec<String> = env::args().collect();
    if a.len() == 3 && a[1] == "bilingual" {
        return bilingual::run(Path::new(&a[2]));
    }
    if !(a.len() == 5 || a.len() == 6) {
        return Err("usage: dem-nx-native ASSETS HEAD THREADS jsonl|http [PORT|embeddings]".into());
    }
    let mut engine = Engine::new(&PathBuf::from(&a[1]), &PathBuf::from(&a[2]), a[3].parse()?)?;
    match a[4].as_str() {
        "jsonl" => {
            let debug = a.get(5).is_some_and(|s| s == "embeddings");
            if a.len() == 6 && !debug {
                return Err("invalid jsonl option".into());
            }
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
                    return Err("oversize input".into());
                }
                let r = serde_json::from_slice::<Value>(&line)
                    .map_err(|e| e.into())
                    .and_then(|v| engine.query(&v, debug));
                writeln!(out,"{}",r.unwrap_or_else(|_|json!({"truncated":true,"diagnostic_only":true,"answers":{},"error":"invalid diagnostic request"})))?;
                out.flush()?;
            }
        }
        "http" => {
            let port: u16 = a.get(5).ok_or("port required")?.parse()?;
            if port == 0 {
                return Err("invalid port".into());
            }
            let server = tiny_http::Server::http(("127.0.0.1", port))?;
            for mut request in server.incoming_requests() {
                if request.method() != &tiny_http::Method::Post
                    || request.url() != "/v1/systemone"
                    || !request.body_length().is_some_and(|n| n > 0 && n <= LIMIT)
                {
                    request.respond(tiny_http::Response::empty(400))?;
                    continue;
                }
                let mut bytes = Vec::new();
                let response = if request
                    .as_reader()
                    .take((LIMIT + 1) as u64)
                    .read_to_end(&mut bytes)
                    .is_ok()
                    && bytes.len() <= LIMIT
                {
                    serde_json::from_slice::<Value>(&bytes)
                        .map_err(|e| e.into())
                        .and_then(|v| engine.query(&v, false))
                } else {
                    Err("invalid body".into())
                };
                match response {
                    Ok(v) => {
                        let header =
                            tiny_http::Header::from_bytes("Content-Type", "application/json")
                                .unwrap();
                        let _ = request.respond(
                            tiny_http::Response::from_string(v.to_string()).with_header(header),
                        );
                    }
                    Err(_) => {
                        let _ = request.respond(tiny_http::Response::empty(400));
                    }
                }
            }
        }
        _ => return Err("invalid mode".into()),
    }
    Ok(())
}
