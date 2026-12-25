# How Waveline works

One program in Rust, twice: as an app for Windows, and compiled to WebAssembly as a page.

```
 the computer · one app · whatever is plugged in · a tab · the microphone · a file · a demo
                             │
                      studio/hearing           levels, spectrum, wave, beat
                             │
                       stage/frame             what a song is doing right now: hits, tension, drop, chapter
                             │
   scene → melt → trail → guest → bend → glow → finish → flash limiter → screen, second screen, clips
```

| Folder | |
| --- | --- |
| [`studio/`](../studio) | Everything about music that needs no computer to be tested: hearing, beat and tempo, reading a song ahead, the queue, the demos, the director that picks scenes, trips |
| [`stage/`](../stage) | Draws music as light on any OpenGL ES 3 or WebGL 2 context: scenes, skins, the melt between scenes and the flash limiter. It opens no window and makes no sound |
| [`app/src/`](../app/src) | Waveline itself, with its controls. What the app and the page share is directly in here |
| [`app/src/native/`](../app/src/native), [`app/src/web/`](../app/src/web) | What each of them does its own way: the window, the sound, files, clips |
| [`web/`](../web) | The page around it: HTML, styles, and `web/build`, which puts it all together |
| [`bench/`](../bench) | Films scenes, measures them and counts flashes, out of sight |

## Hearing

- **In the app** `native/ear.rs` reads along with the speakers or headphones in use, or with a single program such as Spotify, and follows when that changes. Whatever else is plugged in can be picked by hand, with every line it has: the way back from a mixer is often the fifth and sixth. Nothing it hears is ever played again or kept.
- **On the page** a shared tab or the whole computer comes from the browser’s own sharing window. Only the sound is used; the picture that comes with it is stopped at once.
- **Which song it is** the app learns from Windows’ media controls (`native/desk.rs`), so it works with every program that shows up next to the volume slider. A shared tab does not say what it plays.
- **Files and demos** are decoded in Rust as well. `studio/src/survey.rs` reads a song to its end while it plays and finds its drops, so the stage can climb, draw breath and break on the beat. On the page this happens in a worker (`web/work`), beside the picture.

## Drawing

- The stage works in colours brighter than white, which is what makes the glow. Black is really black.
- A scene is one file in `stage/src/scenes/` with its shaders in `stage/shaders/`, and never knows what else is drawn. A skin is a set of colours, a texture and a trail that any scene can wear.
- Shaders compile beside the drawing, and the next scene is prepared while the current one plays, so changing never freezes the picture.
- Heavy scenes draw fewer pixels when a graphics card cannot keep up (`studio/src/pace.rs`).
- The page opens with a picture of the planet (`web/page/planet-*.webp`) and the stage fades in over it, starting at the moment the picture was taken, so the change is not seen. Until the program is there, `web/page/start.js` says which part of the page is being read, so the picture lies where the planet will. A browser that draws without a graphics card keeps the picture until somebody presses something, because every picture it draws there holds up the whole page (`app/src/web/window.rs`). When the planet changes its look, take the three again with `bench planet --greeting --at 4` at 720x1560, 1706x960 and 2560x1440, and keep the top 1154 rows of the first and the left 1387 and 2080 columns of the others.
- The controls are drawn with [egui](https://github.com/emilk/egui). On the page they have a canvas of their own and are drawn only as often as there is time for. Every button there has an invisible twin in HTML (`web/mirror.rs`), so that Tab and screen readers find it.

## Flashing

`stage/src/limit.rs` looks at the finished picture, so it holds for every scene, skin and change, on a second screen and in clips. A large part of the picture may brighten three times in a second and a quarter; after that it waits. This lowers the risk for people with photosensitive epilepsy and does not remove it, so TV mode warns before its first use. Only the strobe switches the limit off, for one visit, after its own warning.

`bench --flash` counts flashes the way WCAG 2.3.1 does. Nothing new in the picture ships before it passes.

## Checks

| Command | Looks at |
| --- | --- |
| `cargo test -p studio -p stage -p waveline` | everything that needs no screen |
| `cargo run -p page -- --check` | that the page opens in Chrome and draws; `CHROME` says where Chrome is |
| `cargo run --release -p bench -- planet` | pictures of a made-up song through one scene |
| `cargo run --release -p bench -- planet --speed --size 2560x1440` | what one picture costs the graphics card |
| `cargo run --release -p bench -- all --flash --skins worn` | flashes, in every scene and the skins it wears best |
| `cargo run --release -p bench -- planet --flash --greeting --fingers` | flashes, while somebody plays the planet on the start page as fast as they can |
| `cargo run --release -p bench -- torture --flash` | flashes, in pictures made to break the limiter |
