#!/usr/bin/env bash
# What a Linux of GitHub's still needs before Waveline can be opened on it and looked at.
set -euo pipefail
sudo apt-get update -qq
sudo apt-get install -y -qq --no-install-recommends xvfb pulseaudio pulseaudio-utils imagemagick desktop-file-utils \
  libegl1 libgles2 libgl1-mesa-dri libpulse0 libxkbcommon0 libxkbcommon-x11-0 libx11-xcb1 libxcursor1 libxi6 libxrandr2 > /dev/null
