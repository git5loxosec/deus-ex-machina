#!/usr/bin/env bash
# Run from a clean checkout. Rust 1.101.0 + aarch64-linux-android, Android NDK r27d.
set -euo pipefail
cd "$(dirname "$0")/.."
: "${ANDROID_NDK_HOME:?NDK r27d}" "${NX_ORT_AAR:?onnxruntime-android 1.23.2 AAR}"
dest=${NX_NATIVE_BUILD_DIR:-"$PWD/target-v36"}
[[ "$dest" = /* ]] || exit 2
mkdir -p "$dest"
echo "82048d1f462218adae4ba76477089ab0ba76093d84f733540066db1a8ba6b827  $NX_ORT_AAR" | sha256sum -c -
unzip -oq "$NX_ORT_AAR" 'headers/*' 'jni/arm64-v8a/*' -d "$dest/ort"
export NX_ORT_INCLUDE="$dest/ort/headers" NX_ORT_LIB="$dest/ort/jni/arm64-v8a"
ndk="$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/linux-x86_64/bin"
export CARGO_TARGET_DIR="$dest/target"
export CC_aarch64_linux_android="$ndk/aarch64-linux-android24-clang"
export AR_aarch64_linux_android="$ndk/llvm-ar"
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$CC_aarch64_linux_android"
export CARGO_TARGET_AARCH64_LINUX_ANDROID_RUSTFLAGS='-C link-arg=-Wl,-z,max-page-size=16384 -C link-arg=-Wl,-rpath,$ORIGIN'
export CARGO_PROFILE_RELEASE_LTO=false CARGO_PROFILE_RELEASE_CODEGEN_UNITS=12 CARGO_PROFILE_RELEASE_OPT_LEVEL=2
cargo build --locked --features nx-bilingual --release --bin deus-ex-machina --example eco36 --target aarch64-linux-android
install -m755 "$dest/target/aarch64-linux-android/release/deus-ex-machina" "$dest/dem"
install -m755 "$dest/target/aarch64-linux-android/release/examples/eco36" "$dest/eco36"
install -m644 "$NX_ORT_LIB/libonnxruntime.so" "$dest/libonnxruntime.so"
