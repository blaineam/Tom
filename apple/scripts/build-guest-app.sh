#!/bin/bash
# Builds an ad-hoc signed Tom.app for the Hank Mac guest (arm64) into apple/build/guest/Tom.app, with the
# screenshot scenes available (-TomScene melody|composer|radio|songs, -TomSilent YES). Never run the app on the host.
set -euo pipefail
export PATH="$HOME/.cargo/bin:$PATH"
cd "$(dirname "$0")/.."
[ -d TomCore.xcframework ] || ./scripts/build-xcframework.sh
xcodegen generate >/dev/null
nice xcodebuild -project Tom.xcodeproj -scheme Tom -configuration Release -destination 'generic/platform=macOS' -derivedDataPath build \
  CODE_SIGN_IDENTITY="-" CODE_SIGNING_REQUIRED=YES CODE_SIGNING_ALLOWED=YES build | tail -1
rm -rf build/guest && mkdir -p build/guest
cp -R build/Build/Products/Release/Tom.app build/guest/Tom.app
codesign --force --deep --sign - --entitlements App/Resources/Tom.entitlements build/guest/Tom.app
echo "built $(pwd)/build/guest/Tom.app"
