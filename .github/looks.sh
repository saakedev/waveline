#!/usr/bin/env bash
# Starts Waveline on a Mac with a script in place of a person, without a sound, and keeps what it showed:
#   .github/looks.sh out/Waveline.app seen
# The app has to be built with the rehearsal feature. More words pick single visits: first, tv, song, given.
set -uo pipefail

app=$(cd "$1" && pwd)
mkdir -p "$2"
seen=$(cd "$2" && pwd)
shift 2
program="$app/Contents/MacOS/Waveline"
bad=0

# One visit: its name, the seconds it may take, the script, and a song for the Finder to hand over. With a song the
# app is opened the way the Finder opens it; without one the program itself is started.
visit() {
  local name=$1 most=$2 script=$3 song=${4:-}
  local home="$seen/$name"
  mkdir -p "$home"
  echo "== $name"
  # GitHub's Macs draw slowly, and the script waits for them.
  local with=(WAVELINE_TEST=tone WAVELINE_TEST_CLOCK=1 WAVELINE_TEST_PATIENT=1 WAVELINE_TEST_SIZE=900x620
    "WAVELINE_TEST_PROFILE=$home/profile" "WAVELINE_TEST_SCRIPT=$script")
  if [ -n "$song" ]; then
    local told=()
    for one in "${with[@]}"; do told+=(--env "$one"); done
    (cd "$home" && exec open -n -W -a "$app" "${told[@]}" --stdout "$home/out.txt" --stderr "$home/out.txt" "$song") &
  else
    (cd "$home" && exec env "${with[@]}" "$program" > out.txt 2>&1) &
  fi
  local it=$!
  local waited=0
  while kill -0 "$it" 2> /dev/null; do
    sleep 1
    waited=$((waited + 1))
    if [ "$waited" -ge "$most" ]; then
      echo "FAILED: $name was still there after $most seconds"
      # Where it is stuck, thread by thread.
      local stuck
      stuck=$(pgrep -x Waveline | head -1)
      [ -n "$stuck" ] && sample "$stuck" 2 -file "$home/stuck.txt" > /dev/null 2>&1
      pkill -9 -x Waveline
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
    picture=$(basename "$picture")
    local lit
    lit=$(sed -n "s|^.*$picture is lit \([0-9.]*\) of 255|\1|p" "$home/out.txt" | tail -1)
    if [ ! -s "$home/$picture" ] || [ -z "$lit" ] || [ "$(echo "$lit < 1.5" | bc)" = 1 ]; then
      echo "FAILED: $name has no picture $picture, or a black one (lit ${lit:-not at all})"
      bad=$((bad + 1))
    fi
  done
}

# What has to have been said in a visit.
said() {
  if ! grep -q "$2" "$seen/$1/out.txt"; then
    echo "FAILED: $1 never said: $2"
    bad=$((bad + 1))
  fi
}

# Somebody who has been here before has read what a dark room full of this can do.
been() {
  mkdir -p "$seen/$1/profile/saake.dev/Waveline"
  echo '{"warned":true}' > "$seen/$1/profile/saake.dev/Waveline/settings.json"
}

# A song of its own: five seconds of one note, made here.
note() {
  [ -s "$seen/note.wav" ] || python3 - "$seen/note.wav" << 'END'
import math, struct, sys, wave
with wave.open(sys.argv[1], "wb") as song:
    song.setnchannels(2)
    song.setsampwidth(2)
    song.setframerate(44100)
    for i in range(44100 * 5):
        value = int(12000 * math.sin(i * 220 * math.tau / 44100) * (0.5 + 0.5 * math.sin(i * 2 * math.tau / 44100)))
        song.writeframes(struct.pack("<hh", value, value))
END
}

wanted=${*:-first tv song given}
for name in $wanted; do
  home="$seen/$name"
  case $name in
    first)
      visit first 300 "1.5 shot 1-welcome.png;1.7 screen $home/screen-1.png;2 state start;2.2 key T;6 shot 2-planet.png;6.2 screen $home/screen-2.png;\
6.4 key O;8 shot 3-hear.png;8.2 key L;10 shot 4-look.png;10.2 key Escape;10.6 click 822,38;12 shot 5-settings.png;12.2 key Escape;12.5 key ?;\
14 shot 6-keys.png;14.2 key Escape;14.5 key V;19 shot 7-next.png;19.2 count first;19.4 state end;19.6 quit"
      ;;
    tv)
      been tv
      visit tv 300 "2 key T;5 key M;8 shot 1-tv.png;8.1 wall 1-wall.png;8.3 screen $home/screen-1.png;8.5 state tv;9 key Escape;11 shot 2-back.png;\
11.2 state back;11.5 key F;15 shot 3-full.png;15.2 screen $home/screen-3.png;15.4 state full;16 key F;19 shot 4-window.png;19.2 state window;\
19.4 count tv;19.6 quit"
      ;;
    song)
      been song
      note
      visit song 300 "2 drop $seen/note.wav;6 shot 1-song.png;6.2 state song;6.4 move 450,560;7 shot 2-deck.png;7.2 screen $home/screen-2.png;7.4 key Q;\
9 shot 3-queue.png;9.2 count song;9.4 quit"
      said song 'on Some("note")'
      ;;
    given)
      been given
      note
      visit given 300 "5 shot $home/1-given.png;5.2 state given;5.4 screen $home/screen-1.png;6 quit" "$seen/note.wav"
      said given "handed over"
      said given 'on Some("note")'
      ;;
    *)
      echo "There is no visit called $name."
      exit 1
      ;;
  esac
done

[ "$bad" = 0 ] || { echo "$bad did not work."; exit 1; }
echo "All of it works."
