//! Standalone feature extraction with rustc. Input columns are JSON-independent TSV.
#[path = "../tools/nx-native/src/align28.rs"]
mod align;
use std::io::{self, BufRead};
fn main() {
    for line in io::stdin().lock().lines() {
        let s = line.unwrap();
        let w: Vec<_> = s.split('\t').collect();
        assert_eq!(w.len(), 9);
        let scores: Vec<f32> = w[..7].iter().map(|x| x.parse().unwrap()).collect();
        let main = align::features(w[7], w[8], scores[0], [scores[1], scores[2]]);
        let v = align::extend(
            main.to_vec(),
            &[[scores[3], scores[4]], [scores[5], scores[6]]],
        );
        println!("{v:?}");
    }
}
