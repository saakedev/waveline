#!/usr/bin/env bash
# badges.sh folder : draws the badges of the README whose numbers change into a folder: release, build, downloads and stars.
# GitHub gives up on a picture after a few seconds, and shields.io takes longer than that when it has to ask GitHub first.
# So the asking is done here, ahead of time, and shields.io only draws. What can't be asked or drawn keeps the last picture.
set -uo pipefail
to="$1"
repo="${GITHUB_REPOSITORY:-saakedev/waveline}"
new="$(mktemp -d)"
trap 'rm -rf "$new"' EXIT
mkdir -p "$to"
missed=0

draw() { # name, what it says, colour, more
  local says="$2" file="$new/$1.svg"
  if [ -z "$says" ] || [ "$says" = null ]; then
    echo "$1: no answer from GitHub, the last picture stays"
    missed=1
    return
  fi
  local written="${says//-/--}"
  if curl -fsS --retry 3 --max-time 30 -o "$file" "https://img.shields.io/badge/$1-${written// /_}-$3?style=for-the-badge&labelColor=000${4:-}" &&
    grep -qi "<svg.*aria-label=\"$1: $says\".*</svg>" "$file"; then
    mv "$file" "$to/$1.svg"
    echo "$1: $says"
  else
    echo "$1: not drawn, the last picture stays"
    missed=1
  fi
}

# 1234 is 1.2k.
short() { awk '/^[0-9]+$/ { if ($1 < 1000) print $1; else if ($1 < 10000) printf "%.1fk\n", int($1 / 100) / 10; else printf "%dk\n", $1 / 1000 }'; }

release="$(gh api "repos/$repo/releases/latest" --jq .tag_name)" || release=""
downloads="$(gh api "repos/$repo/releases" --paginate --jq '.[].assets[].download_count' | awk '{ all += $1 } END { if (NR) print all }')" || downloads=""
stars="$(gh api "repos/$repo" --jq .stargazers_count)" || stars=""
# The last run on main that came to an end. One that was called off says nothing.
build="$(gh api "repos/$repo/actions/workflows/ci.yml/runs?branch=main&event=push&status=completed&per_page=20" \
  --jq '[.workflow_runs[].conclusion | select(. == "success" or . == "failure")][0]')" || build=""

draw release "$release" 6d28d9
case "$build" in
  success) draw build passing brightgreen ;;
  failure) draw build failing red ;;
  *) draw build "" red ;;
esac
draw downloads "$(short <<< "$downloads")" 0369a1
draw stars "$(short <<< "$stars")" b45309 "&logo=github"
exit "$missed"
