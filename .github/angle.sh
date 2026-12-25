#!/usr/bin/env bash
# Builds the two libraries a Mac draws Waveline through Metal with. They are ANGLE, which Chrome draws its pages
# through, built from its sources at one commit, with nothing in it but the way to Metal:
#   .github/angle.sh angle
# In `angle` it leaves libEGL.dylib and libGLESv2.dylib, each for Macs with Apple silicon and for Macs with an Intel
# chip in one file, and LICENSES.txt, which goes wherever they go. A second word does one part of it: `fetch` gets the
# sources, `arm64` or `x64` builds that half into a folder of that name, and `join` makes one of the two halves. Only a
# Mac can do this, and either kind of Mac builds both halves.
#
# The sources and the tools go into angle/sources, between 4 and 5 GB of them, and nowhere else. JOBS says how many
# files are compiled at a time; without it there are as many as the Mac has cores.
set -euo pipefail

# The ANGLE of Chrome 159: the head of its branch chromium/8154. A newer one is a new line here.
ANGLE=a7c669049dfa4981aa817c3132148d7e765645e2
# Google's tools that fetch it, as that ANGLE asks for them.
DEPOT_TOOLS=dcb7182a75ac8d151e6fafb9022f69dd8d443c22
google=https://chromium.googlesource.com

mkdir -p "$1"
out=$(cd "$1" && pwd)
what=${2:-all}
sources="$out/sources"
angle="$sources/angle"
jobs=${JOBS:-$(sysctl -n hw.ncpu)}

# One commit of a repository, without what came before it.
at() {
  git init -q "$1"
  git -C "$1" fetch -q --depth 1 "$2" "$3"
  git -C "$1" -c advice.detachedHead=false checkout -q FETCH_HEAD
  [ "$(git -C "$1" rev-parse HEAD)" = "$3" ] || { echo "$1 is not at $3"; exit 1; }
}

fetch() {
  [ ! -e "$sources/fetched" ] || return 0
  mkdir -p "$sources/home"
  at "$sources/depot_tools" "$google/chromium/tools/depot_tools.git" "$DEPOT_TOOLS"
  at "$angle" "$google/angle/angle.git" "$ANGLE"
  # What ANGLE is built from, as it lists it, without its largest tests and what only other ways to draw need.
  cat > "$angle/.gclient" << 'END'
solutions = [{
    "name": ".",
    "url": "https://chromium.googlesource.com/angle/angle.git",
    "deps_file": "DEPS",
    "managed": False,
    "custom_vars": {"checkout_angle_cl_deps": False, "checkout_angle_dawn_deps": False},
    "custom_deps": {"third_party/VK-GL-CTS/src": None, "third_party/SwiftShader": None},
}]
END
  # Google's tools keep what they download in the home folder and renew themselves. Here their home is in the
  # sources, and they stay as they are.
  (
    export HOME="$sources/home" PATH="$sources/depot_tools:$PATH" DEPOT_TOOLS_UPDATE=0 DEPOT_TOOLS_METRICS=0
    cd "$angle"
    gclient sync --no-history --nohooks
  )
  touch "$sources/fetched"
}

