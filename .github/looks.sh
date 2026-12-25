#!/usr/bin/env bash
# Starts Waveline on a Mac with a script in place of a person, without a sound of its own, and keeps what it showed:
#   .github/looks.sh out/Waveline.app seen
# The app has to be built with the rehearsal feature. More words pick single visits: first, hears, allowed, playing,
# small, song, given, tv, menus, wall, next, beside, paper, papers, kept, refused. One more is only gone on when it is
# named: aloud, which needs REAL, the Waveline people download, to play while this one listens.
set -uo pipefail

app=$(cd "$1" && pwd)
mkdir -p "$2"
seen=$(cd "$2" && pwd)
shift 2
program="$app/Contents/MacOS/Waveline"
bad=0
# How large the window is, and whether it hears a made-up tone in place of the Mac. A visit may say otherwise.
size=900x620
tone=yes

# One visit: its name, the seconds it may take, the script, and a song for the Finder to hand over. With a song the
# app is opened the way the Finder opens it, and with - in its place the same without a song; with nothing the program
# itself is started.
visit() {
  local name=$1 most=$2 script=$3 song=${4:-}
  local home="$seen/$name"
  mkdir -p "$home"
  echo "== $name"
  # GitHub's Macs draw slowly, and the script waits for them.
  local with=(WAVELINE_TEST_CLOCK=1 WAVELINE_TEST_PATIENT=1 "WAVELINE_TEST_SIZE=$size" "WAVELINE_TEST_PROFILE=$home/profile" "WAVELINE_TEST_SCRIPT=$script")
  [ -z "$tone" ] || with+=(WAVELINE_TEST=tone)
  if [ -n "$song" ]; then
    local told=()
    for one in "${with[@]}"; do told+=(--env "$one"); done
    [ "$song" = - ] || told+=("$song")
    (cd "$home" && exec open -n -W -a "$app" --stdout "$home/out.txt" --stderr "$home/out.txt" "${told[@]}") &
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
  echo "$name took $waited seconds"
  if [ "$ended" != 0 ]; then
    echo "FAILED: $name ended with $ended"
    bad=$((bad + 1))
  fi
  if grep -q "OpenGL error\|panicked" "$home/out.txt"; then
    echo "FAILED: $name drew something wrong"
    bad=$((bad + 1))
  fi
  # Every picture that was asked for has to be there, and has to show something.
  for picture in $(echo "$script" | tr ';' '\n' | awk '$2 == "shot" || $2 == "wall" || $2 == "paper" {print $3}'); do
    picture=$(basename "$picture")
    local lit
    lit=$(sed -n "s|^.*$picture is lit \([0-9.]*\) of 255|\1|p" "$home/out.txt" | tail -1)
    if [ ! -s "$home/$picture" ] || [ -z "$lit" ] || [ "$(echo "$lit < 1.5" | bc)" = 1 ]; then
      echo "FAILED: $name has no picture $picture, or a black one (lit ${lit:-not at all})"
      bad=$((bad + 1))
    fi
  done
}

# The pointer kept moving from one second to another, a little to and fro: the controls go when it rests, and on a Mac
# that takes two seconds for a picture it has rested before they are there.
stir() {
  local from=$1 to=$2 x=$3 y=$4 at
  for at in $(seq "$from" 0.25 "$to"); do
    printf '%s move %s,%s;' "$at" "$((x + ${at%.*} % 2 * 4))" "$y"
  done
}

# What has to have been said in a visit, or with a third word in another of its files.
said() {
  if ! grep -q "$2" "$seen/$1/${3:-out.txt}"; then
    echo "FAILED: $1 never said: $2"
    bad=$((bad + 1))
  fi
}

# Somebody who has been here before has read what a dark room full of this can do.
been() {
  mkdir -p "$seen/$1/profile/saake.dev/Waveline"
  echo '{"warned":true}' > "$seen/$1/profile/saake.dev/Waveline/settings.json"
}

# A song of its own: five seconds of one low note that comes and goes, made here. And the same song under names in
# the writing of other countries, which the Mac's own fonts have to write.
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
  far="$seen/far"
  mkdir -p "$far"
  cp "$seen/note.wav" "$far/夜に駆ける 밤편지 你好.wav"
  cp "$seen/note.wav" "$far/नमस्ते สวัสดี Привет.wav"
  cp "$seen/note.wav" "$far/مرحبا שלום ← → ♫.wav"
}

