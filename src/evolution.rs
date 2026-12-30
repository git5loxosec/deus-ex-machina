//! Evaluación local y reproducible; los datos de historial no autorizan cambios.
use crate::{
    memory::{sensitive, Memory, Run},
    projects,
};
use anyhow::{ensure, Context, Result};
use rusqlite::OptionalExtension;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;

const WINDOW: i64 = 120;
const BASE: &str = "evolution_baseline_v2";

#[derive(Serialize, Deserialize)]
struct Observation {
    quality: u8,
    elapsed_ms: u64,
    context_chars: u64,
    rounds: u64,
}

#[derive(Default, Serialize, Deserialize)]
struct Sample {
    through: i64,
    scanned: usize,
    eligible: usize,
    verified: usize,
    unverified: usize,
    failed: usize,
    partial: usize,
    lab_passed: usize,
    lab_failed: usize,
    source: Option<String>,
    tasks: BTreeMap<String, Observation>,
}

pub(crate) fn quality(r: &Run) -> u8 {
    if r.status != "done" {
        return 0;
    }
    // An intermediate technical check is not proof of the requested outcome.
    // Keep incomplete results out of verified grades and performance comparisons.
    if r.evidence == "Resultado parcial" {
        return 0;
    }
    if r.objective.needs_review {
        return 1;
    }
    let proof = r.evidence == "Aplicado en pantalla"
        || (!r.objective.needs_review && !r.objective.observations.is_empty())
        || r.steps
            .iter()
            .any(|s| s.state == "done" && matches!(s.tool.as_str(), "check" | "lab_check"));
    if proof {
        2
    } else {
        1
    }
}

fn fingerprint(m: &Memory) -> Option<String> {
    if m.dir
        .file_name()
        .is_some_and(|s| s == "dem-core" || s == "dem-studio")
    {
        crate::source::fingerprint(&m.dir).ok()
    } else {
        None
    }
}

fn sample(m: &Memory, after: i64) -> Result<Sample> {
    let db = m.db()?;
    let through: i64 = db.query_row("SELECT COALESCE(MAX(seq),0) FROM runs", [], |r| r.get(0))?;
    ensure!(
        through >= after,
        "El historial cambió. Crea una nueva base."
    );
    let mut out = Sample {
        through,
        source: fingerprint(m),
        ..Default::default()
    };
    let mut q =
        db.prepare("SELECT data FROM runs WHERE seq>?1 AND seq<=?2 ORDER BY seq DESC LIMIT ?3")?;
    let mut rows = q.query(rusqlite::params![after, through, WINDOW])?;
    while let Some(row) = rows.next()? {
        out.scanned += 1;
        let r: Run = serde_json::from_str(row.get_ref(0)?.as_str()?)?;
        if !matches!(r.status.as_str(), "done" | "failed" | "partial") {
            continue;
        }
        for step in r.steps.iter().filter(|s| s.tool == "lab_check") {
            match step.state.as_str() {
                "done" => out.lab_passed += 1,
                "failed" => out.lab_failed += 1,
                _ => (),
            }
        }
        if r.reaction.is_some()
            || crate::journal::private(&r)
            || r.prompt.trim().is_empty()
            || sensitive(&r.prompt)
        {
            continue;
        }
        out.eligible += 1;
        let grade = quality(&r);
        match r.status.as_str() {
            "failed" => out.failed += 1,
            "partial" => out.partial += 1,
            _ if grade == 0 => out.partial += 1,
            _ if grade == 2 => out.verified += 1,
            _ => out.unverified += 1,
        }
        // Una coincidencia exige la misma petición, el mismo modo y proveedor.
        // No se almacena ni se exporta el texto original.
        let signature = (r.prompt.trim(), &r.mode, &r.provider);
        let key = projects::hash(&serde_json::to_string(&signature)?);
        out.tasks.entry(key).or_insert(Observation {
            quality: grade,
            elapsed_ms: r.elapsed_ms,
            context_chars: r.context_chars as u64,
            rounds: u64::from(r.rounds),
        });
    }
    Ok(out)
}

fn summary(s: &Sample) -> Value {
    json!({
        "through":s.through,"scanned":s.scanned,"eligible":s.eligible,
        "verified":s.verified,"unverified":s.unverified,"failed":s.failed,
        "partial":s.partial,"lab_passed":s.lab_passed,"lab_failed":s.lab_failed,
        "distinct_tasks":s.tasks.len(),"source":s.source,
        "scope":"latest 120 records; not a global success rate"
    })
}

pub fn report(m: &Memory) -> Result<Value> {
    Ok(summary(&sample(m, 0)?))
}

