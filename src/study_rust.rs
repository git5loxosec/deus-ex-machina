//! Fuentes editoriales explícitas. Nunca se construye una URL con una pregunta o con un PDF.
use crate::{
    memory::{now, Memory},
    study,
};
use anyhow::{ensure, Context, Result};
use reqwest::{redirect::Policy, Client};
use rusqlite::{params, OptionalExtension};
use sha2::{Digest, Sha256};
use std::time::Duration;

pub const TTL: u64 = 86400;
#[derive(Clone, Copy, Debug)]
pub struct Chapter {
    pub lang: &'static str,
    pub aliases: &'static str,
    pub path: &'static str,
}
impl Chapter {
    pub fn url(self) -> String {
        if self.lang != "rust" {
            return self.path.into();
        }
        format!("https://doc.rust-lang.org/stable/book/{}.html", self.path)
    }
    pub fn title(self) -> String {
        format!(
            "{} · {}",
            if self.lang == "rust" {
                "Rust"
            } else {
                self.lang
            },
            self.aliases.split_whitespace().next().unwrap_or("Book")
        )
    }
}
macro_rules! book{ ($($tags:literal => $path:literal),+,)=>{&[$(Chapter{lang:"rust",aliases:$tags,path:$path}),+]}; }
pub const BOOK: &[Chapter] = book! {
"ownership propiedad dueno propietario pertenencia" => "ch04-01-what-is-ownership",
"borrowing borrow prestamo prestamos references reference referencias referencia prestadas prestado" => "ch04-02-references-and-borrowing",
"lifetimes lifetime vidas" => "ch10-03-lifetime-syntax",
"traits trait rasgos rasgo" => "ch10-02-traits",
"generics generic genericos generico" => "ch10-01-syntax",
"slices slice porciones" => "ch04-03-slices",
"result errores errors error" => "ch09-02-recoverable-errors-with-result",
"panic panico" => "ch09-01-unrecoverable-errors-with-panic",
"options option enum enums enumeraciones" => "ch06-01-defining-an-enum",
"match patrones matching" => "ch06-02-match",
"mutability mutable mut variables variable mutabilidad" => "ch03-01-variables-and-mutability",
"types tipos enteros integer" => "ch03-02-data-types",
"functions funciones funcion function" => "ch03-03-how-functions-work",
"struct structs estructuras estructura" => "ch05-01-defining-structs",
"methods method metodos metodo" => "ch05-03-method-syntax",
"modules module modulos modulo mod" => "ch07-02-defining-modules-to-control-scope-and-privacy",
"crates crate packages paquetes" => "ch07-01-packages-and-crates",
"vectors vector vec vectores" => "ch08-01-vectors",
"strings string str cadenas cadena" => "ch08-02-strings",
"hashmap mapas hashmaps" => "ch08-03-hash-maps",
"tests pruebas test prueba assert" => "ch11-01-writing-tests",
"closures closure clausuras" => "ch13-01-closures",
"iterators iterator iter iteradores iterador" => "ch13-02-iterators",
"profiles profile release perfiles perfil" => "ch14-01-release-profiles",
"workspaces workspace" => "ch14-03-cargo-workspaces",
"cargo" => "ch01-03-hello-cargo",
"box punteros pointers" => "ch15-01-box",
"drop destructor" => "ch15-03-drop",
"refcell" => "ch15-05-interior-mutability",
"rc" => "ch15-04-rc",
"mutex arc locks" => "ch16-03-shared-state",
"send sync" => "ch16-04-extensible-concurrency-sync-and-send",
"threads thread hilos hilo concurrencia concurrency" => "ch16-01-threads",
"channels channel canales" => "ch16-02-message-passing",
"async await future futures asincronia asincrono asincrona" => "ch17-01-futures-and-syntax",
"macros macro" => "ch20-05-macros",
"unsafe" => "ch20-01-unsafe-rust",
"rustc rustup instalacion instalar" => "ch01-01-installation",
};
pub const GUIDES: &[Chapter] = &[
    Chapter {
        lang: "python",
        aliases: "asyncio coroutine coroutines tareas tasks",
        path: "https://docs.python.org/3/library/asyncio-task.html",
    },
    Chapter {
        lang: "python",
        aliases: "exceptions excepciones errores errors exception",
        path: "https://docs.python.org/3/tutorial/errors.html",
    },
    Chapter {
        lang: "go",
        aliases: "goroutines goroutine canales channels channel concurrencia concurrency",
        path: "https://go.dev/doc/effective_go",
    },
    Chapter {
        lang: "typescript",
        aliases: "narrowing guards estrechamiento guard",
        path: "https://www.typescriptlang.org/docs/handbook/2/narrowing.html",
    },
    Chapter {
        lang: "javascript",
        aliases: "promises promise promesas promesa",
        path: "https://developer.mozilla.org/en-US/docs/Web/JavaScript/Guide/Using_promises",
    },
    Chapter {
        lang: "kotlin",
        aliases: "coroutines coroutine corrutinas corutinas",
        path: "https://kotlinlang.org/docs/coroutines-basics.html",
    },
    Chapter {
        lang: "sqlite",
        aliases: "transactions transaction transacciones transaccion rollback commit",
        path: "https://www.sqlite.org/lang_transaction.html",
    },
    Chapter {
        lang: "react",
        aliases: "usestate estado state",
        path: "https://react.dev/reference/react/useState",
    },
    Chapter {
        lang: "vue",
        aliases: "reactivity reactividad reactive",
        path: "https://vuejs.org/guide/essentials/reactivity-fundamentals.html",
    },
    Chapter {
        lang: "django",
        aliases: "queryset querysets consultas queries",
        path: "https://docs.djangoproject.com/en/6.1/topics/db/queries/",
    },
    Chapter {
        lang: "blender",
        aliases: "mesh meshes malla mallas primitive_cube_add",
        path: "https://docs.blender.org/api/current/bpy.ops.mesh.html",
    },
];
pub fn chapters(text: &str) -> Vec<Chapter> {
    let words = crate::intent::normalize(text);
    let mut result = Vec::new();
    let has = |key: &str| words.split_whitespace().any(|w| w == key);
    for guide in GUIDES {
        if has(guide.lang) && guide.aliases.split_whitespace().any(has) {
            result.push(*guide)
        }
    }
    if !words.split_whitespace().any(|w| {
        matches!(
            w,
            "rust" | "rustc" | "rustup" | "ownership" | "borrowing" | "lifetimes" | "refcell"
        )
    }) {
        return result;
    }
    for word in words.split_whitespace() {
        if let Some(c) = BOOK
            .iter()
            .find(|c| c.aliases.split_whitespace().any(|a| a == word))
        {
            if !result.iter().any(|p: &Chapter| p.path == c.path) {
                result.push(*c)
            }
        }
    }
    if result.is_empty() && matches!(words.trim(), "rust" | "estudia rust" | "investiga rust") {
        result.push(Chapter {
            lang: "rust",
            aliases: "rust",
            path: "ch00-00-introduction",
        })
    }
    result
}

