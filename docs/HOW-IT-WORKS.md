# How Waveline works

One program in Rust, four times: as an app for Windows, for the Mac and for Linux, and compiled to WebAssembly as a page.

```
 the computer · one app · whatever is plugged in · a tab · the microphone · a file · a demo
                             │
                      studio/feel              levels, spectrum, wave, hits, beat
                             │
                       stage/frame             what a song is doing right now: hits, tension, drop, chapter
                             │
   scene → melt → trail → guest → bend → glow → finish → flash limiter → screen, second screen, clips
```

| Folder | |
| --- | --- |
| [`studio/`](../studio) | Everything about music that needs no computer to be tested: hearing, beat and tempo, reading a song ahead, the queue, the demos, the director that picks scenes, trips |
| [`stage/`](../stage) | Draws music as light on any OpenGL ES 3 or WebGL 2 context, and on the OpenGL of a Mac: scenes, skins, the melt between scenes and the flash limiter. It opens no window and makes no sound |
| [`app/src/`](../app/src) | Waveline itself, with its controls. What the app and the page share is directly in here |
| [`app/src/native/`](../app/src/native), [`app/src/web/`](../app/src/web) | What each of them does its own way: the window, the sound, files, clips |
| [`app/src/native/mac/`](../app/src/native/mac) | What only a Mac needs, kept apart from the Windows files: [On a Mac](#on-a-mac) |
| [`web/`](../web) | The page around it: HTML, styles, and `web/build`, which puts it all together |
| [`bench/`](../bench) | Films scenes, measures them and counts flashes, out of sight |

## Hearing

- **In the app** `native/ear.rs` reads along with the speakers or headphones in use, or with a single program such as Spotify, and follows when that changes. Whatever else is plugged in can be picked by hand, with every line it has: the way back from a mixer is often the fifth and sixth. Nothing it hears is ever played again or kept.
- **On the page** a shared tab or the whole computer comes from the browser’s own sharing window. Only the sound is used; the picture that comes with it is stopped at once.
- **Which song it is** the app learns from Windows’ media controls (`native/desk.rs`), so it works with every program that shows up next to the volume slider. A shared tab does not say what it plays.
- **What is felt** of all that is worked out in `studio/src/feel`, on the clock of the sound: two hundred steps a second, however fast the screen is. Four looks of different lengths tell when something happens and which pitch it was (`looks.rs`). `loud.rs` finds out how loud the song is meant to be, so a quiet one fills the stage as well, and whether it is music at all: a fan only stands there, a song moves. `strikes.rs` tells kicks, snares, hats, bass notes and the tune apart: 196 numbers say what just began and where, and a small table of weights says what that was. Nobody set these by hand. `bench -- teach` makes a thousand pieces on instruments set by dice, where every note is known, and works out the weights that tell them apart best; the ten kilobytes it writes are in `known.bin`. No recorded music is in them. `pulse.rs` weighs every tempo and every place in the beat against each other, so it knows a beat before it comes and keeps it when the drums leave.
- **Files and demos** are decoded in Rust as well. `studio/src/survey.rs` reads a song to its end while it plays and finds its drops, so the stage can climb, draw breath and break on the beat. On the page this happens in a worker (`web/work`), beside the picture.

## Drawing

- The stage works in colours brighter than white, which is what makes the glow. Black is really black.
- A scene is one file in `stage/src/scenes/` with its shaders in `stage/shaders/`, and never knows what else is drawn. A skin is a set of colours, a texture and a trail that any scene can wear.
- Shaders compile beside the drawing, and the next scene is prepared while the current one plays, so changing never freezes the picture.
- Heavy scenes draw fewer pixels when a graphics card cannot keep up (`studio/src/pace.rs`).
- The page opens with a picture of the planet (`web/page/planet-*.webp`) and the stage fades in over it, starting at the moment the picture was taken, so the change is not seen. It is a picture of the first screen, so further down it stays away until the program is there. A browser that draws without a graphics card keeps the picture until somebody presses something, because every picture it draws there holds up the whole page (`app/src/web/window.rs`), and the picture is moved instead of the camera. When the planet or the first place it is looked at from changes, take the three again with `bench planet --greeting --at 4`: `--from 0,.66,-1.45 --size 720x1560`, of which the top 1360 rows are kept, and `--from 0,.33,-.55` at 1706x960 and 2560x1440.
- On the page the camera flies to where the planet belongs. Every part of the start says where that is: with numbers (`data-view`, and `data-tall` for a tall window), or with an empty box (`.orb`) that the planet fills, so the stylesheet decides. `app/src/web/page.rs` works out the way there from how far somebody has scrolled, and `stage/src/camera.rs` flies it, the same on a fast screen as on a slow one. It flies for whoever asked for less motion too: their browser scrolls in steps, and the flight makes one soft way out of them.
- The window in the part about the app is empty as well: the planet in it is the one of the page. What lies over it are Waveline’s own controls, drawn without a window by `app/src/native/faces.rs`. After a change to them: `WAVELINE_TEST_PROFILE=<empty folder> cargo run -p waveline --features rehearsal --example faces -- <folder>`, once as it is and once with `440 420` for phones, and put them into `public/app/` as WebP.
- The guides, the blog and the page about what is counted are words in `web/words`, one file each: a few facts about it on top (`title`, `head`, `day`), then its parts. `web/build/src/words.rs` puts the same head, bar, planet and end around all of them and writes the lists, the site list and `llms.txt`, so a new guide or story is one new file. A story has a `day`, and a page built before that day holds nothing of it. `--day=2026-12-29` builds the page of that day, and `--words <folder>` makes only these pages again in a build that is there already.
- One story can be played with. `web/planet` is the planet alone, without the app around it, as a program of 0.3 MB that only this page loads. The page says where it hangs, which pitch is held and what is struck, and `Lesson` in `stage/src/song.rs` turns that into the same picture a song makes. It asks for a graphics card. Without one, or without the program, the page keeps its film and hides what could be pressed.
- The pictures of all this are taken by one command on Windows, out of sight: `cargo run --release -p page -- --pictures`, or only some with their names after it: `hero`, `skins`, `share`, `get-mac`, `pc-scenes`. `web/build/src/pictures.rs` says what the planet wears and hears in the films of the guides. `posters.rs` makes the rest: the windows of the app, with the controls from `app/src/native/faces.rs` laid over a planet and made-up devices in their lists, the page itself, and what stands on the README, from the pages in `web/pictures`. It counts flashes in every film and stops when a picture got heavier than `web/pictures/sizes.txt` allows.
- No picture of the README waits for anybody else, because GitHub gives up on one after a few seconds. The badges that never change are files in `docs/images/badges`. The four with a number are drawn once an hour by `.github/badges.sh` into the branch `badges`, and keep their last picture when GitHub or shields.io does not answer.
- The controls are drawn with [egui](https://github.com/emilk/egui). On the page they have a canvas of their own and are drawn only as often as there is time for. Every button there has an invisible twin in HTML (`web/mirror.rs`), so that Tab and screen readers find it.

## On a Mac

The same program, built for Apple silicon and for macOS 14.2 or newer.

- **Drawing.** A Mac has no OpenGL ES of its own, and two ways to draw what is written in it (`mac/draws.rs`). One is the Mac’s own OpenGL, the kind for desktops, which stops at 4.1. That has everything the stage uses, so `stage/src/gl.rs` changes one line of every shader as it is compiled: `#version 300 es` becomes `#version 410 core`. A Mac also has to be asked before a shader may choose how large its dots are, and makes its bright textures the older way. The other is Metal, Apple’s own graphics system, by way of ANGLE: two libraries that take OpenGL ES and turn it into Metal, the way a browser on a Mac draws its pages. There no line of a shader changes. Where the two libraries lie in the app, in `Contents/Frameworks`, and start, Metal draws. Anywhere else the Mac’s own OpenGL does. Nothing else differs: the scenes, the skins and the flash limiter are the same files, and `bench` draws the same pictures both ways (`--through`).
- **Why both.** Apple has called its OpenGL old since 2018 and still ships it. It is what every Mac has without anything being brought along, so it stays as the way that always works. Metal is what Apple looks after, but it means two libraries that have to be built, signed and kept up to date with every release. The stage stays written once, for OpenGL ES 3, whichever way a Mac draws it, and the window is written once too: what is in `mac/draws.rs` carries the names the window library gives these things.
- **Waiting for the screen.** The layer Metal draws on holds each picture back until the screen shows the next one. The Mac's own OpenGL is asked to do the same and, on a Mac with Apple's chips, does not: a MacBook Air with an M1 drew 103 pictures a second for a screen that shows 60. So `mac/draws.rs` has the Mac say when the screen begins a picture, and no picture is begun before that. A slow scene loses nothing by it, because a picture that took longer than that starts the next one at once. The calls for this are as old as that OpenGL and Apple has said they will go, so they are looked for by name when the app runs, and a Mac that no longer has them draws as before.
- **Hearing.** `mac/ear.rs` asks the Mac for a tap, which it has had since macOS 14.2: on everything that plays, or on one app alone. No driver is installed, and nobody else hears a difference. The Mac asks whoever sits at it the first time, for the sound only; the older way, ScreenCaptureKit, reaches back to macOS 13 but asks to record the screen as well, and macOS 15 keeps asking that again. The microphone and whatever else is plugged in are asked for only when somebody picks them. After a no, Waveline says so once and shows the way to System Settings (`mac/allow.rs`).
- **Which song it is** Spotify and Music say themselves, to every app that listens (`mac/desk.rs`), so nothing has to be allowed for it. When the player shows a Spotify song, Waveline sends its track or episode ID to Spotify for the cover. It accepts pictures only from Spotify’s image hosts and follows no redirects. Before Waveline first presses play or skip in one of them, the Mac asks.
- **The window** has the three lights of every Mac window instead of buttons of its own (`mac/window.rs`), and the menus are at the top of the screen with the shortcuts people know (`mac/clock.rs`). Songs opened from the Finder or dropped on the icon in the Dock arrive there too. What Mona Sans cannot write is written with the fonts the Mac itself would pick (`mac/letters.rs`).
- **The living wallpaper.** Every window of a Mac lies on a level, and the level of the desktop is in front of the wallpaper the Mac draws itself and behind the icons of the Finder. `mac/paper.rs` puts one window without a frame there for each screen, on every desktop; whatever is pressed is meant for the icons in front of it. The Mac says by itself whether anything of it can be seen, and where it can’t, nothing is drawn. Closing the window leaves the picture up; the icon in the Dock brings the window back.
- **The package** is made by `.github/bundle.sh`: `Waveline.app` in a disk image. Without a certificate from Apple it is signed for nobody in particular, and whoever downloads it has to allow it once in System Settings.

It is checked on GitHub’s Macs (`.github/workflows/mac.yml`, `mac-draws.yml`). `.github/looks.sh` starts the packed app with a script in place of a person and brings back what it showed and said; `.github/draws.sh` draws every scene, texture, trail and light and counts flashes. Those Macs work every dot out without a graphics card, so they show that it draws and hears, and never how fast.

## Flashing

`stage/src/limit.rs` looks at the finished picture, so it holds for every scene, skin and change, on a second screen and in clips. A large part of the picture may brighten three times in a second and a quarter; after that it waits. This lowers the risk for people with photosensitive epilepsy and does not remove it, so TV mode warns before its first use. Only the strobe switches the limit off, for one visit, after its own warning.

`bench --flash` counts flashes the way WCAG 2.3.1 does. Nothing new in the picture ships before it passes.

## Checks

| Command | Looks at |
| --- | --- |
| `cargo test -p studio -p stage -p page -p waveline` | everything that needs no screen |
| `cargo run -p page -- --check` | that the page opens in Chrome and draws; `CHROME` says where Chrome is |
| `cargo run --release -p bench -- planet` | pictures of a made-up song through one scene |
| `cargo run --release -p bench -- planet --speed --size 2560x1440` | what one picture costs the graphics card |
| `cargo run --release -p bench -- all --flash --skins worn` | flashes, in every scene and the skins it wears best |
| `cargo run --release -p bench -- planet --flash --greeting --fingers` | flashes, while somebody plays the planet on the start page as fast as they can |
| `cargo run --release -p bench -- planet --flash --greeting --lesson` | flashes, while somebody presses and scrolls everything in the story of how it hears |
| `cargo run --release -p bench -- torture --flash` | flashes, in pictures made to break the limiter |
| `cargo run --release -p bench -- hear --against bench/hearing.json` | how well the music is heard: kicks, snares, hats, notes, beats and tempo, quiet songs, rooms without music, and what it costs, beside the numbers written down last |
| `cargo run --release -p bench -- planet --plays house` | a scene that hears real sound: a piece from `bench/src/hear/sounds.rs`, a demo or a file. Goes with everything above |
| `bench/weigh.sh` | lines of code, and how large the app and the page are |
