mod agenda;
mod agent;
mod android;
mod api_manager;
mod archive;
mod catalog;
mod cognition;
mod commands;
mod component;
mod config;
mod continuity;
mod conversation;
mod daemon;
mod defense;
mod dialogue;
mod evolution;
mod gateway;
mod gateway_candidates;
mod gateway_policy;
mod hce;
mod hce_nx;
mod nx_quick;
mod nx_literal;
mod nx_studio;
#[cfg(feature = "nx-bilingual")]
mod nx_mobile;
#[cfg(feature="nx-bilingual")]
mod forecast41;
mod intent;
mod journal;
mod lab;
mod live;
mod mcp;
mod meaning;
mod memory;
mod mission;
mod oauth;
mod objective;
mod orchestration;
mod plugin_api;
mod plugins;
mod policy_bench;
mod portrait;
mod presence;
mod projects;
mod reaction;
mod resolution;
mod review;
mod router;
mod safety;
mod snapshot;
mod source;
mod study;
mod study_books;
mod study_rust;
mod universe;
mod upgrade;
mod visual;
mod web_server;
mod workspace;

use anyhow::{bail, ensure, Context, Result};
use clap::Parser;
use config::Config;
use memory::{clean, Run};
use presence::{Presence, Request};
use std::{
    io::{self, Write},
    sync::Arc,
};

