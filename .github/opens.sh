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
# Which chips it is for, and for each of them the oldest macOS it says it opens on and what it was built with.
lipo -archs "$app/Contents/MacOS/Waveline"
otool -arch all -l "$app/Contents/MacOS/Waveline" | grep -E "architecture|^ +(minos|sdk) "
# What a Mac says to somebody who downloaded it.
spctl --assess --type execute --verbose=4 "$app" || true
open -n -a "$app" "$song"
sleep 15
[ -z "$picture" ] || screencapture -x "$picture"
if ! pgrep -lx Waveline; then
  echo "FAILED: it is not running"
  bad=1
fi
# Which half of it runs here. A Mac starts the one for its own chip, and an Intel chip can run no other: so the chip
# of this Mac says it. What the Mac itself knows of the Waveline that runs is written beside it, and whatever that
# is, it counts neither for nor against.
echo "this Mac's chip: $(uname -m), $(sysctl -n machdep.cpu.brand_string)"
running=$(pgrep -x Waveline | head -1)
[ -z "$running" ] || python3 - "$running" << 'END' || true
import ctypes, sys
mac, program = ctypes.CDLL(None), int(sys.argv[1])
# The chip the program is for, as the Mac counts chips.
name, long, kind, size = (ctypes.c_int * 8)(), ctypes.c_size_t(7), ctypes.c_int(0), ctypes.c_size_t(4)
chip = "a chip the Mac did not name"
if mac.sysctlnametomib(b"sysctl.proc_cputype", name, ctypes.byref(long)) == 0:
    name[long.value] = program
    if mac.sysctl(name, long.value + 1, ctypes.byref(kind), ctypes.byref(size), None, ctypes.c_size_t(0)) == 0:
        chip = {0x01000007: "x86_64", 0x0100000C: "arm64"}.get(kind.value, hex(kind.value))
# The Mac marks a program it has to translate for its chip. The number of the program stands a little after the mark,
# which tells that the right place was read.
about, room = ctypes.create_string_buffer(1024), ctypes.c_size_t(1024)
asked = mac.sysctl((ctypes.c_int * 4)(1, 14, 1, program), 4, about, ctypes.byref(room), None, ctypes.c_size_t(0))
way = "and the Mac did not say whether it translates it"
if asked == 0 and int.from_bytes(about.raw[40:44], sys.byteorder) == program:
    way = "translated for this chip" if int.from_bytes(about.raw[32:36], sys.byteorder) & 0x20000 else "not translated"
print(f"the Waveline that runs is for {chip}, {way}")
END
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