build() {
  chip=$1
  fetch
  cd "$angle"
  # Which Mac builds it, and with what.
  sw_vers
  uname -m
  xcodebuild -version || true
  xcrun --sdk macosx --show-sdk-version || true
  # ANGLE has a few shaders of its own. The usual build makes them ready with Apple's compiler for Metal shaders,
  # which is a download of its own since Xcode 26 and not on every Mac. Without it ANGLE makes them when it starts,
  # as it does on an iPhone, and that way every Mac builds the same libraries.
  shaders=src/libANGLE/renderer/metal/metal_backend.gni
  if ! grep -q 'angle_metal_toolchain_dir != "" || false' "$shaders"; then
    sed -i '' 's/(!is_ios && target_os == host_os)/false/' "$shaders"
    grep -q 'angle_metal_toolchain_dir != "" || false' "$shaders" || { echo "$shaders is not what it was"; exit 1; }
  fi
  # For people, without tests, and with no way to draw but Metal.
  how="is_debug=false symbol_level=0 target_cpu=\"$chip\" use_siso=false enable_rust=false enable_rust_cxx=false"
  how="$how treat_warnings_as_errors=false angle_build_tests=false build_angle_deqp_tests=false"
  how="$how angle_enable_gl=false angle_enable_vulkan=false angle_enable_null=false angle_enable_wgpu=false"
  how="$how angle_enable_swiftshader=false angle_build_vulkan_system_info=false angle_has_frame_capture=false"
  how="$how angle_has_rapidjson=false angle_enable_perfetto=false angle_has_histograms=false"
  how="$how angle_has_astc_encoder=false"
  # What the libraries say they are: this commit, on every Mac that builds them.
  export ANGLE_UPSTREAM_HASH=${ANGLE:0:12}
  (
    export HOME="$sources/home"
    buildtools/mac/gn gen "out/$chip" --args="$how"
    third_party/ninja/ninja -C "out/$chip" -j "$jobs" libEGL libGLESv2
  )
  mkdir -p "$out/$chip"
  for library in libEGL libGLESv2; do
    cp "out/$chip/$library.dylib" "$out/$chip/$library.dylib"
    # Without the names nobody calls, and under a name that does not say where it was built.
    strip -x "$out/$chip/$library.dylib"
    install_name_tool -id "@rpath/$library.dylib" "$out/$chip/$library.dylib"
  done
  licences "$chip" > "$out/$chip/LICENSES.txt"
  ls -l "$out/$chip"
}

# The licence of everything in the libraries: ANGLE's, and that of each thing of others that is compiled into them.
licences() {
  # Every folder of others that the compiler read from. Anything new there needs its licence added below.
  parts=$(third_party/ninja/ninja -C "out/$1" -t inputs libEGL libGLESv2)
  others=$({ echo "$parts"; third_party/ninja/ninja -C "out/$1" -t deps $(echo "$parts" | grep '\.o$'); } |
    grep -oE '\.\./\.\./[^ ]*third_party/[^/ ]+' | LC_ALL=C sort -u | tr '\n' ' ')
  known="../../src/common/third_party/xxhash ../../third_party/abseil-cpp ../../third_party/libc++ "
  known="$known../../third_party/libc++abi ../../third_party/llvm-build ../../third_party/llvm-libc "
  known="$known../../third_party/zlib "
  if [ "$others" != "$known" ]; then
    echo "The libraries are built from more than there are licences for: $others" >&2
    exit 1
  fi
  line="================================================================================"
  echo "libEGL.dylib and libGLESv2.dylib are ANGLE (https://chromium.googlesource.com/angle/angle) at commit"
  echo "$ANGLE, built to draw through Metal and nothing else. These are the licences of ANGLE and of"
  echo "everything by others that is compiled into them. Parts of ANGLE are taken from Chromium and one file from V8"
  echo "(Copyright 2020 the V8 project authors), on the terms of Chromium's licence."
  for one in \
    "ANGLE:LICENSE" \
    "Chromium, parts of which are in ANGLE and in zlib:buildtools/LICENSE" \
    "xxHash:src/common/third_party/xxhash/src/LICENSE" \
    "Abseil:third_party/abseil-cpp/LICENSE" \
    "zlib:third_party/zlib/LICENSE" \
    "libc++:third_party/libc++/src/LICENSE.TXT" \
    "libc++abi:third_party/libc++abi/src/LICENSE.TXT" \
    "llvm-libc, and what the compiler adds of LLVM's own:third_party/llvm-libc/src/LICENSE.TXT"; do
    printf '\n%s\n%s\n%s\n\n' "$line" "${one%%:*}" "$line"
    cat "${one#*:}"
  done
  # The descriptions of EGL and OpenGL ES that ANGLE is written to. Each says in itself whose it is and on what terms.
  printf '\n%s\n%s\n%s\n\n' "$line" "The Khronos Group's descriptions of EGL and OpenGL ES" "$line"
  whose='s/^\*\* \(Copyright .* The Khronos Group Inc\.\)$/\1/p'
  egl=$(sed -n "$whose" include/EGL/egl.h)
  gles=$(sed -n "$whose" include/GLES3/gl3.h)
  notice=$(awk '/^\/\*/ { on = 1; next } /^\*\// { exit } on { sub(/^\*\* ?/, ""); print }' include/KHR/khrplatform.h)
  if [ -z "$egl" ] || [ -z "$gles" ] || ! grep -q "SPDX-License-Identifier: Apache-2.0" include/EGL/egl.h ||
    ! grep -q "SPDX-License-Identifier: MIT" include/GLES3/gl3.h; then
    echo "Khronos' descriptions are not on the terms they were" >&2
    exit 1
  fi
  case $notice in
    *"The Khronos Group Inc."*"Permission is hereby granted"*) ;;
    *)
      echo "Khronos' notice is not where it was" >&2
      exit 1
      ;;
  esac
  echo "EGL: $egl"
  echo "On the terms of the Apache License, Version 2.0, which is above, with Abseil."
  echo
  echo "OpenGL ES: $gles"
  echo "On the terms of the MIT licence:"
  echo
  cat << 'END'
Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
END
  echo
  echo "KHR/khrplatform.h, which both of them build on:"
  echo
  echo "$notice"
}

