//! Local-only explicit candidate comparison. Synthetic evidence never ranks real models.
use anyhow::{ensure, Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    io::Read,
    path::Path,
};
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Comparison {
    catalog: Value,
    candidates: Vec<String>,
    #[serde(default)]
    fixture: Option<Fixture>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Fixture {
    provenance: String,
    deadline_ms: u64,
    suite: Vec<Case>,
    records: Vec<Record>,
}
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Case {
    id: String,
    language: Language,
    task_sha256: String,
}
#[derive(Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum Language {
    Es,
    En,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Record {
    model_id: String,
    cases: Vec<Attempt>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Attempt {
    case_id: String,
    status: Status,
    elapsed_ms: u64,
}
#[derive(Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
enum Status {
    Correct,
    Wrong,
    Failure,
    Timeout,
}
#[derive(Serialize)]
struct Score {
    model_id: String,
    correct: usize,
    total: usize,
    es_correct: usize,
    es_total: usize,
    en_correct: usize,
    en_total: usize,
    p95_ms: u64,
    preliminary_quality_floor: bool,
}
fn score(f: &Fixture, r: &Record, s: &BTreeMap<&str, &Case>) -> Result<Score> {
    ensure!(r.cases.len() == s.len(), "Conjuntos distintos");
    let mut seen = BTreeSet::new();
    let (mut es, mut en, mut ec, mut nc) = (0, 0, 0, 0);
    let mut times = vec![];
    for a in &r.cases {
        ensure!(seen.insert(a.case_id.as_str()), "Caso duplicado");
        let c = s
            .get(a.case_id.as_str())
            .context("Caso fuera del conjunto")?;
        ensure!(
            a.elapsed_ms > 0
                && a.elapsed_ms <= f.deadline_ms
                && (a.status != Status::Timeout || a.elapsed_ms == f.deadline_ms),
            "Latencia inválida"
        );
        let correct = usize::from(a.status == Status::Correct);
        match c.language {
            Language::Es => {
                es += 1;
                ec += correct
            }
            Language::En => {
                en += 1;
                nc += correct
            }
        }
        times.push(a.elapsed_ms)
    }
    times.sort_unstable();
    Ok(Score {
        model_id: r.model_id.clone(),
        correct: ec + nc,
        total: es + en,
        es_correct: ec,
        es_total: es,
        en_correct: nc,
        en_total: en,
        p95_ms: times[(95 * times.len()).div_ceil(100) - 1],
        preliminary_quality_floor: es >= 16 && en >= 16 && 10 * ec >= 9 * es && 10 * nc >= 9 * en,
    })
}
fn compare(c: Comparison) -> Result<Value> {
    ensure!(c.candidates.len() <= 32, "Demasiados candidatos");
    let (mut requested, mut eligible, mut rejected) =
        (BTreeSet::new(), BTreeSet::new(), BTreeSet::new());
    for id in &c.candidates {
        ensure!(
            crate::gateway::valid_free_id(id) && requested.insert(id.as_str()),
            "ID :free inválido o duplicado"
        );
        if crate::gateway::catalog_model(&c.catalog, id).is_some() {
            eligible.insert(id.as_str());
        } else {
            rejected.insert(id.as_str());
        }
    }
    let mut scores = vec![];
    let mut sha = None;
    if let Some(f) = c.fixture {
        ensure!(
            f.provenance == "synthetic",
            "No hay evidencia real autorizada"
        );
        ensure!(
            !f.suite.is_empty()
                && f.suite.len() <= 512
                && (1..=120000).contains(&f.deadline_ms)
                && f.records.len() <= 32,
            "Conjunto inválido"
        );
        let mut s = BTreeMap::new();
        for x in &f.suite {
            ensure!(
                !x.id.is_empty()
                    && x.id.len() <= 128
                    && x.id
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
                    && x.task_sha256.len() == 64
                    && x.task_sha256.bytes().all(|b| b.is_ascii_hexdigit())
                    && s.insert(x.id.as_str(), x).is_none(),
                "Caso inválido"
            )
        }
        sha = Some(format!(
            "{:x}",
            Sha256::digest(serde_json::to_vec(&(
                f.deadline_ms,
                s.values().collect::<Vec<_>>()
            ))?)
        ));
        let mut seen = BTreeSet::new();
        for r in &f.records {
            ensure!(
                r.model_id.starts_with("synthetic/")
                    && eligible.contains(r.model_id.as_str())
                    && seen.insert(r.model_id.as_str()),
                "Resultado sintético no atribuible"
            );
            scores.push(score(&f, r, &s)?)
        }
        scores.sort_by(|a, b| {
            b.preliminary_quality_floor
                .cmp(&a.preliminary_quality_floor)
                .then_with(|| b.correct.cmp(&a.correct))
                .then_with(|| a.p95_ms.cmp(&b.p95_ms))
                .then_with(|| a.model_id.cmp(&b.model_id))
        })
    }
    Ok(
        json!({"scope":"offline catalog snapshot; unverified until live catalog recheck","eligible_candidates":eligible,"rejected_candidates":rejected,"synthetic_suite_sha256":sha,"synthetic_scores":scores,"automatic_selection":false,"selected_model":Value::Null,"external_requests":0}),
    )
}
pub fn compare_file(path: &Path) -> Result<Value> {
    let mut f = std::fs::File::open(path)?;
    ensure!(f.metadata()?.is_file(), "Se necesita archivo regular");
    let mut b = vec![];
    (&mut f).take(8 * 1024 * 1024 + 1).read_to_end(&mut b)?;
    ensure!(b.len() <= 8 * 1024 * 1024, "Archivo demasiado grande");
    compare(serde_json::from_slice(&b)?)
}
#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> Value {
        serde_json::from_str(include_str!("../tests/gateway_candidates_fixture.json")).unwrap()
    }
    fn run(v: Value) -> Result<Value> {
        compare(serde_json::from_value(v)?)
    }
    #[test]
    fn quality_before_speed() {
        let r = run(fixture()).unwrap();
        assert_eq!(r["synthetic_scores"][0]["model_id"], "synthetic/c:free");
        assert_eq!(r["synthetic_scores"][2]["preliminary_quality_floor"], false);
        assert_eq!(r["selected_model"], Value::Null)
    }
    #[test]
    fn reject_claimed_real() {
        let mut f = fixture();
        f["fixture"]["provenance"] = json!("measured");
        assert!(run(f).is_err())
    }
    #[test]
    fn no_duplicate_case() {
        let mut f = fixture();
        f["fixture"]["records"][0]["cases"][0]["case_id"] = json!("case-01");
        assert!(run(f).is_err())
    }
    #[test]
    fn private_context_rejected() {
        let mut f = fixture();
        f["project_context"] = json!("MARKER");
        assert!(run(f).is_err())
    }
    #[test]
    fn timeout_counts() {
        let mut f = fixture();
        f["fixture"]["records"][2]["cases"][0]["status"] = json!("timeout");
        assert!(run(f.clone()).is_err());
        f["fixture"]["records"][2]["cases"][0]["elapsed_ms"] = json!(1000);
        let r = run(f).unwrap();
        assert_eq!(r["synthetic_scores"][1]["correct"], 31);
        assert_eq!(r["synthetic_scores"][1]["total"], 32)
    }
    #[test]
    fn paid_catalog_excluded() {
        let mut f = fixture();
        f.as_object_mut().unwrap().remove("fixture");
        f["catalog"]["data"][1]["pricing"]["request"] = json!("0.01");
        let r = run(f).unwrap();
        assert_eq!(r["rejected_candidates"], json!(["synthetic/b:free"]));
        assert_eq!(r["synthetic_scores"], json!([]));
    }
    #[test]
    fn suite_identity() {
        let mut f = fixture();
        let a = run(f.clone()).unwrap()["synthetic_suite_sha256"].clone();
        f["fixture"]["suite"].as_array_mut().unwrap().reverse();
        assert_eq!(run(f.clone()).unwrap()["synthetic_suite_sha256"], a);
        f["fixture"]["suite"][0]["task_sha256"] = json!("f".repeat(64));
        assert_ne!(run(f).unwrap()["synthetic_suite_sha256"], a);
    }
}
