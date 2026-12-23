# Making a scene for Waveline

Waveline turns music into light on true black. People put it on a big TV in a dark room, turn the music up, and nobody touches it for an hour. **Planet** (`src/stage/scenes/planet.ts`) is the bar: one strange, clear thing you recognise from across the room, that could only be doing this because of this song. Tidy and tasteful is not enough. Be bold: trippy, hypnotic, or properly eerie.

## What makes one good enough

- **One thing you can name.** A stranger says what it is, or is unsettled that they can't. No generic bars, rings, grids of cubes, starfields, or plain tunnels.
- **True black around it.** At least half the picture is black most of the time. Never a grey fog, never a lit-up background.
- **Depth.** Something near and out of focus, something sharp, something lost in the dark. Shape by light, not outlines.
- **It never looks like a loop.** Mix slow movements whose lengths don't divide each other, and move along `travel`, not `time`.
- **The music is unmistakable.** A kick visibly does something to the *shape*, not just the brightness. Different pitches move different parts. Still music, still picture.
- **It knows the song.** `tension` holds its breath through a build-up. `drop` breaks something open. Every `chapter` changes the character: another form, another angle, another behaviour. Not another colour.
- **Never flash the whole picture.** Get intensity from motion, depth and colour. Bright things are small, or swell slowly.
- **Colour comes from `hue()`.** Never fixed colours: people choose the light. Low notes near `hue(0.)`, high near `hue(1.)`.

## What made the good ones good

Watch these files; each found one idea that scares or hypnotises: `strings.ts` (a face and hands press through a wall of strings; when it withdraws only its eyes stay), `cobra.ts` (it strikes the lens on the drop, and the place changes while its mouth covers the screen), `skull.ts` (you fall through the socket and land among fourteen singing heads), `fever.ts` (the world burns away along ragged edges, then another seeps in), `lure.ts` (the pretty light is bait), `bloom.ts` (every stalk ends in an eye, and the drop opens them all).

- **Something happens to the viewer**, not just in front of them. It comes at them, passes over them, swallows them, notices them.
- **What happens leaves a mark.** After the drop the place is different and stays so until the next part: broken pieces, more of them, another side of it, another scale. Never the same thing again a bit brighter.
- **A clean circle in the middle, rays from the centre, or a mirrored pair always look like an old music player.** Tear the edge, move it off centre, give each one its own timing.
- **Hits move things, they do not light them.** The app holds back anything that brightens over and over, and that looks dull. Keep the light nearly steady and throw the shape about.
- **Black in the middle of the action** is stronger than light everywhere: a hole, a throat, a gap with two eyes in it.

## How one is built

One TypeScript file in `src/stage/scenes/`, shaped like `planet.ts` (points), `skull.ts` (grains that find a solid shape, break apart and come home), or `fever.ts` (a full-screen shader: `make(null, FRAG)` with `in vec2 uv`, then `full()`). Import only `COMMON` from `../glsl` and the types from `../engine`, add no packages and load no pictures.

To put it in the picker, add a line to `src/stage/scenes/index.ts` and draw its small picture with `node tests/thumbs.cjs <scene>`.

`Kit` (see `src/stage/engine.ts`): `make(vert|null, frag)` gives `{ use(), dispose() }`; `use()` selects the program, fills in everything below and returns setters for your own uniforms (`set.name(value)`, textures `set.name(texture, unit)` with units 0 to 5). `full()` draws the screen, `add()` turns on additive light, `solid()` turns it off. `pair(w, h)` is two float pictures that take turns (`read`, `write`, `swap()`) for feedback and simulations; `target(w, h)` is one. `bind()` draws into one; `canvas()` goes back to the scene. Dispose of what you make. `frame` has the same numbers in TypeScript, and `frame.dt` for simulations (it can be 0: then draw without moving on).

In GLSL, after `${COMMON}` (all of it works in vertex shaders too):

| | |
| --- | --- |
| `heard(band, age)` | `vec2`: x how loud a pitch is, y how far it stands out right now. `band` 0 low to 1 high, `age` seconds ago, up to 4. **y is what reads as "played".** |
| `shape(x, side)` | the sound wave itself, -1 to 1; side 0 left, 1 right |
| `kick`, `hits` | the kick, and `vec3` low, mid, high hits, 0 to 1, fast |
| `bass mid treble level energy calm centre` | slower levels, 0 to 1 |
| `cue` | glides to the next whole number every bar |
| `tension`, `drop`, `chapter`, `travel` | the song's story, described in `src/stage/frame.ts` |
| `rest` | 1 when nothing plays; the scene then breathes quietly, slightly up and to the right so words fit bottom left |
| `time size unit` | seconds, pixels, and the scale for line widths (1 at 900 px high) |
| `hue(band) noise(vec2) fbm(vec2) hash(vec2) hash1(float) turn(angle)` | helpers |

Output is linear light and may go above 1: small spots at 2 to 6 bloom beautifully. Areas should stay under about 0.6. Tone mapping, bloom, grain and the flash guard come after you. Keep GLSL loops bounded and constant; avoid `textureGrad`, `dFdx` in loops, and anything that needs an extension.

Speed: under 4 ms a frame at 1920x1080 on a good graphics card. Raymarching: 60 steps or fewer, with early exit.

It must look right in a tall phone picture as well (`size.x < size.y`).

## Check it

```sh
node tools/bench.mjs src/stage/scenes/yours.ts
```

This needs Google Chrome and no server. It plays a made-up song in about four seconds, without a sound: sparse opening, groove at 8 s, build-up 20 to 28 s, drop at 28 s. It saves twelve pictures on one sheet and prints numbers. **Open the sheet and look at it**, then change the scene, and again. Expect ten or more rounds; the first version is never good. `--full` makes bigger pictures, `--size 540x960` is a phone, `--size 1920x1080 --speed` measures speed, and `--light club` tries other colours.

Rough targets: brightness 0.02 to 0.16 in every part, `kickMovesPicture` over 1.25, `biggestBrightnessRiseIn200ms` under 0.1, movement clearly different between opening, build-up and drop, no `glErrors`. Good numbers don't make a good picture.

Then watch it move. `node tools/film.mjs <song> --scenes yours` films it with real music (needs ffmpeg), and `node tools/flash.mjs <film>` counts its flashes. A scene ships when it passes, and when you would leave it on for an hour.
