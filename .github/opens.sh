#!/usr/bin/env bash
# Opens the Waveline people download the way a person does, with a song of its own, and asks it to quit the way the
# Dock does:
#   .github/opens.sh out/Waveline.app opened.png
# The second word is where a picture of the screen goes, if one is wanted. It says FAILED and ends badly when Waveline
# did not start, did not take the song or did not go when asked. Only on a Mac, and the song is heard there.
set -uo pipefail

app=$(cd "$1" && pwd)
picture=${2:-}
bad=0

# Five seconds of one low note that comes and goes.
song="${TMPDIR:-/tmp}/waveline-opens/note.wav"
mkdir -p "$(dirname "$song")"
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

codesign -dvv "$app"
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
if ! grep -q note.wav "$kept/queue.json"; then
  echo "FAILED: the song it was opened with is not in its queue"
  bad=1
fi
log show --last 3m --style compact --predicate 'process == "Waveline"' | grep -v "com.apple.xpc\|StateRestoration" | tail -40
exit "$bad"
