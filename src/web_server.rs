use crate::{
    memory::{clean, Memory},
    presence::{valid_mode, Presence, Request},
    projects::{self, ProjectMeta},
};
use anyhow::{bail, ensure, Context, Result};
use axum::{
    body::Body,
    extract::{DefaultBodyLimit, Path, Query, State},
    http::{header, HeaderValue, Request as HttpRequest, StatusCode},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Mutex, Weak,
};
use tokio::sync::Mutex as AsyncMutex;

// Serialize only typed Agenda requests for the same project. The file lock
// still protects writes across sessions and other kinds of work.
#[derive(Default)]
struct AgendaWrites {
    projects: Mutex<HashMap<String, Weak<AsyncMutex<()>>>>,
}

impl AgendaWrites {
    fn project(&self, id: &str) -> Arc<AsyncMutex<()>> {
        let mut projects = self.projects.lock().unwrap();
        if let Some(queue) = projects.get(id).and_then(Weak::upgrade) {
            return queue;
        }
        projects.retain(|_, queue| queue.strong_count() > 0);
        let queue = Arc::new(AsyncMutex::new(()));
        projects.insert(id.to_owned(), Arc::downgrade(&queue));
        queue
    }
}

#[derive(Clone)]
struct Web {
    agenda_writes: Arc<AgendaWrites>,
    app: Arc<Presence>,
    session: String,
    preview: String,
    safe: bool,
    port: u16,
    authority: String,
    customized: Arc<AtomicBool>,
}
struct Error(anyhow::Error);
impl From<anyhow::Error> for Error {
    fn from(e: anyhow::Error) -> Self {
        Self(e)
    }
}
impl IntoResponse for Error {
    fn into_response(self) -> Response {
        (
            StatusCode::BAD_REQUEST,
            Json(json!({"ok":false,"error":clean(&self.0.to_string())})),
        )
            .into_response()
    }
}
type Reply = std::result::Result<Json<Value>, Error>;
fn ok(v: Value) -> Reply {
    Ok(Json(v))
}
impl Web {
    fn local_approval(&self) -> bool {
        if self.safe {
            return false;
        }
        if crate::defense::status(&self.app.store.root).is_ok_and(|s| s.custom()) {
            self.customized.store(true, Ordering::Release);
        }
        self.customized.load(Ordering::Acquire)
    }
    fn trusted_ui(&self) -> Result<()> {
        anyhow::ensure!(!self.local_approval(),"Esta operación requiere una interfaz integrada. Inicia dem --safe-ui --open desde Termux.");
        Ok(())
    }
    fn info(&self) -> Value {
        let mut data = self.app.info();
        data["model_hold"] =
            json!(crate::defense::status(&self.app.store.root).is_ok_and(|s| s.model_hold));
        data["local_approval"] = json!(self.local_approval());
        data["nx_bilingual"] = json!(cfg!(feature = "nx-bilingual"));
        data
    }
}
async fn defense_gate(State(w): State<Web>, r: HttpRequest<Body>, next: Next) -> Response {
    let path = r.uri().path().to_string();
    let allowed =
        || crate::defense::status(&w.app.store.root).is_ok_and(|s| s.check(&w.authority).is_ok());
    if allowed() {
        w.local_approval();
        let reply = next.run(r).await;
        if allowed() {
            return reply;
        }
    }
    if path == "/" || path == "/safe/" {
        return resource("index.html",include_bytes!("../studio/protection.html").to_vec(),"default-src 'none';style-src 'unsafe-inline';frame-ancestors 'none';base-uri 'none';form-action 'none'");
    }
    (
        StatusCode::LOCKED,
        [(header::CACHE_CONTROL, "no-store")],
        Json(json!({"ok":false,"error":crate::defense::PAUSED})),
    )
        .into_response()
}
async fn pause(State(w): State<Web>) -> Reply {
    w.app.protect("Pausa solicitada desde Studio.")?;
    ok(json!({"paused":true}))
}
async fn gate(State(w): State<Web>, r: HttpRequest<Body>, next: Next) -> Response {
    let host = format!("127.0.0.1:{}", w.port);
    let h = r.headers();
    if h.get(header::HOST).and_then(|s| s.to_str().ok()) != Some(&host)
        || h.get(header::ORIGIN)
            .is_some_and(|s| s != format!("http://{host}").as_str())
        || h.get(header::AUTHORIZATION).and_then(|s| s.to_str().ok()) != Some(&w.session)
    {
        return (
            StatusCode::UNAUTHORIZED,
            Json(
                json!({"ok":false,"error":"Abre el enlace privado de la sesión actual de Termux."}),
            ),
        )
            .into_response();
    }
    if w.app.shutting_down() {
        return (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(json!({"ok":false,"error":"Daemon está cerrando"})),
        )
            .into_response();
    }
    let mut result = next.run(r).await;
    result
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    result
}

