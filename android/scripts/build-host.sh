#!/bin/bash
# Builds the JNI shim for this computer (a Mac, or Linux on CI) so the Kotlin unit tests can run the real engine on the JVM, no
# emulator needed: android/host-out/libtom_jni.dylib (.so on Linux). The tests skip themselves when it is missing.
set -euo pipefail
here="$(cd "$(dirname "$0")/.." && pwd)"
export PATH="$HOME/.cargo/bin:$PATH"
(cd "$here/../core" && nice cargo build --release --lib --locked 2>&1 | tail -2)
mkdir -p "$here/host-out"
sources=("$here/app/src/main/cpp/tom_jni.c" "$here/app/src/direct/cpp/tom_jni_plus.c")   # both editions' functions
if [ "$(uname)" = Darwin ]; then
  jh="${JAVA_HOME:-$(/usr/libexec/java_home -v 17 2>/dev/null || echo /opt/homebrew/opt/openjdk@17)}"; os=darwin; lib=libtom_jni.dylib; extra=()
else
  jh="${JAVA_HOME:-$(dirname "$(dirname "$(readlink -f "$(command -v javac)")")")}"; os=linux; lib=libtom_jni.so; extra=(-D_GNU_SOURCE -lm -lpthread -ldl)
fi
clang -shared -O2 -fPIC -Wall -Werror -I"$jh/include" -I"$jh/include/$os" -I"$here/../core/include" -I"$here/app/src/main/cpp" \
  "${sources[@]}" "$here/../core/target/release/libtom_core.a" -o "$here/host-out/$lib" ${extra[@]+"${extra[@]}"}
echo "host library: $here/host-out/$lib"
