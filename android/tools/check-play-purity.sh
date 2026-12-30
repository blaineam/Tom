#!/bin/bash
# The Google Play edition is the free features and names nothing else: no paid version, key, purchase or payment page,
# in its code, resources or native library, and none in its store text. It also asks for no network permission.
#   tools/check-play-purity.sh app-play-release.aab
#   tools/check-play-purity.sh --expect-paid app-direct-release.apk
#   tools/check-play-purity.sh --listings play/listings
# The second form is the control: the direct edition does carry the words, so a scan that finds none there is broken.
# BUNDLE-METADATA (R8's name map, for Play Console only) is not installed on a device, and is not scanned.
set -euo pipefail
expect_paid=
if [ "${1:-}" = --listings ]; then
    # Whole words a store page about a free app has no use for, in the languages the listings are in.
    if grep -rniwE 'tom plus|premium|pro|upgrade|unlock|subscription|subscribe|purchase|in-app|paid|trial|abo|abonnement|kaufen|suscripci[oó]n|comprar|acheter|acquisto|assinatura|購入|課金|有料|구매|유료|购买|付费|订阅' "$2"; then
        echo "::error::the store text names something this edition does not have"; exit 1
    fi
    echo "store text is clean"; exit 0
fi
if [ "${1:-}" = --expect-paid ]; then expect_paid=1; shift; fi
[ $# -eq 1 ] || { echo "usage: $0 [--expect-paid] <app.aab|app.apk> | --listings <folder>" >&2; exit 2; }
package=$1
words=(
    'Tom Plus' 'optional extra' 'Paid features' 'hobby project' 'licensing service' 'TOM1' 'TOMR1'
    'licensed.wemiller.com' 'licensed-test.wemiller.com' '/v1/claim' '/v1/checkout' 'checkout.stripe.com'
    'com/blainemiller/tom/plus/' 'com_blainemiller_tom_plus' 'tom_render_exact' 'tom_render_loop'
    'com.android.billingclient' 'com/android/billingclient' 'ko-fi.com' 'github.com/sponsors'
    'android.permission.INTERNET'
)
dir=$(mktemp -d)
trap 'rm -rf "$dir"' EXIT
unzip -q "$package" -x 'BUNDLE-METADATA/*' -d "$dir"
# A bundle keeps these under base/, an APK at its top.
for part in classes.dex libtom_jni.so AndroidManifest.xml; do
    [ -n "$(find "$dir" -name "$part" -print -quit)" ] || { echo "::error::no $part in $package: nothing was checked"; exit 1; }
done
# An APK's manifest is UTF-16: a copy without the zero bytes is what grep can read.
while IFS= read -r f; do tr -d '\000' < "$f" > "$f.txt"; done < <(find "$dir" -name AndroidManifest.xml)
found=0
for word in "${words[@]}"; do
    while IFS= read -r file; do
        found=$((found + 1))
        [ -n "$expect_paid" ] || echo "::error::\"$word\" is in ${file#"$dir"/}"
    done < <(grep -rlaiF -- "$word" "$dir" || true)
done
if [ -n "$expect_paid" ]; then
    [ "$found" -ge 5 ] || { echo "::error::only $found matches in $package, which has the words: the scan is broken"; exit 1; }
    echo "control: $found matches in the direct edition, as expected"
    exit 0
fi
[ "$found" -eq 0 ] || exit 1
echo "nothing beyond the free features in $(basename "$package") ($(find "$dir" -type f | wc -l | tr -d ' ') files, ${#words[@]} words)"
