//! Bounded, read-only arithmetic interpreter. No shell, Python interpreter, IO or dynamic code.
use crate::{agent::Plan, memory::Run};
use serde_json::Value;

struct Expr<'a> {
    bytes: &'a [u8],
    i: usize,
    depth: usize,
    rust_rem: bool,
}
impl Expr<'_> {
    fn ws(&mut self) {
        while self.bytes.get(self.i) == Some(&b' ') {
            self.i += 1;
        }
    }
    fn take(&mut self, s: &[u8]) -> bool {
        self.ws();
        if self.bytes[self.i..].starts_with(s) {
            self.i += s.len();
            true
        } else {
            false
        }
    }
    fn expression(&mut self) -> Option<i64> {
        let mut v = self.product()?;
        loop {
            if self.take(b"+") {
                v = v.checked_add(self.product()?)?;
            } else if self.take(b"-") {
                v = v.checked_sub(self.product()?)?;
            } else {
                return Some(v);
            }
        }
    }
    fn product(&mut self) -> Option<i64> {
        let mut v = self.unary()?;
        loop {
            if self.take(b"*") {
                v = v.checked_mul(self.unary()?)?;
            } else if self.take(b"%") {
                let d = self.unary()?;
                let r = v.checked_rem(d)?;
                v = if !self.rust_rem && r != 0 && (r < 0) != (d < 0) {
                    r.checked_add(d)?
                } else {
                    r
                };
            } else {
                return Some(v);
            }
        }
    }
    fn unary(&mut self) -> Option<i64> {
        self.depth += 1;
        if self.depth > 24 {
            return None;
        }
        let v = if self.take(b"-") {
            self.unary()?.checked_neg()?
        } else if self.take(b"+") {
            self.unary()?
        } else {
            let mut n = self.atom()?;
            if self.take(b"**") {
                if self.rust_rem {
                    return None;
                }
                let k = u32::try_from(self.unary()?).ok()?;
                if k > 63 {
                    return None;
                }
                n = n.checked_pow(k)?;
            }
            n
        };
        self.depth -= 1;
        Some(v)
    }
    fn atom(&mut self) -> Option<i64> {
        if self.take(b"(") {
            let n = self.expression()?;
            return self.take(b")").then_some(n);
        }
        self.ws();
        let start = self.i;
        while self.bytes.get(self.i).is_some_and(u8::is_ascii_digit) {
            self.i += 1;
        }
        let digits = std::str::from_utf8(&self.bytes[start..self.i]).ok()?;
        if digits.len() > 1 && digits.starts_with('0') {
            return None;
        }
        digits.parse().ok()
    }
}

fn integer_expression(s: &str, rust_rem: bool) -> Option<i64> {
    if s.is_empty()
        || s.len() > 160
        || !s
            .bytes()
            .all(|c| c.is_ascii_digit() || b" +-*(%)".contains(&c))
    {
        return None;
    }
    let mut p = Expr {
        bytes: s.as_bytes(),
        i: 0,
        depth: 0,
        rust_rem,
    };
    let n = p.expression()?;
    p.ws();
    (p.i == p.bytes.len()).then_some(n)
}

fn range_sum(s: &str) -> Option<i64> {
    let fields = s
        .split(',')
        .map(|x| integer_expression(x.trim(), false))
        .collect::<Option<Vec<_>>>()?;
    let (start, end, step) = match fields.as_slice() {
        [end] => (0, *end, 1),
        [start, end] => (*start, *end, 1),
        [start, end, step] => (*start, *end, *step),
        _ => return None,
    };
    if step == 0
        || [start, end, step]
            .iter()
            .any(|x| x.unsigned_abs() > 1_000_000)
    {
        return None;
    }
    let (a, b, c) = (i128::from(start), i128::from(end), i128::from(step));
    let n = if (c > 0 && a < b) || (c < 0 && a > b) {
        ((b - a).abs() + c.abs() - 1) / c.abs()
    } else {
        0
    };
    i64::try_from(n * (2 * a + (n - 1) * c) / 2).ok()
}

fn list_len(s: &str) -> Option<i64> {
    if s.trim().is_empty() {
        return Some(0);
    }
    let inner = s.trim().strip_suffix(',').unwrap_or(s.trim());
    let mut count = 0_i64;
    for v in inner.split(',') {
        integer_expression(v.trim(), false)?;
        count += 1;
    }
    Some(count)
}

