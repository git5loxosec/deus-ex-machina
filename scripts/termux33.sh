#!/data/data/com.termux/files/usr/bin/bash
# DEM V33, prueba aislada. No instala ni reemplaza proyectos.
set -euo pipefail
umask 077
main() {
    local check=0
    case "${1-}" in
        --check) check=1 ;;
        '') ;;
        *) echo 'Opción válida: --check' >&2; exit 2 ;;
    esac
    local old="$PWD/DEM29.zip" pack="$PWD/DEM33.zip"
    for f in "$old" "$pack"; do
        [[ -r "$f" ]] || { echo "Falta $f. Conserva ambos ZIP en la misma carpeta." >&2; exit 4; }
    done
    for dep in unzip python sha256sum mktemp; do
        command -v "$dep" >/dev/null || { echo "Falta $dep en Termux." >&2; exit 4; }
    done
    if (( ! check )); then
        if [[ $(uname -m) != aarch64 || $(id -u) == 0 || ${PREFIX-} != */com.termux/files/usr || ! -x /system/bin/getprop ]]; then
            echo 'Ejecuta la prueba en Termux ARM64 sin root.' >&2; exit 3
        fi
        if [[ $(/system/bin/getprop ro.product.cpu.abi) != arm64-v8a || $(/system/bin/getprop ro.kernel.qemu) == 1 || $(/system/bin/getprop ro.boot.qemu) == 1 ]]; then
            echo 'Para medir el teléfono usa un dispositivo físico ARM64.' >&2; exit 3
        fi
        command -v termux-battery-status >/dev/null || { echo 'Falta termux-api para medir la temperatura.' >&2; exit 4; }
    fi
    free=$(df -Pk "$HOME" 2>/dev/null | awk 'END {print $4}') || free=''
    if [[ $free =~ ^[0-9]+$ ]] && (( free < 700000 )); then
        echo 'Libera al menos 700 MB en Termux.' >&2; exit 4
    fi
    scratch=$(mktemp -d "$HOME/.dem-test-33.XXXXXXXX")
    cleanup(){ cd "$HOME" || :; rm -rf -- "$scratch"; }
    trap cleanup EXIT
    trap 'exit 130' HUP INT TERM
    cd "$scratch"
    mkdir models
    echo 'Preparando DEM V33 y verificando modelos…'
    unzip -p "$pack" SHA256SUMS > SHA256SUMS
    sum=$(sha256sum <SHA256SUMS)
    [[ ${sum%% *} == MANIFEST_SHA ]] || { echo 'Manifiesto incorrecto.' >&2; exit 2; }
    while read -r digest name; do
        case "$name" in
            dem|evaluar.py) source_zip="$pack" ;;
            libonnxruntime.so|models/*) source_zip="$old" ;;
            *) exit 2 ;;
        esac
        unzip -p "$source_zip" "$name" > "$name" || { echo "No se pudo extraer $name." >&2; exit 2; }
    done < SHA256SUMS
    sha256sum -c SHA256SUMS >/dev/null || { echo 'Uno de los archivos no coincide. Revisa ambos ZIP.' >&2; exit 2; }
    echo 'Motor Rust V33, biblioteca, 12 recursos y diagnóstico verificados.'
    if (( check )); then return 0; fi
    chmod 700 ./dem
    python -I -u evaluar.py </dev/tty
}
main "$@"
