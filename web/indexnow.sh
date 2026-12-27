#!/usr/bin/env bash
# Tells Bing, Yandex and the other search engines behind IndexNow that pages are new or have changed, so they come and
# read them sooner. Google takes no part in it and reads the site list instead.
#   web/indexnow.sh                 every address in the site list that is online
#   web/indexnow.sh ADDRESS...      only these
#   web/indexnow.sh --show          says what it would send, and sends nothing
# Run it after the pages are online, never before: they fetch the key file from the site to see that it is ours.
set -euo pipefail
cd "$(dirname "$0")/.."

host=wavelineapp.com
show=
if [ "${1:-}" = --show ]; then show=yes; shift; fi

# The key is the one text file in public/ that holds nothing but its own name.
key=
for file in public/*.txt; do
  name=$(basename "$file" .txt)
  if [ "$(cat "$file")" = "$name" ]; then key=$name; fi
done
[ -n "$key" ] || { echo "There is no key file in public/."; exit 1; }

pages=("$@")
if [ ${#pages[@]} -eq 0 ]; then
  while read -r page; do pages+=("$page"); done < <(curl -fsS "https://$host/sitemap.xml" | grep -o '<loc>[^<]*' | cut -c6-)
  [ ${#pages[@]} -gt 0 ] || { echo "https://$host/sitemap.xml could not be read."; exit 1; }
fi
list=$(printf '"%s",' "${pages[@]}")
body="{\"host\":\"$host\",\"key\":\"$key\",\"keyLocation\":\"https://$host/$key.txt\",\"urlList\":[${list%,}]}"

if [ -n "$show" ]; then echo "$body"; exit; fi

said=$(curl -sS -o /dev/null -w '%{http_code}' -X POST https://api.indexnow.org/indexnow -H 'Content-Type: application/json; charset=utf-8' --data "$body")
case $said in
  200 | 202) echo "Taken: ${#pages[@]} addresses." ;;
  403) echo "They could not read https://$host/$key.txt. Publish first." && exit 1 ;;
  422) echo "One of the addresses is not on $host." && exit 1 ;;
  429) echo "Too often. Try again later." && exit 1 ;;
  *) echo "They answered $said." && exit 1 ;;
esac
