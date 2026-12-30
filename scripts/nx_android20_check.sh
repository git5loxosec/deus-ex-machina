#!/system/bin/sh
# Local only. No root, ADB, installation or remote calls.
set -eu
test "$(uname -m)" = aarch64 && test "$(id -u)" -ne 0 && test "$(getprop ro.product.cpu.abi)" = arm64-v8a || { echo "Android ARM64 sin root requerido" >&2; exit 2; }
: "${1:?directorio de DEM}" "${2:?directorio de modelos}"
here=$(cd "$(dirname "$0")" && pwd)
bin=$(cd "$1" && pwd)
export TOKENIZERS_PARALLELISM=false
export LD_LIBRARY_PATH="$bin${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
exec "$bin/dem" --hce-nx-bilingual "$2" <"$here/../tests/nx_android20.jsonl"
