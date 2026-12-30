// Reproducible offline training. No input text or test labels in the binary.
#[path = "../tools/nx-native/src/student41.rs"]
mod student;
use student::*;
struct Row {
    split: i32,
    x: [f64; 11],
    y: f64,
    teacher: f64,
}
fn main() {
    let data: Vec<Row> = include_str!("train41.tsv")
        .lines()
        .map(|line| {
            let a: Vec<f64> = line
                .split_whitespace()
                .map(|n| n.parse::<f64>().unwrap())
                .collect();
            assert!(a.len() == 23 && a.iter().all(|n| n.is_finite()));
            Row {
                split: a[0] as i32,
                x: features(&a[3..].iter().map(|v| *v as f32).collect::<Vec<_>>()),
                y: a[1],
                teacher: a[2],
            }
        })
        .collect();
    let subset = |a, b| {
        data.iter()
            .filter(|r| a <= r.split && r.split <= b)
            .collect::<Vec<_>>()
    };
    let (train, temp, conf, test) = (subset(0, 2), subset(3, 3), subset(4, 4), subset(5, 5));
    let mut w = [0.; 11];
    for epoch in 0..800 {
        let mut g = [0.; 11];
        for r in &train {
            let s = dot(&r.x, &w);
            // Mix the supervised loss with a T=2 soft teacher from out-of-fold scores.
            let e =
                0.35 * (sigmoid(s) - r.y) + 0.65 * 2. * (sigmoid(s / 2.) - sigmoid(r.teacher / 2.));
            for j in 0..11 {
                g[j] += e * r.x[j]
            }
        }
        for j in 0..11 {
            w[j] -= 0.45 / (1. + epoch as f64 / 300.) * (g[j] / train.len() as f64 + 0.002 * w[j])
        }
    }
    let prob = |r: &Row, t: f64| sigmoid(dot(&r.x, &w) / t);
    let nll = |d: &[&Row], t: f64| {
        d.iter()
            .map(|r| {
                let p = prob(r, t);
                -(if r.y > 0. { p } else { 1. - p }).max(1e-14).ln()
            })
            .sum::<f64>()
            / d.len() as f64
    };
    let t = (25..=400)
        .map(|i| i as f64 / 100.)
        .min_by(|a, b| nll(&temp, *a).total_cmp(&nll(&temp, *b)))
        .unwrap();
    let mut scores = conf
        .iter()
        .map(|r| (r.y - prob(r, t)).abs())
        .collect::<Vec<_>>();
    scores.sort_by(f64::total_cmp);
    let q = scores[((scores.len() + 1) as f64 * 0.95).ceil() as usize - 1];
    let mut singles = 0;
    let mut correct = 0;
    for r in &test {
        let p = prob(r, t);
        if (p <= q) != (1. - p <= q) {
            singles += 1;
            correct += usize::from((p > 0.5) == (r.y > 0.));
        }
    }
    println!(
        "pub const WEIGHTS:[f64;11]={w:?};\npub const TEMP:f64={t:?};\npub const Q:f64={q:?};"
    );
    eprintln!(
        r#"{{"fit":{},"temperature_n":{},"conformal_n":{},"development_n":{},"temperature":{},"quantile":{},"nll_before":{},"nll_after":{},"singleton":{},"correct_singleton":{}}}"#,
        train.len(),
        temp.len(),
        conf.len(),
        test.len(),
        t,
        q,
        nll(&test, 1.),
        nll(&test, t),
        singles,
        correct
    );
}
