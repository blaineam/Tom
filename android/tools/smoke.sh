#!/bin/bash
# Smoke test on a running emulator: install the APK, open Tom, play a melody, walk every screen (and Tom Plus where the
# build shows it), and fail on any crash. Screenshots land in the output folder.
#   tools/smoke.sh path/to/app.apk out-dir
set -euo pipefail
apk=$1; out=$2; pkg=com.blainemiller.tom
mkdir -p "$out"
fail() { echo "FAIL: $*" >&2; adb logcat -d > "$out/logcat.txt" || true; grep -E -A25 "FATAL EXCEPTION|Fatal signal" "$out/logcat.txt" | head -60 >&2 || true; echo "On screen:" >&2; adb exec-out screencap -p > "$out/failed.png" || true; adb shell uiautomator dump /sdcard/fail.xml 2>&1 | tail -1 >&2 || true; adb shell cat /sdcard/fail.xml 2>/dev/null | tr '>' '\n' | grep -oE 'package="[^"]*"|(text|content-desc)="[^"]+"' | uniq | head -40 >&2 || true; exit 1; }
alive() {
    adb shell pidof "$pkg" >/dev/null || fail "Tom is not running ($1)"
    adb logcat -d > "$out/logcat.txt"
    ! grep -A3 "FATAL EXCEPTION" "$out/logcat.txt" | grep -q "Process: $pkg" || fail "crash ($1)"
    ! grep "Fatal signal" "$out/logcat.txt" | grep -qE "iller\.tom\)" || fail "native crash ($1)"
    ! grep -q "ANR in $pkg" "$out/logcat.txt" || fail "not responding ($1)"
}
dump() { adb shell uiautomator dump /sdcard/ui.xml >/dev/null 2>&1 || true; adb shell cat /sdcard/ui.xml 2>/dev/null || true; }
scroll() { adb shell input swipe $((w / 2)) $((h * 7 / 10)) $((w / 2)) $((h * 4 / 10)) 400; sleep 1; }
# Taps the middle of the first element whose text or description is exactly $1; scrolls down a few times to find it.
tap() {
    local n b
    for n in 1 2 3 4 5 6; do
        b=$(dump | tr '>' '\n' | grep -E "(text|content-desc)=\"$1\"" | head -1 | grep -oE 'bounds="\[[0-9]+,[0-9]+\]\[[0-9]+,[0-9]+\]"' | grep -oE '[0-9]+' | tr '\n' ' ' || true)
        if [ -n "$b" ]; then set -- "$1" $b; adb shell input tap $((($2 + $4) / 2)) $((($3 + $5) / 2)); sleep "${WAIT:-3}"; return 0; fi
        [ "$n" -lt 2 ] || scroll
        sleep 2
    done
    return 1
}
shot() { adb exec-out screencap -p > "$out/$1.png"; }

read -r w h <<<"$(adb shell wm size | tail -1 | grep -oE '[0-9]+x[0-9]+' | tr x ' ')"
adb install -r "$apk"
adb shell pm grant "$pkg" android.permission.POST_NOTIFICATIONS 2>/dev/null || true
adb logcat -c || true
adb shell am start -W -n "$pkg/.MainActivity"
sleep 8; alive launch; shot melody
for tab in Composer Radio Songs; do tap "$tab" || fail "no $tab tab"; alive "$tab"; shot "$(echo "$tab" | tr 'A-Z' 'a-z')"; done
tap Composer || fail "no Composer tab"
tap "Build a whole song" || fail "no build button"
sleep 10; alive "a whole song"; shot song
if [ -n "${EXPECT_PLUS:-}" ]; then
    tap "Tom Plus" || fail "no Tom Plus button"
    alive "Tom Plus"; shot plus
    scroll; scroll; scroll; shot plus-2; alive "Tom Plus, further down"
else
    ! dump | grep -qiE "tom plus|locked\)|optional extra" || fail "this build names Tom Plus"
fi
echo "smoke ok"