# Ten minutes of one high, quiet note, for another app to play. Too large to keep.
high="${TMPDIR:-/tmp}/waveline-high.wav"
high() {
  [ -s "$high" ] || python3 - "$high" << 'END'
import math, struct, sys, wave
with wave.open(sys.argv[1], "wb") as song:
    song.setnchannels(1)
    song.setsampwidth(2)
    song.setframerate(22050)
    second = b"".join(struct.pack("<h", int(3277 * math.sin(i * 880 * math.tau / 22050))) for i in range(22050))
    song.writeframes(second * 600)
END
}

# Three things play while Waveline listens: the Mac's own player the low note, over and over, and a browser and the
# Mac's film player the high one. Nothing here waits for any of them: a browser that is opened like an app asks for
# the keychain first, with nobody there to answer, and whoever opened it waits for ever. So it is started as a program.
plays() {
  (while true; do afplay "$seen/note.wav"; done) &
  playing=$!
  local chrome="/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"
  if [ -x "$chrome" ]; then
    "$chrome" --use-mock-keychain --no-first-run --no-default-browser-check --disable-search-engine-choice-screen \
      --autoplay-policy=no-user-gesture-required "--user-data-dir=${TMPDIR:-/tmp}/waveline-chrome" "file://$high" > /dev/null 2>&1 &
  else
    echo "There is no Chrome here to play the high note."
  fi
  osascript -e 'tell application "QuickTime Player"' -e "set film to open POSIX file \"$high\"" -e 'play film' -e 'end tell' > "$seen/film.txt" 2>&1 &
  # Both need a moment before there is anything to hear.
  sleep 12
  pgrep -lf "Google Chrome|QuickTime Player" | cut -c1-120 | head -8
  cat "$seen/film.txt"
}
quiet() {
  kill "$playing" 2> /dev/null
  pkill -x afplay
  pkill -x "Google Chrome"
  pkill -x "QuickTime Player"
}

# What the whole screen shows every few seconds, taken from here: an app the Finder opened may not look at the screen.
# The second word says how many seconds lie between two pictures.
watch() {
  (for n in $(seq 1 30); do sleep "${2:-12}"; screencapture -x "$1/screen-$n.png"; done) &
  watching=$!
}

# Whatever the Mac asks is answered, if a script may press that: with yes, or with `no` as the second word with no.
# The question stays for a few seconds first, long enough to be in a picture of the screen. What was found to press
# is written down.
answer() {
  local says=${2:-yes}
  local press='wanted is "Allow" or wanted is "OK"'
  [ "$says" = no ] && press='wanted starts with "Don"'
  cat > "$seen/$says.applescript" << END
tell application "System Events"
  set found to ""
  repeat with aName in {"UserNotificationCenter", "CoreServicesUIAgent", "SecurityAgent", "Waveline"}
    set who to contents of aName
    if exists process who then
      tell process who
        repeat with aWindow in windows
          set found to found & who & " asks with: "
          repeat with aButton in (buttons of aWindow)
            try
              set found to found & (name of aButton as string) & ", "
            end try
          end repeat
          repeat with aButton in (buttons of aWindow)
            try
              set wanted to (name of aButton as string)
              if $press then
                delay 6
                click button wanted of aWindow
                set found to found & "pressed " & wanted & ". "
                exit repeat
              end if
            end try
          end repeat
        end repeat
      end tell
    end if
  end repeat
  return found
end tell
END
  (for _ in $(seq 1 80); do sleep 3; osascript "$seen/$says.applescript" 2>&1; done) > "$1/pressed.txt" &
  answering=$!
}

# Every window that lies below the usual ones, from front to back: who it belongs to and on which level it is. Made
# once, and then asked with "$stand/windows".
below() {
  stand="${TMPDIR:-/tmp}/waveline-stand-in"
  mkdir -p "$stand"
  [ -x "$stand/windows" ] && return
  cat > "$stand/windows.swift" << 'END'
import CoreGraphics
import Foundation
let all = CGWindowListCopyWindowInfo([.optionAll], kCGNullWindowID) as? [[String: Any]] ?? []
for one in all {
    let level = one[kCGWindowLayer as String] as? Int ?? 0
    if level < 0 {
        let place = one[kCGWindowBounds as String] as? [String: Any] ?? [:]
        print(level, one[kCGWindowOwnerName as String] ?? "", "|", one[kCGWindowName as String] ?? "", "|", place["Width"] ?? "", place["Height"] ?? "",
            "| on screen", one[kCGWindowIsOnscreen as String] ?? 0)
    }
}
END
  swiftc -O "$stand/windows.swift" -o "$stand/windows" 2>&1 | tail -5
}

