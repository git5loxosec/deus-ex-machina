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
        match agenda::workflow_step(&memory, id)? {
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
