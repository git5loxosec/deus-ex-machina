//! Orquestación acotada: ejecuta solo pasos del plan elegido, sin aprobar acciones.
use crate::{
    agenda::{self, WorkflowStep},
    memory::clean,
    presence::{Presence, Request},
};
use anyhow::{ensure, Context, Result};
use serde::Serialize;
use std::sync::Arc;

pub fn default_limit() -> u8 {
    4
}

pub fn parse(raw: &str) -> Result<(u32, u8)> {
    let mut fields = raw.split_whitespace();
    let root = fields
        .next()
        .context("Usa :orquestar ID [límite]")?
        .trim_start_matches('#')
        .parse()?;
    let limit = fields
        .next()
        .map(str::parse)
        .transpose()?
        .unwrap_or_else(default_limit);
    ensure!(fields.next().is_none(), "Usa :orquestar ID [límite]");
    Ok((root, limit))
}

#[derive(Serialize)]
struct Receipt {
    task: u32,
    run: String,
    status: String,
    verified: bool,
    specialist: agenda::Specialist,
}

#[derive(Serialize)]
pub struct Report {
    root: u32,
    status: &'static str,
    next: Option<u32>,
    completed: Vec<u32>,
    steps: Vec<Receipt>,
    detail: String,
}

#[derive(Debug, Serialize)]
pub struct Preview {
    root: u32,
    status: &'static str,
    next: Option<u32>,
    completed: Vec<u32>,
    specialist: Option<agenda::Specialist>,
    limit_requested: u8,
    max_parallel: u8,
    executed: u8,
    advisory_only: bool,
}
fn preview_steps<F>(root: u32, ids: &[u32], limit: u8, mut state: F) -> Result<Preview>
where
    F: FnMut(u32) -> Result<(WorkflowStep, Option<agenda::Specialist>)>,
{
    ensure!((1..=8).contains(&limit), "Límite inválido");
    ensure!(
        ids.first() == Some(&root)
            && ids.iter().collect::<std::collections::BTreeSet<_>>().len() == ids.len(),
        "Plan inválido o duplicado"
    );
    let mut r = Preview {
        root,
        status: "complete",
        next: None,
        completed: vec![],
        specialist: None,
        limit_requested: limit,
        max_parallel: 1,
        executed: 0,
        advisory_only: true,
    };
    for id in ids {
        match state(*id)? {
            (WorkflowStep::Complete, None) => r.completed.push(*id),
            (WorkflowStep::Ready, Some(role)) => {
                r.status = "ready";
                r.next = Some(*id);
                r.specialist = Some(role);
                break;
            }
            (WorkflowStep::Barrier(reason), None) => {
                r.status = reason;
                r.next = Some(*id);
                break;
            }
            _ => anyhow::bail!("Estado incoherente"),
        }
    }
    Ok(r)
}
pub fn preview(app: &Arc<Presence>, project: &str, root: u32, limit: u8) -> Result<Preview> {
    ensure!(!app.shutting_down(), "DEM se está deteniendo");
    crate::defense::status(&app.store.root)?.allow()?;
    let m = app.mem(project)?;
    let ids = agenda::workflow_ids(&m, root)?;
    preview_steps(root, &ids, limit, |id| {
        ensure!(!app.shutting_down(), "DEM se está deteniendo");
        crate::defense::status(&app.store.root)?.allow()?;
        agenda::workflow_advice(&m, id)
    })
}
pub async fn execute(
    app: &Arc<Presence>,
    project: &str,
    root: u32,
    limit: u8,
    terminal: bool,
) -> Result<Report> {
    ensure!(
        (1..=8).contains(&limit),
        "El límite debe ser de 1 a 8 pasos."
    );
    let memory = app.mem(project)?;
    let ids = agenda::workflow_ids(&memory, root)?;
    let mut report = Report {
        root,
        status: "complete",
        next: None,
        completed: Vec::new(),
        steps: Vec::new(),
        detail: String::new(),
    };
    for id in ids {
        report.next = Some(id);
        if app.shutting_down() {
            report.status = "stopped";
            break;
        }
        crate::defense::status(&app.store.root)?.allow()?;
        let (state, specialist) = agenda::workflow_advice(&memory, id)?;
        match state {
            WorkflowStep::Complete => {
                report.completed.push(id);
                report.next = None;
                continue;
            }
            WorkflowStep::Barrier(reason) => {
                report.status = reason;
                break;
            }
            WorkflowStep::Ready => (),
        }
        let specialist = specialist.context("No se resolvió el especialista del paso")?;
        if report.steps.len() >= usize::from(limit) {
            report.status = "limit";
            break;
        }
        let (_, mut job) = match app
            .start_tracked(project, Request::Query(format!(":paso {id}")), "")
            .await
        {
            Ok(job) => job,
            Err(e) => {
                report.status = "blocked";
                report.detail = clean(&e.to_string());
                break;
            }
        };
        let mut cancelled = false;
        let result = if terminal {
            tokio::select! {
                result=&mut job=>result,
                _=tokio::signal::ctrl_c()=>{
                    cancelled=true;
                    let _=app.stop(project);
                    job.await
                }
            }
        } else {
            job.await
        };
        let run = result??;
        let state = agenda::workflow_step(&memory, id)?;
        let verified = state == WorkflowStep::Complete;
        report.steps.push(Receipt {
            task: id,
            run: run.id,
            status: run.status,
            verified,
            specialist,
        });
        if verified {
            report.completed.push(id);
            report.next = None;
        }
        if cancelled {
            report.status = "stopped";
            break;
        }
        match state {
            WorkflowStep::Complete => (),
            WorkflowStep::Barrier(reason) => {
                report.status = reason;
                break;
            }
            WorkflowStep::Ready => {
                // Una tarea rechazada o detenida no se reintenta automáticamente.
                report.status = "stopped";
                break;
            }
        }
    }
    Ok(report)
}

#[cfg(test)]
mod preview_tests {
    use super::*;
    #[test]
    fn next_only() {
        let mut seen = vec![];
        let r = preview_steps(1, &[1, 2, 3], 4, |id| {
            seen.push(id);
            Ok(if id == 1 {
                (WorkflowStep::Complete, None)
            } else {
                (WorkflowStep::Ready, Some(agenda::Specialist::Generalist))
            })
        })
        .unwrap();
        assert_eq!(seen, [1, 2]);
        assert_eq!(r.completed, [1]);
        assert_eq!(r.next, Some(2));
        assert_eq!(r.executed, 0)
    }
    #[test]
    fn barriers() {
        for reason in [
            "approval",
            "review",
            "dependency",
            "stale",
            "blocked",
            "charge_check_required",
        ] {
            let r = preview_steps(1, &[1, 2], 4, |id| {
                assert_eq!(id, 1);
                Ok((WorkflowStep::Barrier(reason), None))
            })
            .unwrap();
            assert_eq!(r.status, reason);
            assert_eq!(r.specialist, None)
        }
    }
    #[test]
    fn invalid_plan() {
        assert!(preview_steps(1, &[1, 1], 4, |_| panic!()).is_err())
    }
    #[test]
    fn complete_is_not_replayed() {
        let r = preview_steps(1, &[1, 2], 4, |_| Ok((WorkflowStep::Complete, None))).unwrap();
        assert_eq!(r.status, "complete");
        assert_eq!(r.completed, [1, 2]);
        assert_eq!(r.next, None);
        assert_eq!(r.executed, 0);
    }
}
