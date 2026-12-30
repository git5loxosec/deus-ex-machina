//! Opt-in local short answers. Never opens a project or consumes a model plan.
use anyhow::{ensure, Result};
use serde_json::{json, Value};
use std::time::Duration;

fn body(text: &str, choices: Option<u8>) -> Result<Value> {
    ensure!(
        !text.trim().is_empty()
            && text.len() <= 6000
            && !text.contains('\0')
            && !crate::memory::sensitive(text),
        "Entrada vacía, sensible o demasiado larga"
    );
    let system = match choices {
        None => "Give just the shortest exact answer in the question's language. Use only the bare identifier for a function or subcommand, digits alone for a numeric code. No labels, markdown, sentences or explanation.",
        Some(2) => "Choose A or B. For semantic equivalence, compare who did what to whom, dates, quantities, locations, direction and negation. Require both statements to imply each other. Word overlap alone is insufficient. Follow the given label mapping. Reply with one letter.",
        Some(4) => "Solve the question as a subject expert. Check each option against the exact constraints, including exceptions and negation. Select the best answer. Reply only with A, B, C or D.",
        _ => anyhow::bail!("Se esperan 2 o 4 opciones"),
    };
    let mut v = json!({"model":"qwen3-4b","stream":false,"temperature":0,"cache_prompt":true,
        "max_tokens":if choices.is_some(){1}else{32},
        "chat_template_kwargs":{"enable_thinking":false},
        "messages":[{"role":"system","content":system},{"role":"user","content":text}]});
    if let Some(n) = choices {
        v["grammar"] = json!(if n == 2 {
            "root ::= [AB]"
        } else {
            "root ::= [ABCD]"
        });
    }
    Ok(v)
}

fn decode(v: &Value, choices: Option<u8>) -> Result<String> {
    let row = &v["choices"][0];
    let message = &row["message"];
    ensure!(
        message["tool_calls"].is_null() && message["function_call"].is_null(),
        "Respuesta con herramientas"
    );
    let s = message["content"].as_str().unwrap_or("").trim();
    ensure!(
        !s.is_empty()
            && s.len() <= 512
            && !s.chars().any(char::is_control)
            && !s.contains(['{', '}', '<', '>'])
            && !crate::memory::sensitive(s),
        "Respuesta no válida"
    );
    if let Some(n) = choices {
        ensure!(
            s.len() == 1 && (b'A'..b'A' + n).contains(&s.as_bytes()[0]),
            "Opción fuera de rango"
        );
    } else {
        ensure!(row["finish_reason"] == "stop", "Respuesta incompleta");
    }
    Ok(s.to_owned())
}

pub async fn answer(text: &str, choices: Option<u8>) -> Result<Value> {
    let request = body(text, choices)?;
    if choices.is_none() {
        if let Some(s) = crate::hce_nx::solve(text) {
            return Ok(json!({"answer":s,"actions":[],"source":"PAL"}));
        }
    }
    let client = reqwest::Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(Duration::from_secs(3))
        .timeout(Duration::from_secs(60))
        .build()?;
    let mut response = client
        .post("http://127.0.0.1:8081/v1/chat/completions")
        .json(&request)
        .send()
        .await?
        .error_for_status()?;
    let mut bytes = Vec::new();
    while let Some(block) = response.chunk().await? {
        ensure!(
            bytes.len() + block.len() <= 65536,
            "Respuesta demasiado grande"
        );
        bytes.extend_from_slice(&block);
    }
    let v: Value = serde_json::from_slice(&bytes)?;
    let s = decode(&v, choices)?;
    Ok(json!({"answer":s,"source":"Qwen","actions":[],"tokens":v["usage"]["completion_tokens"]}))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn constrained() {
        assert!(body("token=foo", None).is_err());
        assert!(body("x", Some(3)).is_err());
        assert_eq!(body("x", Some(2)).unwrap()["max_tokens"], 1);
        let mut v = json!({"choices":[{"message":{"content":"C"},"finish_reason":"length"}]});
        assert!(decode(&v, None).is_err());
        assert!(decode(&v, Some(2)).is_err());
        assert_eq!(decode(&v, Some(4)).unwrap(), "C");
        v["choices"][0]["message"]["tool_calls"] = json!([{}]);
        assert!(decode(&v, Some(4)).is_err());
    }
    #[test]
    fn no_plan() {
        for bad in ["", "<think>", "a\nb", "{\"actions\":[]}", "api_key=secret"] {
            let v = json!({"choices":[{"message":{"content":bad},"finish_reason":"stop"}]});
            assert!(decode(&v, None).is_err());
        }
    }
}
