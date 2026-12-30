#!/usr/bin/env bash
# Native E5 companion for Android ARM64 API 24. Offline inputs, no install/root.
set -euo pipefail
: "${ANDROID_NDK_HOME:?NDK r27d required}"
: "${NX_ORT_AAR:?official onnxruntime-android 1.23.2 AAR required}"
: "${NX_NATIVE_BUILD_DIR:?absolute build directory required}"
echo "82048d1f462218adae4ba76477089ab0ba76093d84f733540066db1a8ba6b827  $NX_ORT_AAR" | sha256sum -c
mkdir -p "$NX_NATIVE_BUILD_DIR"
build="$(cd "$NX_NATIVE_BUILD_DIR" && pwd)"
unzip -oq "$NX_ORT_AAR" 'headers/*' 'jni/arm64-v8a/*' -d "$build/ort"
ndk="$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/linux-x86_64/bin"
export NX_ORT_INCLUDE="$build/ort/headers" NX_ORT_LIB="$build/ort/jni/arm64-v8a"
echo "e40f09d07dc53726b8bfbf48a7907673b8f86718a057655a62790a39874a7302  $NX_ORT_LIB/libonnxruntime.so" | sha256sum -c
export CC_aarch64_linux_android="$ndk/aarch64-linux-android24-clang"
export AR_aarch64_linux_android="$ndk/llvm-ar"
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$CC_aarch64_linux_android"
export CARGO_TARGET_AARCH64_LINUX_ANDROID_RUSTFLAGS="-C link-arg=-Wl,-z,max-page-size=16384"
export CARGO_TARGET_DIR="$build/target"
cd "$(dirname "$0")/../tools/nx-native"
cargo build --locked --offline --release --target aarch64-linux-android -j "${DEM_JOBS:-3}"
