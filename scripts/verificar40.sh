#!/usr/bin/env bash
# Host-only integration suite. Use probar.sh from the ZIP for Android.
set -euo pipefail
cd "$(dirname "$0")/.."
: "${V39B_DIR:?Linux V39b directory with deus-ex-machina and parity35}"
: "${V40_DIR:?Linux V40 directory with deus-ex-machina, parity35 and eco39}"
: "${DEM_NX_ASSETS:?ONNX model directory}"
: "${DEM_MCP_NODE:?Absolute trusted Node executable}"
: "${DEM_MCP_FILESYSTEM:?Absolute path to official filesystem server entry point}"
: "${NX_ORT_LIB:?Host ONNX Runtime library directory}"
export DEM_TEST_BIN="$V40_DIR/deus-ex-machina" LD_LIBRARY_PATH="$NX_ORT_LIB${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
out=$(mktemp -d)
echo "Resultados en $out"
cargo test --locked --features nx-bilingual --bin deus-ex-machina
(cd tools/nx-native;cargo test --locked --lib; DEM_NX_VERIFY_GRAPH=1 cargo test --locked --lib -- --ignored --test-threads=1)
for test in test_termux40 mcp_discovery mcp_filesystem evolution; do python3 -B tests/"$test".py;done
for test in test_real40 nx_browser40; do python3 -B tests/"$test".py "$DEM_TEST_BIN" "$DEM_NX_ASSETS";done
for test in new40 reserva40 nx_parity40; do python3 -B tests/"$test".py "$V39B_DIR/parity35" "$V40_DIR/parity35" "$DEM_NX_ASSETS" > "$out/$test.json";done
cpus=$(python3 -c 'import os; print(",".join(map(str,sorted(os.sched_getaffinity(0))[:3])))')
taskset -c "$cpus" python3 -B tests/nx_batch40.py "$V39B_DIR/deus-ex-machina" "$DEM_TEST_BIN" "$DEM_NX_ASSETS" "$V40_DIR/eco39" > "$out/batch40.json"
