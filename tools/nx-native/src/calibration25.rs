//! Studio semantic routing. Coefficients were fit offline on development features.
//! Scores are logits, not posterior probabilities or a reason to bypass a fact alert.
use std::collections::HashSet;

type Coefficients = (f32, [f32; 9]);
const STRICT: Coefficients = (
    -0.9748612,
    [
        1.4396644, 0.2675313, -0.1829905, -0.1003741, -0.3959194, 0.036887, -0.3206591, -0.1902023,
        -0.0881027,
    ],
);
const BROAD: Coefficients = (
    2.7882819,
    [
        2.2261021, 0.5433494, -0.1458156, -0.8663418, 1.0695278, -0.2084063, -0.6374865,
        -0.1502189, 0.273465,
    ],
);
const VERIFY: Coefficients = (
    -2.3053088,
    [
        0.7783516, 0.0798553, -0.9438806, 1.0736185, 1.1907319, -0.1800895, -0.3285702, -4.0610223,
        2.599755,
    ],
);

fn logit((base, weights): Coefficients, fs: [f32; 9]) -> f32 {
    weights.iter().zip(fs).fold(base, |s, (a, b)| s + a * b)
}

struct Words {
    count: usize,
    all: HashSet<String>,
    content: HashSet<String>,
    marked: HashSet<String>,
}
impl Words {
    fn new(s: &str) -> Self {
        let mut all = HashSet::new();
        let mut content = HashSet::new();
        let mut marked = HashSet::new();
        let mut count = 0;
        for w in s
            .split(|c: char| !c.is_alphanumeric())
            .filter(|w| !w.is_empty())
        {
            let lower = w.to_lowercase();
            if count > 0 && (w.starts_with(char::is_uppercase) || w.contains(char::is_numeric)) {
                marked.insert(lower.clone());
            }
            if lower.chars().count() > 3 {
                content.insert(lower.clone());
            }
            all.insert(lower);
            count += 1;
        }
        Self {
            count,
            all,
            content,
            marked,
        }
    }
}

