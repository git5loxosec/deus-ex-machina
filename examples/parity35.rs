//! Validation-only JSONL probe. It reads the official model directory from
//! the first argument. Build the same example against V34 for independent A/B.
use dem_nx_native::{inference_metrics, update_pool, Bilingual};
use std::{
    env,
    io::{stdin, BufRead},
    path::Path,
    time::Instant,
};

fn main() {
    let path = env::args().nth(1).expect("model directory");
    let mut e = Bilingual::deferred(Path::new(&path));
    update_pool(3);
    for line in stdin().lock().lines() {
        let input: serde_json::Value = serde_json::from_str(&line.unwrap()).expect("JSONL");
        let start = Instant::now();
        let mut r = e
            .infer_studio(input)
            .unwrap_or_else(|e| serde_json::json!({"error":e.to_string()}));
        r["t"] = (start.elapsed().as_micros() as u64).into();
        println!("{r}");
    }
    eprintln!("{}", inference_metrics());
}
