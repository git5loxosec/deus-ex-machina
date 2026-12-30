//! One symmetric feature map for training and inference. No input identifiers or corpus tags.
use std::collections::HashSet;
type Set<T> = HashSet<T>;
fn dice<T: Eq + std::hash::Hash>(a: &Set<T>, b: &Set<T>) -> f32 {
    (2 * a.intersection(b).count()) as f32 / (a.len() + b.len()).max(1) as f32
}
fn ratio(a: usize, b: usize) -> f32 {
    a.min(b) as f32 / a.max(b).max(1) as f32
}
struct Text {
    seq: Vec<String>,
    words: Set<String>,
    cap: Set<String>,
    numbers: Set<String>,
    stems: Set<String>,
    pairs: Set<(String, String)>,
    grams: Set<[char; 3]>,
    length: usize,
}
impl Text {
    fn new(x: &str) -> Self {
        let mut cap = Set::new();
        let mut numbers = Set::new();
        let mut seq = Vec::new();
        for s in x
            .split(|c: char| !c.is_alphanumeric())
            .filter(|v| !v.is_empty())
        {
            let word = s.to_lowercase();
            if !seq.is_empty() && s.starts_with(char::is_uppercase) {
                cap.insert(word.clone());
            }
            if s.chars().any(char::is_numeric) {
                numbers.insert(word.clone());
            }
            seq.push(word);
        }
        let words = seq.iter().cloned().collect();
        let stems = seq
            .iter()
            .filter(|s| s.chars().count() > 3)
            .map(|s| s.chars().take(4).collect())
            .collect();
        let pairs = seq
            .windows(2)
            .map(|p| (p[0].clone(), p[1].clone()))
            .collect();
        let chars: Vec<char> = seq.join(" ").chars().collect();
        let grams = chars.windows(3).map(|t| [t[0], t[1], t[2]]).collect();
        Self {
            seq,
            words,
            cap,
            numbers,
            stems,
            pairs,
            grams,
            length: chars.len(),
        }
    }
}
// Bound the quadratic step for long inputs. A token not shared by the other text
// cannot expand the common subsequence.
fn sequence(a: &[String], b: &[String]) -> f32 {
    let a = &a[..a.len().min(128)];
    let b = &b[..b.len().min(128)];
    let mut dp = [0usize; 129];
    for x in a {
        let mut old = 0;
        for (j, y) in b.iter().enumerate() {
            let prev = dp[j + 1];
            dp[j + 1] = if x == y { old + 1 } else { prev.max(dp[j]) };
            old = prev;
        }
    }
    2. * dp[b.len()] as f32 / (a.len() + b.len()).max(1) as f32
}
pub(crate) fn features(a: &str, b: &str, c: f32, bet: [f32; 2]) -> [f32; 20] {
    let x = Text::new(a);
    let y = Text::new(b);
    let all = dice(&x.words, &y.words);
    let seq = sequence(&x.seq, &y.seq);
    let near = dice(&x.grams, &y.grams);
    let both = x.words.intersection(&y.words).count();
    [
        c,
        (bet[0] + bet[1]) * 0.5,
        (bet[0] - bet[1]).abs(),
        all,
        ratio(x.seq.len(), y.seq.len()),
        x.seq.len().min(y.seq.len()) as f32,
        dice(&x.stems, &y.stems),
        dice(&x.pairs, &y.pairs),
        near,
        ratio(x.length, y.length),
        seq,
        all - seq,
        near - all,
        both as f32 / x.words.len().min(y.words.len()).max(1) as f32,
        x.cap.intersection(&y.cap).count() as f32,
        x.cap.symmetric_difference(&y.cap).count() as f32,
        x.numbers.symmetric_difference(&y.numbers).count() as f32,
        x.numbers.intersection(&y.numbers).count() as f32,
        x.words.symmetric_difference(&y.words).count() as f32,
        x.seq.len().abs_diff(y.seq.len()) as f32,
    ]
}
pub(crate) fn extend(mut v: Vec<f32>, scores: &[[f32; 2]]) -> Vec<f32> {
    for p in scores {
        v.push((p[0] + p[1]) * 0.5);
        v.push((p[0] - p[1]).abs());
    }
    v
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn symmetric_features() {
        for (x, y) in [
            ("San Juan es hoy la capital.", "La capital es San Juan."),
            ("a b c d", "a c b d"),
            ("", "?"),
            ("café 42", "cafe 42"),
        ] {
            let a = features(x, y, 0.92, [0.4, -1.2]);
            let b = features(y, x, 0.92, [-1.2, 0.4]);
            assert_eq!(a, b);
            assert!(a.iter().all(|v| v.is_finite()));
        }
    }
    #[test]
    fn order_is_visible() {
        let a = features(
            "Una mujer mira al niño",
            "El niño mira a la mujer",
            0.98,
            [1., 1.],
        );
        assert!(a[10] < a[3]);
    }
}
