//! Waveline as a page.

use wasm_bindgen::prelude::*;

/// Opens Waveline on this page. `work` is the address of the script that opens the copy beside it.
#[wasm_bindgen]
pub fn start(work: String) -> Result<(), JsValue> {
    waveline_app::web::start(work)
}

/// For a page that leads with the planet: where it is looked at from.
#[wasm_bindgen]
pub fn look(x: f64, y: f64, near: f64) {
    waveline_app::lead::change(|lead| lead.view = [x, y, near]);
}

/// Which passage of a song it moves to while nothing plays, and how far a build-up is.
#[wasm_bindgen]
pub fn passage(which: usize, climb: f64) {
    waveline_app::lead::change(|lead| (lead.passage, lead.climb) = (which.min(3), climb));
}

/// Strikes it: kick, snare, hi-hat, bass or tune, and which pitch.
#[wasm_bindgen]
pub fn strike(what: usize, hard: f64, pitch: f64) {
    waveline_app::lead::change(|lead| {
        lead.struck[what.min(4)] = hard;
        if what == 4 {
            lead.pitch = pitch;
        }
    });
}