# What the Mac has written down about Waveline's asking.
written() {
  for whose in "$HOME" ""; do
    sudo sqlite3 "$whose/Library/Application Support/com.apple.TCC/TCC.db" \
      "select service, client, client_type, auth_value, auth_reason, csreq is not null from access where client like '%aveline%'" 2>&1
  done | tee "$1/written.txt"
}

# What the part of the Mac that asks said to itself in the last minutes: why it asked, or why it did not.
asking() {
  log show --last 8m --info --debug --style compact --predicate 'subsystem == "com.apple.TCC"' 2> /dev/null |
    grep -i -E "waveline|AudioCapture|Microphone" | tail -n 400 > "$1/asking.txt"
  echo "the Mac said $(wc -l < "$1/asking.txt" | tr -d ' ') lines about asking, the last of them:"
  tail -n 8 "$1/asking.txt" | cut -c1-360
}

# An answer written where this Mac keeps its answers, for a Mac of GitHub's that never asks: 2 for yes or 0 for no,
# and then what it is an answer to. A line the Mac has there already is copied, with Waveline's name on it.
answered() {
  local value=$1 what
  shift
  for what in "$@"; do
    sudo sqlite3 "$HOME/Library/Application Support/com.apple.TCC/TCC.db" "
      create temp table one as select * from access where service = 'kTCCServiceMicrophone' limit 1;
      update one set service = '$what', client = 'dev.saake.Waveline', client_type = 0, auth_value = $value, csreq = null;
      insert or replace into access select * from one;
      select 'written for ' || client || ': ' || service || ' ' || auth_value from access
        where client = 'dev.saake.Waveline' and service = '$what';" 2>&1
  done
}

