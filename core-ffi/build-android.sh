#!/usr/bin/env bash
# Builds macksie-core-ffi for Android (arm64-v8a + x86_64), regenerates the
# Kotlin bindings, and copies both into the Android app project. Run this
# after changing anything in core-ffi/ or core/ that affects the FFI surface
# or its behavior — the .so files and generated .kt binding checked into
# android/app/src/main/ are build output, not hand-written, and go stale if
# this isn't re-run.
#
# Requires: rustup with aarch64-linux-android + x86_64-linux-android targets,
# cargo-ndk, and ANDROID_NDK_HOME set to an installed NDK (see the Android
# NDK/rustup/cargo-ndk setup already done for this project).
#
# Cargo is not forced offline: a fresh machine (CI) has an empty registry
# cache. To build without network on a prepared machine, set
# CARGO_NET_OFFLINE=true in the environment.

set -euo pipefail

cd "$(dirname "${BASH_SOURCE[0]}")"

: "${ANDROID_NDK_HOME:?Set ANDROID_NDK_HOME to an installed Android NDK}"

ANDROID_APP_ROOT="../android/app/src/main"
KOTLIN_PACKAGE_DIR="$ANDROID_APP_ROOT/java/uniffi/macksie_core_ffi"

echo "==> Building for arm64-v8a and x86_64"
cargo ndk -t arm64-v8a -t x86_64 build --release

echo "==> Copying .so files into jniLibs"
mkdir -p "$ANDROID_APP_ROOT/jniLibs/arm64-v8a" "$ANDROID_APP_ROOT/jniLibs/x86_64"
cp target/aarch64-linux-android/release/libmacksie_core_ffi.so "$ANDROID_APP_ROOT/jniLibs/arm64-v8a/"
cp target/x86_64-linux-android/release/libmacksie_core_ffi.so "$ANDROID_APP_ROOT/jniLibs/x86_64/"

echo "==> Regenerating Kotlin bindings"
mkdir -p "$KOTLIN_PACKAGE_DIR"
cargo run --features uniffi-bindgen --bin uniffi-bindgen -- \
    generate --library target/x86_64-linux-android/release/libmacksie_core_ffi.so \
    --language kotlin --out-dir /tmp/macksie-core-ffi-bindgen --no-format
cp /tmp/macksie-core-ffi-bindgen/uniffi/macksie_core_ffi/macksie_core_ffi.kt "$KOTLIN_PACKAGE_DIR/"
rm -rf /tmp/macksie-core-ffi-bindgen

echo "==> Done. jniLibs and Kotlin bindings updated under $ANDROID_APP_ROOT"
