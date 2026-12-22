#!/usr/bin/env bash
# Ejecutar después de instalar. Sin --modelo solo se evalúa la memoria local.
set -euo pipefail
umask 077
mode="${1:-}"
if (( $# > 1 )) || [[ -n "$mode" && "$mode" != --modelo ]]; then
    echo 'Uso: bash comprobar.sh [--modelo]' >&2
    exit 2
fi
app="${DEM_BIN_DIR:-${PREFIX:?Ejecuta en Termux}/bin}/dem"
if [[ ! -x "$app" ]]; then
    echo 'Instala primero esta compilación con bash abrir.sh.' >&2
    exit 1
fi
scratch=$(mktemp -d "$HOME/dem-prueba.XXXXXXXX")
trap 'rm -rf -- "$scratch"' EXIT
cd "$scratch"
export DEM_WORKSPACE="$scratch/proyectos"
mkdir -p "$scratch/config/dem"
printf '[providers]\n' > "$scratch/config/dem/config.toml"
local_dem() {
    env -i PATH="$PATH" HOME="$scratch" XDG_CONFIG_HOME="$scratch/config" \
        TMPDIR="$scratch" DEM_WORKSPACE="$DEM_WORKSPACE" "$app" -q "$1"
}
local_dem :status > estado
grep -q 'Model2Vec local + conceptos' estado || {
    echo 'Falta la compilación con conceptos o el modelo de idioma.' >&2
    exit 1
}
items=(
    'La carpeta del taller lleva la etiqueta LUCERO'
    'El botón de volumen lleva la etiqueta NUBE'
    'Los empleados de la oficina llevan la etiqueta BRISA'
    'El fondo de pantalla lleva la etiqueta LAGO'
    'La ficha de contraseña de prueba lleva la etiqueta VELA'
    'El archivo del taller lleva la etiqueta MAREA'
    'El mar lleva la etiqueta PLAYA'
    'El control de gastos lleva la etiqueta CAMPO'
    'El directorio telefónico lleva la etiqueta SELVA'
)
for item in "${items[@]}"; do
    local_dem "Recuerda que $item" >/dev/null
done
check_memory() {
    local_dem ":recordar $1" > resultado
    if ! grep -m1 '^Lo que me pediste recordar: ' resultado | grep -qw "$2"; then
        printf 'No recuperé el dato esperado para «%s».\n' "$1" >&2
        exit 1
    fi
    printf 'OK · %s · ' "$1"
    grep -m1 '^\[done\]' resultado
}
check_memory 'control de volumen' NUBE
check_memory 'personal de oficina' BRISA
check_memory wallpaper LAGO
check_memory 'clave de acceso' VELA
check_memory 'documento del taller' MAREA
check_memory 'océano' PLAYA
check_memory 'directorio del taller' LUCERO
echo '7 de 7 consultas locales correctas. Tiempo interno de DEM en milisegundos.'
if [[ "$mode" == --modelo ]]; then
    echo 'Consultando al primer proveedor configurado con el proyecto temporal de prueba.'
    "$app" --mode single -q 'Solo lectura. Responde únicamente con la palabra que identifica al directorio del taller en el historial de este proyecto.' > modelo
    if ! grep -q '^\[done\]' modelo || ! grep -Eiq '^[[:space:]*"]*lucero[[:space:]*".!]*$' modelo; then
        echo 'El proveedor no devolvió la etiqueta esperada en el formato solicitado.' >&2
        exit 1
    fi
    echo 'El proveedor recuperó correctamente la etiqueta.'
    grep -m1 '^\[done\]' modelo
fi
