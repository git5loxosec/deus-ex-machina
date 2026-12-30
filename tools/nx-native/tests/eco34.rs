//! Integration test for the immutable local graphs. Requires DEM_NX_ASSETS.
use dem_nx_native::{inference_metrics, update_pool, Bilingual};
use serde_json::json;
use std::{path::PathBuf, time::Duration};

#[test]
#[ignore = "requires the official, digest-pinned NX models"]
fn reuse_trim_and_guards() {
    let dir = PathBuf::from(std::env::var_os("DEM_NX_ASSETS").expect("model root"));
    let mut local = Bilingual::deferred(&dir);
    update_pool(3);
    let text = json!({"mode":"translate","language":"es","text":"La casa es roja."});
    let a = local.infer_studio(text.clone()).unwrap();
    assert_eq!(local.resident_models(), ["marian"]);
    assert_eq!(a["english"], "The house is red.");
    assert_eq!(local.infer_studio(text.clone()).unwrap(), a);
    assert_eq!(inference_metrics()["mt_hits"], 1);
    assert!(local
        .infer_studio(json!({"mode":"translate","language":"es","text":"ZXQ0XZ"}))
        .is_err());
    let literal =
        json!({"mode":"translate","language":"es","text":"La casa es roja.","keep":["archivo"]});
    assert_eq!(local.infer_studio(literal).unwrap(), a);
    assert_eq!(inference_metrics()["mt_hits"], 1);
    assert_eq!(inference_metrics()["mt_runs"], 2);
    let pair = json!({"mode":"selective","language":"es","review_facts":true,
        "a":"El niño duerme.","b":"El niño descansa."});
    let x = local.infer_studio(pair.clone()).unwrap();
    assert!(x["attempted"] == true && x["answer"] == "Sí");
    let before = inference_metrics();
    update_pool(1);
    assert_eq!(local.infer_studio(pair.clone()).unwrap(), x);
    let after = inference_metrics();
    assert_eq!(before["pair_runs"], after["pair_runs"]);
    assert_eq!(before["mt_runs"], after["mt_runs"]);
    assert!(after["pair_hits"].as_u64().unwrap() > 0);
    assert_eq!(before["parallel"], after["parallel"]);
    let bad = local
        .infer_studio(
            json!({"mode":"selective","language":"es","review_facts":true,
        "a":"El niño duerme 8 horas.","b":"El niño duerme 3 horas."}),
        )
        .unwrap();
    assert_ne!(bad["answer"], "Sí");
    assert_eq!(bad["actions"], json!([]));
    assert_eq!(local.trim(Duration::from_secs(180)), 0);
    assert_eq!(local.trim(Duration::ZERO), 4);
    assert!(local.resident_models().is_empty());
    update_pool(2);
    assert_eq!(local.infer_studio(text).unwrap(), a);
    assert_eq!(
        inference_metrics()["mt_runs"].as_u64().unwrap(),
        after["mt_runs"].as_u64().unwrap() + 1
    );
    assert_eq!(local.resident_models(), ["marian"]);
}
