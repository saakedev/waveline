<a href="https://wavelineapp.com/">
  <picture>
    <source media="(max-width: 600px)" srcset="docs/images/cover-mobile.jpg">
    <img src="docs/images/cover.jpg" width="100%" alt="Waveline. See what you’re hearing. Try the music visualizer in your browser.">
  </picture>
</a>
<br>

<p align="center">
  <strong>A free music visualizer for Windows, Mac and the web.</strong><br>
  Play Spotify, share a YouTube tab or open a song. Your audio stays on your device.
</p>

<p align="center">
  <a href="https://github.com/saakedev/waveline/releases/latest/download/Waveline-Setup.exe"><img src="docs/images/windows.svg" height="44" alt="Download for Windows"></a>
  <a href="https://github.com/saakedev/waveline/releases/latest/download/Waveline.dmg"><img src="docs/images/mac.svg" height="44" alt="Download for macOS"></a>
  <a href="https://wavelineapp.com/"><img src="docs/images/browser.svg" height="44" alt="Try Waveline in your browser"></a>
</p>

<p align="center">
  <a href="https://github.com/saakedev/waveline/releases/latest">Releases</a> ·
  <a href="docs/VERIFY.md">Verify files</a> ·
  <a href="https://wavelineapp.com/guides.html">Guides</a>
</p>

**v1.5 checks** · Microsoft Defender reported no threats in either download. The Windows app is unsigned and the Mac app isn’t notarized. [Scan details and SHA-256 hashes](docs/VERIFY.md).

> **Flashing visuals** · The strobe is off by default. Other effects can still flash.

## Try it with a song you know

- **Spotify or a game** · In the app, pick **Only Spotify** for music or listen to the whole computer for game audio. You can also [share a browser tab with audio](https://wavelineapp.com/spotify-visualizer.html) in Chrome or Edge.
- **A song on your phone** · Open [wavelineapp.com](https://wavelineapp.com/) and pick a file. No account needed.
- **A guitar or turntable** · Press <kbd>O</kbd> in the app and select your audio input. [Connect a record player](https://wavelineapp.com/music-visualizer-for-record-player.html).

## Five scenes, 31 skins

In **Planet**, the bass pushes the bottom ring out. Voices move the middle. The highest notes scatter the grains at the top. Switch scenes during the same chorus and watch what changes.

<p align="center">
  <img src="public/scenes/crowd.webp" width="32%" alt="Crowd, silhouettes reaching into amber spotlights">
  <img src="public/scenes/strings.webp" width="32%" alt="Strings, faces traced in fine purple threads">
  <img src="public/scenes/stairs.webp" width="32%" alt="Stairs, a twisting staircase lit in deep red">
</p>

Try **Crowd** for a live set, **Strings** for a slow vocal or **Stairs** for a steady beat. **Melt** turns a face into ripples of colour.

<details>
<summary><strong>See six skins on Planet</strong></summary>

| Bare | Northern sky | Temple |
| :---: | :---: | :---: |
| ![Amber rings on black](docs/images/bare.webp) | ![Waves of turquoise and green](docs/images/north.webp) | ![Gold petals folding into a tunnel](docs/images/temple.webp) |
| **Black pool** | **Oil slick** | **Wormhole** |
| ![A sphere of blue water](docs/images/pool.webp) | ![Speckled streaks of violet and green](docs/images/slick.webp) | ![Spirals of pink light](docs/images/wormhole.webp) |

Build your own look with 14 lights, 7 trails and 20 textures. Turn on **Spooky** for the haunted variations.

</details>

## Which version should I use?

| | Windows | Mac | Browser |
| --- | --- | --- | --- |
| Audio | PC or app | Mac or app | Tab |
| Spotify | App | App | Web tab |
| Wallpaper | Yes | Yes | No |
| Clips | 15 s or 30 s | No | 15 s |
| RGB | Yes | No | No |
| Updates | Auto | Manual | Reload |

All three play files and accept a microphone. The desktop apps also include a floating player. Windows can sync supported keyboards and mice to the music.

Clips keep audio from song files you open. Clips of another app or tab are silent.

### On Windows

[Download the installer](https://github.com/saakedev/waveline/releases/latest/download/Waveline-Setup.exe) for Windows 11. [Check the file](docs/VERIFY.md#windows) before opening it. You can turn off automatic updates in Settings.

Try [music-reactive wallpaper](https://wavelineapp.com/music-wallpaper-windows.html), or press <kbd>B</kbd> once to start keeping the last 30 seconds and again to save a clip.

### On a Mac

[Download the disk image](https://github.com/saakedev/waveline/releases/latest/download/Waveline.dmg) for macOS 14.2 or newer. Tested on Apple silicon. [Check the file](docs/VERIFY.md#mac), open it and drag Waveline into Applications. If macOS blocks it, you can [use the browser version](https://wavelineapp.com/) instead.

Choose **Listen to this Mac** to let Waveline hear system audio. Microphone access is separate. The Mac app can request cover art from Spotify using the current track ID. [What connects to the internet](SECURITY.md).

### In a browser

[Open the visualizer](https://wavelineapp.com/) and touch the planet to try the demo. For a second display, press <kbd>M</kbd> to open TV mode. [Set up a TV or projector](https://wavelineapp.com/music-visualizer-for-tv.html).

## Build it yourself

Install [Rust](https://rustup.rs/). Use the Visual Studio C++ build tools on Windows or Xcode command line tools on Mac.

```sh
git clone https://github.com/saakedev/waveline.git
cd waveline
cargo run --release -p waveline
```

To run the website instead, use `cargo run -p page -- --quick --serve` and open <http://localhost:5188>.

[How it works](docs/HOW-IT-WORKS.md) · [Make a scene](docs/SCENES.md) · [Host the web version](docs/HOSTING.md) · [Contribute](CONTRIBUTING.md)

## Help keep Waveline going

**Star the repo** to find it again. If something breaks, [report a problem](https://github.com/saakedev/waveline/issues/new/choose) with your OS, audio source and the scene you were using. [Report security issues privately](SECURITY.md#report-a-security-issue).

[MIT license](LICENSE) · [Third-party credits](THIRD-PARTY.md) · [Made by Saake](https://saake.dev/)

Waveline is an independent project. Spotify and YouTube are trademarks of their respective owners.
