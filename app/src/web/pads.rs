//! What is held on a game controller now.

use super::js;
use crate::pad::button;
use wasm_bindgen::JsCast;
use web_sys::{Gamepad, GamepadButton, GamepadMappingType};

/// Browsers number the buttons of every controller they know in the same way.
const NUMBERS: [(u32, u32); 14] = [
    (0, button::A),
    (1, button::B),
    (2, button::X),
    (3, button::Y),
    (4, button::LEFT_SHOULDER),
    (5, button::RIGHT_SHOULDER),
    (6, button::LEFT_TRIGGER),
    (7, button::RIGHT_TRIGGER),
    (8, button::BACK),
    (9, button::START),
    (12, button::UP),
    (13, button::DOWN),
    (14, button::LEFT),
    (15, button::RIGHT),
];

/// The buttons as bits, and where the left stick is, or nothing when there is no such controller.
pub fn read(which: u32) -> Option<(u32, [f32; 2])> {
    let pad: Gamepad = js::window().navigator().get_gamepads().ok()?.get(which).dyn_into().ok()?;
    if !pad.connected() || pad.mapping() != GamepadMappingType::Standard {
        return None;
    }
    let (buttons, axes) = (pad.buttons(), pad.axes());
    let held = NUMBERS.iter().filter(|(number, _)| buttons.get(*number).dyn_into::<GamepadButton>().is_ok_and(|button| button.pressed()));
    // Down is more to a browser, up is more to us.
    let axis = |i: u32| axes.get(i).as_f64().unwrap_or(0.0) as f32;
    Some((held.fold(0, |all, (_, bit)| all | bit), [axis(0), -axis(1)]))
}
