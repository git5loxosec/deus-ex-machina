#!/usr/bin/env bash
# Ejecuta las pruebas completas de un motor con un límite por proceso en Linux.
set -euo pipefail
cd -- "$(dirname -- "$0")/.."
motor="${1:-chromium}"
case "$motor" in
  chromium|firefox|webkit) ;;
  *) echo 'Elige chromium, firefox o webkit.' >&2; exit 2 ;;
esac
export DEM_TEST_BIN="${DEM_TEST_BIN:-$PWD/target/debug/deus-ex-machina}"
test -x "$DEM_TEST_BIN" || { echo "Compila DEM con cargo build --locked"; exit 1; }
for prueba in version conversation study plugins flow reactions agenda android reasoning portrait checkpoint continuity dialogue visual objective components studio live lab_ui universe missions interpret; do
  printf '\n== %s · %s ==\n' "$motor" "$prueba"
  timeout -k 10 240 python3 -Bu "tests/$prueba.py" "$motor"
done
