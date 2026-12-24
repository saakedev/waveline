//! A game controller as a remote control, for whoever sits too far away for the keyboard: the cross and the left stick
//! change the scene and the skin, the shoulders change the song, the triggers the loudness.

use crate::here::pads::read;
use crate::keys::Do;
use web_time::{Duration, Instant};

/// What is held down on a controller, as bits, in the order Windows gives them.
pub mod button {
    pub const UP: u32 = 0x0001;
    pub const DOWN: u32 = 0x0002;
    pub const LEFT: u32 = 0x0004;
    pub const RIGHT: u32 = 0x0008;
    pub const START: u32 = 0x0010;
    pub const BACK: u32 = 0x0020;
    pub const LEFT_SHOULDER: u32 = 0x0100;
    pub const RIGHT_SHOULDER: u32 = 0x0200;
    pub const A: u32 = 0x1000;
    pub const B: u32 = 0x2000;
    pub const X: u32 = 0x4000;
    pub const Y: u32 = 0x8000;
    /// Buttons to us and not to Windows.
    pub const LEFT_TRIGGER: u32 = 0x1_0000;
    pub const RIGHT_TRIGGER: u32 = 0x2_0000;
}

const MEANS: [(u32, Do); 14] = [
    (button::RIGHT, Do::Scene(1)),
    (button::LEFT, Do::Scene(-1)),
    (button::UP, Do::Skin(1)),
    (button::DOWN, Do::Skin(-1)),
    (button::A, Do::Play),
    (button::START, Do::Play),
    (button::B, Do::Close),
    (button::BACK, Do::Close),
    (button::X, Do::Hold),
    (button::Y, Do::Skin(1)),
    (button::LEFT_SHOULDER, Do::Previous),
    (button::RIGHT_SHOULDER, Do::Next),
    (button::LEFT_TRIGGER, Do::Loud(-5)),
    (button::RIGHT_TRIGGER, Do::Loud(5)),
];

/// How far the stick has to go to count, and how far back before it can count again.
const PRESSED: f32 = 0.65;
const LET_GO: f32 = 0.35;
const AGAIN: Duration = Duration::from_millis(220);

/// One controller, and what was held on it a moment ago.
#[derive(Default)]
struct Pad {
    held: u32,
    stick: u32,
    again: Option<Instant>,
}

impl Pad {
    /// What has just been pressed. Loudness goes on for as long as its trigger is held.
    fn follow(&mut self, buttons: u32, [x, y]: [f32; 2], now: Instant) -> Vec<Do> {
        for (value, less, more) in [(x, button::LEFT, button::RIGHT), (y, button::DOWN, button::UP)] {
            if value.abs() >= PRESSED {
                self.stick = (self.stick & !(less | more)) | if value > 0.0 { more } else { less };
            } else if value.abs() <= LET_GO {
                self.stick &= !(less | more);
            }
        }
        let held = buttons | self.stick;
        let pressed = held & !self.held;
        self.held = held;
        let mut all: Vec<Do> = MEANS.iter().filter(|(bit, _)| pressed & bit != 0).map(|(_, what)| *what).collect();
        let triggers = held & (button::LEFT_TRIGGER | button::RIGHT_TRIGGER);
        if triggers == 0 {
            self.again = None;
        } else if self.again.is_none() {
            self.again = Some(now + AGAIN);
        } else if self.again.is_some_and(|again| again <= now) {
            self.again = Some(now + AGAIN);
            all.extend(MEANS.iter().filter(|(bit, _)| triggers & bit != 0).map(|(_, what)| *what));
        }
        all
    }
}

/// All the controllers there can be.
pub struct Pads {
    pads: [Option<Pad>; 4],
    looked: Option<Instant>,
}

impl Pads {
    pub fn new() -> Self {
        Self { pads: Default::default(), looked: None }
    }

    /// What was pressed since the last time. `mine` says whether it was meant for Waveline and not for a game.
    pub fn pressed(&mut self, mine: bool) -> Vec<Do> {
        let now = Instant::now();
        // Asking for a controller that isn't there takes Windows a while, so that is not done with every picture.
        let look = self.looked.is_none_or(|looked| now - looked > Duration::from_secs(3));
        if look {
            self.looked = Some(now);
        }
        let mut all = vec![];
        for (i, place) in self.pads.iter_mut().enumerate().filter(|(_, pad)| look || pad.is_some()) {
            match read(i as u32) {
                Some((buttons, stick)) => {
                    let new = place.is_none();
                    let pressed = place.get_or_insert_default().follow(buttons, stick, now);
                    // What is held while it is plugged in was not pressed for this.
                    if mine && !new {
                        all.extend(pressed);
                    }
                }
                None => *place = None,
            }
        }
        all
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_button_counts_once_and_a_trigger_goes_on() {
        let (mut pad, now) = (Pad::default(), Instant::now());
        let later = |ms: u64| now + Duration::from_millis(ms);
        assert_eq!(pad.follow(button::RIGHT, [0.0; 2], now), [Do::Scene(1)]);
        assert_eq!(pad.follow(button::RIGHT, [0.0; 2], later(500)), []);
        assert_eq!(pad.follow(button::RIGHT_TRIGGER, [0.0; 2], later(600)), [Do::Loud(5)]);
        assert_eq!(pad.follow(button::RIGHT_TRIGGER, [0.0; 2], later(700)), []);
        assert_eq!(pad.follow(button::RIGHT_TRIGGER, [0.0; 2], later(830)), [Do::Loud(5)]);
    }

    #[test]
    fn the_stick_counts_once_for_every_push() {
        let (mut pad, now) = (Pad::default(), Instant::now());
        assert_eq!(pad.follow(0, [0.9, 0.1], now), [Do::Scene(1)]);
        // Shaking near the edge is not another push.
        assert_eq!(pad.follow(0, [0.5, 0.1], now), []);
        assert_eq!(pad.follow(0, [0.9, 0.1], now), []);
        assert_eq!(pad.follow(0, [0.0, 0.0], now), []);
        assert_eq!(pad.follow(0, [-0.8, 0.7], now), [Do::Scene(-1), Do::Skin(1)]);
    }
}
