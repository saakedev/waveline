#!/usr/bin/env bash
# Starts Waveline on a Linux nobody sits at, with a script in place of a person, and keeps what it showed:
#   .github/opens-linux.sh target/release/waveline seen            the app, built with the rehearsal feature
#   .github/opens-linux.sh out/Waveline-linux-x86_64.deb seen      what people download: is it whole, and does it open?
# It brings a screen and a sound server of its own, so nothing is heard and nothing of the computer is touched. It
# needs xvfb, pulseaudio, imagemagick and Mesa. It says FAILED and ends badly when something did not go as it should.
set -uo pipefail

given=$(realpath "$1")
mkdir -p "$2"
seen=$(cd "$2" && pwd)
bad=0
failed() { echo "FAILED: $*"; bad=$((bad + 1)); }

# A graphics card worked out by the processor.
export LIBGL_ALWAYS_SOFTWARE=1 XDG_RUNTIME_DIR XDG_CONFIG_HOME="$seen/settings" WINIT_UNIX_BACKEND=x11
XDG_RUNTIME_DIR=$(mktemp -d)
unset WAYLAND_DISPLAY
export PULSE_SERVER="unix:$XDG_RUNTIME_DIR/sound"
pulseaudio --daemonize=yes --exit-idle-time=-1 -n --disallow-exit \
  -L "module-native-protocol-unix socket=$XDG_RUNTIME_DIR/sound auth-anonymous=1" \
  -L "module-null-sink sink_name=nowhere" || failed "there is no sound server"
pactl set-default-sink nowhere || failed "the sound server does not answer"
trap 'pulseaudio --kill 2> /dev/null' EXIT

# A minute of a kick twice a second, to be played and heard.
python3 - "$seen/kick.wav" << 'END'
import math, struct, sys, wave
with wave.open(sys.argv[1], "wb") as song:
    song.setnchannels(2); song.setsampwidth(2); song.setframerate(48000)
    # Each half-second is identical. Build a single kick and repeat its stereo frames.
    kick = bytearray()
    for i in range(24000):
        t = i / 48000
        value = int(26000 * math.sin(2 * math.pi * (48 * t + 2.2 * (1 - math.exp(-t / .018)))) * math.exp(-t / .11))
        kick.extend(struct.pack("<hh", value, value))
    for _ in range(120):
        song.writeframesraw(kick)
END

lit() { # a picture, and how bright it has to be on the whole, of 255
  local light
  light=$(convert "$1" -colorspace Gray -format '%[fx:mean*255]' info: 2> /dev/null || echo 0)
  echo "$(basename "$1") is lit $light of 255"
  awk -v light="$light" -v least="$2" 'BEGIN { exit !(light >= least) }' || failed "$(basename "$1") stayed dark"
}

if [[ $given == *.deb ]]; then
  # As a person would: installed, found in the menu, opened with a song, closed, removed.
  sudo apt-get install -y "$given" > "$seen/install.txt" 2>&1 || failed "it does not install"
  desktop-file-validate /usr/share/applications/dev.saake.Waveline.desktop || failed "the menu cannot show it"
  ldd "$(command -v waveline)" | grep "not found" && failed "something it needs is missing"
  xvfb-run -a -s "-screen 0 1280x800x24" bash -c '
    waveline "$1/kick.wav" > "$1/opened.txt" 2>&1 & it=$!
    sleep 25; import -window root "$1/opened.png"
    kill -0 $it 2> /dev/null || echo "FAILED: it closed by itself" >> "$1/opened.txt"
    kill $it; wait $it' _ "$seen"
  cat "$seen/opened.txt"
  grep -q "FAILED\|panicked" "$seen/opened.txt" && failed "it did not stay open"
  lit "$seen/opened.png" 2
  sudo apt-get remove -y waveline > /dev/null 2>&1 || failed "it does not go again"
  [ ! -e /usr/bin/waveline ] || failed "it left itself behind"
else
  visit() { # its name, the seconds it may take, and the script
    mkdir -p "$seen/$1"
    echo "== $1"
    (cd "$seen/$1" && WAVELINE_TEST_PATIENT=1 WAVELINE_TEST_SIZE=900x620 WAVELINE_TEST_PROFILE="$seen/$1/profile" WAVELINE_TEST_SCRIPT="$3" \
      timeout "$2" xvfb-run -a -s "-screen 0 1280x800x24" "$given" > out.txt 2>&1) || failed "$1 ended with $?"
    cat "$seen/$1/out.txt"
    grep -q "panicked\|OpenGL error" "$seen/$1/out.txt" && failed "$1 went wrong"
  }
  visit opens 240 "2 shot welcome.png;3 drop $seen/kick.wav;9 shot song.png;10 quit"
  lit "$seen/opens/welcome.png" 2
  lit "$seen/opens/song.png" 2
  # What another program plays is heard, and when none plays, nothing is. A kick is over in a moment, and between two of
  # them it is almost quiet: one look says nothing, so it is asked for the loudest of twelve seconds, for the kicks and
  # for how long it was ever quiet. It looks once a picture, and a busy computer without a graphics card makes one or two
  # of them a second, so many of the 24 kicks may fall between two pictures.
  about() { # the visit: whether it listens, the loudest, the kicks, and how long it was quiet
    sed -nE 's/^song: listens (true|false), loud .* now, ([0-9.]+) at most and ([0-9]+) kicks in [0-9.]+ s, quiet for ([0-9.]+) s$/\1 \2 \3 \4/p' "$seen/$1/out.txt"
  }
  listens() { visit "$1" 240 "2 listen everything;5 heard before;17 heard song;18 shot heard.png;19 quit"; }
  listens silent
  [[ $(about silent) == "true 0.00 0 "* ]] || failed "it hears something where nothing plays"
  paplay "$seen/kick.wav" & other=$!
  listens hears
  about hears | awk '{ heard = $1 == "true" && $2 >= .2 && $3 >= 4 && $4 <= 6 } END { exit !heard }' || {
    failed "it does not hear what another program plays"
    pactl info; for what in sinks sources sink-inputs source-outputs; do echo "-- $what"; pactl -f json list "$what"; echo; done
  }
  kill $other 2> /dev/null
  lit "$seen/hears/heard.png" 2
fi
echo "$bad went wrong."
exit $((bad > 0))
