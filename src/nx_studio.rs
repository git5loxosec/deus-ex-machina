//! Read-only Spanish semantic requests. Never pass their contents to an action planner.
use serde_json::{json, Value};

fn quoted(s: &str) -> Option<(&str, &str)> {
    let open = s.chars().next()?;
    let end = match open {
        '«' => '»',
        '“' => '”',
        '"' => '"',
        '\'' => '\'',
        _ => return None,
    };
    s[open.len_utf8()..].split_once(end)
}

fn compare(a: &str, b: &str) -> Value {
    json!({"language":"es","mode":"selective","a":a.trim(),"b":b.trim(),"review_facts":true})
}

fn parse(q: &str) -> Option<Value> {
    let q = q.trim();
    let (cmd, tail) = q.split_once(char::is_whitespace).unwrap_or((q, ""));
    if cmd.eq_ignore_ascii_case(":comparar") {
        return Some(
            tail.split_once("||")
                .map(|(a, b)| compare(a, b))
                .unwrap_or(Value::Null),
        );
    }
    if cmd.eq_ignore_ascii_case(":traducir") {
        return Some(json!({"language":"es","mode":"translate","text":tail.trim()}));
    }
    if !cfg!(feature = "nx-bilingual") {
        return None;
    }
    for head in [
        "traduce al inglés",
        "traduce al ingles",
        "traducir al inglés",
        "traducir al ingles",
        "pásalo al inglés",
    ] {
        if q.get(..head.len())
            .is_some_and(|s| s.to_lowercase() == head)
        {
            let tail = &q[head.len()..];
            if tail.is_empty() || tail.starts_with(':') || tail.starts_with(char::is_whitespace) {
                let text = tail.trim_start().strip_prefix(':').unwrap_or(tail).trim();
                return Some(json!({"language":"es","mode":"translate","text":text}));
            }
        }
    }
    let i = q.find(['«', '“', '"', '\''])?;
    let head = crate::intent::normalize(&q[..i]);
    if !matches!(
        head.trim(),
        "compara"
            | "comparar"
            | "compara estas frases"
            | "compara estas oraciones"
            | "significan lo mismo"
            | "dicen lo mismo"
            | "es lo mismo"
            | "son equivalentes"
            | "tienen el mismo significado"
            | "quieren decir lo mismo"
            | ""
    ) {
        return None;
    }
    let permissive = head.trim().is_empty();
    let malformed = if permissive { None } else { Some(Value::Null) };
    let Some((a, rest)) = quoted(&q[i..]) else {
        return malformed;
    };
    let Some(j) = rest.find(['«', '“', '"', '\'']) else {
        return malformed;
    };
    if !matches!(
        rest[..j].trim().to_lowercase().as_str(),
        "y" | "con" | "que" | "e" | "o" | ","
    ) {
        return malformed;
    }
    let Some((b, end)) = quoted(&rest[j..]) else {
        return malformed;
    };
    let end = crate::intent::normalize(end);
    if !(matches!(
        end.trim(),
        "significan lo mismo" | "dicen lo mismo" | "son equivalentes" | "quieren decir lo mismo"
    ) || !permissive && end.trim().is_empty())
    {
        return malformed;
    }
    Some(compare(a, b))
}

pub fn matches_request(q: &str) -> bool {
    parse(q).is_some()
}

#[cfg(feature = "nx-bilingual")]
pub fn prepare_language() {
    worker::prime()
}

