#!/data/data/com.termux/files/usr/bin/bash
# DEM V34, prueba aislada. No instala ni reemplaza proyectos.
set -euo pipefail
umask 077
main() {
    local check=0
    case "${1-}" in
        --check) check=1 ;;
        '') ;;
        *) echo 'Opción válida: --check' >&2; exit 2 ;;
    esac
    locate(){
        local dir file
        for dir in "$PWD" "$HOME/downloads" "/sdcard/Download" "$HOME/storage/downloads" "$HOME/Downloads" "$HOME"; do
          for file in "$dir/$1" "$dir/${1%.zip} ("[0-9]*").zip"; do
            if [[ -f $file && -r $file ]]; then printf '%s\n' "$file"; return 0; fi
          done
        done
        echo "Falta $1. Busca en Descargas o abre el archivo con Termux." >&2
        return 4
    }
    local pack old fix
    fix=$(locate DEM34.zip)
    pack=$(locate DEM33.zip 2>/dev/null || :)
    old=$(locate DEM29.zip)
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
    if [[ $free =~ ^[0-9]+$ ]] && (( free < 780000 )); then
        echo 'Libera al menos 780 MB en Termux.' >&2; exit 4
    fi
    scratch=$(mktemp -d "$HOME/.dem-test-34.XXXXXXXX")
    cleanup(){ cd "$HOME" || :; rm -rf -- "$scratch"; }
    trap cleanup EXIT
    trap 'exit 130' HUP INT TERM
    cd "$scratch"
    mkdir models
    echo 'Preparando DEM V34 y verificando modelos…'
    unzip -p "$fix" SHA256SUMS > SHA256SUMS
    sum=$(sha256sum <SHA256SUMS)
    [[ ${sum%% *} == MANIFEST_SHA ]] || { echo 'Manifiesto incorrecto.' >&2; exit 2; }
    while read -r digest name; do
        case "$name" in
            dem|eco34|evaluar.py) source_zip="$fix" ;;
            libonnxruntime.so|models/*) source_zip="$old" ;;
            *) exit 2 ;;
        esac
        unzip -p "$source_zip" "$name" > "$name" || { echo "No se pudo extraer $name." >&2; exit 2; }
    done < SHA256SUMS
    sha256sum -c SHA256SUMS >/dev/null || { echo 'Uno de los archivos no coincide. Revisa DEM34.zip y DEM29.zip.' >&2; exit 2; }
    echo 'Motor Rust V34, lanzador, biblioteca, 12 recursos y diagnóstico verificados.'
    if [[ -n "$pack" ]] && unzip -p "$pack" dem >ref33 2>/dev/null &&
        echo 'a30c4cc304bf9289f64a1c1d4c89f4b8155bdcc0866e65b9f75e4240e5d46f41  ref33' | sha256sum -c - >/dev/null 2>&1; then
        echo 'V33b disponible para comparar.'
        chmod 700 ./ref33
    else
        rm -f ref33
        echo 'Sin referencia V33 verificada. Se probará V34 por separado.'
    fi
    if (( check )); then return 0; fi
    chmod 700 ./dem ./eco34
    python -I -u evaluar.py </dev/tty
}
main "$@"
