#!/usr/bin/env bash
# Opens the Waveline people download the way a person does, with a song of its own, and asks it to quit the way the
# Dock does:
#   .github/opens.sh out/Waveline-1.5.0.dmg opened.png
# Given the picture of a disk, it first takes Waveline out of it, the way it is dragged out of its window. Given the
# app, it opens that. The second word is where a picture of the screen goes, if one is wanted. It says FAILED and ends
# badly when Waveline did not start, did not take the song or did not go when asked. Only on a Mac nobody sits at: the
# song is heard there, and a Waveline that will not go is ended.
set -uo pipefail

given=$1
picture=${2:-}
bad=0
place="${TMPDIR:-/tmp}/waveline-opens-$$"
mkdir -p "$place"

case "$given" in
  *.dmg)
    mkdir "$place/disk"
    if ! hdiutil attach -nobrowse -readonly -mountpoint "$place/disk" "$given" > /dev/null; then
      echo "FAILED: the download does not open"
      exit 1
    fi
    ls -la "$place/disk"
    ditto "$place/disk/Waveline.app" "$place/Waveline.app"
    hdiutil detach "$place/disk" > /dev/null
    app="$place/Waveline.app"
    ;;
  *) app=$(cd "$given" && pwd) ;;
esac
if [ ! -x "$app/Contents/MacOS/Waveline" ]; then
  echo "FAILED: there is no Waveline in it"
  exit 1
fi

# Five seconds of one low note that comes and goes, under a name no earlier visit left behind.
song="$place/note-$$.wav"
python3 - "$song" << 'END'
import math, struct, sys, wave
with wave.open(sys.argv[1], "wb") as song:
    song.setnchannels(2)
    song.setsampwidth(2)
    song.setframerate(44100)
    for i in range(44100 * 5):
        value = int(12000 * math.sin(i * 220 * math.tau / 44100) * (0.5 + 0.5 * math.sin(i * 2 * math.tau / 44100)))
        song.writeframes(struct.pack("<hh", value, value))
END

sw_vers
codesign -dvv "$app"
# Which chips it is for, the oldest macOS it says it opens on, and what it was built with.
lipo -archs "$app/Contents/MacOS/Waveline"
otool -l "$app/Contents/MacOS/Waveline" | grep -E "^ +(minos|sdk) "
# What a Mac says to somebody who downloaded it.
spctl --assess --type execute --verbose=4 "$app" || true
open -n -a "$app" "$song"
sleep 15
[ -z "$picture" ] || screencapture -x "$picture"
if ! pgrep -lx Waveline; then
  echo "FAILED: it is not running"
  bad=1
fi
# Asked to quit the way the Dock asks.
osascript -e 'tell application id "dev.saake.Waveline" to quit' &
sleep 6
if pgrep -x Waveline > /dev/null; then
  echo "FAILED: it did not quit when asked"
  pkill -x Waveline
  bad=1
fi
kept="$HOME/Library/Application Support/saake.dev/Waveline"
ls -la "$kept" && cat "$kept/"*.json
echo
if ! grep -q "$(basename "$song")" "$kept/queue.json"; then
  echo "FAILED: the song it was opened with is not in its queue"
  bad=1
fi
log show --last 3m --style compact --predicate 'process == "Waveline"' | grep -v "com.apple.xpc\|StateRestoration" | tail -40
exit "$bad"
