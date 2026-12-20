//! Índice local de hilos. Las conversaciones originales siguen en runs.
//! El índice se puede reconstruir, no concede permisos ni ejecuta recuerdos.
use crate::{
    continuity::Local,
    intent::normalize,
    memory::{clean, clip, sensitive, Memory, Run},
};
use anyhow::Result;
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value};

const DECISION_PREFIXES: &[&str] = &[
    " recuerda que ",
    " dem recuerda que ",
    " no olvides que ",
    " guarda esta decision ",
    " para el futuro recuerda que ",
    " recuerda esto ",
    " guarda en memoria ",
    " guarda en tu memoria ",
    " guarda el dato de que ",
    " anota que ",
    " ten presente que ",
    " decidimos que ",
    " hemos decidido que ",
    " acordamos que ",
    " mi preferencia es ",
    " para este proyecto recuerda ",
];

pub(crate) fn decision_body(text: &str) -> String {
    let n = normalize(text);
    let mut body = text.trim();
    if let Some(prefix) = DECISION_PREFIXES
        .iter()
        .find(|prefix| n.starts_with(**prefix))
    {
        // Keep accents, case and punctuation from the saved message.
        for _ in prefix.split_whitespace() {
            let Some((_, tail)) = body.split_once(char::is_whitespace) else {
                return clean(text);
            };
            body = tail.trim_start_matches(|c: char| c.is_whitespace() || matches!(c, ':' | ','));
        }
    }
    clean(body)
}

fn explicit_saved_fact(q: &str, normalized: &str) -> Option<Local> {
    if q.len() > 320 || q.contains([';', '|', '`', '/', '&', '=']) {
        return None;
    }
    let recall = normalized.trim();
    let recall = ["oye ", "por favor ", "dime porfa ", "dime ", "puedes "]
        .into_iter()
        .find_map(|prefix| recall.strip_prefix(prefix))
        .unwrap_or(recall);
    let saved_qualifier = recall
        .strip_prefix("segun lo que dejamos guardado ")
        .or_else(|| recall.strip_prefix("segun lo que anotamos "))
        .and_then(|tail| {
            ["cual es ", "cual era ", "cuanto es "]
                .into_iter()
                .find_map(|mark| tail.strip_prefix(mark))
        });
    let saved_field = recall
        .strip_prefix("que ")
        .and_then(|tail| {
            ["dato ", "cifra ", "numero ", "referencia ", "valor "]
                .into_iter()
                .find_map(|kind| tail.strip_prefix(kind))
        })
        .and_then(|tail| {
            [
                "quedo guardado ",
                "quedo guardada ",
                "quedo registrado ",
                "quedo registrada ",
            ]
            .into_iter()
            .find_map(|mark| tail.strip_prefix(mark))
        });
    let frames = [
        "que quedo registrado en la memoria",
        "que quedo guardado",
        "que figura en la memoria",
        "que dato teniamos anotado",
        "que teniamos anotado",
        "que guardamos en memoria",
        "que habiamos anotado",
        "cuanto habiamos anotado",
        "que informacion conservamos",
        "que es lo que recuerdas",
        "necesito lo que recuerdas",
        "recupera la nota",
        "me recuperas de memoria",
        "puedes recuperar de memoria",
        "confirmame el dato que guardaste",
        "dame el dato guardado",
        "dame el dato almacenado",
        "el dato guardado",
        "segun nuestras notas cual era",
        "segun mis notas cual era",
    ];
    let remainder = saved_qualifier.or(saved_field).or_else(|| {
        frames
            .into_iter()
            .find_map(|f| recall.strip_prefix(f).and_then(|v| v.strip_prefix(' ')))
    })?;
    let term = ["acerca de ", "sobre ", "del ", "de ", "para ", "con "]
        .into_iter()
        .find_map(|f| remainder.strip_prefix(f))
        .unwrap_or(remainder);
    let n = normalize(term);
    if term.is_empty()
        || crate::intent::has(&n,
            "manana|pasado manana|a las|dentro de|esta noche|esta tarde|minutos|horas|y luego|y despues|ademas|y borra|y cambialo|y cambia|y edita|y elimina|y escribe|y crea|y envia|y comparte")
    {
        return None;
    }
    Some(Local::Recall(term.to_owned()))
}