#[cfg(feature = "nx-bilingual")]
mod worker {
    use super::*;
    use std::{
        path::PathBuf,
        sync::{
            mpsc::{sync_channel, RecvTimeoutError, SyncSender},
            OnceLock,
        },
        time::Duration,
    };
    use tokio::sync::oneshot;
    type Reply = Result<Value, &'static str>;
    type Job = (Value, oneshot::Sender<Reply>);
    static QUEUE: OnceLock<Option<SyncSender<Job>>> = OnceLock::new();
    fn root() -> Option<PathBuf> {
        if let Some(p) = std::env::var_os("DEM_NX_ASSETS") {
            if p.is_empty() {
                return None;
            }
            return Some(PathBuf::from(p));
        }
        Some(std::env::current_exe().ok()?.parent()?.join("models/nx"))
    }
    pub(super) fn prime() {
        // A foreground job can win the OnceLock. Never create another worker.
        if std::env::var_os("DEM_NX_LANGUAGE_START").is_some_and(|v| v == "1") {
            // Bounded kernel read-ahead during the sensor handshake. Do not
            // construct a model or run inference before the thermal gate.
            tokio::task::spawn_blocking(|| {
                if let Some(path) = root() {
                    let prediction = crate::forecast41::Forecast::read();
                    crate::forecast41::prefetch(&path, prediction.first());
                }
            });
            tokio::spawn(async {
                if crate::nx_mobile::thermal_ready().await.is_ok() {
                    QUEUE.get_or_init(|| start(true));
                }
            });
        }
    }
    fn start(prime: bool) -> Option<SyncSender<Job>> {
        let root = root()?;
        let (tx, rx) = sync_channel::<Job>(2);
        // ORT pointers and mutable tokenizer state never leave this thread.
        std::thread::Builder::new()
            .name("dem-es".into())
            .spawn(move || {
                use crate::nx_mobile as mobile;
                let governor = mobile::Worker::new();
                let mut engine = dem_nx_native::Bilingual::deferred(&root);
                let mut last = std::time::Instant::now();
                let mut prediction=crate::forecast41::Forecast::read();
                let first=prediction.first();
                let mut loaded = prime && governor.run(||{
                    mobile::first41(first);

                    engine.prepare_stage41(first).is_ok()
                });
                let mut maintenance = last;
                let mut prepare40=loaded && mobile::idle_budget40();
                loop {
                    let timeout = if loaded { 12 } else { 180 };
                    let (query, reply) = match rx.recv_timeout(if prepare40{Duration::from_millis(90)}else{Duration::from_secs(timeout)}) {
                        Err(RecvTimeoutError::Timeout) if prepare40 => {
                            prepare40=false;
                            if mobile::idle_budget40(){
                                prediction.persist();
                                let Some(name)=prediction.next(&engine.resident_models()) else {continue};
                                let stage=governor.run(||{
                                    crate::forecast41::prefetch(&root,name);
                                    engine.prepare_stage41(name).map(|_|engine.resident_models().len()<5)
                                });
                                mobile::prepared40(stage.is_ok(),engine.resident_models());
                                prepare40=stage.unwrap_or(false);
                            }
                            continue;
                        }
                        Ok(job) => job,
                        Err(RecvTimeoutError::Timeout) => {
                            prediction.persist();
                            mobile::wake(false, false);
                            if loaded {
                                if let Some(pressure) = mobile::should_release(last.elapsed()) {
                                    engine = dem_nx_native::Bilingual::deferred(&root);
                                    mobile::released(pressure);
                                    loaded = false;
                                } else {
                                    mobile::trim(&mut engine);
                                    maintenance = std::time::Instant::now();
                                    loaded = !engine.resident_models().is_empty();
                                }
                            }
                            continue;
                        }
                        Err(RecvTimeoutError::Disconnected) => break,
                    };
                    if reply.is_closed() {continue}
                    mobile::wake(true, false);
                    let class=crate::forecast41::Forecast::class(&query);
                    let started=std::time::Instant::now();
                    let result = governor.run(|| {
                        if query["mode"] != "translate" && !(query["mode"]=="selective" && query["language"]=="es" && query["review_facts"]==true) {
                            engine.prepare_comparator(&query).map_err(|_|"No pude verificar el modelo local. Revisa DEM_NX_ASSETS y las huellas de los archivos.")?;
                        }
                        if reply.is_closed() {return Err("Tarea detenida")}
                        engine.infer_studio(query).map_err(|_|"No pude procesar el texto de forma segura. Revisa su longitud, los literales y los archivos de traducción.")
                    });
                    last = std::time::Instant::now();
                    if maintenance.elapsed() >= Duration::from_secs(12) {
                        mobile::trim(&mut engine);
                        maintenance = last;
                    }
                    loaded = !engine.resident_models().is_empty();
                    mobile::record(engine.resident_models());
                    let learn=result.as_ref().is_ok_and(|r|r["fallback"]!=true && r["requires_review"]!=true);
                    let elapsed=started.elapsed();
                    let delivered=reply.send(result).is_ok();
                    if delivered && learn{
                        prediction.observe(class,elapsed);
                        prediction.persist();
                        prepare40=mobile::idle_budget40() && prediction.next(&engine.resident_models()).is_some();
                    }
                }
                mobile::wake(false, false);
            }).ok()?;
        Some(tx)
    }
    pub async fn run(input: Value, stop: &tokio::sync::Notify) -> anyhow::Result<Value> {
        tokio::select! {
            biased;
            _ = stop.notified() => anyhow::bail!("Tarea detenida"),
            r = crate::nx_mobile::thermal_ready() => r?,
        }
        let tx = QUEUE
            .get_or_init(|| start(false))
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("No se pudo iniciar el motor local."))?;
        let (send, recv) = oneshot::channel();
        tx.try_send((input, send)).map_err(|_| {
            anyhow::anyhow!("El motor local está ocupado. Vuelve a intentarlo en unos segundos.")
        })?;
        tokio::select! {
         biased;
         _=stop.notified()=>anyhow::bail!("Tarea detenida"),
         r=tokio::time::timeout(Duration::from_secs(120),recv)=>{
            r.map_err(|_|anyhow::anyhow!("El análisis local excedió dos minutos."))??
             .map_err(|e|anyhow::anyhow!(e))
         }
        }
    }
}

