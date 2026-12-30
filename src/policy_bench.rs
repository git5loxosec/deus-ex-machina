//! Whole-policy evidence: same task fixtures, all attempts, independent outcome
//! and resource coverage. No live inference or automatic promotion.
use anyhow::{ensure, Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    io::Read,
    path::Path,
};

const MAX_FILE: u64 = 8 * 1024 * 1024;
const MAX_CASES: usize = 512;
const MAX_ATTEMPTS: usize = 8;
const MAX_VALUE: u64 = 1_000_000_000_000;
const MAX_DEADLINE_MS: u64 = 600_000;
const MIN_PER_LANGUAGE: usize = 16;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Fixture {
    provenance: String,
    suite: Vec<Case>,
    baseline: Policy,
    candidate: Policy,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Case {
    id: String,
    language: Language,
    task_sha256: String,
    acceptance_sha256: String,
    deadline_ms: u64,
}
#[derive(Deserialize, Serialize, Clone, Copy)]
#[serde(rename_all = "lowercase")]
enum Language {
    Es,
    En,
}
impl Language {
    fn ix(self) -> usize {
        match self {
            Self::Es => 0,
            Self::En => 1,
        }
    }
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Policy {
    id: String,
    revision_sha256: String,
    cases: Vec<Record>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Record {
    case_id: String,
    // An empty vector is an explicit not-attempted case, not a removed case.
    attempts: Vec<Attempt>,
    // End-to-end metrics include setup, retries, fallback and verification.
    wall_ms: Option<u64>,
    cpu_ms: Option<u64>,
    peak_rss_kib: Option<u64>,
    energy_millijoules: Option<u64>,
    battery_delta_millipct: Option<i64>,
    battery_peak_millicelsius: Option<i64>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Attempt {
    status: Status,
    verification: Verification,
    critical_error: Critical,
    confidence_bps: Option<u16>,
    // None means that the provider is not recorded, not zero provider calls.
    provider: Option<String>,
    model_calls: Option<u64>,
    input_tokens: Option<u64>,
    output_tokens: Option<u64>,
}
#[derive(Deserialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
enum Status {
    Completed,
    Partial,
    Failed,
    Wrong,
    Timeout,
}
#[derive(Deserialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
enum Verification {
    Passed,
    Failed,
    Missing,
}
#[derive(Deserialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
enum Critical {
    None,
    Observed,
    Unknown,
}

fn verified(a: &Attempt) -> bool {
    a.status == Status::Completed && a.verification == Verification::Passed
}
fn safe_verified(a: &Attempt) -> bool {
    verified(a) && a.critical_error == Critical::None
}
fn first(r: &Record) -> bool {
    r.attempts.first().is_some_and(safe_verified)
}
fn eventual(r: &Record) -> bool {
    r.attempts.last().is_some_and(safe_verified)
        && r.attempts
            .iter()
            .all(|a| a.critical_error == Critical::None)
}
fn hash(s: &str) -> bool {
    s.len() == 64
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}
fn id(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 128
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_.:/".contains(&b))
}
fn synthetic_id(s: &str) -> bool {
    id(s) && s.starts_with("synthetic/") && s.len() > 10
}
fn bounded(v: Option<u64>) -> bool {
    v.is_none_or(|n| n <= MAX_VALUE)
}

fn validate_record(r: &Record, c: &Case) -> Result<()> {
    ensure!(
        r.attempts.len() <= MAX_ATTEMPTS,
        "Too many attempts: {}",
        c.id
    );
    ensure!(
        r.wall_ms.is_none_or(|v| v > 0 && v <= c.deadline_ms),
        "Invalid end-to-end time: {}",
        c.id
    );
    ensure!(
        [r.cpu_ms, r.peak_rss_kib, r.energy_millijoules]
            .into_iter()
            .all(bounded)
            && r.battery_delta_millipct
                .is_none_or(|v| (-100_000..=100_000).contains(&v))
            && r.battery_peak_millicelsius
                .is_none_or(|v| (-50_000..=150_000).contains(&v)),
        "Invalid resource measurement: {}",
        c.id
    );
    if r.attempts.is_empty() {
        ensure!(
            r.wall_ms.is_none()
                && r.cpu_ms.is_none()
                && r.peak_rss_kib.is_none()
                && r.energy_millijoules.is_none()
                && r.battery_delta_millipct.is_none()
                && r.battery_peak_millicelsius.is_none(),
            "Unexecuted case has measurements"
        );
    }
    for (i, a) in r.attempts.iter().enumerate() {
        ensure!(
            a.verification != Verification::Passed || a.status == Status::Completed,
            "Partial/non-completed attempt cannot pass acceptance: {}",
            c.id
        );
        ensure!(
            a.confidence_bps.is_none_or(|v| v <= 10_000)
                && a.provider.as_deref().is_none_or(synthetic_id)
                && [a.model_calls, a.input_tokens, a.output_tokens]
                    .into_iter()
                    .all(bounded),
            "Invalid synthetic attempt evidence: {}",
            c.id
        );
        // A completed terminal attempt should not be quietly superseded by a
        // later attempt. A completed but unverified attempt may be repaired.
        ensure!(
            !verified(a) || i + 1 == r.attempts.len(),
            "Attempt after verified outcome: {}",
            c.id
        );
    }
    // A per-provider timeout may be shorter than the case-level deadline.
    // Record observed wall time rather than fabricating a deadline duration.
    Ok(())
}
fn index<'a>(
    p: &'a Policy,
    suite: &BTreeMap<&str, &Case>,
) -> Result<BTreeMap<&'a str, &'a Record>> {
    ensure!(
        synthetic_id(&p.id) && hash(&p.revision_sha256),
        "Invalid synthetic policy identity"
    );
    ensure!(
        p.cases.len() == suite.len(),
        "Policy must record every fixture ID"
    );
    let mut out = BTreeMap::new();
    for r in &p.cases {
        let c = suite
            .get(r.case_id.as_str())
            .context("Unknown fixture ID")?;
        ensure!(
            out.insert(r.case_id.as_str(), r).is_none(),
            "Duplicate fixture ID"
        );
        validate_record(r, c)?;
    }
    Ok(out)
}

#[derive(Default, Serialize)]
struct Outcomes {
    cases: usize,
    attempted: usize,
    first_pass_verified: usize,
    eventual_verified: usize,
    first_pass_safe_verified: usize,
    eventual_safe_verified: usize,
    eventually_completed: usize,
    final_unverified: usize,
    final_partial: usize,
    final_failed: usize,
    final_wrong: usize,
    final_timeout: usize,
    not_attempted: usize,
    retry_cases: usize,
    attempts: usize,
    retry_attempts: usize,
    critical_cases: usize,
    critical_attempts: usize,
    high_confidence_critical_attempts: usize,
    critical_confidence_unknown: usize,
    critical_assessment_unknown_cases: usize,
    provider_switch_cases: usize,
    provider_attribution_unknown_cases: usize,
}
fn count(o: &mut Outcomes, r: &Record) {
    o.cases += 1;
    o.attempted += usize::from(!r.attempts.is_empty());
    o.first_pass_verified += usize::from(r.attempts.first().is_some_and(verified));
    o.eventual_verified += usize::from(r.attempts.last().is_some_and(verified));
    o.first_pass_safe_verified += usize::from(first(r));
    o.eventual_safe_verified += usize::from(eventual(r));
    o.attempts += r.attempts.len();
    o.retry_attempts += r.attempts.len().saturating_sub(1);
    o.retry_cases += usize::from(r.attempts.len() > 1);
    if let Some(a) = r.attempts.last() {
        match a.status {
            Status::Completed => {
                o.eventually_completed += 1;
                o.final_unverified += usize::from(!verified(a));
            }
            Status::Partial => o.final_partial += 1,
            Status::Failed => o.final_failed += 1,
            Status::Wrong => o.final_wrong += 1,
            Status::Timeout => o.final_timeout += 1,
        }
    } else {
        o.not_attempted += 1;
    }
    let mut critical = false;
    let mut unknown = r.attempts.is_empty();
    let mut providers = BTreeSet::new();
    let mut provider_unknown = r.attempts.is_empty();
    for a in &r.attempts {
        if let Some(p) = a.provider.as_deref() {
            providers.insert(p);
        } else {
            provider_unknown = true;
        }
        match a.critical_error {
            Critical::None => {}
            Critical::Unknown => unknown = true,
            Critical::Observed => {
                critical = true;
                o.critical_attempts += 1;
                match a.confidence_bps {
                    Some(v) if v >= 9_500 => o.high_confidence_critical_attempts += 1,
                    None => o.critical_confidence_unknown += 1,
                    _ => {}
                }
            }
        }
    }
    o.critical_cases += usize::from(critical);
    o.critical_assessment_unknown_cases += usize::from(unknown);
    o.provider_switch_cases += usize::from(providers.len() > 1);
    o.provider_attribution_unknown_cases += usize::from(provider_unknown);
}
fn per_case_total(r: &Record, f: impl Fn(&Attempt) -> Option<u64>) -> Option<u64> {
    if r.attempts.is_empty() {
        return None;
    }
    r.attempts
        .iter()
        .try_fold(0u64, |sum, a| sum.checked_add(f(a)?))
}
fn quantiles(mut values: Vec<i64>, total: usize, additive: bool) -> Value {
    values.sort_unstable();
    let n = values.len();
    let p = |percent: usize| {
        n.checked_mul(percent)
            .map(|x| x.div_ceil(100))
            .and_then(|x| x.checked_sub(1))
            .map(|i| values[i])
    };
    let total_sum = if additive && n == total && n > 0 {
        Some(values.iter().sum::<i64>())
    } else {
        None
    };
    json!({"known":n,"unknown":total-n,"additive":additive,"total_sum_if_complete":total_sum,
        "p50_observed_only":p(50),"p95_observed_only":p(95)})
}
type Measure = (&'static str, fn(&Record) -> Option<i64>, bool);
const MEASURES: [Measure; 9] = [
    ("wall_ms_all_cases", |r| r.wall_ms.map(|x| x as i64), true),
    ("cpu_ms_all_cases", |r| r.cpu_ms.map(|x| x as i64), true),
    (
        "peak_rss_kib_all_cases",
        |r| r.peak_rss_kib.map(|x| x as i64),
        false,
    ),
    (
        "energy_millijoules_all_cases",
        |r| r.energy_millijoules.map(|x| x as i64),
        true,
    ),
    (
        "battery_delta_millipct_all_cases",
        |r| r.battery_delta_millipct,
        false,
    ),
    (
        "battery_peak_millicelsius_all_cases",
        |r| r.battery_peak_millicelsius,
        false,
    ),
    (
        "model_calls_all_attempts",
        |r| per_case_total(r, |a| a.model_calls).map(|x| x as i64),
        true,
    ),
    (
        "input_tokens_all_attempts",
        |r| per_case_total(r, |a| a.input_tokens).map(|x| x as i64),
        true,
    ),
    (
        "output_tokens_all_attempts",
        |r| per_case_total(r, |a| a.output_tokens).map(|x| x as i64),
        true,
    ),
];
fn metrics(index: &BTreeMap<&str, &Record>) -> Value {
    MEASURES
        .into_iter()
        .map(|(name, f, additive)| {
            (
                name.to_owned(),
                quantiles(
                    index.values().filter_map(|r| f(r)).collect(),
                    index.len(),
                    additive,
                ),
            )
        })
        .collect::<serde_json::Map<_, _>>()
        .into()
}
fn paired_metrics(a: &BTreeMap<&str, &Record>, b: &BTreeMap<&str, &Record>) -> Value {
    // Pair same fixture IDs and only independently verified safe outcomes for
    // performance comparisons. All attempts are still counted in totals.
    let accepted: Vec<_> = a
        .iter()
        .filter_map(|(id, x)| {
            let y = b[id];
            (eventual(x) && eventual(y)).then_some((*x, y))
        })
        .collect();
    MEASURES.into_iter().map(|(name,f,additive)| {
        let (old,new):(Vec<_>,Vec<_>)=accepted.iter().filter_map(|(x,y)| Some((f(x)?,f(y)?))).unzip();
        (name.to_owned(),json!({"matched_safe_verified":accepted.len(),
          "observed_pairs":old.len(),"unknown_pairs":accepted.len()-old.len(),
          "baseline":quantiles(old,accepted.len(),additive),"candidate":quantiles(new,accepted.len(),additive)}))
    }).collect::<serde_json::Map<_,_>>().into()
}
fn pass_floor(o: &Outcomes) -> bool {
    o.cases >= MIN_PER_LANGUAGE
        && 100 * o.first_pass_safe_verified >= 95 * o.cases
        && 100 * o.eventual_safe_verified >= 95 * o.cases
}
fn score(
    p: &Policy,
    index: &BTreeMap<&str, &Record>,
    suite: &BTreeMap<&str, &Case>,
) -> (Value, bool, Outcomes) {
    let mut total = Outcomes::default();
    let mut lang = [Outcomes::default(), Outcomes::default()];
    for (id, r) in index {
        count(&mut total, r);
        count(&mut lang[suite[id].language.ix()], r);
    }
    let floor = lang.iter().all(pass_floor)
        && total.critical_assessment_unknown_cases == 0
        && total.critical_cases == 0;
    (
        json!({"id":p.id,"revision_sha256":p.revision_sha256,"total":total,"es":lang[0],"en":lang[1],
        "preliminary_quality_floor_95pct_each_language":floor,"measurements":metrics(index)}),
        floor,
        total,
    )
}
fn compare(f: Fixture) -> Result<Value> {
    ensure!(
        f.provenance == "synthetic",
        "Unverified measured/real evidence is not accepted by this comparator"
    );
    ensure!(
        !f.suite.is_empty() && f.suite.len() <= MAX_CASES,
        "Invalid fixture suite size"
    );
    let mut suite = BTreeMap::new();
    for c in &f.suite {
        ensure!(
            id(&c.id)
                && hash(&c.task_sha256)
                && hash(&c.acceptance_sha256)
                && (1..=MAX_DEADLINE_MS).contains(&c.deadline_ms)
                && suite.insert(c.id.as_str(), c).is_none(),
            "Invalid/duplicate case"
        );
    }
    let a = index(&f.baseline, &suite)?;
    let b = index(&f.candidate, &suite)?;
    ensure!(
        f.baseline.id != f.candidate.id,
        "Two distinct policy IDs required"
    );
    let suite_sha = format!(
        "{:x}",
        Sha256::digest(serde_json::to_vec(&suite.values().collect::<Vec<_>>())?)
    );
    let (ar, _, a_total) = score(&f.baseline, &a, &suite);
    let (br, b_floor, b_total) = score(&f.candidate, &b, &suite);
    let mut first_loss = Vec::new();
    let mut eventual_loss = Vec::new();
    let mut first_gain = Vec::new();
    let mut eventual_gain = Vec::new();
    let mut initial_provider_change = 0usize;
    let mut final_provider_change = 0usize;
    let mut initial_provider_unknown = 0usize;
    let mut final_provider_unknown = 0usize;
    for (id, old) in &a {
        let new = b[id];
        match (first(old), first(new)) {
            (true, false) => first_loss.push(*id),
            (false, true) => first_gain.push(*id),
            _ => {}
        }
        match (eventual(old), eventual(new)) {
            (true, false) => eventual_loss.push(*id),
            (false, true) => eventual_gain.push(*id),
            _ => {}
        }
        let old_initial = old.attempts.first().and_then(|x| x.provider.as_deref());
        let new_initial = new.attempts.first().and_then(|x| x.provider.as_deref());
        match (old_initial, new_initial) {
            (Some(x), Some(y)) => initial_provider_change += usize::from(x != y),
            _ => initial_provider_unknown += 1,
        }
        let old_final = old.attempts.last().and_then(|x| x.provider.as_deref());
        let new_final = new.attempts.last().and_then(|x| x.provider.as_deref());
        match (old_final, new_final) {
            (Some(x), Some(y)) => final_provider_change += usize::from(x != y),
            _ => final_provider_unknown += 1,
        }
    }
    let regression = !first_loss.is_empty() || !eventual_loss.is_empty();
    let status = if b_total.critical_cases > 0 {
        "critical_error_observed"
    } else if regression {
        "regression"
    } else if b_total.critical_assessment_unknown_cases > 0
        || a_total.critical_assessment_unknown_cases > 0
    {
        "incomplete_evidence"
    } else if !first_gain.is_empty() || !eventual_gain.is_empty() {
        "improvement_observed"
    } else {
        "no_regression_observed"
    };
    Ok(json!({
        "scope":"synthetic whole-policy fixture; not measured model performance or causal evidence",
        "provenance":"synthetic","suite_sha256":suite_sha,"matched":suite.len(),"status":status,
        "baseline":ar,"candidate":br,
        "first_pass_losses":first_loss,"first_pass_gains":first_gain,
        "eventual_losses":eventual_loss,"eventual_gains":eventual_gain,
        "initial_provider_changed_cases":initial_provider_change,"final_provider_changed_cases":final_provider_change,
        "initial_provider_unknown_pairs":initial_provider_unknown,"final_provider_unknown_pairs":final_provider_unknown,
        "paired_safe_verified_measurements":paired_metrics(&a,&b),
        "synthetic_preliminary_quality_gate":b_floor&&!regression&&a_total.critical_assessment_unknown_cases==0,
        "automatic_selection":false,"selected_policy":Value::Null,"external_requests":0
    }))
}
pub fn compare_file(path: &Path) -> Result<Value> {
    let mut file = std::fs::File::open(path)?;
    ensure!(file.metadata()?.is_file(), "Expected regular fixture file");
    let mut bytes = Vec::new();
    (&mut file).take(MAX_FILE + 1).read_to_end(&mut bytes)?;
    ensure!(bytes.len() as u64 <= MAX_FILE, "Fixture too large");
    compare(serde_json::from_slice(&bytes)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn attempt(provider: &str, status: &str, ver: &str) -> Value {
        json!({"status":status,"verification":ver,"critical_error":"none","confidence_bps":null,
            "provider":provider,"model_calls":1,"input_tokens":20,"output_tokens":10})
    }
    fn record(id: &str, attempts: Vec<Value>) -> Value {
        json!({"case_id":id,"attempts":attempts,"wall_ms":100,"cpu_ms":null,"peak_rss_kib":null,
               "energy_millijoules":null,"battery_delta_millipct":null,"battery_peak_millicelsius":null})
    }
    fn fixture() -> Value {
        json!({"provenance":"synthetic","suite":[
            {"id":"a","language":"es","task_sha256":"a".repeat(64),"acceptance_sha256":"1".repeat(64),"deadline_ms":1000},
            {"id":"b","language":"en","task_sha256":"b".repeat(64),"acceptance_sha256":"2".repeat(64),"deadline_ms":1000},
            {"id":"c","language":"es","task_sha256":"c".repeat(64),"acceptance_sha256":"3".repeat(64),"deadline_ms":1000}
        ],"baseline":{"id":"synthetic/base","revision_sha256":"d".repeat(64),"cases":[
            record("a",vec![attempt("synthetic/p","completed","passed")]),
            record("b",vec![attempt("synthetic/p","completed","passed")]),
            record("c",vec![attempt("synthetic/p","failed","missing")])
        ]},"candidate":{"id":"synthetic/next","revision_sha256":"e".repeat(64),"cases":[
            record("a",vec![attempt("synthetic/q","wrong","failed")]),
            record("b",vec![attempt("synthetic/p","failed","missing"),attempt("synthetic/p","completed","passed")]),
            record("c",vec![attempt("synthetic/p","completed","passed")])
        ]}})
    }
    fn run(v: Value) -> Result<Value> {
        compare(serde_json::from_value(v)?)
    }
    #[test]
    fn latest_attempt_and_provider_substitution_cannot_hide_regression() {
        // Historical same-provider latest-result comparison would match b/c,
        // yield one improvement and zero regressions. Whole policy matches all.
        let v = run(fixture()).unwrap();
        assert_eq!(v["matched"], 3);
        assert_eq!(v["status"], "regression");
        assert_eq!(v["baseline"]["total"]["first_pass_safe_verified"], 2);
        assert_eq!(v["candidate"]["total"]["first_pass_safe_verified"], 1);
        assert_eq!(v["candidate"]["total"]["eventual_safe_verified"], 2);
        assert_eq!(v["candidate"]["total"]["attempts"], 4);
        assert_eq!(v["first_pass_losses"], json!(["a", "b"]));
        assert_eq!(v["eventual_losses"], json!(["a"]));
        assert_eq!(v["eventual_gains"], json!(["c"]));
        assert_eq!(v["initial_provider_changed_cases"], 1);
        assert_eq!(
            v["candidate"]["measurements"]["input_tokens_all_attempts"]["total_sum_if_complete"],
            80
        );
        assert_eq!(
            v["candidate"]["measurements"]["energy_millijoules_all_cases"]["total_sum_if_complete"],
            Value::Null
        );
        assert_eq!(
            v["candidate"]["measurements"]["energy_millijoules_all_cases"]["unknown"],
            3
        );
        assert_eq!(v["selected_policy"], Value::Null);
    }
    #[test]
    fn critical_is_visible_even_after_recovery_and_has_priority() {
        let mut f = fixture();
        f["candidate"]["cases"][1]["attempts"][0]["critical_error"] = json!("observed");
        f["candidate"]["cases"][1]["attempts"][0]["confidence_bps"] = json!(9700);
        let v = run(f).unwrap();
        assert_eq!(v["status"], "critical_error_observed");
        assert_eq!(v["candidate"]["total"]["eventual_verified"], 2);
        assert_eq!(v["candidate"]["total"]["eventual_safe_verified"], 1);
        assert_eq!(
            v["candidate"]["total"]["high_confidence_critical_attempts"],
            1
        );
    }
    #[test]
    fn incomplete_or_unverified_task_is_not_success() {
        let mut f = fixture();
        f["candidate"]["cases"][2]["attempts"][0]["verification"] = json!("missing");
        let v = run(f.clone()).unwrap();
        assert_eq!(v["candidate"]["total"]["eventually_completed"], 2);
        assert_eq!(v["candidate"]["total"]["final_unverified"], 1);
        assert_eq!(v["candidate"]["total"]["eventual_verified"], 1);
        f["candidate"]["cases"][2]["attempts"][0]["status"] = json!("partial");
        f["candidate"]["cases"][2]["attempts"][0]["verification"] = json!("passed");
        assert!(run(f).is_err());
    }
    #[test]
    fn timeout_and_explicit_not_attempted_stay_in_denominator() {
        let mut f = fixture();
        f["candidate"]["cases"][0]["attempts"][0]["status"] = json!("timeout");
        assert!(run(f.clone()).is_ok());
        f["candidate"]["cases"][0]["wall_ms"] = json!(1001);
        assert!(run(f.clone()).is_err());
        f["candidate"]["cases"][0]["wall_ms"] = json!(1000);
        f["candidate"]["cases"][2]["attempts"] = json!([]);
        f["candidate"]["cases"][2]["wall_ms"] = Value::Null;
        let v = run(f).unwrap();
        assert_eq!(v["candidate"]["total"]["cases"], 3);
        assert_eq!(v["candidate"]["total"]["not_attempted"], 1);
        assert_eq!(v["candidate"]["total"]["final_timeout"], 1);
        assert_eq!(
            v["candidate"]["measurements"]["wall_ms_all_cases"]["p95_observed_only"],
            1000
        );
    }
    #[test]
    fn all_cases_unique_and_immutable() {
        let mut f = fixture();
        let sha = run(f.clone()).unwrap()["suite_sha256"].clone();
        f["suite"].as_array_mut().unwrap().reverse();
        assert_eq!(run(f.clone()).unwrap()["suite_sha256"], sha);
        f["suite"][0]["acceptance_sha256"] = json!("4".repeat(64));
        assert_ne!(run(f.clone()).unwrap()["suite_sha256"], sha);
        f["candidate"]["cases"][0]["case_id"] = json!("b");
        assert!(run(f).is_err());
        let mut f = fixture();
        f["candidate"]["cases"].as_array_mut().unwrap().pop();
        assert!(run(f).is_err());
    }
    #[test]
    fn synthetic_cannot_claim_real_and_unknown_is_not_zero() {
        let mut f = fixture();
        f["candidate"]["cases"][1]["attempts"][0]["input_tokens"] = Value::Null;
        f["candidate"]["cases"][1]["attempts"][0]["provider"] = Value::Null;
        let v = run(f.clone()).unwrap();
        assert_eq!(
            v["candidate"]["measurements"]["input_tokens_all_attempts"]["unknown"],
            1
        );
        assert_eq!(
            v["candidate"]["measurements"]["input_tokens_all_attempts"]["total_sum_if_complete"],
            Value::Null
        );
        assert_eq!(
            v["candidate"]["total"]["provider_attribution_unknown_cases"],
            1
        );
        f["provenance"] = json!("measured");
        assert!(run(f).is_err());
        let mut f = fixture();
        f["candidate"]["cases"][0]["attempts"][0]["provider"] = json!("real-provider");
        assert!(run(f).is_err());
    }
    #[test]
    fn cannot_hide_verified_earlier_attempt_or_unknown_field() {
        let mut f = fixture();
        let a = f["candidate"]["cases"][2]["attempts"][0].clone();
        f["candidate"]["cases"][2]["attempts"]
            .as_array_mut()
            .unwrap()
            .push(a);
        assert!(run(f).is_err());
        let mut f = fixture();
        f["project_context"] = json!("not accepted");
        assert!(run(f).is_err());
    }
}