#[derive(Parser)]
#[command(author, display_name = "DEM", version = concat!("v", env!("CARGO_PKG_VERSION")), about = "DEM · Presencia local para Termux y Linux")]
struct Args {
    /// Realiza una petición sin iniciar el servidor.
    #[arg(short = 'q', long = "query")]
    query: Option<String>,
    #[arg(long, default_value = "principal")]
    project: String,
    #[arg(short = 'p', long)]
    profile: Option<String>,
    #[arg(short = 'm', long)]
    mode: Option<String>,
    #[arg(short = 'w', long)]
    port: Option<u16>,
    /// Sirve Studio sin abrir el intérprete.
    #[arg(long, conflicts_with = "query")]
    serve: bool,
    /// Servidor local supervisado, sin intérprete.
    #[arg(long,conflicts_with_all=["query","serve","open","no_web","reset_ui","daemon_status"])]
    daemon: bool,
    /// Consulta el estado de Daemon sin iniciarlo.
    #[arg(long,conflicts_with_all=["query","serve","open","no_web","reset_ui","daemon"])]
    daemon_status: bool,
    /// Comprobación sintética; no usa red, claves ni proyectos.
    #[arg(long, conflicts_with_all=["query","serve","daemon","daemon_status","open","no_web","reset_ui"])]
    hce_gateway_selftest: bool,
    /// Evaluación pura HCE-NX, sin proyectos, modelos o red.
    #[arg(long, conflicts_with_all=["query","serve","daemon","daemon_status","open","reset_ui"])]
    hce_nx_eval: Option<String>,
    /// Respuesta breve local sin acciones. Requiere Qwen local para lo que PAL no resuelve.
    #[arg(long, conflicts_with_all=["query","serve","daemon","daemon_status","open","reset_ui","hce_nx_eval"])]
    hce_nx_quick: Option<String>,
    /// Compara pares en español e inglés por JSONL local, sin proyectos ni acciones.
    #[cfg(feature = "nx-bilingual")]
    #[arg(long, exclusive = true, value_name = "ASSETS")]
    hce_nx_bilingual: Option<std::path::PathBuf>,
    /// Restringir la salida a una letra entre dos o cuatro opciones.
    #[arg(long, requires="hce_nx_quick",value_parser=["2","4"])]
    nx_choices: Option<String>,
    /// Diagnóstico OpenRouter separado y desactivado por defecto.
    #[arg(long, conflicts_with_all=["hce_gateway_selftest","query","serve","daemon","daemon_status","open","no_web","reset_ui"])]
    hce_openrouter_diagnostic: bool,
    #[arg(long, conflicts_with_all=["hce_gateway_selftest","hce_openrouter_diagnostic","query","serve","daemon","daemon_status","open","no_web","reset_ui"])]
    hce_compare_candidates: Option<std::path::PathBuf>,
    /// Vista previa local de la preferencia y candidatos; no hace solicitudes.
    #[arg(long, conflicts_with_all=["hce_gateway_selftest","hce_openrouter_diagnostic","hce_compare_candidates","query","serve","daemon","daemon_status","open","no_web","reset_ui"])]
    hce_gateway_preview: Option<std::path::PathBuf>,
    /// Compara dos políticas sobre las mismas pruebas sintéticas sin llamar a modelos.
    #[arg(long, conflicts_with_all=["hce_gateway_selftest","hce_openrouter_diagnostic","hce_compare_candidates","hce_gateway_preview","query","serve","daemon","daemon_status","open","no_web","reset_ui"])]
    hce_compare_policy: Option<std::path::PathBuf>,
    /// Abre el enlace de sesión en el navegador de Android.
    #[arg(long, conflicts_with = "query")]
    open: bool,
    /// Usa la interfaz original integrada en el binario.
    #[arg(long)]
    safe_ui: bool,
    /// Restaura la interfaz integrada y sale.
    #[arg(long)]
    reset_ui: bool,
    /// Solo terminal.
    #[arg(long,conflicts_with_all=["serve","open"])]
    no_web: bool,
}
const HELP:&str=":pagina-historial ID · :pagina-restaurar ID actual anterior · :pagina-vincular origen destino tipo · :pagina-relaciones ID\n:pagina-contexto [si/no] · :pagina-buscar tema · :paginas [después de ID] · :pagina ID · :pagina-nueva título | contenido · :pagina-editar ID revisión | título | contenido\n:plugins · :github dueño/repo · :gmail tema · :drive libro · :maps lugar · :ruta origen | destino
:outlook tema · :onedrive archivo · :gcal · :mcal · :plugins conectar gmail
:estudiar RUTA · :biblioteca · :biblioteca vincular CARPETA · :biblioteca sincronizar
:investigar tema · :explicar tema (envía cuatro pasajes como máximo al modelo) · :biblioteca actualizar
:android · :bateria · :carga tarea · :android avisos si · :android apagar
:agenda  ·  :tareas  ·  :aviso tarea en 10 minutos  ·  :tarea título | alta | mañana  ·  :plan objetivo | paso 1 | paso 2
:paso [n]  ·  :orquestar ID [límite]  ·  :orquestar-plan ID [límite]  ·  :verifica n  ·  :hecha n  ·  :bloquear n motivo  ·  :reabrir n  ·  :vence n fecha  ·  :prioridad n alta
:projects  ·  :new nombre  ·  :use id  ·  :studio  ·  :source  ·  :shell  ·  :status  ·  :history
:respaldo-memoria  ·  :restaurar-memoria ID
:contexto  ·  :cronologia días tema  ·  :recordar tema  ·  :remember texto  ·  :actualizar-nota número texto  ·  :memory  ·  :find texto  ·  :forget número  ·  :clear CONFIRMAR
:retrato  ·  :ui  ·  :ui color #2DD4BF  ·  :ui deshacer  ·  :improve objetivo  ·  :core test  ·  :auto código [compartir]
:files  ·  :read ruta  ·  :search texto  ·  :cd ruta (@ vuelve al proyecto)
:comando nombre instrucción  ·  :comandos  ·  :ejecutar nombre  ·  :eliminar-comando nombre
:run orden  ·  :objetivos  ·  :evolucion [base|comparar]  ·  :vision [cliente]  ·  :rutinas  ·  :hacer nombre
:rutina nombre | tarea  ·  :responder id texto
:pending  ·  :approve código  ·  :reject código  ·  :stop  ·  :continue
:mapa tema  ·  :ui fondo aurora  ·  :ui efecto estrellas  ·  :css nombre código  ·  :js nombre código
:modulo JSON  ·  :mover nombre before selector  ·  :html nombre código  ·  :editar archivo antes => después  ·  :quitar nombre
:defensa  ·  :proteger  ·  :recuperar CONFIRMAR  ·  :reanudar-modelos CONFIRMAR\n:mcp herramientas  ·  :mcp diagnostico  ·  :mcp leer RUTA  ·  :mcp lote [rutas JSON]\n:api  ·  :api set  ·  :activate versión  ·  :reset-ui  ·  exit";
fn print_run(r: &Run) {
    if r.reaction.is_some() && r.status == "done" {
        println!("{}", clean(&r.reply));
        return;
    }
    println!("\n[{}] {}   {} ms", r.status, clean(&r.goal), r.elapsed_ms);
    for condition in &r.criteria {
        println!("  · {}", clean(condition));
    }
    for step in &r.steps {
        println!(
            "  {} · {} · {}\n{}",
            step.tool,
            clean(&step.label),
            step.state,
            clean(&step.output)
        );
    }
    println!("{}", clean(&r.reply));
    if r.status == "pending" {
        if r.lab.is_none()
            && r.rounds > 0
            && r.steps
                .last()
                .is_some_and(|s| matches!(s.tool.as_str(), "patch_file" | "write_file"))
        {
            println!("En DEM Core puedes usar :auto {} para probar en una copia. Añade compartir para enviar diagnósticos y permitir una corrección automática con diagnóstico con ejecución de Cargo.",r.ticket);
        }
        println!(
            "Revisa el plan. Confirma con :approve {} o descarta con :reject {}",
            r.ticket, r.ticket
        );
    }
}
async fn query(app: &Arc<Presence>, id: &mut String, line: &str, interactive: bool) -> Result<()> {
    let (cmd, arg) = line.split_once(' ').unwrap_or((line, ""));
    let arg = arg.trim();
    match cmd {
        ":mcp" => {
            defense::status(&app.store.root)?.allow()?;
            let receipt = mcp::cli(&app.store.dir(id)?, arg,interactive).await?;
            println!("{}", serde_json::to_string_pretty(&receipt)?);
            return Ok(());
        }
        ":defensa" => {
            println!("{}", defense::status(&app.store.root)?.summary());
            return Ok(());
        }
        ":proteger" => {
            app.protect("Pausa solicitada en la terminal.")?;
            println!("{}", defense::PAUSED);
            return Ok(());
        }
        ":reanudar-modelos" => {
            ensure!(
                arg == "CONFIRMAR",
                "Usa :reanudar-modelos CONFIRMAR en la terminal local."
            );
            defense::resume_models(&app.store.root)?;
            println!("Acceso a los modelos restablecido.");
            return Ok(());
        }
        ":recuperar" => {
            ensure!(arg == "CONFIRMAR", "{}", defense::RECOVERY);
            defense::recover(&app.store.root)?;
            println!("Activada la base integrada. Se conservaron los proyectos. Usa exit y vuelve a iniciar dem --open para obtener un enlace nuevo.");
            return Ok(());
        }
        _ => {}
    }
    defense::inspect(&app.store.root)?.allow()?;
    if cmd == ":vision" {
        let m = app.mem(id)?;
        let report = if let Some(name) = arg.strip_prefix("imagen ") {
            let defense = defense::status(&app.store.root)?;
            defense.check_model(&defense.generation)?;
            live::image_review(&m.dir, name.trim()).await?
        } else {
            app.live.vision(id, arg)?
        };
        println!("{}", serde_json::to_string_pretty(&report)?);
        return Ok(());
    }
    if cmd == ":evolucion" {
        let m = app.mem(id)?;
        let report = match arg {
            "" | "informe" => evolution::report(&m)?,
            "base" => evolution::checkpoint(&m)?,
            "comparar" => evolution::compare(&m)?,
            _ => bail!("Usa :evolucion [base|comparar]"),
        };
        println!("{}", serde_json::to_string_pretty(&report)?);
        return Ok(());
    }
    if cmd == ":orquestar-plan" {
        let (root, limit) = orchestration::parse(arg)?;
        let report = orchestration::preview(app, id, root, limit)?;
        println!("{}", serde_json::to_string_pretty(&report)?);
        return Ok(());
    }
    if cmd == ":orquestar" {
        let (root, limit) = orchestration::parse(arg)?;
        let report = orchestration::execute(app, id, root, limit, true).await?;
        println!("{}", serde_json::to_string_pretty(&report)?);
        return Ok(());
    }
    let routed = agenda::in_project(&app.store, line)?;
    let line = if let Some((target, task)) = &routed {
        id.clone_from(target);
        println!("Proyecto · {id}");
        task.as_str()
    } else {
        line
    };
    if let Some(req) = plugins::intent(line) {
        return plugins::cli(app, id, req).await;
    }
    if matches!(
        cmd,
        ":estudiar" | ":biblioteca" | ":investigar" | ":explicar" | ":estudio"
    ) || study::question(line).is_some()
    {
        println!(
            "{}",
            clean(&study_books::cli(app, &app.mem(id)?, line).await?)
        );
        return Ok(());
    }
    if !agenda::recognized(line) && android::cli(app, id, line).await? {
        return Ok(());
    }
    if let Some(nav) = agenda::navigate(&app.store, line)? {
        match nav {
            agenda::Navigation::List => println!("{}", agenda::list(&app.store)?),
            agenda::Navigation::Create(name) => {
                *id = app.store.create(&name)?.id;
                println!("Proyecto creado · {id}");
            }
            agenda::Navigation::Open(target) => {
                *id = target;
                println!("Proyecto · {id}");
                let m = app.mem(id)?;
                let db = m.db()?;
                println!(
                    "{}\n{}",
                    agenda::read(&db)?.summary(&db)?,
                    journal::overview(&m)?
                );
            }
        }
        return Ok(());
    }
    let mut task_project = None;
    let routed_studio = if !reaction::possible(line) {
        presence::studio_request(&app.store, id, line)?
    } else {
        None
    };
    let line = if let Some(goal) = routed_studio.as_deref() {
        task_project = Some(projects::STUDIO);
        if *id != projects::STUDIO {
            println!("Destino de esta tarea · DEM Studio");
        }
        goal
    } else if cmd == ":improve" && !arg.is_empty() {
        *id = source::open(&app.store)?.id;
        arg
    } else {
        line
    };
    if task_project.is_none() && !reaction::possible(line) {
        let route = if line.starts_with(':') || agenda::recognized(line) {
            crate::intent::classify(id, line)
        } else {
            continuity::resolve(id, line, &app.mem(id)?, None, true)?.0
        };
        if route.destination(id) == "dem-core" && *id != "dem-core" {
            *id = source::open(&app.store)?.id;
            println!("Destino · DEM Core");
        }
    }
    let m = app.mem(id)?;
    match cmd {
        ":help" => println!("{HELP}"),
        ":source" => {
            let meta = source::open(&app.store)?;
            *id = meta.id;
            if let Some(notice) = source::draft_notice(&app.store) {
                println!("{notice}");
            }
            println!("Copia de trabajo · {}. Para compilar e instalar manualmente usa bash install.sh --build en esa carpeta.",app.store.dir(id)?.display());
        }
        ":shell" => {
            ensure!(
                interactive,
                "La consola interactiva requiere el intérprete local."
            );
            let _guard = m.writable()?;
            println!("Bash interactivo de Termux. Con exit regresas a DEM.");
            let _ = std::process::Command::new("bash")
                .arg("-i")
                .current_dir(m.cwd()?)
                .status()?;
        }
        ":projects" => {
            for p in app.store.list()? {
                println!("{}  {}", p.id, clean(&p.name));
            }
        }
        ":use" | ":studio" if cmd == ":use" || arg.is_empty() => {
            let target = if cmd == ":studio" {
                projects::STUDIO
            } else {
                arg
            };
            app.store.meta(target)?;
            *id = target.into();
            println!("Proyecto · {id}");
        }
        ":new" => {
            *id = app.store.create(arg)?.id;
            println!("Proyecto creado · {id}");
        }
        ":respaldo-memoria" => {
            let (key, file) = archive::backup(&m, id)?;
            println!("Respaldo local {key} · {}\nContiene conversaciones y notas en texto legible. Guarda una copia privada en otro dispositivo.",file.display());
        }
        ":restaurar-memoria" => {
            let count = archive::restore(&m, id, arg.trim())?;
            println!("Registros de memoria recuperados · {count}");
        }
        ":respaldo-workspace" => {
            ensure!(arg.is_empty(), "Usa :respaldo-workspace sin argumentos");
            let (key, file) = workspace::archive::backup(&m, id)?;
            println!("Respaldo Workspace {key} · {}\nEl contenido no está cifrado. Conserva el archivo en privado.", file.display());
        }
        ":restaurar-workspace" => {
            let count = workspace::archive::restore(&m, id, arg.trim())?;
            println!("Páginas de Workspace recuperadas · {count}");
        }
        ":pagina-historial" => {
            let mut args = arg.split_whitespace();
            let page: i64 = args.next().context("Falta ID")?.parse()?;
            let before: i64 = args.next().map(str::parse).transpose()?.unwrap_or(i64::MAX);
            ensure!(args.next().is_none(), "Usa ID [antes de revisión]");
            for (rev, title) in workspace::history(&m.db()?, page, before)? {
                println!("v{} {}", rev, clean(&title));
            }
        }
        ":pagina-restaurar" => {
            let parts = arg
                .split_whitespace()
                .map(str::parse::<i64>)
                .collect::<std::result::Result<Vec<_>, _>>()?;
            ensure!(parts.len() == 3, "Usa ID revisión-actual revisión-anterior");
            let _guard = m.writable()?;
            let p = workspace::restore(&m.db()?, parts[0], parts[1], parts[2])?;
            println!("Página #{} restaurada como v{}", p.id, p.revision);
        }
        ":pagina-vincular" => {
            let parts = arg.split_whitespace().collect::<Vec<_>>();
            ensure!(
                parts.len() == 3,
                "Usa origen destino related|supports|contradicts"
            );
            let _guard = m.writable()?;
            workspace::link(&m.db()?, parts[0].parse()?, parts[1].parse()?, parts[2])?;
            println!("Relación guardada");
        }
        ":pagina-relaciones" => {
            for (a, b, kind) in workspace::links(&m.db()?, arg.parse()?)? {
                println!("#{} → #{} · {}", a, b, kind);
            }
        }
        ":pagina-contexto" => {
            let db = m.db()?;
            if !arg.is_empty() {
                ensure!(matches!(arg, "si" | "no"), "Usa :pagina-contexto si o no");
                let _guard = m.writable()?;
                workspace::set_context(&db, arg == "si")?;
            }
            println!(
                "Compartir fragmentos con el modelo: {}",
                if workspace::context_enabled(&db)? {
                    "sí"
                } else {
                    "no"
                }
            );
        }
        ":pagina-buscar" => {
            for hit in workspace::search(&m.db()?, arg)? {
                println!(
                    "#{} v{} {}\n{}",
                    hit.id,
                    hit.revision,
                    clean(&hit.title),
                    clean(&hit.excerpt)
                );
            }
        }
        ":paginas" => {
            let after = if arg.is_empty() {
                0
            } else {
                arg.parse::<i64>()?
            };
            for (id, title, rev) in workspace::list(&m.db()?, after)? {
                println!("#{} v{} {}", id, rev, clean(&title));
            }
        }
        ":pagina" => {
            let page = workspace::get(&m.db()?, arg.parse()?)?;
            println!(
                "#{} v{} {}\n{}",
                page.id,
                page.revision,
                clean(&page.title),
                clean(&page.body)
            );
        }
        ":pagina-nueva" => {
            let (title, body) = arg.split_once('|').unwrap_or((arg, ""));
            let _guard = m.writable()?;
            let db = m.db()?;
            let id = workspace::create(&db, title, body.trim())?;
            let page = workspace::get(&db, id)?;
            println!("Página #{} v{} guardada", page.id, page.revision);
        }
        ":pagina-editar" => {
            let mut parts = arg.splitn(3, '|');
            let mut key = parts.next().unwrap_or_default().split_whitespace();
            let id: i64 = key
                .next()
                .ok_or_else(|| anyhow::anyhow!("Falta ID"))?
                .parse()?;
            let revision: i64 = key
                .next()
                .ok_or_else(|| anyhow::anyhow!("Falta revisión"))?
                .parse()?;
            ensure!(key.next().is_none(), "Usa ID revisión | título | contenido");
            let title = parts
                .next()
                .ok_or_else(|| anyhow::anyhow!("Falta título"))?;
            let body = parts
                .next()
                .ok_or_else(|| anyhow::anyhow!("Falta contenido"))?;
            let _guard = m.writable()?;
            let db = m.db()?;
            workspace::update(&db, id, revision, title, body.trim())?;
            println!(
                "Página #{} v{} guardada",
                id,
                workspace::get(&db, id)?.revision
            );
        }
        ":cronologia" => {
            let (days,topic)=arg.split_once(' ').context("Usa :cronologia días tema")?;
            let d=days.parse::<u32>()?;
            ensure!((1..=3650).contains(&d) && (1..=320).contains(&topic.trim().chars().count()),"Revisa el intervalo y el tema");
            println!("{}",serde_json::to_string_pretty(&meaning::timeline41(&m.db()?,topic,memory::now(),d)?)?);
        }
        ":actualizar-nota" => {
            let (id,text)=arg.split_once(' ').ok_or_else(||anyhow::anyhow!("Usa :actualizar-nota número texto"))?;
            let _guard=m.writable()?;
            m.revise40(id.parse()?,text)?;
            println!("Nota actualizada.");
        }
        ":remember" => {
            let _guard = m.writable()?;
            m.pin(arg)?;
            println!("Nota fijada.");
        }
        ":memory" => {
            for p in m.pins()? {
                println!("#{} {}", p.id, clean(&p.text));
            }
        }
        ":find" => {
            for (_, s) in m.search(arg)? {
                println!("{}", clean(&s));
            }
        }
        ":forget" => {
            let _guard = m.writable()?;
            m.forget(arg.parse()?)?;
            println!("Nota eliminada.");
        }
        ":clear" => {
            ensure!(arg=="CONFIRMAR","Usa :clear CONFIRMAR para borrar notas, tareas, historial, biblioteca, páginas del Workspace, avisos, conexiones de plugins, registros de aplicación y directorio guardado de este proyecto.");
            let _g = m.writable()?;
            app.android.disable(&m).await?;
            m.clear()?;
            println!("Memoria vaciada.");
        }
        ":history" => {
            let _ = m.lock();
            for r in m.history(12, None)? {
                println!("› {}", clean(&r.prompt));
                print_run(&r);
            }
        }
        ":pending" => {
            let _ = m.lock();
            if let Some(r) = m.last()?.filter(|r| r.status == "pending") {
                print_run(&r)
            } else if let Some(r) = app
                .mem(projects::STUDIO)?
                .last()?
                .filter(|r| r.status == "pending")
            {
                println!("Propuesta pendiente · DEM Studio");
                print_run(&r)
            } else {
                println!("Sin propuestas pendientes.")
            }
        }
        ":stop" => app.stop(id)?,
        ":api" | ":check-api" => {
            if arg == "set" || arg.starts_with("set ") {
                ensure!(
                    interactive,
                    "Configura la clave en el intérprete interactivo de DEM."
                );
                let key = if arg == "set" {
                    rpassword::prompt_password("Clave de Gemini (entrada oculta) · ")?
                } else {
                    arg.trim_start_matches("set ").to_string()
                };
                let router = api_manager::activate(&key).await?;
                *app.router.write().unwrap() = router;
                println!("Gemini verificado. Configuración actualizada.");
            } else {
                let router = app.router.read().unwrap().clone();
                println!("{}", router.diagnose().await?);
            }
        }
        ":activate" => {
            let studio = app.mem(projects::STUDIO)?;
            let _guard = studio.writable()?;
            let v = arg.trim_start_matches('v').parse()?;
            app.store.activate(Some(v))?;
            app.live.notify();
            println!("Studio activo · revisión {v}. Para volver usa :reset-ui.");
        }
        ":studio-base" | ":core-base" => {
            let studio = cmd == ":studio-base";
            ensure!(arg=="CONFIRMAR","Usa {cmd} CONFIRMAR para sustituir los archivos integrados y guardar una nueva versión.");
            let target = if studio {
                projects::STUDIO.into()
            } else {
                source::open(&app.store)?.id
            };
            let state = app.mem(&target)?;
            let _guard = state.writable()?;
            let v = source::write_base(&state.dir, studio)?;
            println!("Base actualizada en {target} · v{v}");
        }
        ":reset-ui" => {
            app.store.activate(None)?;
            app.live.change(id, "", None, &[live::Op::Reset])?;
            println!("Interfaz original restaurada.");
        }
        _ => {
            let req = match cmd {
                ":auto" => {
                    let (ticket, opt) = arg.split_once(' ').unwrap_or((arg, ""));
                    ensure!(
                        matches!(opt, "" | "compartir"),
                        "Usa :auto código [compartir]"
                    );
                    Request::Trial {
                        activate: false,
                        ticket: ticket.into(),
                        share: opt == "compartir",
                    }
                }
                ":approve" | ":reject" => Request::Decision {
                    ticket: arg.into(),
                    yes: cmd == ":approve",
                    share: false,
                },
                _ => Request::Query(line.into()),
            };
            let studio_ticket = if *id != projects::STUDIO {
                match &req {
                    Request::Decision { ticket, .. } if m.pending(ticket).is_err() => {
                        app.mem(projects::STUDIO)?.pending(ticket).is_ok()
                    }
                    _ => false,
                }
            } else {
                false
            };
            let destination = task_project
                .or(studio_ticket.then_some(projects::STUDIO))
                .unwrap_or(id.as_str());
            let mut task = if destination == projects::STUDIO
                && id != projects::STUDIO
                && task_project.is_some()
            {
                app.start_tracked_from(destination, req, "", Some(id.as_str()))
                    .await?
                    .1
            } else {
                app.start(destination, req).await?
            };
            let run = tokio::select! {
                res=&mut task=>res??,
                _=tokio::signal::ctrl_c()=>{let _=app.stop(destination);task.await??}
            };
            print_run(&run);
            if !interactive && (run.task_id.is_some() || run.agenda_change.is_some()) {
                if let Err(e) = app.android.reconcile(&m, false).await {
                    eprintln!("Avisos · {e}");
                }
            }
            if run.status == "failed" {
                bail!("Tarea incompleta")
            }
        }
    }
    Ok(())
}
#[tokio::main(worker_threads = 2)]
async fn main() -> Result<()> {
    unsafe {
        libc::umask(0o077);
    }
    let args = Args::parse();
    #[cfg(feature = "nx-bilingual")]
    let _mobile_shutdown = nx_mobile::Shutdown;
    #[cfg(feature = "nx-bilingual")]
    if args.serve {
        nx_mobile::prepare_sensor();
        nx_studio::prepare_language();
    }
    #[cfg(feature = "nx-bilingual")]
    if let Some(assets) = &args.hce_nx_bilingual {
        return dem_nx_native::run_bilingual(assets).map_err(anyhow::Error::from_boxed);
    }
    if let Some(text) = &args.hce_nx_quick {
        let choices=args.nx_choices.as_deref().map(str::parse::<u8>).transpose()?;
        println!("{}",nx_quick::answer(text,choices).await?);
        return Ok(());
    }
    if let Some(text) = &args.hce_nx_eval {
        println!(
            "{}",
            serde_json::json!({"answer":hce_nx::solve(text),"actions":[]})
        );
        return Ok(());
    }
    if args.hce_gateway_selftest {
        println!("{}", gateway::selftest().await?);
        return Ok(());
    }
    if args.hce_openrouter_diagnostic {
        println!("{}", gateway::opt_in_diagnostic().await?);
        return Ok(());
    }
    if let Some(path) = &args.hce_compare_candidates {
        println!("{}", gateway_candidates::compare_file(path)?);
        return Ok(());
    }
    if let Some(path) = &args.hce_gateway_preview {
        println!(
            "{}",
            gateway_policy::preview_file(path, router::local_only())?
        );
        return Ok(());
    }
    if let Some(path) = &args.hce_compare_policy {
        println!("{}", policy_bench::compare_file(path)?);
        return Ok(());
    }
    if args.daemon_status {
        println!("{}", daemon::status(&config::workspace().join("projects"))?);
        return Ok(());
    }
    let mut conf = Config::load()?;
    if let Some(profile) = args.profile {
        conf.agent.active_profile = profile;
    }
    if let Some(mode) = args.mode {
        conf.agent.mode = mode;
    }
    let app = Presence::new(&conf)?;
    let mut id = args.project;
    app.store.meta(&id)?;
    if args.reset_ui {
        app.store.activate(None)?;
        app.live.change(&id, "", None, &[live::Op::Reset])?;
        return Ok(());
    }
    if let Some(line) = args.query {
        return query(&app, &mut id, line.trim(), false).await;
    }
    println!(
        "DEM v{}  ·  {}  ·  {}",
        env!("CARGO_PKG_VERSION"),
        conf.agent.active_profile,
        app.store.dir(&id)?.display()
    );
    let mut lease = if args.daemon {
        let lease = daemon::Lease::acquire(&app.store.root)?;
        for project in app.store.list()? {
            let result = app
                .store
                .dir(&project.id)
                .and_then(memory::Memory::reconcile_interrupted);
            if let Err(error) = result {
                eprintln!("No se pudo revisar el estado de {} · {error}", project.id);
            }
        }
        Some(lease)
    } else {
        None
    };
    android::Device::monitor(&app);
    if !args.no_web {
        let link = web_server::start(
            app.clone(),
            args.port.unwrap_or(conf.agent.web_port),
            args.safe_ui,
            &id,
        )
        .await?;
        if let Some(lease) = lease.as_mut() {
            let port = reqwest::Url::parse(&link)?
                .port()
                .context("Puerto local no disponible")?;
            lease.running(port)?;
        }
        println!("Studio local · enlace privado de esta sesión\n{link}");
        if !args.serve && !args.daemon {
            println!(
                "Usa este enlace nuevo. Para verificar la versión, abre Ajustes o escribe :status."
            );
        }
        if args.open {
            match std::process::Command::new("termux-open-url")
                .arg(&link)
                .status()
            {
                Ok(status) if status.success() => {}
                Ok(_) => eprintln!("No se pudo abrir el navegador. Abre el enlace manualmente."),
                Err(e) => eprintln!("Abre el enlace manualmente. {e}"),
            }
        }
    }
    if let Some(mut lease) = lease {
        daemon::shutdown_signal().await?;
        app.shutdown();
        let _ = tokio::time::timeout(std::time::Duration::from_secs(5), async {
            while app.active_tasks() != 0 {
                tokio::time::sleep(std::time::Duration::from_millis(50)).await;
            }
        })
        .await;
        lease.finish()?;
        return Ok(());
    }
    if args.serve {
        daemon::shutdown_signal().await?;
        return Ok(());
    }
    if defense::status(&app.store.root)?.paused() {
        println!("{}", defense::PAUSED);
    }
    if defense::status(&app.store.root)?.allow().is_ok() {
        if let Ok(summary) = agenda::portfolio(&app.store, &id) {
            if let Some(rows) = summary["projects"].as_array() {
                for item in rows
                    .iter()
                    .filter(|v| v["attention"].as_u64().unwrap_or_default() > 0)
                {
                    println!(
                        "Agenda · {} · {} · usa :agenda",
                        item["name"].as_str().unwrap_or_default(),
                        item["alert"].as_str().unwrap_or_default()
                    );
                }
            }
        }
    }
    println!(":help muestra los comandos. Usa exit para salir.");
    loop {
        print!("\nDEM · {id} › ");
        io::stdout().flush()?;
        let mut line = String::new();
        if io::stdin().read_line(&mut line)? == 0 {
            break;
        }
        let line = line.trim();
        match line {
            "exit" | "quit" => break,
            "" => continue,
            _ => {}
        }
        if let Err(e) = query(&app, &mut id, line, true).await {
            eprintln!("{}", clean(&format!("{e:#}")));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
