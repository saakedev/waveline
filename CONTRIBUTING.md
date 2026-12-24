# Taking part in Waveline

Thank you for wanting to. Small fixes can go straight to a pull request. For something bigger, open an issue first, so that nobody builds a thing twice.

## Get going

Waveline is Rust, and so is everything that builds it. Install [Rust](https://rustup.rs); on Windows also the Visual Studio C++ build tools.

```sh
cargo run --release -p waveline            # the app
cargo run -p page -- --quick --serve       # the page, at http://localhost:5188
cargo test -p studio -p stage -p waveline  # everything that needs no screen
```

[How it works](docs/HOW-IT-WORKS.md) shows where everything lives and lists the checks.

## A new scene

Read [Make a scene](docs/SCENES.md). One file, one thing you can name, true black around it. Put a short recording with real music in the pull request: scenes are judged by watching them.

## Before you open a pull request

- The tests pass, and so do `cargo fmt --check` and `cargo clippy --all-targets`.
- You used it: in Chrome or Edge, and in the app if you changed that.
- **Anything new in the picture passes the flash test (`bench --flash`).** Never weaken the flash limiter, and never describe Waveline as safe for people with photosensitive epilepsy.
- The words in the interface stay short and plain.
- Nothing leaves the computer: no analytics, no trackers, no keys in the code.
