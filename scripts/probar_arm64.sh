#!/usr/bin/env bash
# Ejecuta el ELF del ZIP o del árbol de compilación con QEMU y bibliotecas Android.
# Aísla los proyectos y el directorio de configuración de todas las pruebas.
set -euo pipefail
: "${ANDROID_HOME:?Hace falta el SDK de Android}"
if [[ $# == 2 && "$1" == --build-tree ]]; then
    tree=$(realpath "$2")
    archive=
elif [[ $# == 1 && "$1" != --build-tree ]]; then
    archive=$(realpath "$1")
    tree=
else
    echo 'Uso: probar_arm64.sh archivo.zip | --build-tree directorio' >&2
    exit 2
fi
area=$(mktemp -d)
trap 'rm -rf -- "$area"' EXIT
runtime="$area/runtime"
mkdir -p "$runtime/system/bin" "$runtime/system/lib64" "$area/home"
if [[ -n "$tree" ]]; then
    source_bin="$tree/bin/android-arm64"
    (cd "$source_bin" && sha256sum -c --quiet SHA256SUMS)
    mkdir -p "$area/pkg/bin/android-arm64"
    install -m 0755 "$source_bin/dem" "$area/pkg/bin/android-arm64/dem"
    install -m 0644 "$source_bin/dem-idioma.dmv" "$area/pkg/bin/android-arm64/dem-idioma.dmv"
    suite="$tree"
    comprobar="$tree/packaging/comprobar.sh"
else
    unzip -q "$archive" -d "$area/pkg"
    (cd "$area/pkg" && sha256sum -c --quiet SHA256SUMS.txt)
    suite="$area/pkg"
    comprobar="$suite/comprobar.sh"
fi
app="$area/pkg/bin/android-arm64/dem"
test -x "$app"
sdk="$ANDROID_HOME/cmdline-tools/latest/bin/sdkmanager"
"$sdk" --install "system-images;android-24;default;arm64-v8a" >/dev/null
img="$ANDROID_HOME/system-images/android-24/default/arm64-v8a/system.img"
if file "$img" | grep -qi 'sparse image'; then
    simg2img "$img" "$area/system.img"
    img="$area/system.img"
fi
# La imagen del SDK no se monta ni se redistribuye.
for path in bin/linker64 lib64/libc.so lib64/libdl.so lib64/libm.so; do
    dest="$runtime/system/$path"
    debugfs -R "dump /$path $dest" "$img"
    if [[ ! -s "$dest" ]]; then
        debugfs -R "dump /system/$path $dest" "$img"
    fi
    test -s "$dest"
done
chmod +x "$runtime/system/bin/linker64"
cd "$area/home"
export HOME="$PWD" XDG_CONFIG_HOME="$PWD/cfg" DEM_WORKSPACE="$PWD/work" TMPDIR="$PWD"
run_dem() {
    timeout 40 qemu-aarch64 -L "$runtime" -E LD_LIBRARY_PATH="$runtime/system/lib64" "$app" "$@"
}
run_dem --version
run_dem -q ':status' | tee estado.txt
grep -q 'Model2Vec' estado.txt
run_dem -q 'Recuerda que el presupuesto del taller es 4700'
run_dem -q '¿Qué recuerdas sobre los costos?' | tee respuesta.txt
grep -q '4700' respuesta.txt
run_dem -q 'Recuerda que la carpeta de facturas se llama Abril'
run_dem -q ':recordar directorio de facturas' | tee respuesta.txt
grep -q 'Abril' respuesta.txt
run_dem -q 'Recuerda que el control de gastos es semanal'
run_dem -q 'Recuerda que el botón de volumen es verde'
run_dem -q ':recordar control de volumen' | tee respuesta.txt
grep -q 'verde' respuesta.txt
if grep -q 'semanal' respuesta.txt; then exit 1; fi
echo 'OK · consultas locales en el ejecutable de Android ARM64'

# Repetir el corpus completo y la conversación con un servidor de prueba local.
cat > "$area/arm64" <<'WRAPPER'
#!/usr/bin/env bash
set -euo pipefail
base=$(dirname "$(realpath "$0")")
export TMPDIR="$HOME"
exec qemu-aarch64 -L "$base/runtime" -E LD_LIBRARY_PATH="$base/runtime/system/lib64" "$base/pkg/bin/android-arm64/dem" "$@"
WRAPPER
chmod +x "$area/arm64"
DEM_TEST_BIN="$area/arm64" python3 -Bu "$suite/tests/interpretacion.py"
if [[ -n "$tree" ]]; then
    printf 'DEM ARM64 · %s bytes de ejecutable\n' "$(stat -c %s "$app")"
fi
if [[ -f "$suite/tests/defense_recovery.py" ]]; then
    DEM_TEST_BIN="$area/arm64" python3 -Bu "$suite/tests/defense_recovery.py"
fi
if [[ -n "$tree" || -f "$suite/tests/gateway_agenda.py" ]]; then
    DEM_TEST_BIN="$area/arm64" python3 -Bu "$suite/tests/gateway_agenda.py"
fi
mkdir -p "$area/prueba-bin"
ln -s "$area/arm64" "$area/prueba-bin/dem"
DEM_BIN_DIR="$area/prueba-bin" bash "$comprobar"
