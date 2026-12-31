#!/bin/sh
# Generates Tom.xcodeproj with the Miller Suite layer. Needs the package, the private registry and icons, and Apple's root
# (see project.suite.yml). Refuses to run without them so a Suite build is never half-configured.
set -eu
cd "$(dirname "$0")/.."
# blaineam/ark with the showcase paywall and the standard purchase sharing. Every Suite app builds against this commit.
MILLER_SUITE_COMMIT=5d426d79653c21cfe52cf46d2134ff34ffe3e562
for v in MILLER_SUITE_PATH MILLER_SUITE_REGISTRY MILLER_SUITE_ROOT_CERT; do
  eval "val=\${$v:-}"; [ -n "$val" ] || { echo "set $v (see project.suite.yml)" >&2; exit 1; }
  [ -e "$val" ] || { echo "$v does not exist: $val" >&2; exit 1; }
done
ICONS=${MILLER_SUITE_ICONS:-$(dirname "$MILLER_SUITE_REGISTRY")/Bundle icons.xcassets}
[ -d "$ICONS" ] || { echo "no app icons at $ICONS: put \"Bundle icons.xcassets\" beside the registry or set MILLER_SUITE_ICONS" >&2; exit 1; }
[ -f "$MILLER_SUITE_PATH/Sources/MillerSuite/Showcase/ShowcaseView.swift" ] || { echo "MILLER_SUITE_PATH is too old: check out ark $MILLER_SUITE_COMMIT" >&2; exit 1; }
# In a git checkout, the folder has to be that commit's, unchanged.
if git -C "$MILLER_SUITE_PATH" rev-parse --git-dir >/dev/null 2>&1; then
  git -C "$MILLER_SUITE_PATH" diff --quiet "$MILLER_SUITE_COMMIT" -- . || { echo "MILLER_SUITE_PATH differs from ark $MILLER_SUITE_COMMIT" >&2; exit 1; }
fi
mkdir -p .suite-inputs
cp "$MILLER_SUITE_REGISTRY" .suite-inputs/MillerSuiteRegistry.json
cp "$MILLER_SUITE_ROOT_CERT" .suite-inputs/AppleRootCA-G3.cer
rm -rf ".suite-inputs/Bundle icons.xcassets"
cp -R "$ICONS" ".suite-inputs/Bundle icons.xcassets"
# Every product with its price, for the tests and the App Review pictures. Prices never live in this repo.
STORE="$(dirname "$MILLER_SUITE_REGISTRY")/Tom.storekit"
rm -f .suite-inputs/Tom.storekit
if [ -f "$STORE" ]; then cp "$STORE" .suite-inputs/Tom.storekit; else echo "note: no Tom.storekit beside the registry, so the purchase test and the review pictures will skip" >&2; fi
exec xcodegen generate --spec project.suite.yml