fn html(raw: &str) -> Result<String> {
    let mut rest = [
        ("<main", "</main>"),
        ("<article role=", "</article>"),
        ("<section id=", "</section>"),
        (
            "<h1 id=\"transaction_control_syntax\"",
            "This page was last updated",
        ),
    ]
    .iter()
    .find_map(|(start, end)| {
        raw.split_once(start)?
            .1
            .split_once('>')?
            .1
            .rsplit_once(end)
            .map(|pair| pair.0)
    })
    .context("No se reconoció el contenido de la guía oficial.")?;
    let mut text = String::new();
    while let Some((before, tag)) = rest.split_once('<') {
        text.push_str(before);
        let (element, after) = tag.split_once('>').context("HTML incompleto.")?;
        rest = after;
        let token = element.split_whitespace().next().unwrap_or("");
        if !element.trim_end().ends_with('/')
            && matches!(token, "script" | "style" | "svg" | "nav" | "button")
        {
            rest = after
                .split_once(&format!("</{token}>"))
                .context("Contenido incompleto.")?
                .1;
        } else if matches!(
            token,
            "p" | "/p" | "div" | "pre" | "br" | "li" | "h1" | "h2" | "h3" | "/h1" | "/h2" | "/h3"
        ) {
            text.push('\n');
        }
    }
    text.push_str(rest);
    let text = text
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&#x27;", "'")
        .replace("&nbsp;", " ")
        .replace("&amp;", "&");
    ensure!(
        text.len() > 300 && !text.replace("U+FFFD '�'", "").contains('\u{fffd}'),
        "El capítulo no contiene texto válido."
    );
    Ok(text)
}

