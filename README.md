<p align="center"><img src="public/mark.svg" width="88" alt=""></p>
<h1 align="center">Waveline</h1>
<p align="center"><strong>See what you’re hearing.</strong><br>Waveline turns the music you are playing into light, for a dark room and a big screen.</p>
<p align="center">
  <a href="https://studio.saake.dev/waveline/"><strong>Open Waveline</strong></a> &nbsp;·&nbsp;
  <a href="https://github.com/saakedev/waveline/releases/latest/download/Waveline-Setup.exe"><strong>Download for Windows</strong></a> &nbsp;·&nbsp;
  <a href="docs/SCENES.md">Make a scene</a>
</p>
<p align="center"><a href="https://github.com/saakedev/waveline/actions/workflows/ci.yml"><img src="https://github.com/saakedev/waveline/actions/workflows/ci.yml/badge.svg" alt="CI"></a> <a href="https://github.com/saakedev/waveline/releases/latest"><img src="https://img.shields.io/github/v/release/saakedev/waveline" alt="Latest release"></a> <a href="LICENSE"><img src="https://img.shields.io/github/license/saakedev/waveline" alt="MIT License"></a></p>

![A planet of light melting into the next scene as the song breaks open](docs/images/hero.webp)

> [!WARNING]
> **Waveline moves fast and can flash.** It holds large flashes back in every scene, which lowers the risk for people with photosensitive epilepsy but does not remove it. The strobe is off until you switch it on.

## Play something

| | What it hears | What you do |
| --- | --- | --- |
| **[Windows app](https://github.com/saakedev/waveline/releases/latest)** | Everything the computer plays: Spotify, YouTube, games, all of it. It shows the song and its cover, and pause and next work. | Press **Listen to this computer** once. After that it listens whenever it opens. |
| **[In the browser](https://studio.saake.dev/waveline/)**, Chrome or Edge on a computer | One tab, or the whole computer | Press **Listen to a tab** and leave the sound switched on in the window that opens |
| **Any modern browser**, phones too | Your own files (MP3, WAV, FLAC, OGG, M4A), the microphone or the built-in demos | Open a file, or press **Play a demo** |

No account, no sign-up. The sound stays on your computer: nothing is uploaded, recorded or measured.

The app is not signed yet, so Windows may say it protected your PC. Press **More info**, then **Run anyway**, or [build it yourself](#build-it-yourself).

## What it does

- **21 scenes and 31 skins.** A planet that bursts, a cobra that strikes on the drop, a stair with no end, a skull you fall through. Each scene is built around one song’s worth of change, not a loop.
- **It knows the song.** Waveline finds the beat, the build-up and the parts of a song. With your own files it reads ahead, so the picture holds its breath before the drop.
- **TV mode.** Only the picture, over the whole screen, changing with the music. A second window can go on the TV while you keep the controls. Arrow keys work like a remote.
- **Take a trip.** 15, 30 or 60 minutes that start gently, go a long way out and bring you back.
- **Somebody may be standing there.** Only in the dark, and you can keep them out.
- **Clips.** Save fifteen seconds as a video. Music that isn’t yours is left out of the sound.

| | | |
| --- | --- | --- |
| ![Skull](docs/images/skull.webp) | ![Cobra](docs/images/cobra.webp) | ![Mushrooms](docs/images/mushrooms.webp) |
| ![Stairs](docs/images/stairs.webp) | ![Melt](docs/images/melt.webp) | ![Fever](docs/images/fever.webp) |

## Build it yourself

**The page** needs [Node.js](https://nodejs.org) 22 or newer.

```sh
git clone https://github.com/saakedev/waveline.git
cd waveline
npm install
npm run dev        # http://localhost:5188
npm run build      # plain static files in dist/, ready for any web host
```

**The Windows app** also needs [Rust](https://rustup.rs) and the Visual Studio C++ build tools.

```sh
npm run app        # opens it
npm run app:build  # makes the installer in desktop/target/release/bundle/nsis/
```

## How it is put together

| Folder | |
| --- | --- |
| [`core/`](core) | The sound engine: playback, live inputs, beat and tempo, the queue, tags and the demos, which are written as data and played by Web Audio. Plain JavaScript, no interface. |
| [`src/stage/`](src/stage) | The light engine on WebGL 2: scenes, skins, the melt between scenes and the flash limiter |
| [`src/tv/`](src/tv) | The director that picks scenes to suit the music, TV mode, trips and the second screen |
| [`src/ui/`](src/ui) | The interface, in React |
| [`desktop/`](desktop) | The Windows app, in Rust with [Tauri](https://tauri.app): hearing the computer, knowing the song, the window |
| [`tests/`](tests), [`tools/`](tools) | Checks, and the tools that film scenes and count flashes |

[How it works](docs/HOW-IT-WORKS.md) goes deeper. [Hosting](docs/HOSTING.md) says what a server has to allow.

## Take part

New scenes are the best thing you can bring: [Make a scene](docs/SCENES.md) explains what makes one good and gives you everything a song can tell it. For anything else, start with [CONTRIBUTING.md](CONTRIBUTING.md). Found something broken? [Open an issue](https://github.com/saakedev/waveline/issues/new/choose).

The app only hears the whole computer on Windows so far. Help with macOS and Linux is very welcome: it is one function in [`desktop/src/sound.rs`](desktop/src/sound.rs).

## About Spotify

You don’t need to log in to see Spotify’s music: the app hears it, and so does the page when you share its tab. The page also has a Spotify login that plays your playlists right there. It is limited to a few invited accounts, because Spotify only opens it to everybody after a review.

Waveline is not affiliated with Spotify, YouTube or anyone else named here.

## Licence

[MIT](LICENSE). The typeface is [Mona Sans](https://github.com/github/mona-sans), under the SIL Open Font License.
