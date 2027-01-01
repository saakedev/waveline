#!/usr/bin/env bash
# Makes what people download for Linux, for 64-bit PCs: a package for Ubuntu and Debian, and an archive for the rest.
#   .github/pack-linux.sh out
# What it is built on decides what it runs on: the glibc of that system or a newer one. So a release is built on the
# oldest Ubuntu there is.
set -euo pipefail
cd "$(dirname "$0")/.."
out=$(realpath -m "${1:?Where to?}")
[ "$(uname -ms)" = "Linux x86_64" ] || { echo "Only on a 64-bit Linux PC."; exit 1; }

cargo build --locked --release -p waveline
program="${CARGO_TARGET_DIR:-target}/release/waveline"
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
glibc=$(readelf -V "$program" | grep -Eo 'GLIBC_[0-9]+\.[0-9]+' | sort -Vu | tail -1 | cut -c7-)

shelf=$(mktemp -d)
trap 'rm -rf -- "$shelf"' EXIT
folder=$shelf/Waveline
package=$shelf/package
mkdir -p "$out" "$folder" "$package"/{DEBIAN,usr/bin,usr/share/{applications,metainfo,doc/waveline,icons/hicolor/256x256/apps}}
install -m755 "$program" "$folder/waveline"
# Only the portable archive opts into self-replacement. Keep this out of the .deb.
printf '%s\n' "$version" > "$folder/.waveline-portable"
chmod 600 "$folder/.waveline-portable"
install -m644 app/icons/icon.png "$folder/waveline.png"
install -m644 app/linux/Waveline.desktop app/linux/dev.saake.Waveline.metainfo.xml app/linux/README.md LICENSE THIRD-PARTY.md "$folder"
install -m644 app/fonts/LICENSE "$folder/Mona-Sans-LICENSE.txt"
echo "Built for 64-bit PCs. Needs glibc $glibc or newer." > "$folder/Requirements.txt"

install -m755 "$program" "$package/usr/bin/waveline"
install -m644 app/linux/Waveline.desktop "$package/usr/share/applications/dev.saake.Waveline.desktop"
install -m644 app/linux/dev.saake.Waveline.metainfo.xml "$package/usr/share/metainfo/dev.saake.Waveline.metainfo.xml"
install -m644 app/icons/icon.png "$package/usr/share/icons/hicolor/256x256/apps/waveline.png"
install -m644 "$folder"/{README.md,THIRD-PARTY.md,Mona-Sans-LICENSE.txt,Requirements.txt} "$package/usr/share/doc/waveline"
install -m644 LICENSE "$package/usr/share/doc/waveline/copyright"
cat > "$package/DEBIAN/control" << END
Package: waveline
Version: $version
Section: sound
Priority: optional
Architecture: amd64
Maintainer: Saake <hi@saake.dev>
Homepage: https://wavelineapp.com/
Depends: libc6 (>= $glibc), libgcc-s1, libpulse0, pulseaudio-utils, libegl1, libgl1, libx11-6, libx11-xcb1, libxcursor1, libxrandr2, libxi6, libxkbcommon0, libxkbcommon-x11-0, libwayland-client0
Recommends: playerctl, xdg-desktop-portal
Description: See what your computer is playing
 A music visualizer. It hears what the computer plays, a microphone or another
 input, and plays songs of your own.
END

# Under names that stay the same from one version to the next, so that one link always finds the newest.
tar --owner=0 --group=0 --numeric-owner -C "$shelf" -czf "$out/Waveline-linux-x86_64.tar.gz" Waveline
dpkg-deb -Zxz --root-owner-group --build "$package" "$out/Waveline-linux-x86_64.deb"
echo "Waveline $version for Linux, glibc $glibc or newer"
ls -l "$out" | awk 'NR > 1 { print $5 " bytes  " $9 }'