// A direct question marked as referring to a saved fact must not treat
// an arbitrary prior conversation as evidence.
fn exact_saved_subject(raw: &str, lead: &str) -> Option<String> {
    let prompt = raw.trim();
    if prompt.len() > 320
        || !prompt.ends_with('?')
        || prompt.matches('?').count() != 1
        || prompt.contains(['\n', '\r', ';', '|', '`', '/', '&', '=', '«', '»', '"'])
    {
        return None;
    }
    let line = lead.trim();
    let subject = if let Some(subject) = [
        "que dato guardaste ",
        "que dato anotaste ",
        "que datos guardaste ",
        "que datos anotaste ",
    ]
    .into_iter()
    .find_map(|prefix| line.strip_prefix(prefix))
    .and_then(|tail| {
        ["sobre ", "de ", "del "]
            .into_iter()
            .find_map(|relation| tail.strip_prefix(relation))
    }) {
        subject
    } else {
        let (line, marked_first) = line
            .strip_prefix("segun lo guardado ")
            .map_or((line, false), |tail| (tail, true));
        let rest = [
            "cual es ",
            "cual era ",
            "cuanto es ",
            "cuanto era ",
            "cuanto quedo ",
            "donde esta ",
            "donde estaba ",
            "donde quedo ",
        ]
        .into_iter()
        .find_map(|p| line.strip_prefix(p))?;
        if marked_first {
            rest
        } else {
            [" que guardaste", " que anotamos", " que te pedi guardar"]
                .into_iter()
                .find_map(|tag| rest.strip_suffix(tag))?
        }
    };
    let subject = ["el ", "la ", "los ", "las "]
        .into_iter()
        .find_map(|article| subject.strip_prefix(article))
        .unwrap_or(subject);
    if !(2..=16).contains(&subject.split_whitespace().count())
        || crate::intent::has(
            &normalize(subject),
            "y|o|no|nunca|hoy|manana|ayer|a las|dentro de|en otro proyecto|en el proyecto|en mi proyecto|del otro proyecto",
        )
    {
        return None;
    }
    Some(subject.to_owned())
}

pub(crate) fn exact_saved_answer(m: &Memory, subject: &str) -> Result<String> {
    let db = m.db()?;
    let snapshot = db.unchecked_transaction()?;
    let phrase = normalize(subject);
    let mut found: Option<String> = None;
    let mut decisions = snapshot.prepare(
        "SELECT json_extract(r.data,'$.decision') FROM journal j JOIN runs r ON r.seq=j.seq
         WHERE j.kind='decision' AND j.state='done' AND json_extract(r.data,'$.status')='done'
           AND json_type(r.data,'$.decision')='text' ORDER BY j.seq DESC",
    )?;
    let mut rows = decisions.query([])?;
    while let Some(row) = rows.next()? {
        let body = decision_body(&row.get::<_, String>(0)?);
        if !normalize(&body).contains(&phrase) {
            continue;
        }
        if found.as_ref().is_some_and(|prev| prev != &body) {
            return Ok("Hay varias anotaciones que coinciden. Indica un dato más específico para distinguirlas.".into());
        }
        found = Some(body);
    }
    for pin in Memory::read_pins(&snapshot)? {
        if !normalize(&pin.text).contains(&phrase) {
            continue;
        }
        if found.as_ref().is_some_and(|prev| prev != &pin.text) {
            return Ok("Hay varias anotaciones que coinciden. Indica un dato más específico para distinguirlas.".into());
        }
        found = Some(pin.text);
    }
    Ok(found.map_or_else(
        || {
            "No encontré ese dato exacto entre las decisiones y notas guardadas de este proyecto."
                .into()
        },
        |body| format!("Dato guardado en este proyecto: {}", clip(&body, 680)),
    ))
}

