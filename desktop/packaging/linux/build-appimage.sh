#!/bin/sh
# Builds Tom-x86_64.AppImage from a release binary. Run on the oldest Linux you want to support (CI uses Ubuntu 22.04),
# because an AppImage needs a glibc at least as new as the one it was built with.
#   packaging/linux/build-appimage.sh path/to/tom out-dir
# Needs appimagetool on PATH (CI downloads a pinned, checksummed copy). Sound (ALSA) and graphics (Vulkan or OpenGL)
# come from the system, as for any desktop app; `ldd` below fails the build if a library is simply missing.
set -eu
BIN=${1:?path to the release binary}
OUT=${2:-dist}
HERE=$(cd "$(dirname "$0")" && pwd)
ASSETS="$HERE/../assets"
APPDIR="$OUT/Tom.AppDir"
rm -rf "$APPDIR"
mkdir -p "$APPDIR/usr/bin" "$APPDIR/usr/share/applications" "$APPDIR/usr/share/metainfo" "$APPDIR/usr/share/icons/hicolor/512x512/apps" "$APPDIR/usr/share/icons/hicolor/256x256/apps"
install -m 755 "$BIN" "$APPDIR/usr/bin/tom"
mkdir -p "$APPDIR/usr/share/licenses/tom"
install -m 644 "$HERE/../../../LICENSE" "$HERE/../../../THIRD-PARTY-NOTICES.txt" "$APPDIR/usr/share/licenses/tom/"
install -m 644 "$HERE/tom.desktop" "$APPDIR/usr/share/applications/tom.desktop"
install -m 644 "$HERE/tom.desktop" "$APPDIR/tom.desktop"
install -m 644 "$HERE/com.blainemiller.Tom.metainfo.xml" "$APPDIR/usr/share/metainfo/com.blainemiller.Tom.metainfo.xml"
install -m 644 "$ASSETS/icon-512.png" "$APPDIR/usr/share/icons/hicolor/512x512/apps/tom.png"
install -m 644 "$ASSETS/icon-256.png" "$APPDIR/usr/share/icons/hicolor/256x256/apps/tom.png"
install -m 644 "$ASSETS/icon-512.png" "$APPDIR/tom.png"
cat > "$APPDIR/AppRun" <<'RUN'
#!/bin/sh
HERE=$(dirname "$(readlink -f "$0")")
exec "$HERE/usr/bin/tom" "$@"
RUN
chmod 755 "$APPDIR/AppRun"
if ldd "$APPDIR/usr/bin/tom" | grep "not found"; then echo "a required library is missing on this machine" >&2; exit 1; fi
ARCH=x86_64 APPIMAGE_EXTRACT_AND_RUN=1 appimagetool "$APPDIR" "$OUT/Tom-x86_64.AppImage"
echo "built $OUT/Tom-x86_64.AppImage"
