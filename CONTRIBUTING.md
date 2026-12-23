# Taking part in Waveline

Thank you for wanting to. Small fixes can go straight to a pull request. For something bigger, open an issue first, so that nobody builds a thing twice.

## Get going

```sh
npm install
npm run dev     # http://localhost:5188
npm test        # needs no browser
```

`npm run app` opens the Windows app; it needs [Rust](https://rustup.rs) and the Visual Studio C++ build tools. [How it works](docs/HOW-IT-WORKS.md) shows where everything lives and lists the checks.

## A new scene

Read [Make a scene](docs/SCENES.md). One file, one thing you can name, true black around it. Put a short recording with real music in the pull request: scenes are judged by watching them.

## Before you open a pull request

- `npm run build` and `npm test` pass. For the app also `cargo fmt --check` and `cargo clippy` in `desktop/`.
- You used it: in Chrome or Edge, and in the app if you changed that.
- **Anything new in the picture passes `tools/flash.mjs`.** Never weaken the flash limiter, and never describe Waveline as safe for people with photosensitive epilepsy.
- The words in the interface stay short and plain.
- Nothing leaves the computer: no analytics, no trackers, no keys in the code.
