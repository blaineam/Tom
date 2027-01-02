#!/usr/bin/env bash
# The Rust engine's crates and, on a Mac, the engine built for the Apple app.
set -euo pipefail
case " $SUITES " in *" syntax "*) exit 0 ;; esac
cargo fetch --manifest-path core/Cargo.toml
if [ "$(uname)" = Darwin ]; then
  rustup target add aarch64-apple-darwin aarch64-apple-ios aarch64-apple-ios-sim
  apple/scripts/build-xcframework.sh
fi
