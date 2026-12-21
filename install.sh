#!/usr/bin/env bash
# Ejecuta desde el directorio extraído con bash install.sh
set -euo pipefail
umask 077
cd -- "$(dirname -- "$0")"
root="$PWD"
arch="$(uname -m)"
build=0
case "${1:-}" in
    --build) build=1 ;;
    "") ;;
    *) printf 'Uso: bash install.sh [--build]\n' >&2; exit 2 ;;
esac
dest="${DEM_BIN_DIR:-$HOME/.local/bin}"
package=""
jobs=2
if [[ -e /system/bin/linker64 || "${PREFIX:-}" = */com.termux/files/usr ]]; then
    jobs=1
    dest="${DEM_BIN_DIR:-${PREFIX:?Ejecuta en Termux}/bin}"
    case "$arch" in
        aarch64|arm64) package=android-arm64 ;;
        x86_64) package=android-x86_64 ;;
    esac
elif [[ "$(uname -s)" = Linux && "$arch" = x86_64 ]]; then
    package=linux-x86_64
fi
if [[ "$build" = 0 && -n "$package" && -f "bin/$package/dem" ]]; then
    src="$root/bin/$package/dem"
    cd "$root/bin/$package"
    sha256sum -c SHA256SUMS
    cd "$root"
else
    command -v cargo >/dev/null || { echo 'Instala Rust y un compilador C. En Termux puedes usar pkg install rust clang.' >&2; exit 1; }
    jobs="${DEM_JOBS:-$jobs}"
    [[ "$jobs" =~ ^[1-9][0-9]*$ ]] || { echo 'DEM_JOBS debe ser un entero positivo.' >&2; exit 1; }
    build_dir="${CARGO_TARGET_DIR:-$root/target}"
    echo "Compilando el código local con $jobs proceso(s)…"
    cargo build --locked --release -j "$jobs" --target-dir "$build_dir"
    src="$build_dir/release/deus-ex-machina"
fi
mkdir -p "$dest"
tmp="$(mktemp "$dest/.dem-XXXXXXXX")"
trap 'rm -f -- "$tmp"' EXIT
cp -- "$src" "$tmp"
chmod 755 "$tmp"
if ! actual=$("$tmp" --version); then
    echo 'El ejecutable no es compatible. Compila desde el código con bash install.sh --build.' >&2
    exit 1
fi
expected=$(awk -F'"' '/^version = "/ {print "DEM v" $2; exit}' Cargo.toml)
if [[ -z "$expected" || "$actual" != "$expected" ]]; then
    printf 'Se esperaba %s y se encontró %s. No se cambió el ejecutable.\n' "$expected" "$actual" >&2
    exit 1
fi
printf '%s\n' "$actual"
for data in "bin/$package/dem-idioma.dmv" "bin/dem-idioma.dmv"; do
    [[ -f "$data" ]] || continue
    table="$(mktemp "$dest/.dem-idioma-XXXXXXXX")"
    trap 'rm -f -- "$tmp" "$table"' EXIT
    cp -- "$data" "$table"
    if [[ "$(sha256sum < "$table" | cut -d' ' -f1)" != 4e7e1b5ce6d9d3cf967f4d36715bba5f826e616b1d5da553a060d4157d8bbb44 ]]; then
        echo 'El vocabulario está dañado. Conservé la instalación anterior.' >&2
        exit 1
    fi
    chmod 644 "$table"
    mv -f -- "$table" "$dest/dem-idioma.dmv"
    echo 'Búsqueda por significado instalada · Model2Vec'
    break
done
if [[ -f "$dest/dem" && -x "$dest/dem" ]] && cmp -s "$dest/dem" "$tmp"; then
    echo 'La versión instalada ya coincide con el paquete.'
else
    if [[ -f "$dest/dem" ]]; then
        backup="$dest/dem.bak-$(date +%Y%m%d-%H%M%S)-$$"
        cp -p "$dest/dem" "$backup"
        printf 'Ejecutable anterior conservado en %s\n' "$backup"
    fi
    mv -f -- "$tmp" "$dest/dem"
fi
printf '\nDEM instalado en %s/dem\n' "$dest"
if [[ "$package" = android-arm64 ]]; then
    echo 'Android opcional · Dentro de DEM usa :android para comprobar los clientes.'
    if ! command -v termux-battery-status >/dev/null; then
        echo 'Para usar el complemento compatible, instala los clientes con pkg install termux-api.'
    fi
fi
case ":$PATH:" in
    *":$dest:"*) echo 'Inicia con dem o con dem --open en Termux.' ;;
    *) printf 'Inicia con "%s/dem"\n' "$dest" ;;
esac
