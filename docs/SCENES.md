# Making a scene for Waveline

Waveline turns music into light on true black. People put it on a big TV in a dark room, turn the music up, and nobody touches it for an hour. **Planet** (`stage/src/scenes/planet.rs`) is the bar: one strange, clear thing you recognise from across the room, that could only be doing this because of this song. Tidy and tasteful is not enough. Be bold: trippy, hypnotic, or properly eerie.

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

Watch these files; each found one idea that scares or hypnotises: `planet.rs` (every circle of latitude is a pitch, so you see the song in its shape, and `stage/src/body.rs` gives it weight: a kick runs round it as a wave, a drop throws it on another orbit), `crowd.rs` (you stand in the middle of a room that gets low, leaves you alone on an empty floor and then closes over your head), `strings.rs` (a face and hands press through a wall of strings; when it withdraws only its eyes stay), `melt.rs` (a face made of moving lines that sings along), `stairs.rs` (a stair with no end, and you are not alone on it).

- **Something happens to the viewer**, not just in front of them. It comes at them, passes over them, swallows them, notices them.
- **What happens leaves a mark.** After the drop the place is different and stays so until the next part: broken pieces, more of them, another side of it, another scale. Never the same thing again a bit brighter.
- **A clean circle in the middle, rays from the centre, or a mirrored pair always look like an old music player.** Tear the edge, move it off centre, give each one its own timing.
- **Hits move things, they do not light them.** The app holds back anything that brightens over and over, and that looks dull. Keep the light nearly steady and throw the shape about.
- **Black in the middle of the action** is stronger than light everywhere: a hole, a throat, a gap with two eyes in it.

## How one is built

One Rust file in `stage/src/scenes/` and its shaders in `stage/shaders/`, shaped like `planet.rs` (points), `strings.rs` (threads) or `melt.rs` (one shader over the whole picture). Add no packages and load no pictures.

```rust
//! What it is, in a sentence.

use crate::gl::Program;
use crate::{Kit, Scene};

struct Yours {
    picture: Program,
}

pub fn make(kit: &Kit) -> Box<dyn Scene> {
    Box::new(Yours { picture: Program::new(&kit.gl, None, shader!("yours.frag")) })
}

impl Scene for Yours {
    fn draw(&mut self, kit: &Kit) {
        kit.select(&self.picture).f("mine", kit.frame.tension);
        kit.full();
    }
}
```

`stage/shaders/yours.frag` starts like this, and `uv` runs from 0 to 1:

```glsl
#version 300 es
precision highp float;
in vec2 uv; out vec4 color;

//: common

uniform float mine;
void main() { color = vec4(hue(uv.x) * heard(uv.x, uv.y * 4.).y, 1.); }
```

To put it in the picker, add `mod yours;` and an entry to `stage/src/scenes/mod.rs`, and a small picture of it to `public/scenes/`.

`Kit` (see `stage/src/engine.rs`): `select(&program)` picks a shader, tells it everything below and returns it, so that you can add your own numbers: `.f()`, `.v2()`, `.v3()`, `.v4()`, lists with `.list1()` to `.list4()`, and `.texture(name, texture, unit)` with units 0 to 5. `full()` covers the picture, `points(count)` draws dots that find their place from `gl_VertexID`, `add()` turns on additive light and `solid()` turns it off. `pair(w, h)` is two pictures that take turns (`read`, `write`, `swap`) for feedback and simulations; `target(w, h)` is one. `bind()` draws into one; `kit.canvas()` goes back to the scene. `kit.frame` has the same numbers in Rust, and `dt` for simulations (it can be 0: then draw without moving on).

In GLSL, after `//: common` (all of it works in vertex shaders too):

| | |
| --- | --- |
| `heard(band, age)` | `vec2`: x how loud a pitch is, y how far it stands out right now. `band` 0 low to 1 high, `age` seconds ago, up to 4. **y is what reads as "played".** |
| `shape(x, side)` | the sound wave itself, -1 to 1; side 0 left, 1 right |
| `kick`, `hits` | the kick, and `vec3` low, mid, high hits, 0 to 1, fast |
| `bass mid treble level energy calm centre` | slower levels, 0 to 1 |
| `cue` | glides to the next whole number every bar |
| `tension`, `drop`, `chapter`, `travel` | the song's story, described in `stage/src/frame.rs` |
| `rest` | 1 when nothing plays; the scene then breathes quietly, slightly up and to the right so words fit bottom left |
| `time size unit` | seconds, pixels, and the scale for line widths (1 at 900 px high) |
| `hue(band) noise(vec2) fbm(vec2) hash(vec2) hash1(float) turn(angle)` | helpers |

Output is linear light and may go above 1: small spots at 2 to 6 bloom beautifully. Areas should stay under about 0.6. Tone mapping, bloom, grain and the flash guard come after you. Keep GLSL loops bounded and constant; avoid `textureGrad`, `dFdx` in loops, and anything that needs an extension.

Speed: under 4 ms a frame at 1920x1080 on a good graphics card. Raymarching: 60 steps or fewer, with early exit.

It must look right in a tall phone picture as well (`size.x < size.y`).

## Check it

```sh
cargo run --release -p bench -- yours --out yours
```

It plays a made-up song through the scene without a window or a sound: sparse opening, groove at 8 s, build-up from 20 s, drop at 28 s. It saves twelve pictures of it. **Open them and look**, then change the scene, and again. Expect ten or more rounds; the first version is never good. `--at 27.6,28.15` picks other moments, `--size 540x960` is a phone, `--light club` tries other colours, and `--size 1920x1080 --speed` measures speed.

Then watch it move, with music you know: `cargo run --release -p waveline`. And count its flashes, in its own light and in the skins it wears:

```sh
cargo run --release -p bench -- yours --flash --skins worn --intensity 1
```

A scene ships when it passes, and when you would leave it on for an hour.
