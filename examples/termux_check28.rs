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

async fn reading(name: &str, args: &[&str]) -> std::result::Result<String, &'static str> {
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
    .map_err(|_| "timeout")?
    .map_err(|e| {
        if e.kind() == std::io::ErrorKind::NotFound {
            "missing"
        } else {
            "launch_error"
        }
    })?;
    if !r.status.success() {
        return Err("exit_error");
    }
    String::from_utf8(r.stdout)
        .map(|s| s.trim().to_owned())
        .map_err(|_| "invalid_utf8")
}
async fn output(name: &str, args: &[&str]) -> Option<String> {
    reading(name, args).await.ok()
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
// Some phones expose neither battery status nor readable sysfs data. Report missing data as null.
fn gauge(key: &str) -> Option<f64> {
    fs::read_to_string(format!("/sys/class/power_supply/battery/{key}"))
        .ok()?
        .trim()
        .parse::<f64>()
        .ok()
        .filter(|n| n.is_finite())
}
async fn battery(physical: bool) -> Value {
    if !physical {
        return Value::Null;
    }
    let start = Instant::now();
    let result = reading("termux-battery-status", &[])
        .await
        .and_then(|s| serde_json::from_str::<Value>(&s).map_err(|_| "invalid_json"));
    let error = result.as_ref().err().copied();
    let data = result.unwrap_or(Value::Null);
    let charge = data["charge_counter"].as_i64().filter(|v| *v > 0);
    let plugged = data["plugged"].as_str().filter(|s| {
        matches!(
            *s,
            "UNPLUGGED" | "PLUGGED_AC" | "PLUGGED_USB" | "PLUGGED_WIRELESS" | "PLUGGED_DOCK"
        )
    });
    let mut pct = data["percentage"]
        .as_f64()
        .filter(|x| (0.0..=100.).contains(x));
    let mut temp = data["temperature"]
        .as_f64()
        .filter(|x| (-30.0..=85.).contains(x));
    let api_pct = pct.is_some();
    let api_temp = temp.is_some();
    if pct.is_none() {
        pct = gauge("capacity").filter(|x| (0.0..=100.).contains(x));
    }
    if temp.is_none() {
        temp = gauge("temp")
            .map(|n| n / 10.)
            .filter(|x| (-30.0..=85.).contains(x));
    }
    let source = |present: bool, api: bool| {
        if !present {
            "unavailable"
        } else if api {
            "termux-api"
        } else {
            "sysfs"
        }
    };
    let status = error.unwrap_or(if api_pct && api_temp {
        "ok"
    } else {
        "incomplete"
    });
    json!({"read_ms":start.elapsed().as_millis(),"api_status":status,"charge_counter":charge,
        "plugged":plugged,"percent":pct,"temperature_c":temp,"percent_source":source(pct.is_some(),api_pct),"temperature_source":source(temp.is_some(),api_temp)})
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
    async fn evaluate(
        &self,
        physical: bool,
        load: bool,
        initial: &Value,
        extended: bool,
        paired: bool,
    ) -> Result<Value> {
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
        if extended {
            cases.extend([
                ("origen",":comparar El tren sale de Lima hacia Cusco. || El tren sale de Cusco hacia Lima.","No,","cambio puntual"),
                ("reparto",":comparar La caja contiene 4 libros y 7 discos. || La caja contiene 7 libros y 4 discos.","No,","cambio puntual"),
                ("límite",":comparar La altura máxima es de 5 metros. || La altura mínima es de 5 metros.","No,","cambio puntual"),
                ("estado",":comparar El abono está vigente. || El abono está vencido.","No,","cambio puntual"),
                ("unidad",":comparar El cable mide 3 metros. || El cable mide 300 cm.","Sí,","relación equivalente"),
                ("pasiva",":comparar Marta envió el correo. || El correo fue enviado por Marta.","Sí,","relación equivalente"),
                ("orden",":comparar La sala tiene 3 sillas y 2 mesas. || La sala tiene 2 mesas y 3 sillas.","Sí,","relación equivalente"),
                ("referencia",":comparar La biblioteca está al este del parque. || El parque está al oeste de la biblioteca.","Sí,","relación equivalente"),
            ]);
        }
        if paired {
            // First valid translation follows the deliberately invalid request.
            // Measure them together to catch deferred rather than eliminated work.
            cases.insert(
                10,
                (
                    "primera-traducción",
                    "Traduce al inglés: La casa es roja.",
                    "red",
                    "Traducción local",
                ),
            );
        }
        let mut results = Vec::new();
        let mut passed = 0;
        let smoke = cases.len();
        let mut load_start = None;
        let sample_interval = if paired { 15 } else { 30 };
        let mut next_sample = sample_interval;
        let mut samples = Vec::new();
        let mut stop_reason = "not_requested";
        let mut n = 0usize;
        let mut cycles = 0;
        loop {
            if n == cases.len() {
                if !load {
                    break;
                }
                let anchor = *load_start.get_or_insert_with(Instant::now);
                if samples.is_empty() || anchor.elapsed().as_secs() >= next_sample {
                    let sample = battery(physical).await;
                    next_sample = anchor.elapsed().as_secs() + sample_interval;
                    samples
                        .push(json!({"elapsed_ms":anchor.elapsed().as_millis(),"battery":sample}));
                    if sample["temperature_c"].as_f64().is_some_and(|v| v >= 43.0)
                        || (cycles == 0
                            && initial["temperature_c"].as_f64().is_some_and(|v| v >= 43.0))
                    {
                        stop_reason = "thermal_stop";
                        break;
                    }
                }
                if anchor.elapsed() >= Duration::from_secs(if paired { 60 } else { 120 }) {
                    stop_reason = "duration_reached";
                    break;
                }
                if cycles >= 200 {
                    stop_reason = "iteration_cap";
                    break;
                }
                // Alternate inference, selective translation and low-latency local checks.
                cases.extend_from_slice(&[
                   ("carga-semántica",":comparar Los científicos presentaron un informe sobre las corrientes marinas. || Mi hermana compró frutas en el mercado local.","No,","E5"),
                   ("carga-bilingüe","Compara «El niño duerme.» y «El niño descansa.»","en español e inglés","tres modelos"),
                   ("carga-traducción","Traduce al inglés: La casa es roja.","red","Traducción local"),
                   ("carga-caliente",":comparar La casa es roja. || La casa es roja.","Sí,","en español"),
                ]);
                cycles += 1;
            }
            let (name, q, answer, evidence) = &cases[n];
            if !paired || n < smoke || (n - smoke).is_multiple_of(40) {
                eprintln!("Prueba {} de {} · {name}", n + 1, cases.len());
            }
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
            results.push(r);
            n += 1;
        }
        let elapsed = load_start
            .map(|z| z.elapsed().as_millis())
            .unwrap_or_default();
        Ok(
            json!({"smoke_count":smoke,"load":{"requested":load,"cycles":cycles,"elapsed_ms":elapsed,"stop":stop_reason,"samples":samples},"passed":passed,"total":results.len(),"ok":passed==results.len(),"authenticated":true,"providers":0,"actions":0,"cases":results}),
        )
    }
}
#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<()> {
    let args: Vec<_> = env::args_os().collect();
    ensure!(
        args.len() == 5
            && (args[1] == "--physical" || args[1] == "--lab" || args[1] == "--lab-load")
            && (args[4] == "29-pair"
                || args[4] == "30-pair"
                || args[4] == "27"
                || args[4] == "28"
                || args[4] == "28-base"
                || args[4] == "29"),
        "Modo, ejecutable y carpeta de modelos requeridos"
    );
    let physical = args[1] == "--physical";
    let device = environment(physical).await?;
    let paired = args[4] == "29-pair" || args[4] == "30-pair";
    let version = if args[4] == "30-pair" {
        30
    } else if args[4] == "27" {
        27
    } else if args[4] == "29" || args[4] == "29-pair" {
        29
    } else {
        28
    };
    let load =
        (paired || args[4] == "28" || args[4] == "29") && (physical || args[1] == "--lab-load");
    let exe = fs::canonicalize(&args[2])?;
    let assets = fs::canonicalize(&args[3])?;
    let dir = env::current_dir()?;
    let home = dir.join(format!("isolated-{version}"));
    fs::create_dir(&home)?;
    fs::create_dir_all(home.join("cfg/dem"))?;
    fs::write(home.join("cfg/dem/config.toml"), "[providers]\n")?;
    let pin = hash(&exe)?;
    if physical && version == 27 {
        ensure!(
            pin == "23148bcc540428332df58594f237f8b1c6dce67458cdcac4c16a449478e4f16b",
            "V27 incorrecta"
        );
    }
    if physical && args[4] == "28-base" {
        ensure!(
            pin == "8af96c1eb7943b499bec090e8530b5e209c2b6dd773f158177f1e9f296e67c7a",
            "V28 incorrecta"
        );
    }
    if physical && paired {
        let expected = if version == 29 {
            "6c57e4505ecd91e5d9601904558673f32e0fe9a2d78c9aadc87ceb7957664610"
        } else {
            "215219e8f573c2c7ca5b00d93800b44ba49e196ea6af5b67e9ad3415f3770305"
        };
        ensure!(pin == expected, "Ejecutable fuera del ensayo");
    }
    let start = battery(physical).await;
    if paired && start["temperature_c"].as_f64().is_some_and(|v| v >= 43.0) {
        println!(
            "{}",
            json!({"version":version,"scope":device,"dem_sha256":pin,"before":start,"stop":"thermal_stop"})
        );
        std::process::exit(10);
    }
    let timer = Instant::now();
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
    let log = home.join("startup.log");
    if paired && version == 30 {
        command.env("DEM_NX_PROFILE", "1");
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
        .stderr(if paired {
            Stdio::from(fs::File::create(&log)?)
        } else {
            Stdio::null()
        })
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
    let startup = timer.elapsed().as_millis();
    let result = instance
        .evaluate(physical, load, &start, version >= 29, paired)
        .await;
    let _ = child.kill().await;
    let result = result?;
    let mut profile = Vec::new();
    if paired && version == 30 {
        let assets: Value =
            serde_json::from_str(include_str!("../tools/nx-native/src/bilingual.json"))?;
        for line in fs::read_to_string(&log)?.lines() {
            if let Some(row) = profile_row(line, &assets) {
                profile.push(row);
            }
        }
    }
    let before = hash(&exe)?;
    ensure!(before == pin, "El ejecutable cambió");
    let end = battery(physical).await;
    let report = json!({"startup_ms":startup,"profile":profile,"version":version,"scope":device,"dem_sha256":before,"before":start,"after":end,"studio":result});
    println!("{}", serde_json::to_string(&report)?);
    if paired
        && (report["studio"]["load"]["stop"] == "thermal_stop"
            || report["after"]["temperature_c"]
                .as_f64()
                .is_some_and(|v| v >= 43.0))
    {
        std::process::exit(10);
    }
    ensure!(report["studio"]["ok"] == true, "Una o más pruebas fallaron");
    Ok(())
}

// Only predeclared counters are exportable. Never copy arbitrary stderr to the report.
fn profile_row(line: &str, assets: &Value) -> Option<Value> {
    let parts: Vec<_> = line.split_whitespace().collect();
    let ["NX30", kind, name, us, ok] = parts.as_slice() else {
        return None;
    };
    if !matches!(*kind, "digest" | "session" | "tokenizer" | "vocabulary")
        || !assets[*name].is_string()
        || !matches!(*ok, "0" | "1")
    {
        return None;
    }
    Some(json!({"stage":kind,"asset":name,"us":us.parse::<u64>().ok()?,"ok":*ok=="1"}))
}
#[cfg(test)]
mod paired_tests {
    use super::*;
    #[test]
    fn export_numeric_counters_only() {
        let allowed = json!({"tokenizer.json":"hash"});
        assert_eq!(
            profile_row("NX30 digest tokenizer.json 43 1", &allowed).unwrap()["us"],
            43
        );
        for line in [
            "Bearer secret",
            "NX30 digest /private/file 0 1",
            "NX30 digest tokenizer.json 12 1 anything",
            "NX30 digest tokenizer.json xx 1",
            "NX30 path tokenizer.json 0 1",
        ] {
            assert!(profile_row(line, &allowed).is_none())
        }
    }
}
