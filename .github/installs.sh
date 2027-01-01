#!/usr/bin/env bash
# Puts Waveline on this computer, lets newer ones move in and takes it off again, all for real:
#   .github/installs.sh Waveline-Setup.exe
set -euo pipefail
[ "${GITHUB_ACTIONS:-}" = true ] || { echo "Only for a computer that is thrown away afterwards."; exit 1; }

setup=$(realpath "$1")
home="$(cygpath "$LOCALAPPDATA")/Programs/Waveline"
app="$home/Waveline.exe"
key='HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\Waveline'

soon() { for _ in $(seq 40); do "$@" > /dev/null 2>&1 && return; sleep 0.5; done; echo "never happened: $*"; ls -la "$home" || true; exit 1; }
gone() { [ ! -e "$1" ]; }
end() { taskkill //F //IM Waveline.exe > /dev/null 2>&1 || true; sleep 1; }
# A newer one that was downloaded: what makes it different, and the sum it should have.
wait_with() {
  mkdir -p "$home/newer"
  cp "$setup" "$home/newer/Waveline-Setup.exe"
  printf '%s' "$1" >> "$home/newer/Waveline-Setup.exe"
  cp "$home/newer/Waveline-Setup.exe" newer.exe
  printf '999.0.0 %s' "${2:-$(sha256sum newer.exe | cut -d' ' -f1)}" > "$home/newer/ready"
}

echo "It moves in, over the first Waveline for Windows"
mkdir -p "$home/resources" "$home/locales"
touch "$home/resources/app.asar" "$home/ffmpeg.dll" "$home/Uninstall.exe" "$home/mine.txt"
"$setup"
soon cmp "$setup" "$app"
soon gone "$home/resources"
gone "$home/ffmpeg.dll"
[ -e "$home/mine.txt" ]
soon reg query "$key" //v DisplayVersion
end

echo "It moves in silently and stays closed"
"$setup" --silent
cmp "$setup" "$app"
sleep 3
if [ -n "$(tasklist | grep -i '^Waveline.exe' || true)" ]; then echo "it is open"; exit 1; fi

echo "A newer one that is not what it should be stays out"
wait_with bad 0000
"$app" & sleep 5
cmp "$setup" "$app"
end

echo "A newer one moves in when Waveline is opened"
wait_with one
"$app" & soon cmp newer.exe "$app"
end

echo "A newer one moves in when Waveline is closed, and does not open it again"
wait_with two
"$home/newer/Waveline-Setup.exe" --renew rest
soon cmp newer.exe "$app"
if [ -n "$(tasklist | grep -i '^Waveline.exe' || true)" ]; then echo "it is open"; exit 1; fi

echo "It moves out"
"$app" --uninstall
soon gone "$app"
if reg query "$key" > /dev/null 2>&1; then echo "Windows still lists it"; exit 1; fi
[ -e "$home/mine.txt" ]
echo "All of it works."