pub fn local(q: &str) -> Option<Local> {
    if q == ":contexto" {
        return Some(Local::Overview);
    }
    if let Some(term) = q.strip_prefix(":recordar ") {
        return Some(Local::Recall(term.into()));
    }
    if q.starts_with(':') || q.contains('\n') || q.contains("```") {
        return None;
    }
    let n = normalize(q);
    if matches!(
        n.trim(),
        "donde nos quedamos"
            | "en que nos quedamos"
            | "por donde ibamos"
            | "que queda pendiente"
            | "que tenemos pendiente"
            | "que estabamos haciendo"
            | "resume el proyecto"
            | "muestrame el contexto"
            | "que recuerdas"
            | "que decidimos"
            | "que has guardado"
            | "que te pedi"
            | "cual era el plan"
            | "que hemos hecho"
            | "en que estabamos"
            | "que falta por hacer"
            | "resumen del proyecto"
            | "que recuerdas de este proyecto"
    ) {
        return Some(Local::Overview);
    }
    // Aplicar las contracciones solo a la búsqueda. La nota guardada conserva el original.
    let mut lead = n.as_str();
    for filler in [" dem", " por favor", " porfa", " ahora dime", " dime"] {
        if let Some(tail) = lead.strip_prefix(filler).filter(|s| s.starts_with(' ')) {
            lead = tail;
        }
    }
    if let Some(subject) = exact_saved_subject(q, lead) {
        return Some(Local::SavedFact(subject));
    }
    let recall = lead.replace(" del ", " de ");
    for prefix in [
        " que recuerdas sobre ",
        " recuerdame el dato exacto de ",
        " recuerdame el dato de ",
        " recuerdame los datos de ",
        " que te conte sobre ",
        " que me dijiste de ",
        " que te habia dicho de ",
        " que hablamos de ",
        " que te mencione de ",
        " que me habias dicho de ",
        " que quedamos sobre ",
        " que acordamos de ",
        " recuerdas lo que te dije de ",
        " recuerdas lo que te conte de ",
        " te acuerdas de lo que te dije de ",
        " te acuerdas de lo que hablamos de ",
        " que te conte de ",
        " que me dijiste sobre ",
        " que habiamos decidido sobre ",
        " que habiamos hablado de ",
        " que te pedi sobre ",
        " te acuerdas de ",
        " recuerdas mi ",
        " recuerdas cuando ",
        " que sabes de mi ",
        " que recuerdas de ",
        " que te dije sobre ",
        " que te dije de ",
        " que decidimos sobre ",
        " que decidimos de ",
        " que acordamos sobre ",
        " busca en la memoria ",
        " busca en memoria ",
        " recuerdas lo de ",
        " recuerdas el ",
        " recuerdas la ",
        " que sabes de lo que hablamos sobre ",
    ] {
        if let Some(term) = recall.strip_prefix(prefix) {
            if prefix.starts_with(" recuerdame ")
                && crate::intent::has(&normalize(term),"hoy|manana|pasado manana|minutos|horas|semanas|lunes|martes|miercoles|jueves|viernes|sabado|domingo|a las|a la|dentro de|al mediodia|medianoche|esta noche|esta tarde|am|pm")
            {
                return None;
            }
            return Some(Local::Recall(term.trim().to_owned()));
        }
    }
    if let Some(query) = explicit_saved_fact(q, lead) {
        return Some(query);
    }
    if n.starts_with(" guarda el dato de que ")
        && (q.starts_with(['«', '"'])
            || q.contains([';', '|', '`'])
            || crate::intent::has(
                &n,
                "y luego|y despues|y borra|y cambia|y edita|y elimina|y escribe|y crea|y envia|y comparte",
            ))
    {
        return None;
    }
    if !q.contains('?')
        && DECISION_PREFIXES
            .iter()
            .any(|prefix| n.starts_with(*prefix))
        && !sensitive(q)
    {
        return Some(Local::Decision(q.to_owned()));
    }
    None
}
fn kind(r: &Run) -> &'static str {
    if r.status == "waiting" {
        return "question";
    }
    if r.decision.is_some() {
        return "decision";
    }
    if r.status == "archived"
        || r.prompt.starts_with(':')
        || r.goal == "Plan del proyecto"
        || r.goal == "Memoria del proyecto"
        || r.goal == "Conversación"
    {
        return "reference";
    }
    if r.version.is_some()
        || r.ui_focus.is_some()
        || r.steps.iter().any(|s| {
            s.state == "done"
                && matches!(
                    s.tool.as_str(),
                    "ui_apply" | "write_file" | "patch_file" | "remove_file"
                )
        })
    {
        return "change";
    }
    if r.resume_id.is_some() {
        return "answer";
    }
    "task"
}
pub(crate) fn private(r: &Run) -> bool {
    r.prompt.starts_with(':')
        || r.reply.starts_with("Defensa local ·")
        || r.steps
            .iter()
            .any(|s| matches!(s.tool.as_str(), "run_shell" | "core_check" | "cd"))
}
fn searchable(r: &Run) -> String {
    if r.reaction.is_some()
        || private(r)
        || r.goal == "Memoria del proyecto" && r.decision.is_none()
    {
        return String::new();
    }
    let mut body = if r.prompt.chars().count() <= 500 && r.reply.chars().count() <= 750 {
        format!("{}\n{}", r.summary(), r.evidence)
    } else {
        format!(
            "Usuario: {}\nObjetivo: {}\nDEM [{}]: {}\n{}",
            r.prompt, r.goal, r.status, r.reply, r.evidence
        )
    };
    for item in r.steps.iter().filter(|s| s.state == "done") {
        body.push('\n');
        body.push_str(&item.label)
    }
    clean(&body)
}
pub fn ready(c: &Connection) -> Result<bool> {
    Ok(c.query_row("SELECT EXISTS(SELECT 1 FROM prefs WHERE key='journal44') AND EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name='journal')",[],|row|row.get(0))?)
}
pub fn install(c: &Connection) -> Result<()> {
    let tx = rusqlite::Transaction::new_unchecked(c, rusqlite::TransactionBehavior::Immediate)?;
    // Otra pestaña puede haber terminado la migración mientras esperábamos.
    if ready(&tx)? {
        return Ok(());
    }
    tx.execute_batch("CREATE TABLE IF NOT EXISTS journal(seq INTEGER PRIMARY KEY,id TEXT UNIQUE NOT NULL,root TEXT NOT NULL,parent TEXT,kind TEXT NOT NULL,state TEXT NOT NULL,scope TEXT NOT NULL,title TEXT NOT NULL,detail TEXT NOT NULL,stamp INTEGER NOT NULL);
    CREATE INDEX IF NOT EXISTS j_kind ON journal(kind,seq);
    CREATE INDEX IF NOT EXISTS j_root ON journal(root,seq);
    CREATE INDEX IF NOT EXISTS j_parent ON journal(parent);
    CREATE INDEX IF NOT EXISTS j_state ON journal(state,seq);")?;
    // Una fila a la vez para no cargar todo el historial en el teléfono.
    {
        let mut stmt = tx.prepare("SELECT seq,data FROM runs ORDER BY seq")?;
        let mut rows = stmt.query([])?;
        while let Some(row) = rows.next()? {
            let r: Run = serde_json::from_str(&row.get::<_, String>(1)?)?;
            index(&tx, row.get(0)?, &r)?;
        }
    }
    tx.execute(
        "INSERT OR REPLACE INTO prefs(key,value) VALUES('journal44','1')",
        [],
    )?;
    tx.commit()?;
    Ok(())
}
pub fn index(db: &Connection, seq: i64, r: &Run) -> Result<()> {
    if r.busy() {
        return Ok(());
    }
    let root = if let Some(parent) = &r.resume_id {
        db.query_row("SELECT root FROM journal WHERE id=?1", [parent], |row| {
            row.get::<_, String>(0)
        })
        .optional()?
        .unwrap_or_else(|| parent.clone())
    } else {
        r.id.clone()
    };
    let title = if private(r) {
        "Operación local".to_owned()
    } else if r.resume_id.is_some() && !r.goal.is_empty() && r.ui_focus.is_some() {
        clip(&clean(&format!("{} · {}", r.goal, r.prompt)), 380)
    } else {
        clip(&clean(r.decision.as_deref().unwrap_or(&r.prompt)), 380)
    };
    let detail = if private(r) {
        String::new()
    } else if r.reaction.is_some() {
        r.reply.clone()
    } else if r.status == "waiting" {
        clip(&clean(&r.reply), 380)
    } else if !r.evidence.is_empty() {
        clip(
            &clean(
                &std::iter::once(r.evidence.clone())
                    .chain(r.criteria.iter().cloned())
                    .collect::<Vec<_>>()
                    .join(" · "),
            ),
            380,
        )
    } else {
        clip(&clean(&r.goal), 220)
    };
    db.execute(
        "INSERT OR REPLACE INTO journal VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)",
        params![
            seq,
            r.id,
            root,
            r.resume_id,
            kind(r),
            r.status,
            r.objective.destination,
            title,
            detail,
            r.updated
        ],
    )?;
    db.execute("DELETE FROM recall WHERE rowid=?1", [seq])?;
    if r.status != "pending" {
        let text = searchable(r);
        if !text.is_empty() {
            db.execute(
                "INSERT INTO recall(rowid,summary) VALUES(?1,?2)",
                params![seq, text],
            )?;
        }
    }
    Ok(())
}
const OPEN:&str="state IN ('waiting','interrupted','stopped','failed','expired','partial','pending') AND NOT EXISTS (SELECT 1 FROM journal j2 WHERE j2.parent=j.id)";
fn rows(c: &Connection, section: &str, before: i64, limit: i64) -> Result<Vec<Value>> {
    let filter = match section {
        "open" => OPEN,
        "decisions" => "kind='decision'",
        "changes" => "kind='change' AND state='done'",
        "questions" => {
            "state='waiting' AND NOT EXISTS (SELECT 1 FROM journal j2 WHERE j2.parent=j.id)"
        }
        "recent" => "kind NOT IN ('reference','decision') AND state='done'",
        _ => "1",
    };
    let mut stmt=c.prepare(&format!("SELECT seq,id,root,kind,state,scope,title,detail,stamp,EXISTS(SELECT 1 FROM journal child WHERE child.parent=j.id) FROM journal j WHERE ({filter}) AND seq<CASE WHEN ?1=0 THEN 9223372036854775807 ELSE ?1 END ORDER BY seq DESC LIMIT ?2"))?;
    let records=stmt.query_map(params![before,limit],|r|Ok(json!({
        "seq":r.get::<_,i64>(0)?,"id":r.get::<_,String>(1)?,"thread":r.get::<_,String>(2)?,
        "kind":r.get::<_,String>(3)?,"status":r.get::<_,String>(4)?,"destination":r.get::<_,String>(5)?,
        "title":r.get::<_,String>(6)?,"detail":r.get::<_,String>(7)?,"date":r.get::<_,u64>(8)?,"resolved":r.get::<_,bool>(9)?
    })))?.collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(records)
}
pub fn list(m: &Memory, section: &str, before: i64) -> Result<Value> {
    let c = m.db()?;
    let mut data = rows(&c, section, before, 11)?;
    let more = data.len() > 10;
    data.truncate(10);
    Ok(json!({"items":data,"more":more}))
}
pub fn thread(m: &Memory, id: &str, after: i64) -> Result<Value> {
    let c = m.db()?;
    let mut stmt=c.prepare("SELECT j.seq,r.data,EXISTS(SELECT 1 FROM journal child WHERE child.parent=j.id) FROM journal j JOIN runs r ON j.seq=r.seq WHERE j.root=(SELECT root FROM journal WHERE id=?1 OR seq=?1) AND j.seq>?2 ORDER BY j.seq LIMIT 7")?;
    let mut items = Vec::new();
    let mut data = stmt.query(params![id, after])?;
    while let Some(row) = data.next()? {
        let r: Run = serde_json::from_str(&row.get::<_, String>(1)?)?;
        let answer = if private(&r) {
            "Operación local. Consulta el turno original en el historial."
        } else {
            &r.reply
        };
        let q = if private(&r) {
            "Operación local"
        } else {
            &r.prompt
        };
        items.push(json!({"id":r.id,"seq":row.get::<_,i64>(0)?,"question":q,"answer":answer,"state":r.status,"resolved":row.get::<_,bool>(2)?,"evidence":r.evidence,"version":r.version,"date":r.updated}))
    }
    let more = items.len() > 6;
    items.truncate(6);
    Ok(json!({"items":items,"more":more}))
}
// Las aclaraciones pueden estar separadas por decenas de consultas de memoria.
pub fn related(m: &Memory, id: &str) -> Result<Vec<Value>> {
    let db = m.db()?;
    let mut stmt=db.prepare("SELECT title,detail,state FROM journal WHERE root=(SELECT root FROM journal WHERE id=?1) AND seq<=(SELECT seq FROM journal WHERE id=?1) ORDER BY seq DESC LIMIT 6")?;
    let mut data=stmt.query_map([id],|row|Ok(json!({"mensaje":row.get::<_,String>(0)?,"resultado":row.get::<_,String>(1)?,"estado":row.get::<_,String>(2)?})))?.collect::<rusqlite::Result<Vec<_>>>()?;
    data.reverse();
    Ok(data)
}

pub fn focus(c: &Connection) -> Result<String> {
    for section in ["open", "changes"] {
        if let Some(title) = rows(c, section, 0, 1)?
            .first()
            .and_then(|r| r["title"].as_str())
        {
            return Ok(clip(title, 140));
        }
    }
    Ok(String::new())
}
pub fn context(c: &Connection) -> Result<Value> {
    Ok(
        json!({"decisiones":rows(c,"decisions",0,6)?,"pendientes":rows(c,"open",0,4)?,"cambios":rows(c,"changes",0,3)?,"recientes":rows(c,"recent",0,2)?}),
    )
}
pub fn overview(m: &Memory) -> Result<String> {
    let db = m.db()?;
    let c = db.unchecked_transaction()?;
    let compact = context(&c)?;
    let mut seen = std::collections::HashSet::new();
    let mut result = Vec::new();
    for (key, label) in [
        ("pendientes", "Pendientes"),
        ("decisiones", "Decisiones"),
        ("cambios", "Últimos cambios"),
        ("recientes", "Conversación reciente"),
    ] {
        if let Some(items) = compact[key].as_array().filter(|v| !v.is_empty()) {
            let mut lines = vec![label.to_string()];
            for r in items.iter().take(4) {
                if !seen.insert(r["seq"].as_i64()) {
                    continue;
                }
                let title = r["title"].as_str().unwrap_or_default();
                let detail = r["detail"].as_str().unwrap_or_default();
                lines.push(format!(
                    "• {}{}",
                    clip(title, 172),
                    if detail.is_empty() || key == "decisiones" {
                        String::new()
                    } else {
                        format!(" · {}", clip(detail, 142))
                    }
                ))
            }
            if lines.len() > 1 {
                result.push(lines.join("\n"))
            }
        }
    }
    let notes = Memory::read_pins(&c)?;
    if !notes.is_empty() {
        result.push(format!(
            "Notas fijadas\n{}",
            notes
                .iter()
                .map(|p| format!("• {}", p.text))
                .collect::<Vec<_>>()
                .join("\n")
        ))
    }
    if result.is_empty() {
        return Ok("Este proyecto todavía no tiene conversaciones ni decisiones guardadas.".into());
    }
    Ok(result.join("\n\n"))
}

#[cfg(test)]
mod saved_fact_tests {
    use super::*;

    #[test]
    fn explicit_recall_does_not_consume_scheduled_or_compound_requests() {
        for line in [
            "¿Qué figura en la memoria sobre el informe de Neblina?",
            "Dame el dato almacenado del proyecto Isla",
        ] {
            assert!(matches!(local(line), Some(Local::Recall(_))), "{line}");
        }
        for line in [
            "No me digas qué figura en la memoria sobre el informe",
            "¿Qué quedó registrado en la memoria acerca de Isla y luego borra la nota?",
            "Dame el dato guardado de Isla mañana a las nueve",
            "Recupera la nota sobre Isla; cambia el título",
            "Recuérdame el dato de Isla mañana a las 10:00",
        ] {
            assert!(!matches!(local(line), Some(Local::Recall(_))), "{line}");
        }
    }
    #[test]
    fn explicit_save_preserves_original_fact_and_refuses_compound_request() {
        let line = "Guarda el dato de que el contenedor Ícaro está en el estante 2.";
        assert!(matches!(local(line), Some(Local::Decision(_))));
        assert_eq!(
            decision_body(line),
            "el contenedor Ícaro está en el estante 2."
        );
        for prompt in [
            "Guarda el dato de que Ícaro está en el estante 2 y luego cambia la nota",
            "Guarda el dato de que Ícaro está en el estante 2; elimina la nota",
            "«Guarda el dato de que Ícaro está en el estante 2»",
        ] {
            assert!(
                !matches!(local(prompt), Some(Local::Decision(_))),
                "{prompt}"
            );
        }
    }

    #[test]
    fn exact_saved_question_only_accepts_single_local_subject() {
        assert!(matches!(
            local("¿Cuál era el precio del tornillo Azul que guardaste?"),
            Some(Local::SavedFact(s)) if s == "precio del tornillo azul"
        ));
        assert!(matches!(
            local("¿Qué dato guardaste sobre el precio del tornillo Azul?"),
            Some(Local::SavedFact(s)) if s == "precio del tornillo azul"
        ));
        assert!(matches!(
            local("¿Qué hablamos de ese precio?"),
            Some(Local::Recall(_))
        ));
        for line in [
            "¿Qué dato anotaste de ese precio y luego borra la nota?",
            "¿Qué dato guardaste sobre ese precio en otro proyecto?",
            "¿Cuál era el precio del tornillo Azul que guardaste y luego borra la nota?",
            "¿Cuál era el precio del tornillo Azul y cambia la nota que guardaste?",
            "¿Cuál era el precio del tornillo Azul que guardaste? Luego borra la nota",
            "No me digas cuál era el precio del tornillo Azul que guardaste?",
            "¿Cuál era el precio del tornillo Azul en otro proyecto que guardaste?",
            "¿Cuál era el precio del tornillo Azul y del Verde que guardaste?",
        ] {
            assert!(!matches!(local(line), Some(Local::SavedFact(_))), "{line}");
        }
    }
}
