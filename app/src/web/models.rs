//! Shapes for the stage. The page does not bring them along: each is fetched when a scene first needs it.

use super::js;
use super::pictures::fetch;
use stage::Engine;
use std::cell::RefCell;
use std::collections::HashMap;
use wasm_bindgen_futures::spawn_local;

thread_local! {
    /// Every model that was asked for: nothing while it is on its way or after it was handed over, else what came.
    static SHELF: RefCell<HashMap<&'static str, Option<Vec<u8>>>> = RefCell::default();
    /// How often each was asked for in vain.
    static IN_VAIN: RefCell<HashMap<&'static str, u32>> = RefCell::default();
}

/// Asks for what the stage is waiting for, and hands over what has come.
pub fn tend(engine: &mut Engine) {
    for name in engine.wants() {
        let came = SHELF.with_borrow_mut(|shelf| match shelf.get_mut(name) {
            Some(came) => came.take(),
            None => {
                shelf.insert(name, None);
                ask(name);
                None
            }
        });
        // A host may answer with a page of words where the shape should be, or with half of it.
        if came.is_some_and(|bytes| !engine.give(name, bytes)) {
            again(name);
        }
    }
}

fn ask(name: &'static str) {
    spawn_local(async move {
        match fetch(&format!("models/{name}.bin")).await {
            Ok(bytes) => drop(SHELF.with_borrow_mut(|shelf| shelf.insert(name, Some(bytes)))),
            Err(_) => again(name),
        }
    });
}

/// Without it the scene cannot come. It is asked for again, should it still be wanted: after four seconds at first,
/// then after twice as long each time, and never more often than once a minute, so that no host is pestered.
fn again(name: &'static str) {
    let times = IN_VAIN.with_borrow_mut(|all| {
        let times = all.entry(name).or_default();
        *times += 1;
        *times
    });
    let wait = (4000 << (times - 1).min(4)).min(60_000);
    js::after(wait, move || SHELF.with_borrow_mut(|shelf| drop(shelf.remove(name))));
}
