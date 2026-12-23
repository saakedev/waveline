# How Waveline works

```
 a tab · the computer · the microphone · a file · a demo
                       │
                core/audio.js          levels, spectrum, wave, beat
                       │
              src/stage/frame.ts       what a song is doing right now: hits, tension, drop, chapter
                       │
   scene → melt → trail → guest → bend → glow → finish → flash limiter → screen, second screen, clips
```

## Hearing

- **A shared tab or the whole computer** comes from the browser’s own sharing window. Only the sound is used; the picture that comes with it is stopped at once.
- **In the Windows app** `desktop/src/sound.rs` reads along with the speakers or headphones in use (WASAPI loopback), follows when that changes, and hands pieces of sound to the page. `src/pipe.worklet.js` turns them back into a flow. Neither is ever connected to the speakers: they are where the sound comes from.
- **Which song it is** comes from Windows’ media controls (`desktop/src/playing.rs`), so it works with every app that shows up next to the volume slider. A shared tab does not say what it plays.
- **Files and demos** are played by `core/player.js`. While one plays, `src/stage/ahead.ts` reads it to the end and finds its drops, so the stage can climb, draw breath and break on the beat.

## Drawing

- The stage works in colours brighter than white, which is what makes the glow. Black is really black.
- A scene is one file in `src/stage/scenes/` and never knows what else is drawn. A skin is a set of colours, a texture and a trail that any scene can wear.
- Shaders compile beside the drawing, and the next scene is prepared while the current one plays, so changing never freezes the picture.
- Heavy scenes draw fewer pixels when a graphics card cannot keep up (`core/visual/pace.js`).

## Flashing

`src/stage/limit.ts` looks at the finished picture, so it holds for every scene, skin and change, on a second screen and in clips. A large part of the picture may brighten three times in a second and a quarter; after that it waits. This lowers the risk for people with photosensitive epilepsy and does not remove it, so TV mode warns before its first use. Only the strobe switches the limit off, for one visit, after its own warning.

`tools/flash.mjs` counts the flashes in a film the way WCAG 2.3.1 does. Nothing new in the picture ships before it passes.

## The app and the page

The app opens its own copy of the page and no website. The page gets one object from it, `wavelineApp` (`desktop/src/bridge.js`, `src/desk.ts`): what is playing, that app’s buttons, the sound, and the window’s three buttons. It can reach nothing else on the computer.

## Checks

`npm test` runs the tests that need no browser. The ones below drive Google Chrome, muted, against `npm run dev`, or any address in `ORIGIN`.

| Command | Looks at |
| --- | --- |
| `node tests/start.cjs` | that the page opens, draws and plays |
| `node tests/controls.cjs [spotify\|free\|tab\|songs\|tv\|trip\|skins]` | volume, queue, TV mode, trips, skins, and Spotify against a stand-in |
| `node tests/paths.cjs [ways\|files\|sizes]` | cancelled and silent shares, files, queue, keyboard, small screens |
| `node tests/tab.cjs` | listening to a real second tab, and the clip it saves |
| `node tests/clip.cjs` | a clip with sound |
| `node tests/smooth.cjs`, `open.cjs`, `two.cjs` | freezes, how long a scene takes to open, and hours with a second screen |
| `node tests/native.cjs` | the Spotify login and player against a stand-in |
| `node tests/app.cjs`, `app-real.cjs` | the built Windows app, first with stand-ins, then with a real song from another program |
| `node tools/bench.mjs <scene.ts> --speed --size 2560x1440` | what one picture costs the graphics card |
| `node tools/film.mjs <song> --scenes planet,fever` | films scenes with a song (needs ffmpeg) |
| `node tools/flash.mjs film.mp4` | counts the flashes in it |
