#!/usr/bin/env bash
# Makes what people download for a Mac: Waveline is built once for Macs with Apple silicon and once for Macs with an
# Intel chip, the two are joined into one program, and bundle.sh packs that as the picture of a disk:
#   .github/download.sh out
# The test on GitHub's Macs and a release make it with this one script, so a release is made the way that was tried.
# Only a Mac can do this, and either kind of Mac can.
#
# With a certificate from Apple it is signed as the one Apple knows, and Apple looks at it. CERTIFICATE is the
# certificate with its key, a .p12 file written as base64, CERTIFICATE_PASSWORD opens it, and SIGN_AS is the name it
# goes by. APPLE_ID, APPLE_PASSWORD and APPLE_TEAM say who asks Apple to look. Without CERTIFICATE none of this happens
# and it is signed for nobody in particular.
set -euo pipefail

out=$1
if [ -n "${CERTIFICATE:-}" ]; then
  keys=$RUNNER_TEMP/waveline.keychain-db
  lock=$(uuidgen)
  security create-keychain -p "$lock" "$keys"
  security set-keychain-settings -lut 3600 "$keys"
  security unlock-keychain -p "$lock" "$keys"
  echo "$CERTIFICATE" | base64 --decode > "$RUNNER_TEMP/certificate.p12"
  security import "$RUNNER_TEMP/certificate.p12" -P "$CERTIFICATE_PASSWORD" -A -t cert -f pkcs12 -k "$keys"
  security set-key-partition-list -S apple-tool:,apple: -k "$lock" "$keys" > /dev/null
  security list-keychain -d user -s "$keys"
  rm "$RUNNER_TEMP/certificate.p12"
fi

# Each half is built by the name of its chip, so it comes out the same whichever Mac makes it. A Mac starts the half
# that is for its own chip.
rustup target add aarch64-apple-darwin x86_64-apple-darwin
for chip in aarch64 x86_64; do
  cargo build --release --locked -p waveline --target "$chip-apple-darwin"
done
mkdir -p target/both
lipo -create -output target/both/waveline target/{aarch64,x86_64}-apple-darwin/release/waveline
.github/bundle.sh target/both/waveline "$out" disk

if [ -n "${CERTIFICATE:-}" ]; then
  xcrun notarytool submit "$out"/Waveline-*.dmg --apple-id "$APPLE_ID" --password "$APPLE_PASSWORD" --team-id "$APPLE_TEAM" --wait
  xcrun stapler staple "$out"/Waveline-*.dmg
fi