pub async fn start(app: Arc<Presence>, port: u16, safe: bool, project: &str) -> Result<String> {
    #[cfg(feature = "nx-bilingual")]
    crate::nx_mobile::prepare_sensor();
    let mut listener = None;
    for p in port..=port.saturating_add(10) {
        if let Ok(l) = tokio::net::TcpListener::bind(("127.0.0.1", p)).await {
            listener = Some(l);
            break;
        }
    }
    let listener =
        listener.ok_or_else(|| anyhow::anyhow!("No hay puerto libre. Prueba con -w 8091"))?;
    let port = listener.local_addr()?.port();
    let token = projects::random_id(24)?;
    let state = Web {
        agenda_writes: Arc::default(),
        authority: crate::defense::status(&app.store.root)?.generation,
        customized: Arc::new(AtomicBool::new(false)),
        app,
        session: format!("Bearer {token}"),
        preview: projects::random_id(16)?,
        safe,
        port,
    };
    let api = Router::new()
        .route("/info", get(info))
        .route("/gateway/v1/status", get(gateway_status))
        .route(
            "/gateway/v1/projects/:id/query",
            post(gateway_query).layer(DefaultBodyLimit::max(32768)),
        )
        .route("/gateway/v1/projects/:id/runs/:run", get(gateway_run))
        .route(
            "/gateway/v1/projects/:id/agenda/items",
            post(gateway_agenda_add),
        )
        .route("/gateway/v1/projects/:id/events", get(proactive_events))
        .route("/gateway/v1/projects/:id/vision", get(vision_report))
        .route(
            "/gateway/v1/projects/:id/capabilities",
            get(capability_report),
        )
        .route("/gateway/v1/projects/:id/evolution", get(evolution_report))
        .route(
            "/gateway/v1/projects/:id/evolution/checkpoint",
            post(evolution_checkpoint),
        )
        .route(
            "/gateway/v1/projects/:id/evolution/comparison",
            get(evolution_compare),
        )
        .route(
            "/gateway/v1/projects/:id/orchestrate",
            post(gateway_orchestrate).layer(DefaultBodyLimit::max(4096)),
        )
        .route("/defense/pause", post(pause))
        .route("/live", get(live_state).post(live_change))
        .route("/live/report", post(live_report))
        .route("/live/photo", get(load_photo).post(save_photo))
        .route("/projects/:id/android", post(android))
        .route(
            "/projects/:id/plugins",
            post(plugin_action).layer(DefaultBodyLimit::max(65536)),
        )
        .route("/projects/:id/study", post(study_action))
        .route(
            "/projects/:id/study/book",
            post(upload_book).layer(DefaultBodyLimit::max(crate::study_books::MAX)),
        )
        .route("/projects/:id/intent", post(intent))
        .route("/projects/:id/missions", get(dashboard).post(routine))
        .route("/live/studio", post(studio_action))
        .route("/live/base", post(base_version))
        .route("/lab/preview", post(lab_preview))
        .route("/lab/result", post(lab_result))
        .route("/mode", post(mode))
        .route("/agenda", get(agenda))
        .route("/projects", get(list).post(create))
        .route("/source", post(source))
        .route("/core/install", post(install_core))
        .route("/projects/:id", get(meta).delete(delete))
        .route("/projects/:id/meta", post(save))
        .route("/projects/:id/publish", post(publish))
        .route("/projects/:id/state", get(state_view))
        .route("/projects/:id/wait", get(wait_for_update))
        .route("/projects/:id/chat", post(chat))
        .route("/projects/:id/studio-task/:run", get(studio_task))
        .route("/projects/:id/decision", post(decision))
        .route("/projects/:id/stop", post(stop))
        .route(
            "/projects/:id/workspace",
            get(workspace_list).post(workspace_save),
        )
        .route("/projects/:id/workspace/:page", get(workspace_get))
        .route(
            "/projects/:id/workspace-context",
            get(workspace_context_get).post(workspace_context_set),
        )
        .route("/projects/:id/memory", post(memory))
        .route("/projects/:id/journal", get(journal))
        .route("/projects/:id/search", get(search))
        .route("/projects/:id/files", get(files))
        .route("/projects/:id/file", get(file).post(edit))
        .route("/projects/:id/restore", post(restore))
        .route_layer(middleware::from_fn_with_state(state.clone(), gate));
    let routes = Router::new()
        .nest("/api", api)
        .route("/", get(index))
        .route("/safe/", get(safe_index))
        .route("/studio.js", get(asset))
        .route("/missions.js", get(asset))
        .route("/progress.js", get(asset))
        .route("/safe/progress.js", get(asset))
        .route("/android.js", get(asset))
        .route("/safe/android.js", get(asset))
        .route("/agenda.js", get(asset))
        .route("/safe/agenda.js", get(asset))
        .route("/portrait.js", get(asset))
        .route("/safe/portrait.js", get(asset))
        .route("/release.js", get(asset))
        .route("/safe/release.js", get(asset))
        .route("/history.js", get(asset))
        .route("/safe/history.js", get(asset))
        .route("/palette.js", get(asset))
        .route("/safe/palette.js", get(asset))
        .route("/vision.js", get(asset))
        .route("/safe/vision.js", get(asset))
        .route("/plan.js", get(asset))
        .route("/safe/plan.js", get(asset))
        .route("/runtime.js", get(asset))
        .route("/safe/runtime.js", get(asset))
        .route("/modules.js", get(asset))
        .route("/modules/:name", get(module_asset))
        .route("/safe/missions.js", get(asset))
        .route("/universe.js", get(asset))
        .route("/safe/universe.js", get(asset))
        .route("/live.js", get(asset))
        .route("/lab.js", get(asset))
        .route("/safe/lab.js", get(asset))
        .route("/lab/:key/*path", get(lab_asset))
        .route("/extension.js", get(asset))
        .route("/safe/live.js", get(asset))
        .route("/studio.css", get(asset))
        .route("/safe/studio.js", get(asset))
        .route("/safe/studio.css", get(asset))
        .route("/view/:key/:id/", get(preview_index))
        .route("/view/:key/:id/*path", get(preview))
        .route("/p/:id/", get(public_index))
        .route("/p/:id/*path", get(public_file))
        .layer(middleware::from_fn_with_state(state.clone(), defense_gate))
        .layer(DefaultBodyLimit::max(3 * 1024 * 1024))
        .with_state(state);
    tokio::spawn(async move {
        if let Err(e) = axum::serve(listener, routes).await {
            eprintln!("Error de Studio · {e}")
        }
    });
    Ok(format!(
        "http://127.0.0.1:{port}/#key={token}&project={project}"
    ))
}

