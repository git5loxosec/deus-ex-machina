#!/usr/bin/env bash
# Atajo para instalar DEM y abrir exclusivamente el binario nuevo.
set -euo pipefail
cd -- "$(dirname -- "$0")"
if [[ -z "${PREFIX:-}" ]]; then
    echo 'Abre este paquete desde Termux.'
    exit 1
fi
export DEM_BIN_DIR="${DEM_BIN_DIR:-$PREFIX/bin}"
sha256sum -c --quiet SHA256SUMS.txt
bash ./install.sh
programa="$DEM_BIN_DIR/dem"
version=$("$programa" --version)
esperada=$(awk -F'"' '/^version = "/ {print "DEM v" $2; exit}' Cargo.toml)
if [[ -z "$esperada" || "$version" != "$esperada" ]]; then
    printf 'La versión instalada es %s. Se detuvo el inicio.\n' "$version" >&2
    exit 1
fi
printf 'Versión comprobada · %s\n' "$version"
if command -v dem >/dev/null && ! [[ "$(command -v dem)" -ef "$programa" ]]; then
    printf 'Aviso. El comando dem apunta a otra copia. Usa "%s" --open para esta instalación.\n' "$programa" >&2
fi
exec "$programa" --open
