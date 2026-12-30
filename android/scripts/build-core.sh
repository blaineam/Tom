#!/bin/bash
# Cross-compiles the Rust core (../core) into static libraries for Android: android/core-out/<abi>/libtom_core.a.
# Gradle runs this before the native build (task buildTomCore); you can also run it by hand.
# Usage: scripts/build-core.sh [abi ...]   (default: arm64-v8a x86_64)
set -euo pipefail
here="$(cd "$(dirname "$0")/.." && pwd)"
export PATH="$HOME/.cargo/bin:$PATH"   # Homebrew's rust has no Android targets
export ANDROID_NDK_HOME="${ANDROID_NDK_HOME:-$(ls -d "${ANDROID_HOME:-/nonexistent}"/ndk/* /opt/homebrew/share/android-commandlinetools/ndk/* 2>/dev/null | sort | tail -1)}"
abis=("$@"); [ ${#abis[@]} -eq 0 ] && abis=(arm64-v8a x86_64)
for abi in "${abis[@]}"; do
  out="$here/core-out/$abi"
  mkdir -p "$out"
  (cd "$here/../core" && nice cargo ndk -t "$abi" -o "$here/core-out/.jni" build --release --lib --locked 2>&1 | tail -3)
done
# cargo-ndk copies the cdylib; the static library is what the JNI shim links, so copy that from target/.
for abi in "${abis[@]}"; do
  case "$abi" in arm64-v8a) triple=aarch64-linux-android;; x86_64) triple=x86_64-linux-android;; armeabi-v7a) triple=armv7-linux-androideabi;; x86) triple=i686-linux-android;; esac
  cp "$here/../core/target/$triple/release/libtom_core.a" "$here/core-out/$abi/libtom_core.a"
done
rm -rf "$here/core-out/.jni"
echo "core built for: ${abis[*]}"
