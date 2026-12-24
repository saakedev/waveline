<p align="center"><img src="public/mark.svg" width="88" alt=""></p>
<h1 align="center">Waveline</h1>
<p align="center"><strong>See what you’re hearing.</strong><br>Waveline turns the music you are playing into light, for a dark room and a big screen.</p>
<p align="center">
  <a href="https://studio.saake.dev/waveline/"><strong>Open Waveline</strong></a> &nbsp;·&nbsp;
  <a href="https://github.com/saakedev/waveline/releases/latest/download/Waveline-Setup.exe"><strong>Get the app for Windows</strong></a> &nbsp;·&nbsp;
  <a href="docs/SCENES.md">Make a scene</a>
</p>
<p align="center"><a href="https://github.com/saakedev/waveline/actions/workflows/ci.yml"><img src="https://github.com/saakedev/waveline/actions/workflows/ci.yml/badge.svg" alt="CI"></a> <a href="LICENSE"><img src="https://img.shields.io/github/license/saakedev/waveline" alt="MIT License"></a></p>

![A planet of light melting into the next scene as the song breaks open](docs/images/hero.webp)

> [!WARNING]
> **Waveline moves fast and can flash.** It holds large flashes back in every scene, which lowers the risk for people with photosensitive epilepsy but does not remove it. The strobe is off until you switch it on.

## Play something

| | What it hears | What you do |
| --- | --- | --- |
| **[The app for Windows](https://github.com/saakedev/waveline/releases/latest)** | Everything the computer plays, or only one app, such as Spotify | Open it and play something |
| **[In the browser](https://studio.saake.dev/waveline/)**, Chrome or Edge on a computer | One tab, or the whole computer | Press **Listen to a tab** and leave the sound switched on in the window that opens |
| **Any modern browser**, phones too | Your own files, the microphone or the built-in demos | Open a file, or press **Play a demo** |

No account, no sign-up. The sound stays on your computer: nothing is uploaded or measured. The app asks GitHub twice a day whether there is a newer version, and you can switch that off.

The app is new and not signed yet, so Windows may say it protected your PC. **More info**, then **Run anyway** opens it.

## What it does

- **21 scenes and 31 skins.** A planet that bursts, a cobra that strikes on the drop, a stair with no end, a skull you fall through. Each scene is built around one song’s worth of change, not a loop.
- **It knows the song.** Waveline finds the beat, the build-up and the parts of a song. With your own files it reads ahead, so the picture holds its breath before the drop.
- **TV mode.** Only the picture, over the whole screen, changing with the music. A second window can go on the TV while you keep the controls. Arrow keys work like a remote.
- **Take a trip.** 15, 30 or 60 minutes that start gently, go a long way out and bring you back.
- **Somebody may be standing there.** Only in the dark, and you can keep them out.
- **Clips.** Save fifteen seconds as a video, wide or tall. Music that isn’t yours is left out of the sound.

The app for Windows also does this, all of it off until you switch it on:

- **Living wallpaper.** The picture moves behind your desktop icons, and rests under windows and games.
- **The screen while you’re away.** When music plays and nobody touches anything, it fills the screen. Move the mouse and everything is as you left it.
- **The last 30 seconds.** Something looked great? Press **B**, or **Ctrl Alt B** in any app, and it is a video.
- **Small player.** Press **W**. It stays on top of everything, wherever you put it.
- **Keyboard and mouse lights.** They follow the scene, through Windows Dynamic Lighting, Razer Synapse or [OpenRGB](https://openrgb.org).
- **Next to the clock.** It can start with Windows and stay there. **Ctrl Alt W** opens and hides it.

| | | |
| --- | --- | --- |
| ![Skull](docs/images/skull.webp) | ![Cobra](docs/images/cobra.webp) | ![Mushrooms](docs/images/mushrooms.webp) |
| ![Stairs](docs/images/stairs.webp) | ![Melt](docs/images/melt.webp) | ![Fever](docs/images/fever.webp) |

## Build it yourself

Waveline is written in [Rust](https://rustup.rs), the app and the page alike. On Windows you also need the Visual Studio C++ build tools.

```sh
git clone https://github.com/saakedev/waveline.git
cd waveline
cargo run --release -p waveline        # the app
cargo run -p page -- --serve            # the page, at http://localhost:5188 and as static files in dist/
```

## How it is put together

| Folder | |
| --- | --- |
| [`studio/`](studio) | The ears: beat, tempo and the parts of a song, the queue, the demos, and the director that picks scenes to suit the music |
| [`stage/`](stage) | The light: scenes, skins, the melt between scenes and the flash limiter, on OpenGL or WebGL 2 |
| [`app/`](app) | Waveline itself: the controls, and what the app and the page each do their own way |
| [`web/`](web) | The page, and the tool that puts it together |
| [`bench/`](bench) | Films scenes, measures them and counts flashes |

[How it works](docs/HOW-IT-WORKS.md) goes deeper. [Hosting](docs/HOSTING.md) says what a server has to allow.

## Take part

New scenes are the best thing you can bring: [Make a scene](docs/SCENES.md) explains what makes one good and gives you everything a song can tell it. For anything else, start with [CONTRIBUTING.md](CONTRIBUTING.md). Found something broken? [Open an issue](https://github.com/saakedev/waveline/issues/new/choose).

The app only hears the whole computer on Windows so far. Help with macOS and Linux is very welcome: it is one file, [`app/src/native/ear.rs`](app/src/native/ear.rs).

## About Spotify

You don’t need to log in to see Spotify’s music: play it in a tab and share that tab. The page also has a Spotify login that plays your playlists right there. It is limited to a few invited accounts, because Spotify only opens it to everybody after a review.

Waveline is not affiliated with Spotify, YouTube or anyone else named here.

## Licence

[MIT](LICENSE). [What others made](THIRD-PARTY.md) keeps its own licence. The typeface is [Mona Sans](https://github.com/github/mona-sans), under the SIL Open Font License.
