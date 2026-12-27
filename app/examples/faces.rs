//! Draws the controls over nothing, for the page to lay over its planet. No window opens:
//!   WAVELINE_TEST_PROFILE=<empty folder> cargo run -p waveline --features rehearsal --example faces -- <folder> [width] [height]
use std::path::PathBuf;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut words = std::env::args().skip(1);
    let folder = PathBuf::from(words.next().ok_or("where to?")?);
    let mut size = |usual: f32| words.next().map_or(Ok(usual), |word| word.parse());
    waveline_app::native::faces::draw(&folder, [size(960.0)?, size(620.0)?], [360.0, 240.0], 2.0)
}
