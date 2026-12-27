# Taking part in Waveline

Thank you for wanting to. Small fixes can go straight to a pull request. For something bigger, open an issue first, so that nobody builds a thing twice.

## Get going

Waveline is Rust, and so is everything that builds it. Install [Rust](https://rustup.rs); on Windows also the Visual Studio C++ build tools.

```sh
cargo run --release -p waveline            # the app
cargo run -p page -- --quick --serve       # the page, at http://localhost:5188
cargo test -p studio -p stage -p page -p waveline  # everything that needs no screen
```

[How it works](docs/HOW-IT-WORKS.md) shows where everything lives and lists the checks.

## Where things live

| You want to change | Look in |
| --- | --- |
| How music is heard: loudness, pitches, drums, beat | `studio/src/feel/` |
| What a moment means: what stands out, tension, drops | `stage/src/sense.rs`, `ear.rs`, `story.rs` |
| The numbers every scene reads | `stage/src/frame.rs`, and for shaders `stage/shaders/common.glsl` |
| One scene, or a new one | `stage/src/scenes/NAME.rs` and `stage/shaders/NAME*`; [Make a scene](docs/SCENES.md) |
| Skins, textures, trails, colours | `stage/src/skins.rs`, `textures.rs`, `trails.rs`, `lights.rs` |
| The flash limiter | `stage/src/limit.rs`. Never weaker |
| Buttons, panels and words, everywhere | `app/src/ui/` |
| The window, sound, files, clips of the app | `app/src/native/`, with `mac/` and `linux/` for what only they need |
| The same for the page | `app/src/web/` |
| The page around it | `web/page/`, `public/` |
| The guides and the blog | `web/words/` |
| Which scene comes when, the queue, the demos | `studio/src/show.rs`, `director.rs`, `queue.rs`, `demo/` |
| Releases | [RELEASING.md](RELEASING.md) |

`studio` and `stage` know nothing about a computer, so the app and the page share them. Put a change there whenever it fits.

## Prove it

| What you touched | Run |
| --- | --- |
| Anything | `cargo fmt`, `cargo test -p studio -p stage` |
| Hearing | `cargo run --release -p bench -- hear --against bench/hearing.json`. Choose between two ways with `--dice 120`, and look at `--held` once, at the end |
| What a drum or a note sounds like (`studio/src/feel/strikes.rs`) | `cargo run --release -p bench -- teach` works its table out anew, in about seven minutes |
| Anything in the picture | `cargo run --release -p bench -- SCENE --flash --skins worn`, and look at `bench -- SCENE --out folder/name` yourself |
| Speed | `bench -- SCENE --speed --size 2560x1440` |
| Size | `bench/weigh.sh` |

GitHub checks every pull request on Windows and Linux and opens the page, in about two minutes: push early and let it. `gh pr checks`, and `gh run view RUN --log-failed` when it is red. Macs are few there, so a Mac tries it after it is merged. If you changed `app/src/native/mac/`, ask for one before: `gh workflow run ci.yml --ref my-branch`.

## How a pull request looks here

- One purpose. A clean-up changes nothing anybody notices, and a change of behaviour cleans nothing up.
- A title that says what is different, in plain words: “Hear a kick the same on every screen”.
- What changes, then how you checked it, with numbers before and after. A picture or a film for anything that can be seen.
- Comments say why, not what. Names are words. No package without a licence that goes with MIT and a line in `THIRD-PARTY.md`.
- Merged with “rebase”, so every commit builds and says one thing.

## A new scene

Read [Make a scene](docs/SCENES.md). One file, one thing you can name, true black around it. Put a short recording with real music in the pull request: scenes are judged by watching them.

## Before you open a pull request

- The tests pass, and so do `cargo fmt --check` and `cargo clippy --all-targets`.
- You used it: in Chrome or Edge, and in the app if you changed that.
- **Anything new in the picture passes the flash test (`bench --flash`).** Never weaken the flash limiter, and never describe Waveline as safe for people with photosensitive epilepsy.
- The words in the interface stay short and plain.
- Nothing leaves the computer: no analytics, no trackers, no keys in the code.
- Merging publishes nothing, and only the maintainer publishes, because the app updates itself: [Making a release](RELEASING.md).
