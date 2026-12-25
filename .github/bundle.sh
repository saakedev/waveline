#!/usr/bin/env bash
# Makes Waveline.app out of the program that was built and, with `disk` as the last word, the picture of a disk it is
# downloaded as:
#   .github/bundle.sh target/release/waveline out disk
# Only a Mac can do this.
#
# Without anything else it is signed for nobody in particular, which is the least a Mac with Apple silicon asks for
# before it starts a program at all. With SIGN_AS, the name of a certificate in the keychain, it is signed as the one
# Apple knows by that name.
set -euo pipefail

program=$1
out=$2
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
app="$out/Waveline.app"

rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp "$program" "$app/Contents/MacOS/Waveline"
sed "s/VERSION/$version/g" app/mac/Info.plist > "$app/Contents/Info.plist"
plutil -lint "$app/Contents/Info.plist"

# The icon, in every size a Mac asks for.
icons=$(mktemp -d)/Waveline.iconset
mkdir -p "$icons"
for size in 16 32 128 256 512; do
  sips -z "$size" "$size" app/icons/mac.png --out "$icons/icon_${size}x${size}.png" > /dev/null
  sips -z $((size * 2)) $((size * 2)) app/icons/mac.png --out "$icons/icon_${size}x${size}@2x.png" > /dev/null
done
iconutil -c icns "$icons" -o "$app/Contents/Resources/Waveline.icns"

if [ -n "${SIGN_AS:-}" ]; then
  codesign --force --options runtime --timestamp --entitlements app/mac/Waveline.entitlements --sign "$SIGN_AS" "$app"
else
  codesign --force --sign - "$app"
fi
codesign --verify --strict --verbose=2 "$app"

echo "$app"
du -sh "$app" | cut -f1
[ "${3:-}" = disk ] || exit 0

# What is downloaded: the app, and next to it the folder it is dragged into.
disk="$out/Waveline-$version.dmg"
shelf=$(mktemp -d)
cp -R "$app" "$shelf/"
ln -s /Applications "$shelf/Applications"
rm -f "$disk"
hdiutil create -volname Waveline -srcfolder "$shelf" -format ULFO -ov "$disk" > /dev/null
if [ -n "${SIGN_AS:-}" ]; then
  codesign --force --timestamp --sign "$SIGN_AS" "$disk"
fi
echo "$disk"
ls -l "$disk" | awk '{print $5 " bytes"}'
