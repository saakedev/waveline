<a href="https://wavelineapp.com/"><img src="docs/images/hero.webp" width="100%" alt="Waveline: see what you’re hearing. A planet of light moves with a song and changes from fire to acid, gold, northern lights, water and ghosts."></a>

<h1 align="center">Waveline</h1>

<p align="center">
  <a href="https://github.com/saakedev/waveline/releases/latest/download/Waveline-Setup.exe"><img src="docs/images/download.png" height="52" alt="Download for Windows"></a>&nbsp;
  <a href="https://wavelineapp.com/"><img src="docs/images/try.png" height="52" alt="Try it in your browser"></a>
</p>

<p align="center">
  A music visualizer for Windows and the Mac with <b>native Spotify support</b>. Press play and watch it turn into light.<br>
  YouTube, games, a turntable, everything. Free, no account, and the sound never leaves your computer.<br>
  <b>Two seconds to try:</b> open <a href="https://wavelineapp.com/">wavelineapp.com</a> and touch the planet.
</p>

<p align="center">
  <a href="https://github.com/saakedev/waveline/stargazers"><img src="https://img.shields.io/github/stars/saakedev/waveline?style=flat&color=fff8ee&labelColor=181615" alt="Stars"></a>
  <a href="https://github.com/saakedev/waveline/releases/latest"><img src="https://img.shields.io/github/v/release/saakedev/waveline?style=flat&color=fff8ee&labelColor=181615" alt="Latest version"></a>
  <a href="https://github.com/saakedev/waveline/actions/workflows/ci.yml"><img src="https://github.com/saakedev/waveline/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <a href="LICENSE"><img src="https://img.shields.io/github/license/saakedev/waveline?style=flat&color=fff8ee&labelColor=181615" alt="MIT licence"></a>
</p>

> [!WARNING]
> **Waveline moves fast and can flash.** It holds large flashes back in every scene, which lowers the risk for people with photosensitive epilepsy but does not remove it. The strobe is off until you switch it on.

## One planet, 31 skins

It is made of seventy thousand grains, and every ring of it is a pitch. Bass shoves the bottom out, voices ripple through the middle, bright sounds throw sparks off the top. Then you dress it.

| ![Bare](docs/images/bare.webp) | ![Temple](docs/images/temple.webp) | ![Northern sky](docs/images/north.webp) |
| :---: | :---: | :---: |
| Bare | Temple | Northern sky |
| ![Black pool](docs/images/pool.webp) | ![Wormhole](docs/images/wormhole.webp) | ![Oil slick](docs/images/slick.webp) |
| Black pool | Wormhole | Oil slick |

None of them right? Mix your own from 14 lights, 7 trails and 20 textures, or let the cover of the song pick the colours.

## Feeling spooky?

There is a switch for that. The colours drain, things start to follow you, and once in a while somebody is standing in the picture. Leave it off and nobody comes.

| ![Haunted](docs/images/haunted.webp) | ![Bloodbath](docs/images/bloodbath.webp) | ![Stairs](docs/images/stairs.webp) |
| :---: | :---: | :---: |
| Haunted | Bloodbath | Stairs |

## Does it work with…