#[cfg(feature = "nx-bilingual")]
fn describe(out: &Value) -> (String, String) {
    if let Some(en) = out["english"].as_str() {
        return (en.to_owned(), "Traducción local al inglés".into());
    }
    let compared = if out["attempted"] == true {
        "Comparación local en español e inglés"
    } else {
        "Comparación local en español"
    };
    let route = if out["translation_bound"] == true {
        "Comparación local en español · tres modelos · decisión por límites".to_string()
    } else if out["requires_review"] == true {
        "Revisión local de datos".to_owned()
    } else if out["verified_difference"] == true {
        "Revisión local de datos · cambio puntual".to_owned()
    } else if out["semantic_difference"] == true {
        format!("Revisión local de datos · {compared} · contraste semántico")
    } else if out["panel_difference"] == true {
        format!("Revisión local de datos · {compared} · consenso negativo")
    } else if out["fallback"] == true {
        "Lectura en español. La traducción local falló.".to_owned()
    } else if out["compatibility"] == true {
        format!("{compared} · compatibilidad V21")
    } else if out["aligned_relation"] == true {
        format!("{compared} · relación equivalente")
    } else if out["notation"] == true {
        format!("{compared} · notación equivalente")
    } else if out["narrative"] == true {
        format!("{compared} · E5 y BETO en ambos órdenes, calibración de textos extensos")
    } else if out["router41"] == true {
        format!("{compared} · E5 y BETO con verificación por límites")
    } else if out["bounded"] == true {
        format!("{compared} · E5, BETO y ALBETO en ambos órdenes")
    } else if out["symmetric"] == true {
        if out["semantic"] == true {
            format!("{compared} · E5 y BETO en ambos órdenes")
        } else {
            format!("{compared} · E5 y tres clasificadores en ambos órdenes")
        }
    } else if out["context_name"] == true {
        format!("Revisión local de datos · {compared} · nombres en contexto")
    } else if out["semantic"] == true {
        format!("{compared} · E5 y BETO")
    } else if out["aligned_names"] == true {
        format!("Revisión local de datos · {compared} · variantes de escritura")
    } else if out["single"] == true {
        format!("{compared} · BETO")
    } else if out["fast"] == true {
        format!("{compared} · dos modelos")
    } else if out["albert"].is_number() {
        format!("{compared} · tres modelos")
    } else {
        compared.to_owned()
    };
    let route = if out["recalibrated"] == true {
        format!("{route} · verificación calibrada")
    } else {
        route
    };
    let answer = if out["requires_review"] == true
        || out["verified_difference"] == true
        || out["panel_difference"] == true
    {
        let facts = out["review_reasons"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|r| match r.as_str() {
                Some("quantity") => "cifras o unidades",
                Some("attribute") => "estado, dirección o alcance",
                Some("polarity") => "negación o presencia de una condición",
                Some("name") => "nombres",
                Some("roles") => "quién hizo qué",
                _ => "literales",
            })
            .collect::<Vec<_>>()
            .join(" y ");
        if out["verified_difference"] == true {
            format!("No, detecté diferencias en {facts} en la misma relación.")
        } else if out["panel_difference"] == true {
            format!(
                "No, parecen expresar ideas diferentes. También detecté diferencias en {facts}."
            )
        } else {
            format!("Detecté diferencias en {facts}. Revisa esos datos antes de considerar equivalentes las frases.")
        }
    } else if out["fallback"] == true {
        "No pude verificar la equivalencia en inglés. Revisa las dos frases.".into()
    } else {
        match out["answer"].as_str() {
            Some("Sí") => "Sí, parecen expresar lo mismo.",
            Some("No") => "No, parecen expresar ideas diferentes.",
            _ => "No pude verificar la equivalencia.",
        }
        .into()
    };
    (format!("{answer}\n\n{route}"), route)
}

