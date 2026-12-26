# Waveline on Linux

For 64-bit PCs. The two downloads hold the same program. `Requirements.txt` says which glibc it needs at least.

## Install or run

On a compatible Ubuntu or Debian system, install the local `.deb` with your package manager and open Waveline from the applications menu. You can also run `waveline` in a terminal. Remove it with `sudo apt remove waveline`.

For the portable archive, extract the `.tar.gz` and run `./waveline` from the extracted folder. Drop a song on the window or pass an audio path as an argument. No administrator privileges are needed to use the archive.

Use a Wayland or X11 desktop with OpenGL ES 3 capable graphics. Local audio playback needs the PulseAudio client libraries. Live input also needs `pactl` and `parec` from your distribution’s PulseAudio tools. A PipeWire system can supply the audio server via PipeWire-Pulse. Keep your existing audio server. A desktop file picker may need the desktop portal for your environment.

## Use it

- Choose **Listen to this computer** to show the sound on your default output. This can include notifications and calls.
- Press **O** for output and input choices. Microphone use is a separate choice. If system sound is unavailable the app does not substitute a microphone.
- Open a local audio file or try the built-in demo. Optional `playerctl` supplies title information and controls for compatible MPRIS players. It does not isolate one app’s audio.
- Settings use `$XDG_CONFIG_HOME/saake.dev/Waveline`, falling back to `~/.config/saake.dev/Waveline`.

Not on Linux yet: listening to one app alone, the living wallpaper, the icon beside the clock, clips, glowing keyboards, starting with the computer and updating itself. Visual effects can flash. Strobe is off by default.

## Build it

With Rust, a C compiler and pkg-config: `cargo run --release -p waveline`. `.github/pack-linux.sh out` makes both downloads.

## What was tried

It is opened on Ubuntu by GitHub's computers with every change: on a screen and with a sound server made for the test, without a graphics card. It has not been tried with real speakers, a real microphone, Wayland or the many graphics cards there are.
