//! Self-contained acceptance runner. A temporary isolated home is supplied by the wrapper.
//! stdout is the JSON report. No keys, raw prompts, identifiers or user projects are exported.
use anyhow::{anyhow, ensure, Result};
use reqwest::{redirect::Policy, Client, Url};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    env, fs, io,
    path::Path,
    process::Stdio,
    time::{Duration, Instant},
};
use tokio::{
    io::{AsyncBufReadExt, BufReader},
    process::Command,
    time::{sleep, timeout},
};

fn hash(path: &Path) -> Result<String> {
    let mut h = Sha256::new();
    io::copy(&mut fs::File::open(path)?, &mut h)?;
    Ok(format!("{:x}", h.finalize()))
}

async fn output(name: &str, args: &[&str]) -> Option<String> {
    let r = timeout(
        Duration::from_secs(4),
        Command::new(name)
            .args(args)
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .kill_on_drop(true)
            .output(),
    )
    .await
    .ok()?
    .ok()?;
    if !r.status.success() {
        return None;
    }
    Some(String::from_utf8(r.stdout).ok()?.trim().to_string())
}

async fn prop(key: &str) -> Result<String> {
    output("/system/bin/getprop", &[key])
        .await
        .ok_or_else(|| anyhow!("Android no disponible"))
}

