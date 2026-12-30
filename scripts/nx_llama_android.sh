#!/usr/bin/env bash
# Cross-compile offline using pre-acquired pinned sources; no install, no root.
set -euo pipefail
: "${ANDROID_NDK_HOME:?Android NDK r27d requerido}"
: "${NX_LLAMA_ARCHIVE:?llama-cpp-python 0.3.38 tar.gz requerido}"
: "${NX_KLEIDI_ARCHIVE:?KleidiAI v1.32.0 tar.gz requerido}"
: "${NX_BUILD_DIR:?Directorio de compilación local requerido}"
echo "0570c9736b5e2a239b651da18687238eeba7fc2369dcdfd8cbb009dc1321e23f  $NX_LLAMA_ARCHIVE" | sha256sum -c
echo "a48d373e7c5d721a0aecbf5ddaf0bdf245bc8064e6b84086f13db0e102b553a6  $NX_KLEIDI_ARCHIVE" | sha256sum -c
mkdir -p "$NX_BUILD_DIR"/{llama,kleidiai}
base="$(cd "$NX_BUILD_DIR" && pwd)"
tar xf "$NX_LLAMA_ARCHIVE" -C "$base/llama" --strip-components=1
tar xf "$NX_KLEIDI_ARCHIVE" -C "$base/kleidiai" --strip-components=1
cmake -S "$base/llama/vendor/llama.cpp" -B "$base/build" -G Ninja \
  -DCMAKE_TOOLCHAIN_FILE="$ANDROID_NDK_HOME/build/cmake/android.toolchain.cmake" \
  -DANDROID_ABI=arm64-v8a -DANDROID_PLATFORM=android-24 -DANDROID_STL=c++_static \
  -DGGML_CPU_KLEIDIAI=ON -DFETCHCONTENT_SOURCE_DIR_KLEIDIAI="$base/kleidiai" \
  -DFETCHCONTENT_FULLY_DISCONNECTED=ON -DGGML_NATIVE=OFF -DGGML_OPENMP=OFF -DBUILD_SHARED_LIBS=OFF \
  -DCMAKE_SHARED_LINKER_FLAGS=-Wl,-z,max-page-size=16384 -DCMAKE_EXE_LINKER_FLAGS=-Wl,-z,max-page-size=16384 \
  -DLLAMA_BUILD_TESTS=OFF -DLLAMA_BUILD_EXAMPLES=OFF -DLLAMA_BUILD_TOOLS=ON \
  -DLLAMA_BUILD_SERVER=ON -DLLAMA_BUILD_UI=OFF -DLLAMA_CURL=OFF -DCMAKE_BUILD_TYPE=Release
cmake --build "$base/build" --target llama-server -j "${DEM_JOBS:-3}"
