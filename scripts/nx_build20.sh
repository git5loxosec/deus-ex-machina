#!/usr/bin/env bash
# Build both ARM64 variants with the same official ORT and NDK as the companion.
set -euo pipefail
cd "$(dirname "$0")/.."
: "${ANDROID_NDK_HOME:?NDK r27d}" "${NX_ORT_AAR:?onnxruntime-android 1.23.2}" "${NX_NATIVE_BUILD_DIR:?absolute output path}"
[[ "$NX_NATIVE_BUILD_DIR" == /* ]] || exit 2
export CARGO_PROFILE_RELEASE_LTO=false CARGO_PROFILE_RELEASE_CODEGEN_UNITS=12 CARGO_PROFILE_RELEASE_OPT_LEVEL=2
bash scripts/nx_ort_android.sh
export CARGO_TARGET_DIR="$NX_NATIVE_BUILD_DIR/target"
export NX_ORT_INCLUDE="$NX_NATIVE_BUILD_DIR/ort/headers"
export NX_ORT_LIB="$NX_NATIVE_BUILD_DIR/ort/jni/arm64-v8a"
ndk="$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/linux-x86_64/bin"
export CC_aarch64_linux_android="$ndk/aarch64-linux-android24-clang"
export AR_aarch64_linux_android="$ndk/llvm-ar"
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$CC_aarch64_linux_android"
export CARGO_TARGET_AARCH64_LINUX_ANDROID_RUSTFLAGS="-C link-arg=-Wl,-z,max-page-size=16384"
cargo build --locked --offline --features nx-bilingual --release --target aarch64-linux-android -j "${DEM_JOBS:-3}"
dir="$NX_NATIVE_BUILD_DIR/run"
mkdir -p "$dir"
install -m755 "$CARGO_TARGET_DIR/aarch64-linux-android/release/deus-ex-machina" "$dir/dem"
install -m755 "$CARGO_TARGET_DIR/aarch64-linux-android/release/dem-nx-native" "$dir/dem-nx-native"
install -m644 "$NX_ORT_LIB/libonnxruntime.so" "$dir/libonnxruntime.so"
