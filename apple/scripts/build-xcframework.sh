#!/bin/bash
# Builds core/ for macOS, iPhone and the iOS Simulator (arm64 only) into apple/TomCore.xcframework.
set -euo pipefail
export PATH="$HOME/.cargo/bin:$PATH"   # rustup toolchain carries the iOS targets (Homebrew rust does not)
cd "$(dirname "$0")/../.."
OUT=apple/TomCore.xcframework
rm -rf "$OUT"
args=()
for t in aarch64-apple-darwin aarch64-apple-ios aarch64-apple-ios-sim; do
  nice cargo build --release --offline --manifest-path core/Cargo.toml --target "$t" --lib
  args+=(-library "core/target/$t/release/libtom_core.a" -headers core/include)
done
xcodebuild -create-xcframework "${args[@]}" -output "$OUT"
echo "built $OUT"