wanted=${*:-first hears allowed playing small song given tv menus wall next beside icon paper papers kept signs refused}
for name in $wanted; do
  home="$seen/$name"
  case $name in
    first)
      visit first 300 "1.5 shot 1-welcome.png;1.7 screen $home/screen-1.png;2 state start;2.2 key T;6 shot 2-planet.png;6.2 screen $home/screen-2.png;\
6.4 key O;8 shot 3-hear.png;8.2 key L;10 shot 4-look.png;10.2 key Escape;10.4 move 822,38;10.8 click 822,38;12 shot 5-settings.png;12.2 key Escape;\
12.5 key ?;14 shot 6-keys.png;14.2 key Escape;14.4 count first;14.6 state end;14.8 quit"
      ;;
    tv)
      been tv
      visit tv 300 "2 key T;5 key M;8 shot 1-tv.png;8.3 screen $home/screen-1.png;8.5 state tv;9 key Escape;11 shot 2-back.png;\
11.2 state back;11.5 key F;15 shot 3-full.png;15.2 screen $home/screen-3.png;15.4 state full;16 key F;19 shot 4-window.png;19.2 state window;\
19.4 count tv;19.6 quit"
      ;;
    menus)
      # The menus at the top of the screen, opened with the keys, the way somebody without a mouse opens them: Control
      # and F2 lead to the menu bar, and the arrows from one menu to the next. Then one line is picked, TV mode, and
      # Waveline is quit with the keys every Mac app is quit with. A Mac this slow answers no questions about its
      # menus while it draws, so nothing here asks any: the keys go to whoever is in front.
      been menus
      size=480x480
      press() {
        osascript -e "tell application \"System Events\" to key code $1 ${2:-}"
        sleep 2
      }
      (
        until grep -q "^up:" "$home/out.txt" 2> /dev/null; do sleep 1; done
        osascript -e 'tell application "System Events" to set frontmost of process "Waveline" to true'
        sleep 2
        # To the menu bar, where the apple comes first, one to the right and down into the first menu.
        press 120 "using control down"
        press 124
        press 125
        for menu in Waveline File Controls View Window Help; do
          screencapture -x "$home/menu-$menu.png"
          press 124
        done
        press 53
        press 53
        # Once more: the fourth menu after the apple, down to its seventh line, and Return.
        press 120 "using control down"
        for _ in 1 2 3 4; do press 124; done
        for _ in 1 2 3 4 5 6 7; do press 125; done
        screencapture -x "$home/menu-picking.png"
        press 36
        echo "picked TV mode"
        until grep -q "^picked:" "$home/out.txt" 2> /dev/null; do sleep 1; done
        osascript -e 'tell application "System Events" to set frontmost of process "Waveline" to true' \
          -e 'tell application "System Events" to keystroke "q" using command down'
        for _ in 1 2 3 4 5 6 7 8 9 10 11 12; do
          sleep 1
          pgrep -x Waveline > /dev/null || { echo "quit with the keys"; break; }
        done
      ) > "$home/menus.txt" 2>&1 &
      pressing=$!
      visit menus 900 "2 key T;3 state up;80 state picked;130 state late;131 quit" -
      size=900x620
      # Whoever pressed the keys has a moment to write down that Waveline went.
      for _ in $(seq 1 20); do
        kill -0 "$pressing" 2> /dev/null || break
        sleep 1
      done
      kill "$pressing" 2> /dev/null
      cat "$home/menus.txt"
      said menus "picked: .*dark true"
      said menus "quit with the keys" menus.txt
      ;;
    small)
      # The small player, which stays over everything else in a corner of the screen.
      been small
      visit small 300 "2 key T;3 key W;5 state small;5.2 move 170,100;6 shot 1-small.png;6.3 screen $home/screen-1.png;7 key W;9 state large;\
9.2 shot 2-large.png;9.4 count small;9.6 quit"
      said small "small true, dark false, size \[352, 198\]"
      ;;
    wall)
      # The picture in a second window, for a TV: switched on in the settings, and off again. With one screen it is
      # a window to drag there. It is the fourth line there, after going on when closed, the wallpaper and the small
      # player, and the window is tall enough to have it in sight.
      been wall
      size=900x720
      visit wall 400 "2 key T;$(stir 4 4.75 822 38)5 click 822,38;6.5 shot 0-settings.png;7 move 830,455;8 click 830,455;11 shot 1-main.png;\
11.2 wall 1-wall.png;11.6 screen $home/screen-1.png;12 state wall;12.4 move 776,455;13 click 776,455;15 shot 2-closed.png;\
15.2 screen $home/screen-2.png;15.4 state closed;15.6 count wall;15.8 quit"
      size=900x620
      said wall "1-wall.png is lit"
      ;;
    beside)
      # A second screen that is made up: the other window goes there by itself and fills it.
      been beside
      size=900x720
      visit beside 600 "0.5 beside 1280x720;1.5 screens;2 key T;$(stir 4 4.75 822 38)5 click 822,38;7 move 830,455;8 click 830,455;12 shot 1-main.png;\
12.2 wall 1-wall.png;12.6 screen $home/screen-1.png $home/screen-2.png;13 state beside;13.4 count beside;13.6 quit"
      size=900x620
      said beside "1-wall.png is lit"
      ;;
    icon)
      # Going on when the window is closed: switched on in the settings, where it is the first line. An icon comes up
      # at the top of the screen, on the right. The window is closed and Waveline is still there. Then the icon's menu
      # is opened and its first line picked, Open Waveline, and the window is back. Nothing is drawn while the window
      # is closed, so even a slow Mac answers when it is asked to open that menu; the line is picked with the keys.
      been icon
      (
        until grep -q "^closed:" "$home/out.txt" 2> /dev/null; do sleep 1; done
        sleep 2
        screencapture -x "$home/screen-2.png"
        # Whoever asks is not kept waiting until the menu is closed again.
        osascript -e 'ignoring application responses' \
          -e 'tell application "System Events" to tell process "Waveline" to click menu bar item 1 of menu bar 2' -e 'end ignoring'
        echo "asked for the icon's menu: $?"
        sleep 3
        screencapture -x "$home/menu-icon.png"
        osascript -e 'tell application "System Events" to key code 125'
        sleep 1
        osascript -e 'tell application "System Events" to key code 36'
        echo "picked its first line with the keys"
        sleep 2
        # A menu that nothing was picked from would stay open for good.
        grep -q "picked from the icon" "$home/out.txt" || osascript -e 'tell application "System Events" to key code 53'
      ) > "$home/icon.txt" 2>&1 &
      pressing=$!
      visit icon 600 "2 key T;$(stir 4 4.75 822 38)5 click 822,38;6.5 shot $home/1-settings.png;7 move 838,162;8 click 838,162;\
9.5 shot $home/2-on.png;10 key Escape;11 state on;11.4 screen $home/screen-1.png;12 call close;13 state closed;75 state back;76 call up;77 state end;\
78 shot $home/3-back.png;78.4 count icon;78.6 quit" -
      kill "$pressing" 2> /dev/null
      cat "$home/icon.txt"
      said icon "the icon at the top of the screen: true"
      said icon "^closed: seen false, closed true"
      # Whether a script may press that icon on a Mac of GitHub's has to be seen once before every run is held to it.
      if grep -q "picked from the icon: Up" "$home/out.txt"; then
        said icon "^back: seen true, closed false"
      else
        echo "NOTE: the icon's menu was not pressed here, so opening the window from it was not seen"
      fi
      ;;
    signs)
      # Opening at sign-in, as far as a Mac of GitHub's lets anyone see: Waveline asks the Mac to put it on the list of
      # what opens then, the Mac's own record of that list is kept, and Waveline asks to be taken off again. Nobody
      # signs in here, so nothing is ever opened by it. On any other Mac it asks for nothing and changes nothing.
      been signs
      [ -z "${CI:-}" ] || export WAVELINE_TEST_SIGN_IN=real
      (
        until grep -q "^sign-in: asked to be put" "$home/out.txt" 2> /dev/null; do sleep 1; done
        sleep 2
        sudo -n sfltool dumpbtm 2> /dev/null | grep -i -B3 -A14 waveline > "$home/list.txt"
        echo "the Mac's own record of the list: $(grep -c . "$home/list.txt") lines about Waveline"
      ) > "$home/signs.txt" 2>&1 &
      listing=$!
      visit signs 300 "2 key T;4 starts on;30 starts off;32 state end;33 quit"
      kill "$listing" 2> /dev/null
      unset WAVELINE_TEST_SIGN_IN
      cat "$home/signs.txt"
      [ ! -s "$home/list.txt" ] || cat "$home/list.txt"
      grep "^sign-in:" "$home/out.txt" | sed 's/^/NOTE: /'
      ;;
    song)
      been song
      note
      visit song 300 "2 drop $seen/note.wav;6 shot 1-song.png;6.2 state song;$(stir 6.5 9 450 560)9.1 shot 2-deck.png;9.3 screen $home/screen-2.png;\
9.5 drop $far/夜に駆ける 밤편지 你好.wav;9.7 drop $far/नमस्ते สวัสดี Привет.wav;9.9 drop $far/مرحبا שלום ← → ♫.wav;10.3 key Q;\
12.3 shot 3-queue.png;12.5 count song;12.7 quit"
      said song 'on Some("note")'
      ;;
    given)
      been given
      note
      visit given 300 "5 shot $home/1-given.png;5.2 state given;6 quit" "$seen/note.wav"
      said given "handed over"
      said given 'on Some("note")'
      ;;
    hears)
      # The real ear, and the Mac asking whether Waveline may listen. Nobody has said yes or no before.
      been hears
      note
      high
      plays
      watch "$home" 4
      answer "$home"
      tone=
      size=480x480
      visit hears 600 "1 hears;2 listen everything;16 state asked;17 hears;18 listen microphone;32 state microphone;33 hears;34 quit" -
      tone=yes
      size=900x620
      kill "$watching" "$answering" 2> /dev/null
      quiet
      written "$home"
      asking "$home"
      said hears "may hear"
      said hears "pressed Allow" pressed.txt
      said hears "hears Everything at"
      said hears "hears Microphone at"
      # A Mac that never asked has nobody to say yes to, and Waveline waits for an answer. On a Mac of GitHub's the
      # yes is then written where the Mac keeps its answers, so that what comes after still shows whether Waveline
      # hears there. That the Mac asks has not been seen there, and stays counted above.
      rm -f "$seen/unasked"
      if [ -n "${CI:-}" ] && ! grep -q "asks with" "$home/pressed.txt"; then
        touch "$seen/unasked"
        echo "NOTE: this Mac never asked, so a yes is written for what comes after"
        answered 2 kTCCServiceAudioCapture kTCCServiceMicrophone
      fi
      ;;
    allowed)
      # Opened again after the yes of the visit before: the Mac remembers, and nothing is asked.
      been allowed
      note
      high
      written "$home"
      plays
      watch "$home"
      answer "$home"
      tone=
      size=480x480
      visit allowed 900 "1 hears;2 listen everything;8 state everything;9 listen Google Chrome;15 state chrome;15.5 listen QuickTime Player;\
21.5 state film;22 key P;24 state spotify;25 listen microphone;30 state microphone;31 hears;32 quit" -
      tone=yes
      size=900x620
      kill "$watching" "$answering" 2> /dev/null
      quiet
      if grep -q "asks with" "$home/pressed.txt"; then
        echo "FAILED: allowed was asked again: $(tr '\n' ' ' < "$home/pressed.txt")"
        bad=$((bad + 1))
      fi
      said allowed "may hear: Some(Some(true))"
      said allowed "hears Everything at"
      said allowed "hears Microphone at"
      # The button for Spotify asks the ear for the app by the name a Mac knows it by. Nobody plays Spotify here.
      said allowed "nothing of Spotify has sound open"
      # All of it is loud and low, and the browser or the film player alone is quiet and high: one app really is heard
      # by itself.
      wrong=$(awk '
        /^hears Everything at/ { now = "all" }
        /^hears App\(/ { now = "one" }
        /^hears Microphone at/ { now = "room" }
        /the loudest/ {
          loud = $6 + 0
          note = $NF + 0
          if (now == "all" && loud > 0.2) all = 1
          if (now == "one" && loud > 0.02 && loud < 0.2 && note > 840 && note < 920) one = 1
        }
        END {
          if (!all) print "FAILED: allowed never heard everything, loud and low"
          if (!one) print "FAILED: allowed never heard one app alone, quiet and high"
        }' "$home/out.txt")
      if [ -n "$wrong" ]; then
        echo "$wrong"
        bad=$((bad + $(echo "$wrong" | wc -l)))
      fi
      ;;
    playing)
      # Spotify calls out which song is on, and Waveline shows it. There is no Spotify here: an app that only bears
      # its name stands in, and a small program calls out in its place. It calls while the Finder is in front, as
      # somebody does who picks the next song in another app: a Mac keeps such calls back from whoever is behind,
      # unless they ask for them at once.
      been playing
      stand="${TMPDIR:-/tmp}/waveline-stand-in"
      mkdir -p "$home" "$stand/Spotify.app/Contents/MacOS"
      cat > "$stand/Spotify.app/Contents/Info.plist" << 'END'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
	<key>CFBundleIdentifier</key>
	<string>com.spotify.client</string>
	<key>CFBundleExecutable</key>
	<string>Spotify</string>
	<key>CFBundleName</key>
	<string>Spotify</string>
	<key>CFBundlePackageType</key>
	<string>APPL</string>
	<key>LSUIElement</key>
	<true/>
</dict>
</plist>
END
      printf '#!/bin/sh\nsleep 900\n' > "$stand/Spotify.app/Contents/MacOS/Spotify"
      chmod +x "$stand/Spotify.app/Contents/MacOS/Spotify"
      open -g "$stand/Spotify.app"
      cat > "$stand/calls.swift" << 'END'
import Foundation
let about: [String: Any] = [
    "Player State": "Playing", "Name": "A song", "Artist": "Somebody", "Album": "An album",
    "Track ID": "spotify:track:11dFghVXANMlKmJXsNCbNl", "Duration": 212000, "Playback Position": 12.5,
]
for _ in 0..<60 {
    DistributedNotificationCenter.default().postNotificationName(
        Notification.Name("com.spotify.client.PlaybackStateChanged"), object: nil, userInfo: about, deliverImmediately: false)
    print("called out")
    Thread.sleep(forTimeInterval: 4)
}
END
      swiftc -O "$stand/calls.swift" -o "$stand/calls" 2>&1 | tail -5
      (
        for n in $(seq 1 100); do
          sleep 2
          osascript -e 'tell application "Finder" to activate' \
            -e 'tell application "System Events" to get name of first process whose frontmost is true' 2>&1
          # Not before Waveline is there, and behind.
          [ "$n" = 5 ] && "$stand/calls" > "$home/called.txt" 2>&1 &
        done > "$home/front.txt"
      ) &
      calling=$!
      visit playing 400 "2 key T;$(stir 10 13 450 560)13.1 shot 1-playing.png;13.2 state playing;13.4 screen $home/screen-1.png;\
13.6 key W;14.6 move 170,100;16 shot 2-small.png;16.2 state small;16.4 screen $home/screen-2.png;17 quit"
      kill "$calling" 2> /dev/null
      pkill -f "waveline-stand-in/calls"
      pkill -f "waveline-stand-in/Spotify.app"
      echo "in front meanwhile: $(sort "$home/front.txt" | uniq -c | tr '\n' ' ')"
      said playing 'on Some("A song")'
      said playing 'small: .*small true.*on Some("A song")'
      # The cover comes from Spotify's own address. Whether a Mac of GitHub's may ask there is not Waveline's doing.
      grep "the cover of" "$home/out.txt" || echo "NOTE: playing never said what became of the cover"
      grep -q "the cover of .*: [0-9]* bytes" "$home/out.txt" || echo "NOTE: playing got no cover"
      ;;
    next)
      # Another scene, the crowd: first as the planet melts into it, then by itself. Every scene but the planet takes
      # these Macs half a minute a picture, so the window is as small as it gets.
      been next
      size=380x480
      visit next 1500 "0.5 key T;1 key V;3 shot 1-next.png;7 shot 2-crowd.png;7.2 state next;7.4 count next;7.6 quit"
      size=900x620
      # The scene it went to is kept for the next time.
      cat "$home/profile/saake.dev/Waveline/settings.json"
      echo
      grep -q '"scene":"crowd"' "$home/profile/saake.dev/Waveline/settings.json" || echo "NOTE: next did not keep the crowd as its scene"
      ;;
    paper)
      # The picture behind the icons of the desktop. The window is closed and the picture stays; the app is opened
      # once more, as pressing its icon in the Dock does, and the window is back; then the picture is taken down.
      been paper
      below
      mkdir -p "$home"
      echo "an icon to lie in front of the picture" > "$HOME/Desktop/Waveline was here.txt"
      watch "$home" 8
      # From outside, as the Finder and the Dock are: the windows are listed while the picture hangs, and when the
      # window is closed the app is opened once more.
      (
        until grep -q "^hung:" "$home/out.txt" 2> /dev/null; do sleep 1; done
        "$stand/windows" > "$home/windows.txt" 2>&1
        until grep -q "^closed:" "$home/out.txt" 2> /dev/null; do sleep 1; done
        sleep 4
        screencapture -x "$home/only-the-wallpaper.png"
        open "$app"
        echo "opened once more"
      ) > "$home/again.txt" 2>&1 &
      again=$!
      size=520x360
      visit paper 900 "2 key T;4 call backdrop;8 state hung;8.4 paper $home/1-paper.png;12 call close;13 state closed;30 state again;31 call backdrop;\
34 state down;35 end" -
      size=900x620
      kill "$watching" "$again" 2> /dev/null
      rm -f "$HOME/Desktop/Waveline was here.txt"
      cat "$home/windows.txt" "$home/again.txt"
      # One of the windows that lie below the usual ones is Waveline's.
      said paper "Waveline" windows.txt
      said paper "hung: seen true, closed false.*backdrop true"
      said paper "closed: seen false, closed true.*backdrop true"
      said paper "asked for again"
      said paper "again: seen true, closed false"
      said paper "down: .*backdrop false"
      ;;
    papers)
      # The same with two screens. The second one comes while the picture hangs, as when a TV is plugged in: the
      # picture is hung again, and then there is one on each.
      been papers
      below
      mkdir -p "$home"
      echo "an icon to lie in front of the picture" > "$HOME/Desktop/Waveline was here.txt"
      (
        until grep -q "^two:" "$home/out.txt" 2> /dev/null; do sleep 1; done
        "$stand/windows" > "$home/windows.txt" 2>&1
      ) &
      listing=$!
      size=520x480
      visit papers 900 "2 key T;3 call backdrop;5 state hung;5.5 beside 1280x720;6 screens;9 state two;9.2 paper 1-paper.png;\
9.6 screen $home/screen-1.png $home/screen-2.png;10.5 call backdrop;12 state down;12.5 quit"
      size=900x620
      kill "$listing" 2> /dev/null
      rm -f "$HOME/Desktop/Waveline was here.txt"
      cat "$home/windows.txt"
      said papers "hung: .*backdrop true, drawn true"
      said papers "two: .*backdrop true, drawn true"
      # One for each screen.
      if [ "$(grep -c "Waveline" "$home/windows.txt" 2> /dev/null)" != 2 ]; then
        echo "FAILED: papers did not hang a picture on each of the two screens"
        bad=$((bad + 1))
      fi
      said papers "down: .*backdrop false"
      ;;
    kept)
      # The picture was up when Waveline was closed the last time. So it hangs again by itself, with nothing pressed
      # and nothing playing.
      mkdir -p "$home/profile/saake.dev/Waveline"
      echo '{"warned":true,"own":{"backdrop":true}}' > "$home/profile/saake.dev/Waveline/settings.json"
      size=520x480
      visit kept 600 "3 state hung;3.4 paper 1-paper.png;4 call backdrop;5.5 state down;6 quit"
      size=900x620
      said kept "hung: .*backdrop true, drawn true"
      said kept "down: .*backdrop false"
      ;;
    refused)
      # Somebody says no to the Mac's question. Waveline says so once and shows the way to where that is changed,
      # and when it is changed there, the next press hears. Here the change is written where the Mac keeps its
      # answers, as nobody can flip the switch.
      been refused
      note
      high
      tccutil reset AudioCapture dev.saake.Waveline 2>&1
      if [ -n "${CI:-}" ]; then
        for whose in "$HOME" ""; do
          sudo sqlite3 "$whose/Library/Application Support/com.apple.TCC/TCC.db" \
            "delete from access where client = 'dev.saake.Waveline' and service = 'kTCCServiceAudioCapture'" 2>&1
        done
        # Where the Mac never asks, the no is written too.
        [ ! -e "$seen/unasked" ] || answered 0 kTCCServiceAudioCapture
      fi
      written "$home"
      plays
      watch "$home" 4
      answer "$home" no
      (
        until grep -q "^refused:" "$home/out.txt" 2> /dev/null; do sleep 1; done
        [ -z "${CI:-}" ] || sudo sqlite3 "$HOME/Library/Application Support/com.apple.TCC/TCC.db" \
          "update access set auth_value = 2 where client = 'dev.saake.Waveline' and service = 'kTCCServiceAudioCapture'" 2>&1
        echo "the answer was changed to yes"
      ) > "$home/changed.txt" &
      changing=$!
      tone=
      # A low window, where the greeting has the least room: what Waveline says must not lie on its headline.
      size=640x480
      # What Waveline says about the no stays for a few seconds, and how many of the script's seconds that is depends
      # on how fast the Mac draws. So there are many pictures, and it is in some of them.
      shots=""
      for at in 3 3.5 4 4.5 5 5.5 6 7 8 9 10 12; do shots+="$at shot $home/said-$at.png;"; done
      visit refused 900 "1 hears;1.5 shot $home/0-before.png;2 listen everything;${shots}16 state refused;24 listen everything;36 state again;\
36.2 shot $home/4-again.png;37 hears;38 quit" -
      tone=yes
      size=900x620
      kill "$watching" "$answering" "$changing" 2> /dev/null
      quiet
      written "$home"
      cat "$home/changed.txt"
      [ -e "$seen/unasked" ] || said refused "pressed Don" pressed.txt
      said refused "may not hear Everything: Refused"
      # Whether the Mac takes an answer that was written and not pressed is the Mac's business: said, not counted.
      grep -q "hears Everything at" "$home/out.txt" || echo "NOTE: after the answer was changed, refused still did not hear"
      ;;
    aloud)
      # The Waveline people download plays a song aloud, and the one with the script listens to this Mac. What it
      # hears is that song: two minutes of one steady note that nothing else here plays.
      been aloud
      if [ ! -d "${REAL:-}" ]; then
        echo "FAILED: aloud needs REAL, the Waveline people download"
        bad=$((bad + 1))
        continue
      fi
      long="${TMPDIR:-/tmp}/waveline-long.wav"
      [ -s "$long" ] || python3 - "$long" << 'END'
