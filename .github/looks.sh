#!/usr/bin/env bash
# Starts Waveline on a Mac with a script in place of a person, without a sound, and keeps what it showed:
#   .github/looks.sh out/Waveline.app seen
# The app has to be built with the rehearsal feature. More words pick single visits: first, tv, song.
set -uo pipefail

app=$(cd "$1" && pwd)
mkdir -p "$2"
seen=$(cd "$2" && pwd)
shift 2
program="$app/Contents/MacOS/Waveline"
bad=0

# One visit: its name, the seconds it may take, the seconds at which the whole screen is kept as well, and the script.
visit() {
  local name=$1 most=$2 looks=$3 script=$4
  local home="$seen/$name"
  mkdir -p "$home"
  echo "== $name"
  (
    cd "$home" || exit 1
    WAVELINE_TEST=tone WAVELINE_TEST_CLOCK=1 WAVELINE_TEST_SIZE=1280x800 WAVELINE_TEST_PROFILE="$home/profile" WAVELINE_TEST_SCRIPT="$script" \
      exec "$program" > out.txt 2>&1
  ) &
  local it=$!
  for at in $looks; do
    (sleep "$at" && screencapture -x "$home/screen-$at.png") &
  done
  local waited=0
  while kill -0 "$it" 2> /dev/null; do
    sleep 1
    waited=$((waited + 1))
    if [ "$waited" -ge "$most" ]; then
      echo "FAILED: $name was still there after $most seconds"
      kill -9 "$it" 2> /dev/null
      bad=$((bad + 1))
      break
    fi
  done
  wait "$it"
  local ended=$?
  cat "$home/out.txt"
  if [ "$ended" != 0 ]; then
    echo "FAILED: $name ended with $ended"
    bad=$((bad + 1))
  fi
  if grep -q "OpenGL error\|panicked" "$home/out.txt"; then
    echo "FAILED: $name drew something wrong"
    bad=$((bad + 1))
  fi
  # Every picture that was asked for has to be there, and has to show something.
  for picture in $(echo "$script" | tr ';' '\n' | awk '$2 == "shot" || $2 == "wall" {print $3}'); do
    local lit
    lit=$(sed -n "s/^$picture is lit \([0-9.]*\) of 255/\1/p" "$home/out.txt" | tail -1)
    if [ ! -s "$home/$picture" ] || [ -z "$lit" ] || [ "$(echo "$lit < 1.5" | bc)" = 1 ]; then
      echo "FAILED: $name has no picture $picture, or a black one (lit ${lit:-not at all})"
      bad=$((bad + 1))
    fi
  done
}

# Somebody who has been here before has read what a dark room full of this can do.
been() {
  mkdir -p "$seen/$1/profile/saake.dev/Waveline"
  echo '{"warned":true}' > "$seen/$1/profile/saake.dev/Waveline/settings.json"
}

wanted=${*:-first tv song}
for name in $wanted; do
  case $name in
    first)
      visit first 60 "7 14" "1.5 shot 1-welcome.png;2 state start;2.2 key T;8 shot 2-planet.png;8.2 key O;9.5 shot 3-hear.png;9.7 key L;11 shot 4-look.png;\
11.2 key Escape;11.6 click 1200,38;13 shot 5-settings.png;13.2 key Escape;13.5 key ?;15 shot 6-keys.png;15.2 key Escape;15.5 key V;21 shot 7-crowd.png;\
21.2 count first;21.4 state end;21.6 quit"
      ;;
    tv)
      been tv
      visit tv 60 "9 16.5" "2 key T;6 key M;9.5 shot 1-tv.png;9.7 state tv;10 key Escape;13 shot 2-back.png;13.2 state back;13.5 key F;16.5 shot 3-full.png;\
16.7 state full;17 key F;20 shot 4-window.png;20.2 state window;20.4 count tv;20.6 quit"
      ;;
    song)
      been song
      # A song of its own: five seconds of one note, made here.
      python3 - "$seen/song/note.wav" << 'END'
import math, struct, sys, wave
with wave.open(sys.argv[1], "wb") as song:
    song.setnchannels(2)
    song.setsampwidth(2)
    song.setframerate(44100)
    for i in range(44100 * 5):
        value = int(12000 * math.sin(i * 220 * math.tau / 44100) * (0.5 + 0.5 * math.sin(i * 2 * math.tau / 44100)))
        song.writeframes(struct.pack("<hh", value, value))
END
      visit song 60 "6" "2 drop $seen/song/note.wav;6.5 shot 1-song.png;6.7 state song;7 key Q;8.5 shot 2-queue.png;9 count song;9.2 quit"
      ;;
    *)
      echo "There is no visit called $name."
      exit 1
      ;;
  esac
done

[ "$bad" = 0 ] || { echo "$bad did not work."; exit 1; }
echo "All of it works."