pub(super) struct Route {
    pub score: f32,
    pub panel: bool,
    pub broad: bool,
    pub overlap: f32,
    features: [f32; 9],
}
pub(super) fn route(a: &str, b: &str, cos: f32, beto: f32) -> Route {
    let x = Words::new(a);
    let y = Words::new(b);
    let n = x.count.min(y.count);
    let rho = n as f32 / x.count.max(y.count).max(1) as f32;
    let shared = x.all.intersection(&y.all).count() as f32;
    let overlap = 2. * shared / (x.all.len() + y.all.len()).max(1) as f32;
    let content = 2. * x.content.intersection(&y.content).count() as f32
        / (x.content.len() + y.content.len()).max(1) as f32;
    let containment = shared / x.all.len().min(y.all.len()).max(1) as f32;
    let common = x.marked.intersection(&y.marked).count() as f32 / 3.;
    let changes = x.marked.symmetric_difference(&y.marked).count() as f32 / 3.;
    let fs = [
        (cos - 0.94) * 35.,
        beto.clamp(-5., 5.) / 4.,
        (overlap - 0.5) * 2.,
        (rho - 0.8) * 3.,
        n.min(32) as f32 / 16. - 1.,
        common,
        changes,
        (content - 0.5) * 2.,
        containment - overlap,
    ];
    let verify = logit(
        VERIFY,
        [
            fs[0],
            fs[2],
            fs[3],
            fs[4],
            fs[5],
            fs[6],
            fs[7],
            fs[8],
            fs[1].abs(),
        ],
    );
    let strict = logit(STRICT, fs);
    let broad = logit(BROAD, fs);
    // A cosine near 1 can also indicate one reversed predicate or an exchanged argument.
    // Compare both orders rather than treating a high cosine as a positive vote.
    let close = cos >= 0.95 && rho >= 0.80 && n >= 8 && verify >= 0.45;
    let dense = overlap >= 0.65 && (verify >= 0. || (cos >= 0.96 && beto < 0.));
    let panel = close || dense || (overlap >= 0.72 && rho >= 0.78 && n >= 8);
    // Long, lexically distant paraphrases can change detail and length. Discount weak
    // matches and prevent the length term alone from overturning semantic distance.
    let narrative = n >= 10 && (overlap < 0.62 || rho < 0.72) && !panel;
    let score = if narrative {
        (broad - 0.25).min(95. * (cos - 0.895))
    } else {
        strict
    };
    Route {
        features: fs,
        score,
        panel,
        broad: narrative,
        overlap,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn near_duplicate_requires_verification() {
        let r = route(
            "El equipo local venció al conjunto visitante en el estadio",
            "El conjunto visitante venció al equipo local en el estadio",
            0.99,
            -1.,
        );
        assert!(r.panel && !r.broad);
    }
    #[test]
    fn unrelated_length_does_not_confirm_and_punctuation_is_finite() {
        let a = "Los técnicos archivaron sus informes en la oficina durante toda la tarde";
        let b = "Una familia aprendió cómo cultivar fresas sin usar recipientes de plástico";
        let r = route(a, b, 0.86, 1.);
        assert!(r.score < 0. && r.broad);
        assert!(route("!!!", "???", 0.99, 0.).score.is_finite());
    }
    #[test]
    fn lexical_features_have_no_directional_bias() {
        let a = "Diez jugadores disputaron la final de la competición deportiva.";
        let b = "La última jornada del torneo reunió a diez deportistas en la cancha.";
        let x = route(a, b, 0.93, -0.6);
        let y = route(b, a, 0.93, -0.6);
        assert_eq!((x.panel, x.score, x.overlap), (y.panel, y.score, y.overlap));
    }
}

// Post-calibration on prior answered pairs only. No text, gold, domain or
// benchmark IDs are present at runtime. Depth-two additive trees are embedded
// with the executable so no additional runtime or model download is needed.
type Node = (i8, f64, i16, i16, f64);
type Ensemble = (f64, Vec<Vec<Node>>);
fn decision(inputs: &[f32; 12]) -> Option<f64> {
    static MODEL: std::sync::OnceLock<Option<Ensemble>> = std::sync::OnceLock::new();
    if inputs.iter().any(|f| !f.is_finite()) {
        return None;
    }
    let (prior, trees) = MODEL
        .get_or_init(|| serde_json::from_str(include_str!("equivalence27.json")).ok())
        .as_ref()?;
    if trees.len() != 64 {
        return None;
    }
    let mut margin = *prior;
    for tree in trees {
        let mut k = 0usize;
        let mut contribution = None;
        for _ in 0..3 {
            let &(feature, boundary, left, right, value) = tree.get(k)?;
            if feature == -2 {
                contribution = Some(value);
                break;
            }
            let value = f64::from(*inputs.get(usize::try_from(feature).ok()?)?);
            k = usize::try_from(if value <= boundary { left } else { right }).ok()?;
        }
        margin += contribution?;
    }
    margin.is_finite().then_some(margin)
}

pub(super) fn calibrate(a: &str, b: &str, out: &mut serde_json::Value) {
    if out["fallback"] == true
        || out["exact"] == true
        || out["requires_review"] == true
        || out["review_reasons"].is_array()
    {
        return;
    }
    let Some(c) = out["cosine"].as_f64() else {
        return;
    };
    let Some(beta) = out["initial_beto"].as_f64() else {
        return;
    };
    let affirmative = match out["answer"].as_str() {
        Some("Sí") => true,
        Some("No") => false,
        _ => return,
    };
    let r = route(a, b, c as f32, beta as f32);
    if r.features[4] < 5. / 16. - 1. {
        return;
    }
    let mut f = [0f32; 12];
    f[..9].copy_from_slice(&r.features);
    f[9] = if affirmative { 1. } else { -1. };
    f[10] = if out["semantic"] == true { 1. } else { 0. };
    f[11] = logit(STRICT, r.features);
    let Some(v) = decision(&f) else { return };
    let yes = v >= -0.50;
    out["calibrated_margin"] = serde_json::json!(v);
    if yes != affirmative {
        out["answer"] = serde_json::json!(if yes { "Sí" } else { "No" });
        out["recalibrated"] = serde_json::json!(true);
    }
}
#[cfg(test)]
mod boost_tests {
    use super::*;
    #[test]
    fn fixed_reference_predictions() {
        for (f, want) in [
            (
                [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
                -0.7684118329482422,
            ),
            (
                [
                    0.4, -0.76, 0.22, 0.5, -0.25, 0.0, 0.67, 0.0, 0.35, -1.0, 1.0, -0.84,
                ],
                -1.2522386723737384,
            ),
            (
                [
                    1.47, 0.73, 0.52, 0.4, 0.3, 1.0, 0.33, 0.4, 0.15, 1.0, 0.0, 0.8,
                ],
                2.2126360049422327,
            ),
        ] {
            assert!((decision(&f).unwrap() - want).abs() < 1e-5);
        }
        assert!(decision(&[f32::NAN; 12]).is_none());
    }
    #[test]
    fn never_override_unresolved_or_unavailable() {
        for flag in ["requires_review", "fallback", "exact"] {
            let mut out = serde_json::json!({"answer":"No","initial_beto":4.2,"cosine":0.997});
            out[flag] = serde_json::json!(true);
            let initial = out.clone();
            calibrate(
                "El libro quedó en el mostrador.",
                "El libro está sobre el mostrador.",
                &mut out,
            );
            assert_eq!(out, initial);
        }
    }
}
