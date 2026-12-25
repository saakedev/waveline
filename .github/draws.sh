#!/usr/bin/env bash
# Draws what Waveline can draw on this computer, out of sight and without a sound, and keeps what came of it:
#   .github/draws.sh target/release/bench seen pictures
# The last word is what to do: pictures, speed, flashes or switching. More after it goes to the bench as it is.
#
# GitHub's Macs have no graphics card that knows OpenGL, so they work every dot out one by one: a picture of the planet
# takes a second there, and one of the crowd a quarter of a minute. SLOW=1 asks for small pictures, four of them for a
# second of the song, and lays textures and trails over the planet: enough to see that all of it can be drawn there,
# and how the flash limiter does, but not how fast a real Mac is.
set -uo pipefail

bench=$1
seen=$2
what=$3
shift 3
bad=0
slow=${SLOW:-}
try() {
  echo "-- $*"
  "$bench" "$@" || { echo "FAILED: $*"; bad=$((bad + 1)); }
}
names() { "$bench" --names "$1"; }

case $what in
  pictures)
    mkdir -p "$seen"/{scenes,resting,textures,trails,lights,large}
    if [ -n "$slow" ]; then
      few=(--size 320x180 --pace 4)
      for scene in $(names scenes); do try "$scene" --at 1,2 --out "$seen/scenes/$scene" "${few[@]}" "$@"; done
      # What the planet turns into only comes when the music rests, nine seconds in.
      for scene in $(names resting); do try "$scene" --at 9 --out "$seen/resting/$scene" "${few[@]}" "$@"; done
      for texture in $(names textures); do try planet --texture "$texture" --at 1 --out "$seen/textures/$texture" "${few[@]}" "$@"; done
      for trail in $(names trails); do try planet --trail "$trail" --at 1 --out "$seen/trails/$trail" "${few[@]}" "$@"; done
      for light in $(names lights); do try strings --light "$light" --at 1 --out "$seen/lights/$light" "${few[@]}" "$@"; done
      # One as large as the screen of a MacBook Pro, to see that there is room for it.
      try planet --at 1 --pace 2 --size 3456x2234 --out "$seen/large/planet" "$@"
    else
      for scene in $(names scenes); do try "$scene" --at 4,19.9 --out "$seen/scenes/$scene" "$@"; done
      for scene in $(names resting); do try "$scene" --at 9 --out "$seen/resting/$scene" "$@"; done
      for texture in $(names textures); do try crowd --texture "$texture" --at 4 --out "$seen/textures/$texture" "$@"; done
      for trail in $(names trails); do try planet --trail "$trail" --at 4 --out "$seen/trails/$trail" "$@"; done
      for light in $(names lights); do try strings --light "$light" --at 4 --out "$seen/lights/$light" "$@"; done
      # As large as the screen of a MacBook Pro, where every dot of it counts.
      for scene in $(names scenes); do try "$scene" --at 4 --size 3456x2234 --out "$seen/large/$scene" "$@"; done
    fi
    ;;
  speed)
    # A MacBook Air and a large MacBook Pro.
    for size in 2560x1600 3456x2234; do
      for scene in $(names scenes); do
        echo "$scene at $size"
        try "$scene" --speed --at 2,4 --size "$size" "$@"
      done
    done
    ;;
  flashes)
    if [ -n "$slow" ]; then
      # The same few seconds, as small, can be counted on any other computer and laid beside these. Not smaller: at
      # half this size the count fails on every computer.
      try blink9,red6,corner,turns,burstfield,edge8,board,stripes --flash --seconds 4 --size 320x180 "$@"
      try planet --flash --greeting --fingers --seconds 8 --size 320x180 "$@"
      try planet --flash --skins worn --seconds 4 --size 320x180 "$@"
      # And the rest of what was made to break the limiter, as far as the time goes.
      try blink5,blink20,soft4,deepred6,deepred4,corner4,corner10,sides,overstripes,overfield,burststripes,edge5,board20,board4,ball \
        --flash --seconds 4 --size 320x180 "$@"
    else
      try all --flash --skins worn "$@"
      try torture --flash "$@"
      try planet --flash --greeting --fingers "$@"
    fi
    ;;
  switching)
    mkdir -p "$seen/switching"
    try all --switch --out "$seen/switching" "$@"
    ;;
  *)
    echo "There is no $what."
    exit 1
    ;;
esac

[ "$bad" = 0 ] || { echo "$bad did not work."; exit 1; }
echo "All of it works."
