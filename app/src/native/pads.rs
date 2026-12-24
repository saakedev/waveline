//! What is held on a game controller now.

use crate::pad::button;

/// The buttons as bits, and where the left stick is, or nothing when there is no such controller.
#[cfg(windows)]
pub fn read(which: u32) -> Option<(u32, [f32; 2])> {
    use windows::Win32::UI::Input::XboxController::{XInputGetState, XINPUT_STATE};
    let mut state = XINPUT_STATE::default();
    // SAFETY: the state outlives the call.
    if unsafe { XInputGetState(which, &mut state) } != 0 {
        return None;
    }
    let pad = state.Gamepad;
    let trigger = |value: u8, bit: u32| if value > 127 { bit } else { 0 };
    let buttons = u32::from(pad.wButtons.0) | trigger(pad.bLeftTrigger, button::LEFT_TRIGGER) | trigger(pad.bRightTrigger, button::RIGHT_TRIGGER);
    Some((buttons, [pad.sThumbLX, pad.sThumbLY].map(|value| f32::from(value) / 32_767.0)))
}

#[cfg(not(windows))]
pub fn read(_: u32) -> Option<(u32, [f32; 2])> {
    None
}