import math, struct, sys, wave
with wave.open(sys.argv[1], "wb") as song:
    song.setnchannels(2)
    song.setsampwidth(2)
    song.setframerate(44100)
    second = b"".join(struct.pack("<hh", *[int(8192 * math.sin(i * 330 * math.tau / 44100))] * 2) for i in range(44100))
    song.writeframes(second * 120)
END
      # Whatever was answered before, the Mac is asked anew, and a script says yes.
      tccutil reset AudioCapture dev.saake.Waveline 2>&1
      if [ -n "${CI:-}" ]; then
        for whose in "$HOME" ""; do
          sudo sqlite3 "$whose/Library/Application Support/com.apple.TCC/TCC.db" \
            "delete from access where client = 'dev.saake.Waveline' and service = 'kTCCServiceAudioCapture'" 2>&1
        done
        [ ! -e "$seen/unasked" ] || answered 2 kTCCServiceAudioCapture
      fi
      open -n -a "$REAL" "$long"
      sleep 10
      watch "$home" 6
      answer "$home"
      tone=
      size=480x480
      visit aloud 600 "1 hears;2 listen everything;18 state aloud;19 quit" -
      tone=yes
      size=900x620
      kill "$watching" "$answering" 2> /dev/null
      pkill -x Waveline
      said aloud "hears Everything at"
      wrong=$(awk '
        /the loudest/ { if ($6 + 0 > 0.05 && $NF + 0 > 322 && $NF + 0 < 338) song = 1 }
        END { if (!song) print "FAILED: aloud never heard the song of the other Waveline" }' "$home/out.txt")
      if [ -n "$wrong" ]; then
        echo "$wrong"
        bad=$((bad + 1))
      fi
      ;;
    *)
      echo "There is no visit called $name."
      exit 1
      ;;
  esac
done

[ "$bad" = 0 ] || { echo "$bad did not work."; exit 1; }
echo "All of it works."
