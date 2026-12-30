#!/usr/bin/env bash
# The raw Mac App Store screenshots on a CI Mac: each -TomScene screen of a fresh build, silent, as pictures of its window in
# apple/build/store-shots/mac/NN-<scene>.png. (At home the QA guest takes them: apple/qa/screens.shots.json.)
#   apple/scripts/store-captures.sh mac        Never run it on a Mac somebody is using.
set -euo pipefail
cd "$(dirname "$0")/../.."
[ "${1:-mac}" = mac ] || { echo "usage: $0 mac"; exit 2; }
command -v rustup >/dev/null && rustup target add aarch64-apple-darwin aarch64-apple-ios aarch64-apple-ios-sim
apple/scripts/build-guest-app.sh
out=apple/build/store-shots/mac; rm -rf "$out"; mkdir -p "$out"
shared="$(cd .. && pwd)/_shared/screenshots"
n=0
for scene in melody:6 composer:6 radio:8 songs:4; do
  n=$((n + 1)); s="${scene%%:*}"
  apple/build/guest/Tom.app/Contents/MacOS/Tom -TomScene "$s" -TomSilent YES >/dev/null 2>&1 & pid=$!
  sleep "$((${scene#*:} + 6))"
  id="$(swift "$shared/mac-window-id.swift" "$pid")"
  screencapture -o -x -l"$id" "$out/$(printf '%02d' $n)-$s.png"
  kill "$pid"; wait "$pid" 2>/dev/null || true
done
ls "$out"