join() {
  cmp "$out/arm64/LICENSES.txt" "$out/x64/LICENSES.txt"
  cp "$out/arm64/LICENSES.txt" "$out/LICENSES.txt"
  for library in libEGL libGLESv2; do
    lipo -create -output "$out/$library.dylib" "$out/arm64/$library.dylib" "$out/x64/$library.dylib"
    # Signed for nobody in particular, which is the least a Mac with Apple silicon asks for before it loads it.
    codesign --force --sign - "$out/$library.dylib"
    codesign --verify --strict --verbose=2 "$out/$library.dylib"
    # Which chips it is for, the oldest macOS each half says it loads on, and what it needs from the Mac.
    lipo -archs "$out/$library.dylib"
    otool -arch all -l "$out/$library.dylib" | grep -E "architecture|^ +(minos|sdk) "
    otool -arch all -L "$out/$library.dylib"
    chips=$(lipo -archs "$out/$library.dylib" | tr ' ' '\n' | sort | tr '\n' ' ')
    [ "$chips" = "arm64 x86_64 " ] || { echo "$library is not for both chips"; exit 1; }
    # Waveline is for macOS 14.2 and newer, so the libraries may not ask for more.
    for oldest in $(otool -arch all -l "$out/$library.dylib" | awk '$1 == "minos" { print $2 }'); do
      newer=$(printf '%s\n' "$oldest" 14.2 | sort -t. -k1,1n -k2,2n | tail -1)
      [ "$newer" = 14.2 ] || { echo "$library asks for macOS $oldest"; exit 1; }
    done
    # Nothing but what every Mac has, no OpenGL, and no word of where it was built.
    for need in $(otool -arch all -L "$out/$library.dylib" | awk '/^\t/ { print $1 }' | sort -u); do
      case $need in
        *OpenGL*)
          echo "$library still draws with OpenGL"
          exit 1
          ;;
        "@rpath/$library.dylib" | /usr/lib/* | /System/Library/Frameworks/*) ;;
        *)
          echo "$library needs $need, which a Mac may not have"
          exit 1
          ;;
      esac
    done
  done
  ls -l "$out"/*.dylib "$out/LICENSES.txt"
}

case $what in
  fetch) fetch ;;
  arm64 | x64) build "$what" ;;
  join) join ;;
  all)
    build arm64
    build x64
    join
    ;;
  *)
    echo "There is no $what."
    exit 1
    ;;
esac
