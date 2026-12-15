#!/bin/bash
# Builds the JNI shim for this Mac (arm64) so the Kotlin unit tests can run the real engine on the JVM, no
# emulator needed: android/host-out/libtom_jni.dylib. The tests skip themselves when it is missing.
set -euo pipefail
here="$(cd "$(dirname "$0")/.." && pwd)"
export PATH="$HOME/.cargo/bin:$PATH"
(cd "$here/../core" && nice cargo build --release --lib --locked 2>&1 | tail -2)
mkdir -p "$here/host-out"
jh="${JAVA_HOME:-$(/usr/libexec/java_home -v 17 2>/dev/null || echo /opt/homebrew/opt/openjdk@17)}"
clang -shared -O2 -fPIC -Wall -Werror -I"$jh/include" -I"$jh/include/darwin" -I"$here/../core/include" \
  "$here/app/src/main/cpp/tom_jni.c" "$here/../core/target/release/libtom_core.a" -o "$here/host-out/libtom_jni.dylib"
echo "host library: $here/host-out/libtom_jni.dylib"
