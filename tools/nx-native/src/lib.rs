#![recursion_limit = "256"]
use std::path::PathBuf;
include!("shared.rs");
pub use bilingual::{reserved as reserved_translation_marker, Local as Bilingual};
pub use eco::{metrics as inference_metrics, update_pool};

/// JSONL input from stdin. No remote inference or project access.
pub fn run_bilingual(assets: &Path) -> Result<()> {
    bilingual::run(assets)
}

/// A capitalized word can move to the start of the other sentence. Compare
/// spelling in both full sentences before flagging a possible substitution.
/// Quantity and literal checks stay independent of this heuristic.
fn name_substitution(a: &str, b: &str) -> bool {
    use std::collections::HashSet;
    fn words(s: &str) -> (HashSet<String>, HashSet<String>) {
        let mut all = HashSet::new();
        let mut names = HashSet::new();
        let s = s.nfc().collect::<String>();
        for token in s
            .split(|c: char| !c.is_alphabetic())
            .filter(|s| !s.is_empty())
        {
            let word = token.to_lowercase();
            if token.starts_with(char::is_uppercase)
                && (token.chars().all(char::is_uppercase) && token.chars().count() > 1
                    || !matches!(
                        word.as_str(),
                        "a" | "el"
                            | "la"
                            | "lo"
                            | "las"
                            | "los"
                            | "al"
                            | "en"
                            | "de"
                            | "por"
                            | "para"
                            | "un"
                            | "una"
                            | "unos"
                            | "unas"
                            | "este"
                            | "esta"
                            | "estos"
                            | "estas"
                            | "es"
                            | "era"
                            | "fue"
                            | "son"
                            | "su"
                            | "sus"
                            | "durante"
                            | "como"
                            | "además"
                            | "también"
                            | "se"
                            | "con"
                            | "del"
                            | "si"
                            | "según"
                            | "cuando"
                            | "hasta"
                            | "desde"
                            | "pero"
                            | "que"
                            | "y"
                            | "sin"
                            | "tras"
                            | "entre"
                            | "mientras"
                            | "más"
                            | "después"
                            | "ante"
                            | "sobre"
                            | "hoy"
                            | "antes"
                            | "luego"
                            | "no"
                            | "ha"
                            | "quien"
                            | "hay"
                            | "le"
                            | "yo"
                            | "tú"
                            | "me"
                    ))
            {
                names.insert(word.clone());
            }
            all.insert(word);
        }
        (all, names)
    }
    let (aw, an) = words(a);
    let (bw, bn) = words(b);
    !an.is_subset(&bw) && !bn.is_subset(&aw)
}

/// Studio checks substitutions before loading either model. The public V20
/// JSONL review_facts contract remains available separately for strict callers.
pub fn review_conflict(query: &Value) -> Result<Option<Value>> {
    let mut result = json!({"actions":[],"answer":null});
    bilingual::review(query, &mut result)?;
    if query["review_facts"] == true {
        let a = query["a"].as_str().ok_or("a")?;
        let b = query["b"].as_str().ok_or("b")?;
        let reasons = result["review_reasons"].as_array_mut().ok_or("review")?;
        reasons.retain(|r| r != "name");
        if name_substitution(a, b) {
            reasons.push(json!("name"));
        }
        result["requires_review"] = json!(!reasons.is_empty());
    }
    Ok((result["requires_review"] == true).then_some(result))
}

mod studio;