// Paired concepts are a veto only. They must never force a positive verdict.
#[cfg(feature = "nx-bilingual")]
fn drift(input: &Value) -> bool {
    let (Some(a), Some(b)) = (input["a"].as_str(), input["b"].as_str()) else {
        return false;
    };
    let (a, b) = (crate::intent::normalize(a), crate::intent::normalize(b));
    let a = format!(" {a} ").replace(" sin embargo ", " ");
    let b = format!(" {b} ").replace(" sin embargo ", " ");
    let has = crate::intent::has;
    if has(&a, "no|nunca|jamas|ningun|ninguna|tampoco|sin")
        != has(&b, "no|nunca|jamas|ningun|ninguna|tampoco|sin")
    {
        return true;
    }
    [
        (
            "mas|aumenta|aumentar|sube|subir",
            "menos|reduce|reducir|baja|bajar",
        ),
        ("antes|anterior", "despues|posterior"),
        (
            "abre|abrir|abierto|enciende|encender|activa|activar",
            "cierra|cerrar|cerrado|apaga|apagar|desactiva|desactivar",
        ),
        (
            "aceptar|acepta|permitir|permite",
            "rechazar|rechaza|denegar|deniega",
        ),
        ("comprar|compra|compro", "vender|vende|vendio"),
        ("ayer", "hoy|manana"),
        ("hoy", "manana"),
        ("siempre", "nunca"),
    ]
    .iter()
    .any(|(x, y)| {
        let signed = |s: &str| has(s, x) as i8 - has(s, y) as i8;
        signed(&a) * signed(&b) < 0
    })
}

