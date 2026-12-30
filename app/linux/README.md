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
- When Waveline plays a local file, use your keyboard’s media keys or your desktop’s player controls (MPRIS). When you listen to another app, it keeps those controls.
- Open another song from your file manager to play it in the same window. On Wayland you can also drop files on the window.
- Full screen and a second screen keep the display awake on desktops that support `org.freedesktop.ScreenSaver`.
- Settings use `$XDG_CONFIG_HOME/saake.dev/Waveline`, falling back to `~/.config/saake.dev/Waveline`.

Not on Linux yet: listening to one app alone, the living wallpaper, the icon beside the clock, clips, glowing keyboards, and starting with the computer. Visual effects can flash. Strobe is off by default.

## Updates

The package manager owns the `.deb` installation. Install newer packages through it. The original v1.6 downloads require a manual upgrade.

New portable archives include a hidden `.waveline-portable` file. Keep it beside `waveline` in a folder under your home directory that only you can write to. With **Settings → Update by itself** on (the default), Waveline checks GitHub after 20 seconds and then every 12 hours while open. If the computer is offline, Waveline tries again after 5 minutes, then 10, then 20, doubling the wait up to 12 hours. **Check now** runs the check immediately. This needs `/usr/bin/curl`.

Waveline checks GitHub’s SHA-256 digests and the release’s `SHA256SUMS`. It replaces only the executable, and only for a newer stable portable release. Music keeps playing. The new version runs the next time you open the app. If the new version fails to start, close Waveline and run these commands in its folder to stop further updates and restore the previous version.

```sh
mv .waveline-portable .waveline-portable.disabled
mv -f waveline.previous waveline
```

## Build it

With Rust, a C compiler and pkg-config: `cargo run --release -p waveline`. `.github/pack-linux.sh out` makes both downloads.

## What was tried

The Ubuntu checks use X11, a virtual sound server and software rendering. A separate KDE Plasma 6 session on Wayland with PipeWire covered media keys, dropping songs, minimizing the window, opening a second file and restarting the sound server. GNOME, physical microphones and most graphics cards remain untested.