| | |
| --- | --- |
| **Spotify** | Yes. The app hears it by itself, with the name of the song. In the browser, share its tab |
| **YouTube, SoundCloud, Apple Music, games** | Yes. The app hears whatever your computer plays, or just the one app you pick |
| **rekordbox** and other DJ software | It should, while it plays through Windows’ own sound. With ASIO, or a controller that keeps the sound to itself, pick what your mixer sends back in. I haven’t tried it on real decks yet: [tell me how it goes](https://github.com/saakedev/waveline/issues/new/choose) |
| **A turntable, a guitar, a synth** | Yes. Plug it in, press <kbd>O</kbd> and pick it |
| **A Mac** | Yes, with [the app for the Mac](#on-a-mac). Or [in the browser](https://wavelineapp.com/), where Chrome can share a tab |
| **A phone** | [In the browser](https://wavelineapp.com/), with a song of yours or the microphone |

## Get the app

The page is for trying it. The app is the real thing.

| | In the browser | The app for Windows |
| --- | --- | --- |
| **Spotify** | Share its tab, again every time | Native. Press play, and only Spotify gets in, with the name of the song |
| **Everything else** | Your own songs, a tab or the microphone | Whatever your PC plays, one app alone, or anything you plug in |
| **Starts** | When you open the page | By itself, with Windows, if you like |
| **On your desktop** | | A living wallpaper, and a small player that floats on top |
| **Saves** | The next 15 seconds | Also the 30 seconds that just happened. Press <kbd>B</kbd> once to switch it on, and again whenever something looked great |
| **When you walk away** | | Your music gets the whole screen |
| **Keyboard and mouse** | | Glow along, through Windows, Razer Synapse or [OpenRGB](https://openrgb.org) |

[Download it](https://github.com/saakedev/waveline/releases/latest/download/Waveline-Setup.exe), open it, play something. That is all.

The app is not signed yet, so Windows may say it protected your PC. Press **More info**, then **Run anyway**. Everything it does is in this repository, and every release comes with a checksum. It keeps itself up to date from the releases here, never during a song, and you can switch that off. [What changed](CHANGELOG.md) says what every version brought.

### On a Mac

Waveline for the Mac is new. It needs a Mac with Apple silicon, which is an M1 or anything newer, and macOS 14.2 or newer. So far it has run on one M1 and on GitHub's Macs, not yet with a real Spotify and not yet with a second screen.

Get `Waveline.dmg` from [the latest release](https://github.com/saakedev/waveline/releases/latest), open it and drag Waveline into Applications.

It is not signed with Apple yet, so the Mac refuses to open it the first time. Open **System Settings**, go to **Privacy & Security**, scroll down to **Security** and press **Open Anyway** next to Waveline. Then confirm with your password or Touch ID. That is how Apple describes it; I have not watched it happen on a downloaded copy yet, so [tell me](https://github.com/saakedev/waveline/issues/new/choose) if it goes another way. After that it opens like any other app.

The first time you press **Listen to this Mac**, the Mac asks whether Waveline may record the sound of the computer. That is how it hears Spotify, YouTube and everything else, and nothing of it leaves the Mac. It asks for the microphone only when you pick the microphone.

| | The app for the Mac |
| --- | --- |
| **There** | Every scene and skin. Whatever the Mac plays, or Spotify alone, with the name and cover of the song. Your own songs. The living wallpaper behind your icons, on every screen. The small player, a second screen and the TV |
| **Not there yet** | Starting with the Mac. Updating itself: a new version is a new download. Saving clips and the last 30 seconds. Taking the screen when you walk away. Glowing keyboards. The cover of a song from Apple Music |

### Get started

- [Use Waveline with Spotify](https://wavelineapp.com/spotify-visualizer.html): pick **Only Spotify** on Windows, or share the Web Player tab.
- [Visualize music in your browser](https://wavelineapp.com/visualize-music-online.html): try a song, a YouTube tab or the microphone.
- [Set up a music-reactive wallpaper](https://wavelineapp.com/music-wallpaper-windows.html): put the planet behind your Windows desktop icons.
- [Follow YouTube or YouTube Music](https://wavelineapp.com/youtube-music-visualizer.html): share the tab in Chrome or Edge, or let the app listen to your browser.
- [Put it on a TV or a projector](https://wavelineapp.com/music-visualizer-for-tv.html): a second window with only the picture, and TV mode.
- [Let it follow a record player](https://wavelineapp.com/music-visualizer-for-record-player.html): the microphone with no cables, or the turntable plugged into the PC.
- [All guides](https://wavelineapp.com/guides.html), among them a comparison with other free visualizers and the way back to the old Media Player visualizations.

## It listens to the song

Waveline finds the beat, the tempo, the build-up and the parts of a song, live. It holds its breath before the drop and breaks something open when it lands. Give it your own files and it reads ahead, so it knows the drop is coming before you do.

Put it on the TV with <kbd>M</kbd> and use the arrow keys as a remote. Or take a trip: 15, 30 or 60 minutes that start gently, go a long way out and bring you back.

## Build it yourself

It is all [Rust](https://rustup.rs), the app and the page alike. On Windows you also need the Visual Studio C++ build tools, on a Mac the command line tools of Xcode.

```sh
git clone https://github.com/saakedev/waveline.git
cd waveline
cargo run --release -p waveline        # the app
cargo run -p page -- --serve            # the page, at http://localhost:5188
```

| Folder | |
| --- | --- |
| [`studio/`](studio) | The ears: beat, tempo, the parts of a song, and the director that picks what fits |
| [`stage/`](stage) | The light: scenes, skins and the flash limiter, on OpenGL or WebGL 2 |
| [`app/`](app) | Waveline itself, and what the app and the page each do their own way |
| [`web/`](web) | The page, and the tool that puts it together |
| [`bench/`](bench) | Films scenes, measures them and counts flashes |

[How it works](docs/HOW-IT-WORKS.md) goes deeper, and [Hosting](docs/HOSTING.md) says what a server has to allow.

## Make it better

- **Make a scene.** The best thing you can bring. [Here is how](docs/SCENES.md).
- **Bring it to Linux.** Hearing the whole computer works on Windows and on a Mac so far. It is one file for each: [`app/src/native/ear.rs`](app/src/native/ear.rs) and [`app/src/native/mac/ear.rs`](app/src/native/mac/ear.rs).
- **Found something broken?** [Tell me](https://github.com/saakedev/waveline/issues/new/choose).

If you like what Waveline does with your music, use **Star** at the top of this repository to save it for later.

## Small print

Waveline is not affiliated with Spotify, YouTube or anyone else named here. The page also has a Spotify login for a few invited accounts, because Spotify only opens it to everybody after a review. You don’t need it: share the tab or use the app.

[MIT](LICENSE). [What others made](THIRD-PARTY.md) keeps its own licence. The typeface is [Mona Sans](https://github.com/github/mona-sans), under the SIL Open Font License.

<p align="center"><a href="https://saake.dev/"><img src="docs/images/saake.svg" height="40" alt="Made with care by Saake"></a></p>