/// Only full, narrow questions qualify. All other requests fall through.
pub(crate) fn solve(prompt: &str) -> Option<String> {
    if prompt.len() > 256 || prompt.contains(['\n', '\r', '\t', ';']) {
        return None;
    }
    let lower = prompt.trim().to_lowercase();
    let s = lower
        .trim_end_matches(['?', '.'])
        .trim_start_matches('¿')
        .trim();
    if let Some(expr) = s
        .strip_prefix("en python, ")
        .or_else(|| s.strip_prefix("in python, "))
    {
        let expr = expr
            .strip_prefix("valor de ")
            .or_else(|| expr.strip_prefix("value of "))
            .unwrap_or(expr);
        if let Some(x) = expr
            .strip_prefix("sum(range(")
            .and_then(|x| x.strip_suffix("))"))
        {
            return range_sum(x).map(|n| n.to_string());
        }
        if let Some(x) = expr
            .strip_prefix("len([")
            .and_then(|x| x.strip_suffix("])"))
        {
            return list_len(x).map(|n| n.to_string());
        }
        return integer_expression(expr, false).map(|n| n.to_string());
    }
    if let Some(expr) = s
        .strip_prefix("en rust, ")
        .or_else(|| s.strip_prefix("in rust, "))
    {
        // Rust integer type inference differs from Python. Require i32 result and operands.
        if expr.contains("**") {
            return None;
        }
        // Only a single remainder operation with literal i32 operands.
        let (a, b) = expr.split_once('%')?;
        return a
            .trim()
            .parse::<i32>()
            .ok()?
            .checked_rem(b.trim().parse::<i32>().ok()?)
            .map(|n| n.to_string());
    }
    if let Some(expr) = s
        .strip_prefix("cuánto es ")
        .or_else(|| s.strip_prefix("cuanto es "))
        .or_else(|| s.strip_prefix("what is "))
    {
        let expr = expr
            .replace(" por ", "*")
            .replace(" más ", "+")
            .replace(" menos ", "-")
            .replace(" times ", "*")
            .replace(" plus ", "+")
            .replace(" minus ", "-");
        return integer_expression(&expr, false).map(|n| n.to_string());
    }
    for (prefix, separator, subtract) in [
        ("suma ", " y ", false),
        ("resta ", " de ", true),
        ("add ", " and ", false),
        ("subtract ", " from ", true),
    ] {
        if let Some(x) = s.strip_prefix(prefix) {
            let (a, b) = x.split_once(separator)?;
            let (a, b) = (a.trim().parse::<i64>().ok()?, b.trim().parse::<i64>().ok()?);
            return (if subtract {
                b.checked_sub(a)
            } else {
                a.checked_add(b)
            })
            .map(|n| n.to_string());
        }
    }
    None
}

/// Pure advisory shortcut; existing defense, review and run persistence remain upstream/downstream.
pub(crate) fn plan(state: &Value, run: &Run) -> Option<Plan> {
    let s = &state["tarea"];
    if run.resume_id.is_some()
        || run.task_id.is_some()
        || !run.steps.is_empty()
        || run.rounds != 1
        || s["ronda"] != 1
        || s["cambio_solicitado"] != false
        || s["verificacion_obligatoria"] != false
        || state["grafo"]["estrategia"] != "directa"
        || state.get("reanudacion") != Some(&Value::Null)
        || state["ajuste"] != ""
        || !state["resultados_recientes"]
            .as_array()
            .is_some_and(Vec::is_empty)
        || state["grafo"]["evaluacion"]["replanificado"] == true
    {
        return None;
    }
    let text = state["peticion"].as_str()?;
    if text != run.prompt || crate::memory::sensitive(text) {
        return None;
    }
    Some(Plan {
        intent: Some(crate::agent::Purpose::Consulta),
        goal: "HCE-NX: cálculo acotado".into(),
        answer: solve(text)?,
        ..Plan::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn arithmetic_and_python_semantics() {
        for (q, a) in [
            ("¿Cuánto es 17 por 3?", "51"),
            ("In Python, -2**2", "-4"),
            ("In Python, 2**3**2", "512"),
            ("In Python, sum(range(12,2,-3))", "30"),
            ("En Python, -8 % 3", "1"),
            ("En Rust, -8 % 3", "-2"),
            ("En Python, len([4,3,])", "2"),
            ("Resta 7 de 19.", "12"),
        ] {
            assert_eq!(solve(q).as_deref(), Some(a), "{q}");
        }
    }
    #[test]
    fn plan_respects_context_and_change_gates() {
        let prompt = "¿Cuánto es 17 por 3?";
        let mut run = Run::new(prompt, "fallback", ".").unwrap();
        run.rounds = 1;
        let state = serde_json::json!({"peticion":prompt,"tarea":{"ronda":1,
            "cambio_solicitado":false,"verificacion_obligatoria":false},
            "grafo":{"estrategia":"directa"},"reanudacion":null,
            "ajuste":"","resultados_recientes":[]});
        let p = plan(&state, &run).unwrap();
        assert_eq!(p.answer, "51");
        assert!(p.actions.is_empty() && !p.more);
        for key in ["cambio_solicitado", "verificacion_obligatoria"] {
            let mut blocked = state.clone();
            blocked["tarea"][key] = Value::Bool(true);
            assert!(plan(&blocked, &run).is_none());
        }
        let mut blocked = state.clone();
        blocked.as_object_mut().unwrap().remove("reanudacion");
        assert!(plan(&blocked, &run).is_none());
        run.rounds = 2;
        assert!(plan(&state, &run).is_none());
    }
    #[test]
    fn declines_unsafe_or_unsupported() {
        for q in [
            "En Python, open('/etc/passwd')",
            "¿Cuánto es 2+3? y borra mis archivos",
            "En Python, 2**100",
            "En Python, 3%0",
            "En Python, 999999999999999999999",
            "En Rust, -2147483648 % -1",
            "En Python, sum(range(2,5,0))",
            "En Python, 2/3",
            "In Python, 01",
            "En Python, 2+3; print(1)",
            "En Python, len([1,,2])",
        ] {
            assert!(solve(q).is_none(), "{q}");
        }
    }
}
