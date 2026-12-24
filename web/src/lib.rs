//! Waveline as a page.

use wasm_bindgen::prelude::*;

/// Opens Waveline on this page. `work` is the address of the script that opens the copy beside it.
#[wasm_bindgen]
pub fn start(work: String) -> Result<(), JsValue> {
    waveline_app::web::start(work)
}
