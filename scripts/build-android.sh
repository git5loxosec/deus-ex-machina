#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname -- "$0")/.."
: "${ANDROID_NDK_HOME:?Indica el directorio del Android NDK}"
export PATH="$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/linux-x86_64/bin:$PATH"
export CC_aarch64_linux_android=aarch64-linux-android24-clang
export AR_aarch64_linux_android=llvm-ar
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER=aarch64-linux-android24-clang
# Evitar que las rutas locales de Cargo y del proyecto aparezcan en los diagnósticos integrados.
cargo_home="${CARGO_HOME:-$HOME/.cargo}"
export CARGO_ENCODED_RUSTFLAGS="-C"$'\x1f'"link-arg=-Wl,-z,max-page-size=16384"$'\x1f'"--remap-path-prefix=$cargo_home=/cargo"$'\x1f'"--remap-path-prefix=$PWD=/dem"
cargo build --locked --target aarch64-linux-android --release -j "${DEM_JOBS:-3}"
mkdir -p bin/android-arm64
install -m 0755 "${CARGO_TARGET_DIR:-target}"/aarch64-linux-android/release/deus-ex-machina bin/android-arm64/dem
(cd bin/android-arm64 && sha256sum dem >SHA256SUMS)
