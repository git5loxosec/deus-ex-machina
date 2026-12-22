#!/usr/bin/env bash
# Arranque privado del ensayo; no reemplaza el DEM global ni toca Termux oficial.
set -euo pipefail
umask 077
here="$(cd -- "$(dirname -- "$0")" && pwd -P)"
app="$here/bin/android-arm64/dem"
usage='Uso: bash ensayo.sh [--comprobar | --sin-abrir]'
case "${1:-}" in ""|--comprobar|--sin-abrir) ;; *) echo "$usage" >&2; exit 2;; esac
[[ $# -le 1 ]] || { echo "$usage" >&2; exit 2; }
printf 'Comprobando el contenido del ensayo…\n'
(cd "$here"; sha256sum -c --quiet SHA256SUMS.txt)
if [[ "${1:-}" == '--comprobar' ]]; then
    printf 'Integridad verificada. Esta opción no ejecuta DEM.\n'
    exit 0
fi
[[ -n "${PREFIX:-}" && "$(uname -m)" == aarch64 && -x "$PREFIX/bin/pkg" ]] ||
    { echo 'Abre esta copia desde Termux en un dispositivo Android ARM64.' >&2; exit 1; }
[[ "$(command -v termux-battery-status || true)" ]] ||
    echo 'Para datos de Android, instala el complemento Termux:API compatible y los clientes con pkg install termux-api.'
case "$here/" in "$HOME/"*) ;; *) echo 'Extrae el ZIP dentro de tu carpeta personal de Termux, no en Descargas.' >&2; exit 1;; esac
state="$HOME/.local/share/dem-ensayo"
mkdir -p -- "$state/config" "$state/workspace"
export DEM_WORKSPACE="$state/workspace" XDG_CONFIG_HOME="$state/config"
chmod u+x -- "$app"
printf 'Iniciando DEM con datos de ensayo separados…\n'
if [[ "${1:-}" == '--sin-abrir' ]] || ! command -v termux-open-url >/dev/null; then
    exec "$app" --serve -w 0
fi
exec "$app" --serve --open -w 0
