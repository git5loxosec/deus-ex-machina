#!/data/data/com.termux/files/usr/bin/bash
# DEM V40. Inicio local o diagnóstico temporal.
set -euo pipefail
umask 077
main() {
    if (( $# == 0 )); then set -- --auto; fi
    local check=0 screen=1 studio=0 opt
    local home="$HOME/DEM40"
    for opt in "$@"; do
        case "$opt" in
            --studio) studio=1 ;;
            --check) check=1 ;;
            --pantalla) : ;;
            --sin-pantalla|--auto) screen=0 ;;
            --wake) : ;;
            *) echo 'Opciones válidas --studio, --check, --pantalla, --sin-pantalla, --auto y --wake' >&2; exit 2 ;;
        esac
    done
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
    local old fix
    if (( studio && $# != 1 )); then
        echo 'Usa --studio por separado.' >&2
        exit 2
    fi
    if (( studio )) && [[ -e $home || -L $home ]]; then
        if [[ -d $home && ! -L $home && -f $home/abrir.sh && ! -L $home/abrir.sh ]]; then
            local sum
            sum=$(sha256sum < "$home/abrir.sh")
            if [[ ${sum%% *} == OPENER_SHA ]]; then exec bash "$home/abrir.sh"; fi
        fi
        echo 'La carpeta ~/DEM40 ya existe y no coincide con esta edición. Se conserva intacta.' >&2
        exit 3
    fi
    fix=${DEM40_ARCHIVE:-}
    if [[ -z $fix ]]; then fix=$(locate DEM40.zip); fi
    [[ $fix = /* ]] || fix="$PWD/$fix"
    old="$fix"
    for dep in unzip sha256sum mktemp; do
        command -v "$dep" >/dev/null || { echo "Falta $dep en Termux." >&2; exit 4; }
    done
    if (( ! studio && ! check )); then
        python -I -c 'import sys; sys.exit(0 if sys.version_info >= (3,11) else 1)' || { echo 'Se necesita Python 3.11 o posterior.' >&2; exit 4; }
    fi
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
    scratch=$(mktemp -d "$HOME/.dem-test-40.XXXXXXXX")
    cleanup(){ cd "$HOME" || :; if [[ -n $scratch ]]; then rm -rf -- "$scratch"; fi; }
    trap cleanup EXIT
    trap 'exit 130' HUP INT TERM
    cd "$scratch"
    mkdir models
    echo 'Preparando DEM V40 y verificando modelos…'
    unzip -p "$fix" SHA256SUMS > SHA256SUMS
    sum=$(sha256sum <SHA256SUMS)
    [[ ${sum%% *} == MANIFEST_SHA ]] || { echo 'Manifiesto incorrecto.' >&2; exit 2; }
    while read -r digest name; do
        case "$name" in
            dem|ref38|eco39|evaluar.py|protocolo.py|abrir.sh) source_zip="$fix" ;;
            libonnxruntime.so|models/*) source_zip="$old" ;;
            *) exit 2 ;;
        esac
        unzip -p "$source_zip" "$name" > "$name" || { echo "No se pudo extraer $name." >&2; exit 2; }
    done < SHA256SUMS
    sha256sum -c SHA256SUMS >/dev/null || { echo 'Uno de los archivos no coincide. Revisa DEM40.zip.' >&2; exit 2; }
    echo 'Motores Rust V40 y V39b, lanzador, biblioteca, 12 recursos y diagnóstico verificados.'
    if (( check )); then return 0; fi
    chmod 700 ./dem ./ref38 ./eco39 ./abrir.sh
    if (( studio )); then
        cd "$HOME"
        mv -Tn -- "$scratch" "$home"
        if [[ -e $scratch ]]; then echo 'Carpeta ocupada. No se reemplazó nada.' >&2; exit 3; fi
        scratch=''
        trap - EXIT HUP INT TERM
        echo 'Instalación lista. Para volver a abrir usa bash ~/DEM40/abrir.sh'
        exec bash "$home/abrir.sh"
    fi
    echo 'Validando el protocolo antes de medir el dispositivo…'
    python -I -B -c 'import sys,runpy;sys.path.insert(0,".");import evaluar;sys.modules["termux40"]=evaluar;runpy.run_path("protocolo.py",run_name="__main__")'
    if (( screen )) && ( : </dev/tty ) 2>/dev/null; then
        python -I -u evaluar.py "$@" </dev/tty
    else
        python -I -u evaluar.py "$@" </dev/null
    fi
}
main "$@"