pub fn checkpoint(m: &Memory) -> Result<Value> {
    let _guard = m.writable()?;
    let s = sample(m, 0)?;
    m.db()?.execute(
        "INSERT OR REPLACE INTO prefs VALUES(?1,?2)",
        rusqlite::params![BASE, serde_json::to_string(&s)?],
    )?;
    Ok(summary(&s))
}

fn median(v: &mut [u64]) -> Option<f64> {
    v.sort_unstable();
    let mid = v.len() / 2;
    let upper = *v.get(mid)? as f64;
    if v.len().is_multiple_of(2) {
        Some((v[mid - 1] as f64 + upper) / 2.0)
    } else {
        Some(upper)
    }
}

pub fn compare(m: &Memory) -> Result<Value> {
    let raw: String = m
        .db()?
        .query_row("SELECT value FROM prefs WHERE key=?1", [BASE], |r| r.get(0))
        .optional()?
        .context("Primero guarda una base con :evolucion base")?;
    let baseline: Sample = serde_json::from_str(&raw)?;
    let current = sample(m, baseline.through)?;
    let (mut matched, mut improved, mut regressed) = (0, 0, 0);
    let (mut elapsed_a, mut elapsed_b) = (Vec::new(), Vec::new());
    let (mut context_a, mut context_b) = (Vec::new(), Vec::new());
    let (mut rounds_a, mut rounds_b) = (Vec::new(), Vec::new());
    for (key, after) in &current.tasks {
        let Some(before) = baseline.tasks.get(key) else {
            continue;
        };
        matched += 1;
        if after.quality > before.quality {
            improved += 1;
        } else if after.quality < before.quality {
            regressed += 1;
        }
        // Solo se compara el rendimiento entre resultados verificados.
        if before.quality == 2 && after.quality == 2 {
            elapsed_a.push(before.elapsed_ms);
            elapsed_b.push(after.elapsed_ms);
            context_a.push(before.context_chars);
            context_b.push(after.context_chars);
            rounds_a.push(before.rounds);
            rounds_b.push(after.rounds);
        }
    }
    let performance_pairs = elapsed_a.len();
    let mut deltas:Vec<i64>=elapsed_a.iter().zip(&elapsed_b).map(|(a,b)| (*b as i128-*a as i128).clamp(i64::MIN as i128,i64::MAX as i128) as i64).collect();
    deltas.sort_unstable();
    let slow=deltas.iter().filter(|x|**x>0).count();
    let over=elapsed_a.iter().zip(&elapsed_b).filter(|(a,b)|**a<500 && **b>=500).count();
    let gate=if regressed>0 || current.lab_failed>0 {"reject"}
        else if performance_pairs<3 || matched<baseline.tasks.len() {"insufficient"}
        else if over>0 || slow*3>=performance_pairs*2 {"review_latency"}
        else {"review"};
    let state = if matched == 0 {
        "insufficient"
    } else if regressed > 0 {
        "regression"
    } else if improved > 0 {
        "improvement_observed"
    } else {
        "no_regression_observed"
    };
    Ok(json!({
        "v41_review":gate,"latency_pairs":{"slower":slow,"crossed_500":over,"worst_delta_ms":deltas.last()},
        "v40_review": if regressed>0 || current.lab_failed>0 {"reject"} else if performance_pairs<3 || matched<baseline.tasks.len() {"insufficient"} else {"review"},
        "unmatched_baseline":baseline.tasks.len().saturating_sub(matched),
        "automatic_apply":false,
        "status":state,"matched":matched,"improved":improved,"regressed":regressed,
        "unchanged":matched-improved-regressed,"baseline":summary(&baseline),
        "candidate":summary(&current),"performance_pairs":performance_pairs,
        "elapsed_ms":{"baseline":median(&mut elapsed_a),"candidate":median(&mut elapsed_b)},
        "context_chars":{"baseline":median(&mut context_a),"candidate":median(&mut context_b)},
        "rounds":{"baseline":median(&mut rounds_a),"candidate":median(&mut rounds_b)},
        "scope":"matched recent observations, no causal or statistical claim"
    }))
}

#[test]
fn incomplete_outcome_is_not_verified_by_an_intermediate_check() {
    let mut r = Run::new("Modificar interfaz", "fallback", ".").unwrap();
    r.status = "done".into();
    r.steps.push(crate::memory::Step {
        tool: "lab_check".into(),
        label: "Prueba intermedia".into(),
        state: "done".into(),
        output: "Correcto".into(),
    });
    r.objective.needs_review = true;
    assert_eq!(quality(&r), 1);
    r.objective.needs_review = false;
    r.evidence = "Resultado parcial".into();
    assert_eq!(quality(&r), 0);
    r.evidence.clear();
    assert_eq!(quality(&r), 2);
}