async fn info(State(w): State<Web>) -> Reply {
    let mut info = w.info();
    #[cfg(feature = "nx-bilingual")]
    { info["nx_mobile"] = crate::nx_mobile::status(); }
    info["preview"] = json!(w.preview);
    info["safe_ui"] = json!(w.safe);
    let hf_configured = info["providers"].as_array().is_some_and(|p| {
        p.iter()
            .any(|n| n.as_str().is_some_and(|s| s.starts_with("HuggingFace · ")))
    });
    let openrouter_configured = info["providers"].as_array().is_some_and(|p| {
        p.iter()
            .any(|n| n.as_str().is_some_and(|s| s.starts_with("OpenRouter · ")))
    });
    info["hce"] =
        crate::hce::studio_status(info["mode"].as_str(), hf_configured, openrouter_configured);
    ok(info)
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct VisionQuery {
    #[serde(default)]
    client: String,
}

async fn vision_report(
    State(w): State<Web>,
    Path(id): Path<String>,
    Query(q): Query<VisionQuery>,
) -> Reply {
    let _ = w.app.mem(&id)?;
    ok(w.app.live.vision(&id, &q.client)?)
}

async fn proactive_events(State(w): State<Web>, Path(id): Path<String>) -> Reply {
    ok(w.app.android.inbox(&w.app.mem(&id)?)?)
}

async fn capability_report(State(w): State<Web>, Path(id): Path<String>) -> Reply {
    let m = w.app.mem(&id)?;
    let defense = crate::defense::inspect(&w.app.store.root)?;
    let (android, events) = w.app.android.evidence(&m)?;
    let vision = w.app.live.vision(&id, "")?;
    let data = json!({"version":1,"project":id,"defense":defense.evidence(),
        "android":android,"proactivity":events,"vision":vision});
    ok(data)
}

async fn evolution_report(State(w): State<Web>, Path(id): Path<String>) -> Reply {
    let m = w.app.mem(&id)?;
    let data = tokio::task::spawn_blocking(move || crate::evolution::report(&m))
        .await
        .map_err(anyhow::Error::from)??;
    ok(data)
}

async fn evolution_checkpoint(State(w): State<Web>, Path(id): Path<String>) -> Reply {
    w.trusted_ui()?;
    let m = w.app.mem(&id)?;
    let data = tokio::task::spawn_blocking(move || crate::evolution::checkpoint(&m))
        .await
        .map_err(anyhow::Error::from)??;
    ok(data)
}

async fn evolution_compare(State(w): State<Web>, Path(id): Path<String>) -> Reply {
    let m = w.app.mem(&id)?;
    let data = tokio::task::spawn_blocking(move || crate::evolution::compare(&m))
        .await
        .map_err(anyhow::Error::from)??;
    ok(data)
}

async fn gateway_status(State(w): State<Web>) -> Reply {
    ok(json!({
        "version":1,
        "local":true,
        "daemon":crate::daemon::status(&w.app.store.root)?,
        "active_tasks":w.app.active_tasks(),
        "approvals":"studio-or-terminal"
    }))
}

async fn gateway_query(
    State(w): State<Web>,
    Path(id): Path<String>,
    Json(b): Json<Chat>,
) -> std::result::Result<(StatusCode, Json<Value>), Error> {
    w.trusted_ui()?;
    let (run, job) = w
        .app
        .start_tracked(&id, Request::Query(b.query), &b.client)
        .await?;
    drop(job);
    Ok((
        StatusCode::ACCEPTED,
        Json(json!({"version":1,"project":id,"run":run})),
    ))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AgendaAdd {
    operation: String,
    title: String,
}

async fn gateway_agenda_add(
    State(w): State<Web>,
    Path(id): Path<String>,
    Json(body): Json<AgendaAdd>,
) -> std::result::Result<(StatusCode, Json<Value>), Error> {
    let turn = w.agenda_writes.project(&id).lock_owned().await;
    w.trusted_ui()?;
    let operation = body.operation.clone();
    let receipt = tokio::task::spawn_blocking(move || -> Result<_> {
        let _turn = turn;
        ensure!(!w.app.shutting_down(), "Daemon está cerrando");
        crate::defense::inspect(&w.app.store.root)?.check(&w.authority)?;
        crate::agenda::add_once(&w.app.mem(&id)?, &body.operation, &body.title)
    })
    .await
    .map_err(anyhow::Error::from)??;
    Ok(match receipt {
        Some(receipt) => (
            StatusCode::OK,
            Json(json!({"version":1,"operation":operation,"item":receipt.id})),
        ),
        None => (
            StatusCode::CONFLICT,
            Json(json!({"ok":false,"error":"Ese ID ya corresponde a otra tarea"})),
        ),
    })
}

#[derive(Deserialize)]
struct Orchestrate {
    root: u32,
    #[serde(default = "crate::orchestration::default_limit")]
    limit: u8,
}

async fn gateway_orchestrate(
    State(w): State<Web>,
    Path(id): Path<String>,
    Json(b): Json<Orchestrate>,
) -> Reply {
    w.trusted_ui()?;
    let report = crate::orchestration::execute(&w.app, &id, b.root, b.limit, false).await?;
    ok(json!(report))
}

async fn gateway_run(State(w): State<Web>, Path((id, run)): Path<(String, String)>) -> Reply {
    if !projects::valid_id(&run) {
        return Err(Error(anyhow::anyhow!("ID de trabajo no válido")));
    }
    let r = w.app.mem(&id)?.get_run(&run)?;
    ok(json!({
        "version":1,
        "project":id,
        "run":r.id,
        "status":r.status,
        "reply":clean(&r.reply),
        "requires_approval":r.status == "pending",
        "elapsed_ms":r.elapsed_ms
    }))
}

#[derive(Deserialize)]
struct Mode {
    mode: String,
}
async fn mode(State(w): State<Web>, Json(body): Json<Mode>) -> Reply {
    if !valid_mode(&body.mode) {
        return Err(Error(anyhow::anyhow!("Modo inválido")));
    }
    *w.app.mode.write().unwrap() = body.mode;
    ok(w.info())
}
async fn install_core(State(w): State<Web>, Json(req): Json<crate::upgrade::Install>) -> Reply {
    if w.local_approval() {
        return Err(Error(anyhow::anyhow!(
            "La instalación del núcleo requiere reiniciar DEM con --safe-ui."
        )));
    }
    let data =
        tokio::task::spawn_blocking(move || crate::upgrade::install(&w.app.mem("dem-core")?, req))
            .await
            .map_err(anyhow::Error::from)??;
    ok(data)
}
async fn source(State(w): State<Web>) -> Reply {
    let (m, notice) = tokio::task::spawn_blocking(move || -> Result<_> {
        let m = crate::source::open(&w.app.store)?;
        Ok((m, crate::source::draft_notice(&w.app.store)))
    })
    .await
    .map_err(anyhow::Error::from)??;
    ok(json!({"project":m,"notice":notice}))
}
#[derive(Deserialize)]
struct Current {
    current: String,
}
async fn agenda(State(w): State<Web>, Query(q): Query<Current>) -> Reply {
    let store = w.app.store.clone();
    ok(
        tokio::task::spawn_blocking(move || crate::agenda::portfolio(&store, &q.current))
            .await
            .map_err(anyhow::Error::from)??,
    )
}
async fn list(State(w): State<Web>) -> Reply {
    ok(json!({"projects":w.app.store.list()?}))
}
#[derive(Deserialize)]
struct Name {
    name: String,
}
async fn create(State(w): State<Web>, Json(b): Json<Name>) -> Reply {
    ok(json!({"project":w.app.store.create(&b.name)?}))
}
async fn meta(State(w): State<Web>, Path(id): Path<String>) -> Reply {
    ok(json!({"project":w.app.store.meta(&id)?}))
}
async fn delete(State(w): State<Web>, Path(id): Path<String>) -> Reply {
    w.trusted_ui()?;
    let m = w.app.mem(&id)?;
    let _guard = m.writable()?;
    if id != projects::STUDIO && id != projects::DEFAULT {
        w.app.android.disable(&m).await?;
    }
    w.app.store.delete(&id)?;
    ok(json!({"ok":true}))
}
async fn save(
    State(w): State<Web>,
    Path(id): Path<String>,
    Json(mut b): Json<ProjectMeta>,
) -> Reply {
    let m = w.app.mem(&id)?;
    let _guard = m.writable()?;
    let old = w.app.store.meta(&id)?;
    b.id = id;
    b.status = old.status;
    if b.visibility == "private" {
        b.status = "draft".into();
    }
    w.app.store.save(&b)?;
    ok(json!({"project":b}))
}
async fn publish(State(w): State<Web>, Path(id): Path<String>) -> Reply {
    w.trusted_ui()?;
    let m = w.app.mem(&id)?;
    let _guard = m.writable()?;
    let mut p = w.app.store.meta(&id)?;
    if id == projects::STUDIO {
        return Err(Error(anyhow::anyhow!("Activa Studio desde Termux")));
    }
    if p.status == "published" {
        p.status = "draft".into();
        p.visibility = "private".into();
    } else {
        p.status = "published".into();
        p.visibility = "public".into();
    }
    w.app.store.save(&p)?;
    ok(json!({"project":p}))
}
#[derive(Deserialize, Default)]
struct Params {
    days:Option<u32>,
    cursor: Option<String>,
    before: Option<String>,
    version: Option<u32>,
    path: Option<String>,
    q: Option<String>,
}
async fn wait_for_update(State(w): State<Web>, Path(id): Path<String>) -> Reply {
    w.app.store.meta(&id)?;
    w.app.wait_for_update(&id).await;
    ok(json!({"refresh":true}))
}
async fn state_view(
    State(w): State<Web>,
    Path(id): Path<String>,
    Query(p): Query<Params>,
) -> Reply {
    let meta = w.app.store.meta(&id)?;
    let dir = w.app.store.dir(&id)?;
    let mut data = tokio::task::spawn_blocking(move || {
        crate::snapshot::read(dir, p.before.as_deref(), p.cursor.as_deref())
    })
    .await
    .map_err(anyhow::Error::from)??;
    data["info"] = w.info();
    data["project"] = json!(meta);
    ok(data)
}
#[derive(Deserialize)]
struct Chat {
    query: String,
    #[serde(default)]
    client: String,
    #[serde(default)]
    studio_run: Option<String>,
    // Old clients still receive just a run identifier.
    #[serde(default)]
    wait_local_ms: u32,
}
fn local_wait(chat: &Chat) -> Option<std::time::Duration> {
    (chat.wait_local_ms != 0
        && chat.studio_run.is_none()
        && crate::nx_studio::matches_request(&chat.query))
        .then(|| std::time::Duration::from_millis(u64::from(chat.wait_local_ms.min(1200))))
}

#[test]
fn only_explicit_local_chats_may_wait() {
    let mut c: Chat = serde_json::from_value(json!({"query":":traducir Hola"})).unwrap();
    assert!(local_wait(&c).is_none());
    c.wait_local_ms = u32::MAX;
    assert_eq!(local_wait(&c).unwrap().as_millis(), 1200);
    c.studio_run = Some(String::from("run"));
    assert!(local_wait(&c).is_none());
    c.studio_run = None;
    c.query = String::from(":run pwd");
    assert!(local_wait(&c).is_none());
}

fn scoped_studio_run(w: &Web, origin: &str, run: &str) -> anyhow::Result<crate::memory::Run> {
    ensure!(projects::valid_id(run), "ID de trabajo no válido");
    w.app.store.meta(origin)?;
    let task = w.app.mem(projects::STUDIO)?.get_run(run)?;
    ensure!(
        task.ui_project.as_deref() == Some(origin),
        "La tarea pertenece a otro proyecto."
    );
    Ok(task)
}
async fn studio_task(State(w): State<Web>, Path((id, run)): Path<(String, String)>) -> Reply {
    ok(json!(scoped_studio_run(&w, &id, &run)?))
}
async fn chat(State(w): State<Web>, Path(id): Path<String>, Json(b): Json<Chat>) -> Reply {
    let entered = std::time::Instant::now();
    let wait = local_wait(&b);
    let routed = if let Some(run) = &b.studio_run {
        scoped_studio_run(&w, &id, run)?;
        if b.query != format!(":continue {run}") {
            return Err(Error(anyhow::anyhow!(
                "Usa la tarea indicada para retomar."
            )));
        }
        Some(b.query.clone())
    } else {
        crate::presence::studio_request(&w.app.store, &id, &b.query)?
    };
    let (target, query) = routed.map_or((id.as_str(), b.query), |query| (projects::STUDIO, query));
    let origin = (target != id).then_some(id.as_str());
    let (run, job) = w
        .app
        .start_tracked_from(target, Request::Query(query), &b.client, origin)
        .await?;
    // The tracked task performs all checks and commits the run. Waiting
    // on its handle cannot issue a second request. Timeout detaches it,
    // keeping /wait, /state and Stop available to the client.
    if let Some(limit) = wait.filter(|_| target == id) {
        let accepted_us = entered.elapsed().as_micros() as u64;
        let remaining = limit.saturating_sub(entered.elapsed());
        if let Ok(Ok(Ok(done))) = tokio::time::timeout(remaining, job).await {
            if done.id == run
                && done.provider == "Local"
                && done.steps.is_empty()
                && done.task_id.is_none()
                && done.resume_id.is_none()
                && matches!(done.status.as_str(), "done" | "failed" | "stopped")
            {
                let completed_us = entered.elapsed().as_micros() as u64;
                return ok(json!({"ok":true,"target":target,"run":run,
                    "local_result":done,"rss_kb":crate::presence::rss(),
                    "accepted_us":accepted_us,"completed_us":completed_us}));
            }
        }
    }
    ok(json!({"ok":true,"target":target,"run":run}))
}
#[derive(Deserialize)]
struct Decision {
    #[serde(default)]
    activate: bool,
    #[serde(default)]
    lab: bool,
    #[serde(default)]
    client: String,
    ticket: String,
    yes: bool,
    #[serde(default)]
    share: bool,
}
async fn decision(State(w): State<Web>, Path(id): Path<String>, Json(b): Json<Decision>) -> Reply {
    if b.yes && w.local_approval() {
        let (_, data) = w.app.mem(&id)?.pending(&b.ticket)?;
        let proposal: crate::agent::Proposal =
            serde_json::from_str(&data).context("Revisa la propuesta pendiente")?;
        if crate::defense::owner_only(&proposal.batch, b.lab, &id) {
            crate::defense::event(
                &w.app.store.root,
                "Autorización de terminal reservada al usuario local.",
            )?;
            return Err(Error(anyhow::anyhow!(
                "Usa la terminal local de DEM para revisar esta operación."
            )));
        }
    }
    drop(
        w.app
            .start_client(
                &id,
                if b.lab && b.yes {
                    Request::Trial {
                        activate: b.activate,
                        ticket: b.ticket,
                        share: b.share,
                    }
                } else {
                    Request::Decision {
                        ticket: b.ticket,
                        yes: b.yes,
                        share: b.share,
                    }
                },
                &b.client,
            )
            .await?,
    );
    ok(json!({"ok":true}))
}
async fn stop(State(w): State<Web>, Path(id): Path<String>) -> Reply {
    w.app.stop(&id)?;
    ok(json!({"ok":true}))
}
#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
enum MemCmd {
    Pin { text: String },
    Revise { id: i64, text: String },
    Forget { id: i64 },
    Clear { confirm: String },
}
async fn edit_memory(app: &Presence, m: &Memory, cmd: MemCmd) -> Result<()> {
    let _guard = m.writable()?;
    match cmd {
        MemCmd::Pin { text } => m.pin(&text),
        MemCmd::Revise { id, text } => m.revise40(id, &text),
        MemCmd::Forget { id } => m.forget(id),
        MemCmd::Clear { confirm } => {
            ensure!(confirm == "CONFIRMAR", "Falta confirmación");
            app.android.disable(m).await?;
            m.clear()
        }
    }
}
async fn memory(State(w): State<Web>, Path(id): Path<String>, Json(cmd): Json<MemCmd>) -> Reply {
    if !matches!(cmd, MemCmd::Pin { .. }) {
        w.trusted_ui()?;
    }
    let m = w.app.mem(&id)?;
    edit_memory(&w.app, &m, cmd).await?;
    ok(json!({"pins":m.pins()?}))
}
#[derive(Deserialize, Default)]
#[serde(default)]
struct JournalQuery {
    section: String,
    before: i64,
    thread: Option<String>,
    after: i64,
}
async fn journal(
    State(w): State<Web>,
    Path(id): Path<String>,
    Query(p): Query<JournalQuery>,
) -> Reply {
    let m = w.app.mem(&id)?;
    if let Some(thread) = p.thread {
        ok(crate::journal::thread(&m, &thread, p.after)?)
    } else {
        ok(crate::journal::list(&m, &p.section, p.before)?)
    }
}
async fn search(State(w): State<Web>, Path(id): Path<String>, Query(p): Query<Params>) -> Reply {
    let m = w.app.mem(&id)?;
    let query=p.q.unwrap_or_default();
    if let Some(days)=p.days{
        if !(1..=3650).contains(&days) || !(1..=320).contains(&query.trim().chars().count()){return Err(anyhow::anyhow!("Intervalo o tema inválido").into());}
        return ok(crate::meaning::timeline41(&m.db()?,&query,crate::memory::now(),days).map_err(anyhow::Error::from)?);
    }
    ok(json!({"matches":m.search(&query)?}))
}
async fn files(State(w): State<Web>, Path(id): Path<String>, Query(p): Query<Params>) -> Reply {
    let dir = w.app.store.dir(&id)?;
    let base = projects::version_dir(&dir, p.version)?;
    ok(json!({"files":projects::files(&base)?,"versions":projects::versions(&dir)?}))
}
async fn file(State(w): State<Web>, Path(id): Path<String>, Query(p): Query<Params>) -> Reply {
    let base = projects::version_dir(&w.app.store.dir(&id)?, p.version)?;
    let content = projects::read_text(&base, &p.path.unwrap_or_default())?;
    ok(json!({"revision":projects::hash(&content),"content":content}))
}
#[derive(Deserialize)]
struct Change {
    path: String,
    content: String,
    revision: String,
}
async fn edit(State(w): State<Web>, Path(id): Path<String>, Json(b): Json<Change>) -> Reply {
    let m = w.app.mem(&id)?;
    let v = tokio::task::spawn_blocking(move || -> Result<u32> {
        let _guard = m.writable()?;
        projects::apply(&m.dir, &[(b.path, Some(b.content), b.revision)])
    })
    .await
    .map_err(anyhow::Error::from)??;
    ok(json!({"version":v}))
}
#[derive(Deserialize)]
struct Restore {
    version: u32,
}
async fn restore(State(w): State<Web>, Path(id): Path<String>, Json(b): Json<Restore>) -> Reply {
    w.trusted_ui()?;
    let m = w.app.mem(&id)?;
    let v = tokio::task::spawn_blocking(move || -> Result<u32> {
        let _guard = m.writable()?;
        projects::restore(&m.dir, b.version)
    })
    .await
    .map_err(anyhow::Error::from)??;
    ok(json!({"version":v}))
}

fn mime(path: &str) -> &'static str {
    match path
        .rsplit('.')
        .next()
        .unwrap_or_default()
        .to_lowercase()
        .as_str()
    {
        "html" | "htm" => "text/html; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "gif" => "image/gif",
        "ico" => "image/x-icon",
        "json" => "application/json",
        "md" | "txt" => "text/plain; charset=utf-8",
        "woff2" => "font/woff2",
        "wasm" => "application/wasm",
        "mp3" => "audio/mpeg",
        "wav" => "audio/wav",
        "mp4" => "video/mp4",
        _ => "application/octet-stream",
    }
}
fn resource(path: &str, data: Vec<u8>, policy: &str) -> Response {
    (
        [
            (header::CONTENT_TYPE, mime(path)),
            (header::CONTENT_SECURITY_POLICY, policy),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
            (header::REFERRER_POLICY, "no-referrer"),
            (header::CACHE_CONTROL, "no-store"),
        ],
        data,
    )
        .into_response()
}
fn studio(w: &Web, name: &str, safe: bool) -> Response {
    match w.app.store.asset(name,w.safe||safe){
        Ok(text)=>resource(name,text.into_bytes(),"default-src 'none'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:; connect-src 'self'; frame-src 'self'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'"),
        Err(_)=>StatusCode::NOT_FOUND.into_response()
    }
}
async fn index(State(w): State<Web>) -> Response {
    studio(&w, "index.html", false)
}
async fn safe_index(State(w): State<Web>) -> Response {
    studio(&w, "index.html", true)
}
async fn module_asset(State(w): State<Web>, Path(name): Path<String>) -> Response {
    let path = format!("modules/{name}");
    if !crate::component::is_file(&path) {
        return StatusCode::NOT_FOUND.into_response();
    }
    studio(&w, &path, false)
}
async fn asset(State(w): State<Web>, uri: axum::http::Uri) -> Response {
    studio(
        &w,
        uri.path().rsplit('/').next().unwrap_or_default(),
        uri.path().starts_with("/safe/"),
    )
}
fn view(w: &Web, id: &str, path: &str, key: Option<&str>, inspect: bool) -> Response {
    let check = || -> Result<Vec<u8>> {
        let meta = w.app.store.meta(id)?;
        match key {
            Some(k) if k == w.preview => {}
            None if meta.status == "published"
                && meta.visibility != "private"
                && id != projects::STUDIO => {}
            _ => bail!("Reservado"),
        }
        if id == projects::STUDIO && path == "modules.js" {
            let mut data = std::collections::BTreeMap::new();
            crate::component::collect(&w.app.store.dir(id)?, &mut data)?;
            return Ok(crate::component::manifest(&data).into_bytes());
        }
        w.app.store.serve(id, path)
    };
    match check() {
        Ok(mut data) => {
            if inspect && key.is_some() && path == "index.html" {
                let inject = format!("<script>{}</script>", include_str!("../studio/picker.js"));
                let insertion = data
                    .windows(6)
                    .position(|s| s.eq_ignore_ascii_case(b"<head>"))
                    .map(|n| n + 6)
                    .unwrap_or(0);
                data.splice(insertion..insertion, inject.into_bytes());
            }
            let base = if let Some(k) = key {
                format!("view/{k}")
            } else {
                "p".into()
            };
            let origin = format!("http://127.0.0.1:{}/{base}/{id}/", w.port);
            let policy=format!("sandbox allow-scripts allow-forms allow-modals; default-src 'none'; script-src 'unsafe-inline' {origin}; style-src 'unsafe-inline' {origin}; img-src data: blob: {origin}; font-src data: {origin}; media-src blob: {origin}; connect-src {origin}; base-uri 'none'; form-action 'none'");
            let mut r = resource(path, data, &policy);
            r.headers_mut().insert(
                header::ACCESS_CONTROL_ALLOW_ORIGIN,
                HeaderValue::from_static("*"),
            );
            r
        }
        Err(_) => StatusCode::NOT_FOUND.into_response(),
    }
}
async fn preview_index(
    State(w): State<Web>,
    Path((key, id)): Path<(String, String)>,
    Query(p): Query<Params>,
) -> Response {
    view(
        &w,
        &id,
        "index.html",
        Some(&key),
        p.q.as_deref() == Some("pick"),
    )
}
async fn preview(
    State(w): State<Web>,
    Path((key, id, path)): Path<(String, String, String)>,
) -> Response {
    view(&w, &id, &path, Some(&key), false)
}
async fn public_index(State(w): State<Web>, Path(id): Path<String>) -> Response {
    view(&w, &id, "index.html", None, false)
}
async fn public_file(State(w): State<Web>, Path((id, path)): Path<(String, String)>) -> Response {
    view(&w, &id, &path, None, false)
}

#[derive(Deserialize)]
struct LivePoll {
    client: String,
    project: String,
    since: Option<String>,
}
async fn live_state(State(w): State<Web>, Query(q): Query<LivePoll>) -> Reply {
    if let Some(ref cursor) = q.since {
        if !w.app.live.wait(cursor).await {
            return ok(json!({"idle":true}));
        }
    }
    ok(w.app
        .live
        .snapshot(&w.app.store, &q.client, &q.project, q.since.is_some())?)
}
#[derive(Deserialize)]
struct ChangeSet {
    base: u64,
    project: String,
    client: String,
    changes: Vec<crate::live::Op>,
}
async fn live_change(State(w): State<Web>, Json(c): Json<ChangeSet>) -> Reply {
    w.app.store.meta(&c.project)?;
    w.app
        .live
        .change(&c.project, &c.client, Some(c.base), &c.changes)?;
    ok(w.app
        .live
        .snapshot(&w.app.store, &c.client, &c.project, true)?)
}
async fn live_report(State(w): State<Web>, Json(s): Json<crate::live::Screen>) -> Reply {
    w.app.live.report(s)?;
    ok(json!({"ok":true}))
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Activation {
    version: Option<u32>,
    digest: Option<String>,
}
async fn studio_action(State(w): State<Web>, Json(body): Json<Activation>) -> Reply {
    let app = w.app.clone();
    let data = tokio::task::spawn_blocking(move || -> Result<_> {
        let m = app.mem(projects::STUDIO)?;
        let _guard = m.writable()?;
        let mut d = app.store.review(body.version, body.digest.as_deref())?;
        if let (Some(v), None) = (body.version, &body.digest) {
            let dir = projects::version_dir(&m.dir, Some(v))?;
            d["preview"] = json!(app.lab.make(&dir, None, "", None)?);
        }
        if body.digest.is_some() {
            app.live.notify();
        }
        Ok(d)
    })
    .await
    .map_err(anyhow::Error::from)??;
    ok(data)
}

async fn lab_preview(State(w): State<Web>, Json(body): Json<crate::lab::Draft>) -> Reply {
    let dir = w.app.store.dir(projects::STUDIO)?;
    let preview = w.app.lab.make(&dir, Some(body), "", None)?;
    ok(json!({"preview":preview}))
}
async fn lab_result(State(w): State<Web>, Json(body): Json<crate::lab::ResultSet>) -> Reply {
    w.app.lab.finish(body)?;
    ok(json!({"ok":true}))
}
async fn lab_asset(State(w): State<Web>, Path((key, path)): Path<(String, String)>) -> Response {
    let Some(text) = w.app.lab.file(&key, &path) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let origin = format!("http://127.0.0.1:{}/lab/{key}/", w.port);
    let csp=format!("sandbox allow-scripts; default-src 'none'; script-src {origin}; style-src 'unsafe-inline' {origin}; img-src data: blob:; font-src data:; connect-src 'none'; frame-src 'none'; base-uri 'none'; form-action 'none'");
    let mut r = resource(&path, text.into_bytes(), &csp);
    r.headers_mut().insert(
        header::ACCESS_CONTROL_ALLOW_ORIGIN,
        HeaderValue::from_static("*"),
    );
    r
}

#[derive(Deserialize)]
struct Upload {
    jpeg: String,
}
async fn save_photo(State(w): State<Web>, Json(b): Json<Upload>) -> Reply {
    ok(json!({"key":crate::universe::upload(&w.app.store,&b.jpeg)?}))
}
#[derive(Deserialize)]
struct Photo {
    key: String,
}
async fn load_photo(State(w): State<Web>, Query(q): Query<Photo>) -> Reply {
    ok(json!({"jpeg":crate::universe::load(&w.app.store,&q.key)?}))
}
async fn android(
    State(w): State<Web>,
    Path(id): Path<String>,
    Json(req): Json<crate::android::Request>,
) -> Reply {
    w.trusted_ui()?;
    ok(w.app.android.handle(w.app.mem(&id)?, &id, req).await?)
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct UploadName {
    name: String,
}

async fn upload_book(
    State(w): State<Web>,
    Path(id): Path<String>,
    Query(upload): Query<UploadName>,
    body: axum::body::Bytes,
) -> Reply {
    w.trusted_ui()?;
    if upload.name.len() > 768 || upload.name.contains(['/', '\\']) {
        return Err(Error(anyhow::anyhow!("Indica solo el nombre del libro.")));
    }
    let msg = crate::study_books::add(&w.app, &w.app.mem(&id)?, &upload.name, &body, None).await?;
    ok(json!({"message":msg}))
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct StudyAction {
    op: String,
    q: Option<String>,
    doc: Option<i64>,
    enabled: Option<bool>,
}
async fn study_action(
    State(w): State<Web>,
    Path(id): Path<String>,
    Json(b): Json<StudyAction>,
) -> Reply {
    w.trusted_ui()?;
    let m = w.app.mem(&id)?;
    match b.op.as_str() {
        "list" => ok(crate::study::catalog(&m)?),
        "ask" | "explain" => ok(json!(
            crate::study::ask(
                &w.app,
                &m,
                b.q.as_deref().context("Indica el tema.")?,
                b.op == "explain"
            )
            .await?
        )),
        "refresh" => ok(json!({"message":crate::study::refresh(&m).await?})),
        "context" => {
            let _guard = m.writable()?;
            crate::study::set_context(&m, b.enabled.context("Indica tu preferencia.")?)?;
            ok(crate::study::catalog(&m)?)
        }
        "online" => {
            let _guard = m.writable()?;
            crate::study::set_online(&m, b.enabled.context("Indica tu preferencia.")?)?;
            ok(crate::study::catalog(&m)?)
        }
        "remove" => {
            let _guard = m.writable()?;
            crate::study::remove(&m, b.doc.context("Selecciona la fuente.")?)?;
            ok(crate::study::catalog(&m)?)
        }
        _ => Err(Error(anyhow::anyhow!(
            "Operación de biblioteca desconocida."
        ))),
    }
}
async fn plugin_action(
    State(w): State<Web>,
    Path(id): Path<String>,
    Json(req): Json<crate::plugins::Request>,
) -> Reply {
    w.trusted_ui()?;
    ok(crate::plugins::handle(&w.app, &id, req).await?)
}
async fn intent(State(w): State<Web>, Path(id): Path<String>, Json(b): Json<Chat>) -> Reply {
    ensure_size(&b.query)?;
    if crate::nx_studio::matches_request(&b.query) {
        w.app.store.meta(&id)?;
        return ok(json!({"kind":"local","target":id}));
    }
    let routed = crate::agenda::in_project(&w.app.store, &b.query)?;
    let (id, q) = routed
        .as_ref()
        .map_or((id.as_str(), b.query.as_str()), |(to, task)| {
            (to.as_str(), task.as_str())
        });
    if let Some(mut req) = crate::plugins::intent(q) {
        if !matches!(req.op.as_str(), "list" | "query") {
            req.op = "list".into();
            req.query.clear();
        }
        return ok(json!({"kind":"plugin","request":req,"target":id}));
    }
    let m = w.app.mem(id)?;
    if crate::workspace::explicit_creation(q) {
        return ok(json!({"kind":"local","target":id}));
    }
    if crate::reaction::decide(&m, q)?.is_some() {
        return ok(json!({"kind":"reaction","target":id}));
    }
    if let Some(q) = crate::study::question(q) {
        return ok(json!({"kind":"study","q":q,"target":id}));
    }
    use crate::agenda::Navigation;
    if let Some(nav) = crate::agenda::navigate(&w.app.store, &b.query)? {
        return ok(match nav {
            Navigation::List => json!({"kind":"projects"}),
            Navigation::Create(name) => json!({"kind":"newProject","name":name}),
            Navigation::Open(target) => json!({"kind":"openProject","target":target}),
        });
    }
    if let Some((target, task)) = &routed {
        return ok(json!({"kind":"local","target":target,"task":task}));
    }
    if crate::agenda::recognized(&b.query) || crate::agenda::title_reply(&m, q)?.is_some() {
        return ok(json!({"kind":"local","target":id}));
    }
    if let Some(op) = crate::android::intent(&b.query) {
        return ok(json!({"kind":"android","op":op,"target":id}));
    }
    if crate::presence::layout_reply(&w.app.store, id, q)?.is_some()
        || crate::component::relocation(&w.app.store, q)?.is_some()
    {
        return ok(json!({"kind":"snippet","target":projects::STUDIO}));
    }
    let (direct, _) = crate::continuity::resolve(id, q, &m, None, true)?;
    if direct.destination(id) == projects::STUDIO && w.app.router.read().unwrap().names().is_empty()
    {
        let dir = w.app.store.dir(projects::STUDIO)?;
        if crate::component::offline_theme(q, &dir).is_some()
            || (crate::intent::mutation(id, q)
                && crate::intent::allows_studio(id, q)
                && (crate::component::offline_cube(q, &dir).is_some()
                    || crate::component::visual_role(q) == crate::component::VisualRole::Ask))
        {
            return ok(json!({"kind":"snippet","target":projects::STUDIO}));
        }
    }
    ok(json!({"kind":direct.kind(),"target":direct.destination(id)}))
}
fn ensure_size(s: &str) -> Result<()> {
    ensure!(s.len() <= 24000, "La petición supera 24 000 bytes");
    Ok(())
}

#[derive(Deserialize)]
struct BaseRequest {
    confirm: Option<String>,
}
async fn base_version(State(w): State<Web>, Json(req): Json<BaseRequest>) -> Reply {
    let m = w.app.mem(projects::STUDIO)?;
    let _guard = m.writable()?;
    let digest = crate::source::fingerprint(&m.dir)?;
    if let Some(loaded) = req.confirm {
        if loaded != digest {
            return Err(Error(anyhow::anyhow!(
                "El borrador ha cambiado. Revísalo de nuevo."
            )));
        }
        let version = crate::source::write_base(&m.dir, true)?;
        return ok(json!({"version":version}));
    }
    ok(json!({"digest":digest}))
}

#[derive(Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
struct Routine {
    op: String,
    name: String,
    task: String,
    event: String,
    enabled: bool,
    client: String,
}
async fn dashboard(State(w): State<Web>, Path(id): Path<String>) -> Reply {
    let m = w.app.mem(&id)?;
    let goals=m.open_goals()?.into_iter().map(|g|json!({"id":g.id,"task":crate::memory::clip(&g.prompt,240),"status":g.status,"steps":g.steps.iter().filter(|s|s.state=="done").count(),"note":crate::memory::clip(&g.reply,155)})).collect::<Vec<_>>();
    let mut modules = vec![];
    let studio = w.app.store.dir(projects::STUDIO)?;
    for path in ["extension.js", "studio.css", "index.html"] {
        if let Ok(text) = projects::read_text(&studio, path) {
            for row in text
                .lines()
                .filter_map(|s| {
                    s.trim()
                        .strip_prefix("/* DEM:")
                        .or_else(|| s.trim().strip_prefix("<!-- DEM:"))
                })
                .take(40)
            {
                if let Some(name) = row
                    .split_whitespace()
                    .next()
                    .filter(|n| projects::valid_id(n))
                {
                    modules.push(json!({"path":path,"name":name}));
                }
            }
        }
    }
    for f in projects::files(&studio)? {
        if let Some(name) = crate::component::name(&f.path) {
            modules.push(json!({"name":name,"path":f.path}));
        }
    }
    ok(json!({"routines":m.routines()?,"goals":goals,"modules":modules}))
}
async fn routine(State(w): State<Web>, Path(id): Path<String>, Json(b): Json<Routine>) -> Reply {
    let m = w.app.mem(&id)?;
    let _guard = m.writable()?;
    match b.op.as_str() {
        "save" => {
            crate::mission::remember(&m, &b.name, &b.task, &b.event)?;
        }
        "delete" => m.remove_routine(&b.name)?,
        "dismiss" => {
            let mut goal = m.resume(Some(&b.name))?;
            goal.status = "archived".into();
            m.save(&mut goal, None)?;
        }
        "execute" => {
            let Some(row) = m
                .routines()?
                .into_iter()
                .find(|v| v["name"] == b.name && v["event"] == b.event && v["enabled"] == true)
            else {
                return ok(json!({"changed":false}));
            };
            if !projects::valid_id(&b.client) {
                return Err(Error(anyhow::anyhow!("Pestaña desconocida")));
            }
            let ops: Vec<crate::live::Op> =
                serde_json::from_value(row["ops"].clone()).map_err(anyhow::Error::from)?;
            let changed = w.app.live.routine(&id, &b.client, &ops)?;
            if changed {
                let mut r = crate::memory::Run::new(
                    &format!(":hacer {}", b.name),
                    "local",
                    &m.dir.to_string_lossy(),
                )?;
                r.goal = format!("Rutina · {}", b.name);
                r.provider = "Evento local".into();
                r.criteria = crate::mission::describe(&ops);
                crate::mission::focus(&mut r, &ops);
                r.evidence = "Ajustes guardados".into();
                r.finish(
                    "done",
                    &format!(
                        "Rutina aplicada por evento · {}. Usa :ui deshacer para revertir.",
                        b.event
                    ),
                );
                m.save(&mut r, None)?;
            }
            return ok(json!({"changed":changed}));
        }
        "toggle" => {
            let mut d = m
                .routines()?
                .into_iter()
                .find(|v| v["name"] == b.name)
                .ok_or_else(|| anyhow::anyhow!("Rutina inexistente"))?;
            d["enabled"] = json!(b.enabled);
            m.save_routine(&b.name, &d)?;
        }
        _ => return Err(Error(anyhow::anyhow!("Acción de rutina desconocida"))),
    }
    ok(json!({"saved":true}))
}

#[derive(Deserialize)]
struct WorkspaceQuery {
    after: Option<i64>,
    q: Option<String>,
}
#[derive(Deserialize)]
struct WorkspaceSave {
    id: Option<i64>,
    revision: Option<i64>,
    title: String,
    body: String,
}
async fn workspace_list(
    State(w): State<Web>,
    Path(id): Path<String>,
    Query(q): Query<WorkspaceQuery>,
) -> Reply {
    w.trusted_ui()?;
    let data = tokio::task::spawn_blocking(move || -> Result<Value> {
        let m = w.app.mem(&id)?;
        let db = m.db()?;
        if let Some(query) = q.q {
            return Ok(json!({"matches":crate::workspace::search(&db,&query)?}));
        }
        Ok(json!({"pages":crate::workspace::list(&db,q.after.unwrap_or(0))?}))
    })
    .await
    .map_err(anyhow::Error::from)??;
    ok(data)
}
async fn workspace_get(State(w): State<Web>, Path((id, page)): Path<(String, i64)>) -> Reply {
    w.trusted_ui()?;
    let data = tokio::task::spawn_blocking(move || -> Result<Value> {
        let m = w.app.mem(&id)?;
        Ok(json!({"page":crate::workspace::get(&m.db()?,page)?}))
    })
    .await
    .map_err(anyhow::Error::from)??;
    ok(data)
}
async fn workspace_save(
    State(w): State<Web>,
    Path(id): Path<String>,
    Json(b): Json<WorkspaceSave>,
) -> Reply {
    w.trusted_ui()?;
    let data = tokio::task::spawn_blocking(move || -> Result<Value> {
        let m = w.app.mem(&id)?;
        let _guard = m.writable()?;
        let db = m.db()?;
        let page = match (b.id, b.revision) {
            (None, None) => crate::workspace::create(&db, &b.title, &b.body)?,
            (Some(id), Some(rev)) => {
                crate::workspace::update(&db, id, rev, &b.title, &b.body)?;
                id
            }
            _ => bail!("Falta ID o revisión"),
        };
        Ok(json!({"page":crate::workspace::get(&db,page)?}))
    })
    .await
    .map_err(anyhow::Error::from)??;
    ok(data)
}

#[derive(Deserialize)]
struct WorkspaceContext {
    enabled: bool,
}
async fn workspace_context_get(State(w): State<Web>, Path(id): Path<String>) -> Reply {
    w.trusted_ui()?;
    let m = w.app.mem(&id)?;
    ok(json!({"enabled":crate::workspace::context_enabled(&m.db()?)?}))
}
async fn workspace_context_set(
    State(w): State<Web>,
    Path(id): Path<String>,
    Json(b): Json<WorkspaceContext>,
) -> Reply {
    w.trusted_ui()?;
    let m = w.app.mem(&id)?;
    let _guard = m.writable()?;
    crate::workspace::set_context(&m.db()?, b.enabled)?;
    ok(json!({"enabled":b.enabled}))
}

#[test]
fn agenda_serializes_only_the_same_project() {
    let queues = AgendaWrites::default();
    let first = queues.project("faro").try_lock_owned().unwrap();
    assert!(queues.project("faro").try_lock_owned().is_err());
    assert!(queues.project("taller").try_lock_owned().is_ok());
    drop(first);
    assert!(queues.project("faro").try_lock_owned().is_ok());
    assert_eq!(queues.projects.lock().unwrap().len(), 1);
}
