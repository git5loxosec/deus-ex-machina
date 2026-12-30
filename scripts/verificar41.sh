#!/usr/bin/env bash
# Host-only integration suite. Use probar.sh from the ZIP for Android.
set -euo pipefail
cd "$(dirname "$0")/.."
: "${V40_DIR:?Linux V40 directory with deus-ex-machina and parity35}"
: "${V41_DIR:?Linux V41 directory with deus-ex-machina, parity35 and eco39}"
: "${DEM_NX_ASSETS:?ONNX model directory}"
: "${DEM_MCP_NODE:?Absolute trusted Node executable}"
: "${DEM_MCP_FILESYSTEM:?Absolute path to official filesystem server entry point}"
: "${NX_ORT_LIB:?Host ONNX Runtime library directory}"
export DEM_TEST_BIN="$V41_DIR/deus-ex-machina" LD_LIBRARY_PATH="$NX_ORT_LIB${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
out=$(mktemp -d)
echo "Resultados en $out"
cargo test --locked --features nx-bilingual --bin deus-ex-machina -- --test-threads=3
(cd tools/nx-native;cargo test --locked --lib; DEM_NX_VERIFY_GRAPH=1 cargo test --locked --lib -- --ignored --test-threads=1)
for test in test_termux41 mcp_discovery mcp_filesystem evolution integration41; do python3 -B tests/"$test".py;done
for test in test_real41 nx_browser41; do python3 -B tests/"$test".py "$DEM_TEST_BIN" "$DEM_NX_ASSETS";done
for test in new41 reserva41 nx_parity41; do python3 -B tests/"$test".py "$V40_DIR/parity35" "$V41_DIR/parity35" "$DEM_NX_ASSETS" > "$out/$test.json";done
cpus=$(python3 -c 'import os; print(",".join(map(str,sorted(os.sched_getaffinity(0))[:3])))')
rustc --edition 2021 -O tests/fit41.rs -o "$out/train41"
"$out/train41" > "$out/weights41.rs" 2> "$out/entrenamiento.json"
cmp tools/nx-native/src/weights41.rs "$out/weights41.rs"
if [[ -n "${DEM_PAWS41:-}" ]]; then
    for v in 40 41; do
        dir=V${v}_DIR
        taskset -c "$cpus" python3 -B tests/paws41.py infer "$DEM_PAWS41" "$out/paws$v.json" "${!dir}/parity35" "$DEM_NX_ASSETS"
    done
    python3 -B tests/paws41.py score "$DEM_PAWS41" "$out/paws.json" "$out/paws40.json" "$out/paws41.json"
else
    echo 'PAWS-X omitido. Configura DEM_PAWS41 con el Parquet indicado en PAPERS.md.'
fi
for i in 1 2 3;do
    taskset -c "$cpus" python3 -B tests/nx_batch41.py "$V40_DIR/deus-ex-machina" "$DEM_TEST_BIN" "$DEM_NX_ASSETS" "$V41_DIR/eco39" > "$out/ab$i.json"
done
taskset -c "$cpus" python3 -B tests/starts41.py "$V40_DIR/deus-ex-machina" "$DEM_TEST_BIN" "$DEM_NX_ASSETS" > "$out/starts.json"
taskset -c "$cpus" python3 -B tests/nx_batch41.py "$V40_DIR/deus-ex-machina" "$DEM_TEST_BIN" "$DEM_NX_ASSETS" "$V41_DIR/eco39" --learned-only > "$out/extra41.json"
if [[ -n "${DEM_ARM_WRAPPER:-}" ]];then
    python3 -B tests/smoke_arm41.py "$DEM_ARM_WRAPPER" "${DEM_ARM_BIN:?Path to Android DEM}" "$DEM_NX_ASSETS"
fi
python3 -B tests/summarize41.py "$out"
echo "Pruebas terminadas. Resultados en $out"