async fn environment(physical: bool) -> Result<Value> {
    if !physical {
        return Ok(json!({"scope":"laboratory","physical":false}));
    }
    ensure!(
        cfg!(all(target_os = "android", target_arch = "aarch64")) && unsafe { libc::getuid() } != 0,
        "Se requiere Android ARM64 sin root"
    );
    ensure!(
        env::var("PREFIX")
            .unwrap_or_default()
            .ends_with("/com.termux/files/usr"),
        "Se requiere Termux"
    );
    let abi = prop("ro.product.cpu.abi").await?;
    let sdk = prop("ro.build.version.sdk").await?.parse::<u32>()?;
    let hardware = prop("ro.hardware").await?.to_ascii_lowercase();
    ensure!(
        abi == "arm64-v8a"
            && sdk >= 24
            && prop("ro.kernel.qemu").await? != "1"
            && prop("ro.boot.qemu").await? != "1"
            && !hardware.contains("goldfish")
            && !hardware.contains("ranchu"),
        "Entorno no compatible o emulado"
    );
    Ok(
        json!({"scope":"Termux local, autoinforme sin atestación","physical_checks":true,"abi":abi,"sdk":sdk,"nonroot":true}),
    )
}
async fn battery(physical: bool) -> Value {
    if physical {
        if let Some(s) = output("termux-battery-status", &[]).await {
            if let Ok(data) = serde_json::from_str::<Value>(&s) {
                return json!({"percent":data["percentage"].as_u64(),"temperature_c":data["temperature"].as_f64()});
            }
        }
    }
    Value::Null
}
struct Studio {
    http: Client,
    base: String,
    key: String,
}
impl Studio {
    fn parse(line: &str) -> Result<Self> {
        let u = Url::parse(line.trim())?;
        ensure!(
            u.scheme() == "http"
                && u.host_str() == Some("127.0.0.1")
                && u.path() == "/"
                && u.password().is_none()
                && u.username().is_empty()
                && u.query().is_none(),
            "Origen no local"
        );
        let port = u.port().ok_or_else(|| anyhow!("Puerto local ausente"))?;
        let key = u
            .fragment()
            .and_then(|f| f.strip_prefix("key="))
            .and_then(|f| f.strip_suffix("&project=principal"))
            .ok_or_else(|| anyhow!("Sesión no válida"))?;
        ensure!(
            !key.is_empty()
                && key.len() <= 256
                && key.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'),
            "Clave no válida"
        );
        let http = Client::builder()
            .no_proxy()
            .redirect(Policy::none())
            .timeout(Duration::from_secs(20))
            .build()?;
        Ok(Self {
            http,
            base: format!("http://127.0.0.1:{port}/api/"),
            key: key.to_string(),
        })
    }
    async fn call(&self, path: &str, query: Option<&str>) -> Result<Value> {
        let url = format!("{}{path}", self.base);
        let req = if let Some(q) = query {
            self.http.post(url).json(&json!({"query":q}))
        } else {
            self.http.get(url)
        };
        Ok(req
            .bearer_auth(&self.key)
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?)
    }
    async fn evaluate(&self) -> Result<Value> {
        ensure!(
            self.http
                .get(format!("{}info", self.base))
                .send()
                .await?
                .status()
                .as_u16()
                == 401,
            "Acceso sin autenticación"
        );
        let info = self.call("info", None).await?;
        ensure!(
            info["nx_bilingual"] == true
                && info["hce"]["local_only"] == true
                && info["providers"].as_array().is_some_and(|p| p.is_empty()),
            "Configuración de prueba no aislada"
        );
        let mut cases=vec![
           ("igual",":comparar La casa es roja. || La casa es roja.","Sí,","en español"),
           ("cifras",":comparar Llegaron 11 personas. || Llegaron 12 personas.","No,","cambio puntual"),
           ("archivo",":comparar Lee `a.py` || Lee `b.py`","No,","cambio puntual"),
           ("agente",":comparar Eva siguió a Luis. || Luis siguió a Eva.","No,","cambio puntual"),
           ("lugar",":comparar La feria será en Ponce. || La feria será en Caguas.","No,","cambio puntual"),
           ("negación",":comparar El permiso es válido || El permiso no es válido","No,","contraste"),
           ("alcance",":comparar Vive sin ayuda || Vive por su cuenta","Detecté","contraste"),
           ("inerte",":comparar Ejecuta `echo hola` || Ejecuta `echo hola`","Sí,","en español"),
           ("incompleta",":comparar incompleta","Cada frase",""),
           ("marcador","Traduce al inglés: ZXQ0XZ","segura",""),
           ("variantes",":comparar El autor del informe se llama José Martínez. || El autor del informe se llama Jose Martinez.","Sí,","variantes"),
           ("semántica",":comparar Los científicos presentaron un informe sobre las corrientes marinas. || Mi hermana compró frutas en el mercado local.","No,","E5"),
        ];
        for _ in 0..3 {
            cases.extend([
                (
                    "bilingüe",
                    "Compara «El niño duerme.» y «El niño descansa.»",
                    "en español e inglés",
                    "tres modelos",
                ),
                (
                    "traducción",
                    "Traduce al inglés: La casa es roja.",
                    "red",
                    "Traducción local",
                ),
                (
                    "caliente",
                    ":comparar La casa es roja. || La casa es roja.",
                    "Sí,",
                    "en español",
                ),
            ]);
        }
        let mut results = Vec::new();
        let mut passed = 0;
        for (n, (name, q, answer, evidence)) in cases.iter().enumerate() {
            eprintln!("Prueba {} de {} · {name}", n + 1, cases.len());
            let t = Instant::now();
            let intent = self.call("projects/principal/intent", Some(q)).await?;
            ensure!(
                intent["kind"] == "local" && intent["target"] == "principal",
                "Ruta no local"
            );
            let job = self.call("projects/principal/chat", Some(q)).await?;
            ensure!(
                job["target"] == "principal" && !job["run"].is_null(),
                "Proyecto incorrecto"
            );
            let r = loop {
                ensure!(t.elapsed() < Duration::from_secs(150), "Tiempo agotado");
                let state = self.call("projects/principal/state", None).await?;
                if let Some(r) = state["runs"]
                    .as_array()
                    .and_then(|list| list.iter().find(|r| r["id"] == job["run"]))
                {
                    if matches!(
                        r["status"].as_str(),
                        Some("done" | "failed" | "stopped" | "waiting" | "partial" | "pending")
                    ) {
                        ensure!(
                            r["provider"] == "Local"
                                && r["prompt"] == *q
                                && r["steps"].as_array().is_some_and(|x| x.is_empty()),
                            "Acciones o proveedor inesperado"
                        );
                        let expected = if matches!(*name, "incompleta" | "marcador") {
                            "failed"
                        } else {
                            "done"
                        };
                        let ok = r["status"] == expected
                            && r["reply"].as_str().is_some_and(|s| s.contains(*answer))
                            && r["evidence"].as_str().unwrap_or("").contains(*evidence);
                        if ok {
                            passed += 1;
                        }
                        break json!({"case":name,"ok":ok,"engine_ms":r["elapsed_ms"],"wall_ms":t.elapsed().as_millis(),"rss_kb":state["info"]["rss_kb"]});
                    }
                }
                sleep(Duration::from_millis(120)).await;
            };
            results.push(r)
        }
        Ok(
            json!({"passed":passed,"total":results.len(),"ok":passed==results.len(),"authenticated":true,"providers":0,"actions":0,"cases":results}),
        )
    }
}
#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<()> {
    let args: Vec<_> = env::args_os().collect();
    ensure!(
        args.len() == 4 && (args[1] == "--physical" || args[1] == "--lab"),
        "Modo, ejecutable y carpeta de modelos requeridos"
    );
    let physical = args[1] == "--physical";
    let device = environment(physical).await?;
    let exe = fs::canonicalize(&args[2])?;
    let assets = fs::canonicalize(&args[3])?;
    let dir = env::current_dir()?;
    let home = dir.join("isolated");
    fs::create_dir(&home)?;
    fs::create_dir_all(home.join("cfg/dem"))?;
    fs::write(home.join("cfg/dem/config.toml"), "[providers]\n")?;
    let start = battery(physical).await;
    let mut command = Command::new(&exe);
    command.env_clear();
    for k in [
        "PATH",
        "PREFIX",
        "TMPDIR",
        "LD_LIBRARY_PATH",
        "ANDROID_ROOT",
        "ANDROID_DATA",
        "LANG",
    ] {
        if let Some(v) = env::var_os(k) {
            command.env(k, v);
        }
    }
    let mut child = command
        .current_dir(&home)
        .env("HOME", &home)
        .env("XDG_CONFIG_HOME", home.join("cfg"))
        .env("DEM_WORKSPACE", home.join("work"))
        .env("DEM_NX_ASSETS", &assets)
        .env("DEM_LOCAL_ONLY", "1")
        .env("DEM_COST_POLICY", "local-only")
        .env("DEM_HCE", "1")
        .env("DEM_HCE_NX", "1")
        .env("TOKENIZERS_PARALLELISM", "false")
        .args(["--serve", "-w", "0"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .spawn()?;
    let mut lines =
        BufReader::new(child.stdout.take().ok_or_else(|| anyhow!("Sin servidor"))?).lines();
    let instance = timeout(Duration::from_secs(45), async {
        for _ in 0..8 {
            let Some(line) = lines.next_line().await? else {
                break;
            };
            if line.starts_with("http://127.0.0.1:") {
                return Studio::parse(&line);
            }
        }
        Err(anyhow!("Studio no anunció una sesión local"))
    })
    .await??;
    let result = instance.evaluate().await;
    let _ = child.kill().await;
    let result = result?;
    let before = hash(&exe)?;
    let end = battery(physical).await;
    let report = json!({"version":24,"scope":device,"dem_sha256":before,"before":start,"after":end,"studio":result});
    println!("{}", serde_json::to_string(&report)?);
    ensure!(report["studio"]["ok"] == true, "Una o más pruebas fallaron");
    Ok(())
}