// Only an aligned antonym or a simple inserted negation can directly reject.
// A broader polarity alert still requests review.
#[cfg(feature = "nx-bilingual")]
fn aligned_contrast(input: &Value) -> bool {
    if !drift(input) {
        return false;
    }
    let (a, b) = (
        input["a"].as_str().unwrap_or(""),
        input["b"].as_str().unwrap_or(""),
    );
    if a.contains(['`', '/']) || b.contains(['`', '/']) {
        return false;
    }
    let (a, b) = (crate::intent::normalize(a), crate::intent::normalize(b));
    let (a, b): (Vec<_>, Vec<_>) = (
        a.split_whitespace().collect(),
        b.split_whitespace().collect(),
    );
    if a.len() == b.len() {
        // Same subject, past and present forms of the same regular verb,
        // distinct day. Do not collapse a noun such as "la mañana".
        let n=a.len();
        if n>=3 && a[..n-2]==b[..n-2] && a[n-1]!=b[n-1]
            && [a[n-1],b[n-1]].iter().all(|w|matches!(*w,"ayer"|"hoy"|"manana"))
            && !a.iter().chain(&b).any(|w|matches!(*w,"no"|"ni"|"nunca"|"sin"|"si"|"que"|"o"|"y")) {
            let past_present=|past:&str,present:&str| {
                past.strip_suffix('o').is_some_and(|stem|stem.len()>=3 && present.strip_suffix('a')==Some(stem))
            };
            if past_present(a[n-2],b[n-2]) || past_present(b[n-2],a[n-2]) {return true}
        }
        let mut changes = a.iter().zip(b.iter()).filter(|(x, y)| x != y);
        let neg = [
            "sin", "no", "nunca", "tampoco", "ningun", "ninguna", "jamas",
        ];
        return changes
            .next()
            .is_some_and(|(x, y)| drift(&compare(x, y)) && !neg.contains(x) && !neg.contains(y))
            && changes.next().is_none();
    }
    let (long, short) = if a.len() > b.len() { (a, b) } else { (b, a) };
    if long.len() != short.len() + 1 {
        return false;
    }
    let Some(index) = long.iter().position(|w| *w == "no") else {
        return false;
    };
    long.get(index + 1).is_some_and(|w| {
        matches!(
            *w,
            "es" | "está"
                | "esta"
                | "tiene"
                | "quiere"
                | "puede"
                | "llegó"
                | "llego"
                | "funciona"
                | "acepta"
                | "permite"
                | "cambia"
                | "hay"
        )
    }) && long[..index] == short[..index]
        && long[index + 1..] == short[index..]
}

