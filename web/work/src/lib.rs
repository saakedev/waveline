//! What Waveline does beside the page, so that the picture never waits for it: opening songs, making the demos, and
//! reading whole songs ahead. It draws nothing, and the page asks for it only when there is a song to open.

use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub fn work() {
    waveline_app::web::work();
}
