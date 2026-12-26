#!/usr/bin/env bash
# The version, from the one place it is written down (Cargo.toml), and what CHANGELOG.md says about it:
#   .github/version.sh            1.6, the way it is called: without a last .0
#   .github/version.sh --title    what stands behind it in its heading
#   .github/version.sh --notes    everything under that heading
set -euo pipefail
cd "$(dirname "$0")/.."

version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
name=${version%.0}
case "${1:-}" in
  --title) said=$(sed -n "s/^## ${name//./\\.}: //p" CHANGELOG.md | head -1) ;;
  # From its heading to the next one.
  --notes) said=$(awk -v name="$name" '/^## / { on = ($2 == name ":"); next } on' CHANGELOG.md) ;;
  *) said=$name ;;
esac
[ -n "$said" ] || { echo "CHANGELOG.md says nothing about $name. It needs a heading like \"## $name: What is new\"." >&2; exit 1; }
printf '%s\n' "$said"