pub async fn handle(
    r: &mut crate::memory::Run,
    stop: &tokio::sync::Notify,
) -> anyhow::Result<bool> {
    let Some(input) = parse(&r.prompt) else {
        return Ok(false);
    };
    r.provider = "Local".into();
    r.goal = if input["mode"] == "translate" {
        "Traducir al inglés"
    } else {
        "Comparar significados"
    }
    .into();
    let fields: &[&str] = if input["mode"] == "translate" {
        &["text"]
    } else {
        &["a", "b"]
    };
    anyhow::ensure!(fields.iter().all(|k|input[*k].as_str().is_some_and(|s|!s.is_empty()&&s.len()<=4096)),
 "Usa «Compara “frase A” y “frase B”» o «Traduce al inglés» seguido del texto. Cada frase admite hasta 4096 bytes.");
    #[cfg(feature = "nx-bilingual")]
    {
        if input["mode"] == "translate"
            && input["text"]
                .as_str()
                .is_some_and(dem_nx_native::reserved_translation_marker)
        {
            anyhow::bail!(
                "No pude traducir el texto de forma segura. Contiene un marcador reservado."
            );
        }
        if drift(&input) {
            // Broader contrasts only resolve negatively with local supporting evidence.
            if !aligned_contrast(&input)
                && ["a", "b"].iter().all(|k| {
                    input[*k]
                        .as_str()
                        .is_some_and(|s| s.split_whitespace().count() >= 8)
                })
            {
                let mut contrast = input.clone();
                contrast["contrast_review"] = json!(true);
                let out = worker::run(contrast, stop).await?;
                if out["answer"] == "No"
                    && out["fallback"] != true
                    && out["margin"]
                        .as_f64()
                        .or_else(|| out["margin_max"].as_f64())
                        .is_some_and(|m| m < -0.85)
                {
                    r.reply="No, parecen expresar ideas diferentes. Detecté un contraste de sentido o de tiempo.".into();
                    r.evidence = "Revisión local de contraste con verificación".into();
                    return Ok(true);
                }
            }
            r.reply=if aligned_contrast(&input) {
                "No, hay una diferencia de sentido o de tiempo en la misma frase."
            }else{
                "Detecté una diferencia de sentido o de tiempo. Revisa el texto original antes de considerar equivalentes las frases."
            }.into();
            r.evidence = "Revisión local de contraste".into();
            return Ok(true);
        }
        let out = worker::run(input, stop).await?;
        (r.reply, r.evidence) = describe(&out);
        Ok(true)
    }
    #[cfg(not(feature = "nx-bilingual"))]
    {
        let _ = stop;
        anyhow::bail!(
            "Esta compilación de DEM requiere nx-bilingual para comparar y traducir localmente."
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn explicit_commands_are_only_text() {
        let v = parse(":comparar :ejecutar algo || :studio borra todo").unwrap();
        assert_eq!(v["a"], ":ejecutar algo");
        assert_eq!(v["review_facts"], true);
        assert!(parse(":comparar sin separador").unwrap().is_null());
        assert!(parse(":status").is_none());
        assert!(parse("Cambia el fondo de Studio a rojo").is_none());
    }
    #[cfg(feature = "nx-bilingual")]
    #[test]
    fn contrasts_are_not_equivalence() {
        for (a, b) in [
            ("Hazlo", "No lo hagas"),
            ("Quiero más luz", "Quiero menos luz"),
            ("Abre x", "Cierra x"),
            ("Llegó ayer", "Llegó hoy"),
        ] {
            assert!(drift(&compare(a, b)));
            assert!(drift(&compare(b, a)));
        }
        assert!(!drift(&compare("Hola", "Hola")));
        assert!(!drift(&compare("No abras", "No abras")));
    }
    #[cfg(feature = "nx-bilingual")]
    #[test]
    fn name_reordering_is_not_a_substitution() {
        let held = |a, b| {
            dem_nx_native::review_conflict(&compare(a, b))
                .unwrap()
                .is_some()
        };
        assert!(!held("María vive en San Juan.", "En San Juan vive María."));
        assert!(!held("Érika llegó.", "Llegó E\u{301}rika."));
        assert!(held("Lima es la sede.", "Madrid es la sede."));
        assert!(held("El teatro está en Madrid.", "El teatro está en Lima."));
        assert!(held("Llegaron 11.", "Llegaron 12."));
        assert!(held("Abre `config.ini`", "Abre `datos.ini`"));
    }
    #[cfg(feature = "nx-bilingual")]
    #[test]
    fn direct_contrast_requires_alignment() {
        for (a, b) in [
            ("El tren llegó", "El tren no llegó"),
            ("Hay más luz", "Hay menos luz"),
            ("Ayer salió", "Hoy salió"),
        ] {
            assert!(aligned_contrast(&compare(a, b)));
            assert!(aligned_contrast(&compare(b, a)));
        }
        for (a, b) in [
            ("Vive sin ayuda", "Vive por su cuenta"),
            ("Lucía no quiere café", "Ella prefiere té"),
            ("Lee `abre`", "Lee `cierra`"),
        ] {
            assert!(!aligned_contrast(&compare(a, b)));
        }
    }

    #[cfg(feature = "nx-bilingual")]
    #[test]
    fn conjunction_is_not_a_negation() {
        assert!(!drift(&compare("Sin embargo, Ana vino", "Ana vino")));
        assert!(drift(&compare("Viajó sin permiso", "Viajó con permiso")));
        assert!(drift(&compare("Viajó sin embargos", "Viajó con embargos")));
    }

    #[cfg(feature = "nx-bilingual")]
    #[test]
    fn natural_queries() {
        for s in [
            "¿Significan lo mismo «A» y «B»?",
            "Compara “A” con “B”.",
            "¿Es lo mismo \"A\" que \"B\"?",
            "¿«A» y «B» son equivalentes?",
        ] {
            assert_eq!(parse(s), Some(compare("A", "B")), "{s}")
        }
        assert_eq!(
            parse("Traduce al inglés: Abre `x.py`.").unwrap()["text"],
            "Abre `x.py`."
        );
        assert!(parse("¿«A» y «B» son azules?").is_none());
        assert!(parse("Compara «A» y «B» y elimina el proyecto")
            .unwrap()
            .is_null());
        assert!(parse("Traduce al inglesito").is_none());
    }
}
