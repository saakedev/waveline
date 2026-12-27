//! Draws the controls over nothing, for the page and the guides to lay over a planet. No window opens:
//!   WAVELINE_TEST_PROFILE=<empty folder> cargo run -p waveline --features rehearsal --example faces -- <folder> [width] [height]
//! With `guides` behind the folder it draws what the guides show, which `page --pictures` does by itself.
use std::path::PathBuf;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut words: Vec<String> = std::env::args().skip(1).collect();
    let guide = words.iter().position(|word| word == "guides").map(|at| words.remove(at)).is_some();
    let mut words = words.into_iter();
    let folder = PathBuf::from(words.next().ok_or("where to?")?);
    let mut size = |usual: f32| words.next().map_or(Ok(usual), |word| word.parse());
    waveline_app::native::faces::draw(&folder, guide, [size(960.0)?, size(620.0)?], [360.0, 240.0], 2.0)
}
