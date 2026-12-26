#!/usr/bin/env bash
# A release from beginning to end, in three commands. RELEASING.md says when to use them.
#   .github/release.sh version 1.6.0   writes the new version down, on a branch with a pull request
#   .github/release.sh draft           builds and tries it for Windows, the Mac and Linux, and lays out a draft
#   .github/release.sh publish         hands the draft to everybody. This cannot be taken back.
set -euo pipefail
cd "$(dirname "$0")/.."
page=saakedev/waveline

# What is on main at GitHub is what gets built, whatever this folder is at.
name_on_main() {
  git fetch -q origin main
  local version
  version=$(git show origin/main:Cargo.toml | sed -n 's/^version = "\(.*\)"/\1/p' | head -1)
  echo "${version%.0}"
}
newest_run() { gh run list -R "$page" --workflow release.yml --branch main --event workflow_dispatch --limit 1 --json databaseId --jq '.[0].databaseId // 0'; }

case "${1:-}" in
  version)
    new=${2:?Which version? For example 1.6.0}
    [[ $new =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || { echo "A version has three numbers: 1.6.0"; exit 1; }
    [ -z "$(git status --porcelain)" ] || { echo "There are changes that belong to nothing yet."; exit 1; }
    git fetch -q origin main
    git switch -q -c "release-$new" origin/main
    sed -i.old "1,/^version = /s/^version = .*/version = \"$new\"/" Cargo.toml && rm Cargo.toml.old
    title=$(.github/version.sh --title) || { git switch -q - && git branch -q -D "release-$new"; exit 1; }
    cargo update --workspace --offline --quiet
    git commit -q -am "Version $new"
    git push -q -u origin "release-$new"
    gh pr create -R "$page" --base main --head "release-$new" --title "Version $new" --body "$title. Merging this publishes nothing: \`.github/release.sh draft\` comes next."
    ;;
  draft)
    name=$(name_on_main)
    before=$(newest_run)
    gh workflow run release.yml -R "$page" --ref main -f draft=true
    run=$before
    for _ in $(seq 30); do
      sleep 3
      run=$(newest_run)
      [ "$run" = "$before" ] || break
    done
    [ "$run" != "$before" ] || { echo "GitHub did not start it: gh run list -R $page --workflow release.yml"; exit 1; }
    echo "https://github.com/$page/actions/runs/$run"
    gh run watch "$run" -R "$page" --exit-status --interval 60 > /dev/null || { echo "It did not work: gh run view $run -R $page --log-failed"; exit 1; }
    gh release view "v$name" -R "$page" --json name,isDraft,url,assets --jq '"\(.name)\ndraft: \(.isDraft)\n\(.url)\n" + ([.assets[] | "\(.name)  \(.size)"] | join("\n"))'
    ;;
  publish)
    name=$(name_on_main)
    [ "$(gh release view "v$name" -R "$page" --json isDraft --jq .isDraft)" = true ] || { echo "There is no draft of $name."; exit 1; }
    read -r -p "Every Waveline for Windows takes $name by itself within a day. Type $name to go on: " said
    [ "$said" = "$name" ] || { echo "Nothing happened."; exit 1; }
    gh release edit "v$name" -R "$page" --draft=false --latest
    # The way the app finds it.
    curl -sI "https://github.com/$page/releases/latest" | grep -i "^location:"
    ;;
  *)
    sed -n '2,5s/^# //p' "$0"
    exit 1
    ;;
esac