pub fn client() -> Result<Client> {
    // Respeta el almacén de CA del entorno si está indicado expresamente.
    let mut client = Client::builder();
    if let Some(p) = std::env::var_os("SSL_CERT_FILE")
        .map(std::path::PathBuf::from)
        .filter(|p| p.is_absolute())
    {
        if let Ok(bundle) = crate::projects::bytes(&p, 2 * 1024 * 1024) {
            for ca in reqwest::Certificate::from_pem_bundle(&bundle).unwrap_or_default() {
                client = client.add_root_certificate(ca);
            }
        }
    }
    Ok(client
        .redirect(Policy::none())
        .https_only(true)
        .connect_timeout(Duration::from_secs(5))
        .timeout(Duration::from_secs(12))
        .user_agent("DEM/2.0.0")
        .build()?)
}
pub async fn update(client: &Client, m: &Memory, c: Chapter, force: bool) -> Result<String> {
    let url = c.url();
    let old = m
        .db()?
        .query_row(
            "SELECT id,checked,etag,sha FROM study_docs WHERE url=?",
            [&url],
            |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, u64>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                ))
            },
        )
        .optional()?;
    let mut request = client.get(&url);
    if let Some((_, at, etag, _)) = &old {
        if !force && now().checked_sub(*at).is_some_and(|age| age < TTL) {
            return Ok("copia oficial consultada hace menos de 24 h".into());
        }
        if !etag.is_empty() {
            request = request.header(reqwest::header::IF_NONE_MATCH, etag)
        }
    }
    let mut res = request
        .send()
        .await
        .context("Sin conexión verificable con la documentación oficial.")?;
    let mut db = m.db()?;
    if let Some((id, _, _, _)) = old.as_ref().filter(|_| res.status() == 304) {
        db.execute(
            "UPDATE study_docs SET checked=? WHERE id=?",
            params![now(), id],
        )?;
        return Ok("confirmado sin cambios".into());
    }
    ensure!(
        res.status() == 200
            && res
                .headers()
                .get("content-type")
                .and_then(|s| s.to_str().ok())
                .is_some_and(|s| s.starts_with("text/html")),
        "El servidor no devolvió el capítulo. HTTP {}",
        res.status()
    );
    let etag = res
        .headers()
        .get("etag")
        .and_then(|v| v.to_str().ok())
        .filter(|s| s.len() < 256)
        .unwrap_or("")
        .to_owned();
    let mut bytes = Vec::new();
    while let Some(chunk) = res.chunk().await? {
        ensure!(
            bytes.len() + chunk.len() <= 1024 * 1024,
            "Respuesta oficial demasiado grande."
        );
        bytes.extend_from_slice(&chunk);
    }
    let text = html(std::str::from_utf8(&bytes)?)?;
    let sha = format!("{:x}", Sha256::digest(text.as_bytes()));
    let tx = db.transaction()?;
    if let Some((id, _, _, digest)) = &old {
        if *digest == sha {
            tx.execute(
                "UPDATE study_docs SET checked=?,etag=? WHERE id=?",
                params![now(), etag, id],
            )?;
            tx.commit()?;
            return Ok("confirmado sin cambios".into());
        }
        tx.execute("DELETE FROM study_docs WHERE id=?", [id])?;
    }
    study::store(&tx, &c.title(), "oficial", &sha, &text, Some((&url, &etag)))?;
    tx.commit()?;
    Ok("capítulo oficial actualizado".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn guide_scope() {
        assert!(chapters("estado de mi app").is_empty());
        assert!(chapters("Python ownership")
            .iter()
            .all(|c| c.lang != "python"));
        assert_eq!(chapters("Promesas en JavaScript")[0].lang, "javascript");
        for c in GUIDES {
            let q = format!(
                "{} {}",
                c.lang,
                c.aliases.split_whitespace().next().unwrap()
            );
            assert_eq!(chapters(&q)[0].url(), c.path);
        }
        assert!(html(&format!(
            "<article role='main'><nav>secret</nav>{}</article>",
            "test ".repeat(90)
        ))
        .is_ok());
    }
    #[test]
    fn only_allowed_pages() {
        let q = chapters("Rust ownership y préstamos https://falso.invalid");
        assert_eq!(q.len(), 2);
        assert!(q[1]
            .url()
            .ends_with("ch04-02-references-and-borrowing.html"));
        assert!(chapters("Historia del arte y sus técnicas").is_empty());
        let body = format!(
            "<main><script>nunca()</script><p>{}</p></main>",
            "&amp;mut ".repeat(70)
        );
        assert!(!html(&body).unwrap().contains("nunca"));
        assert!(html("Error").is_err());
    }
}
