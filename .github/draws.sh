#!/usr/bin/env bash
# Draws what Waveline can draw on this computer, out of sight and without a sound, and keeps what came of it:
#   .github/draws.sh target/release/bench seen pictures
# The last word is what to do: pictures, speed, flashes or switching. More after it goes to the bench as it is.
set -uo pipefail

bench=$1
seen=$2
what=$3
shift 3
bad=0
try() {
  echo "-- $*"
  "$bench" "$@" || { echo "FAILED: $*"; bad=$((bad + 1)); }
}
names() { "$bench" --names "$1"; }

case $what in
  pictures)
    mkdir -p "$seen"/{scenes,resting,textures,trails,lights,skins,large}
    for scene in $(names scenes); do try "$scene" --at 4,19.9 --out "$seen/scenes/$scene" "$@"; done
    for scene in $(names resting); do try "$scene" --at 9 --out "$seen/resting/$scene" "$@"; done
    for texture in $(names textures); do try crowd --texture "$texture" --at 4 --out "$seen/textures/$texture" "$@"; done
    for trail in $(names trails); do try planet --trail "$trail" --at 4 --out "$seen/trails/$trail" "$@"; done
    for light in $(names lights); do try strings --light "$light" --at 4 --out "$seen/lights/$light" "$@"; done
    # As large as the screen of a MacBook Pro, where every dot of it counts.
    for scene in $(names scenes); do try "$scene" --at 4 --size 3456x2234 --out "$seen/large/$scene" "$@"; done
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
    try all --flash --skins worn "$@"
    try torture --flash "$@"
    try planet --flash --greeting --fingers "$@"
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
