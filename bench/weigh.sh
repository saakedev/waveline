#!/usr/bin/env bash
# How large Waveline is: lines of code in every folder, and what was built last. Run it before and after a change.
#   bench/weigh.sh            only what is there already
#   bench/weigh.sh --build    builds the app and the page first and says how long each took from nothing
set -euo pipefail
cd "$(dirname "$0")/.."
target=${CARGO_TARGET_DIR:-target}

lines() { git ls-files -- "$@" | tr '\n' '\0' | xargs -0 cat | grep -cv '^[[:space:]]*$' || true; }
printf '%-34s %8s\n' "Lines that are not empty" ""
for part in studio/src stage/src stage/shaders app/src bench/src web .github; do
  printf '  %-32s %8s\n' "$part" "$(lines "$part/*.rs" "$part/*.frag" "$part/*.vert" "$part/*.glsl" "$part/*.js" "$part/*.css" "$part/*.html" "$part/*.sh" "$part/*.yml")"
done
for part in web native native/mac native/linux; do
  printf '  %-32s %8s\n' "  app/src/$part" "$(lines "app/src/$part/*.rs")"
done
printf '  %-32s %8s\n' "packages in Cargo.lock" "$(grep -c '^\[\[package\]\]' Cargo.lock)"

if [ "${1:-}" = --build ]; then
  timed() { local from=$SECONDS; "$@" > /dev/null 2>&1; printf '  %-32s %7ss\n' "$name" $((SECONDS - from)); }
  echo "Builds"
  cargo clean --release -p waveline -p studio -p stage > /dev/null 2>&1
  name="the app, our code only" timed cargo build --release --locked -p waveline
  name="the page" timed cargo run -p page
fi

size() { [ -f "$1" ] && printf '  %-32s %8s KB %8s KB packed\n' "$2" $(($(wc -c < "$1") / 1024)) $(($(gzip -9c "$1" | wc -c) / 1024)) || true; }
echo "Sizes"
size "$target/release/waveline.exe" "the app for Windows"
size "$target/release/waveline" "the app"
for file in dist/assets/web-*.wasm dist/assets/work-*.wasm dist/index.html; do
  size "$file" "$(basename "$file" | sed 's/-[0-9a-f]\{10\}//')"
done
