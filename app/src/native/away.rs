//! When music plays and nobody is at the computer, the picture can have the screen. The first touch gives it back.

/// How long there has to be music before it counts, in seconds, so that the sound of a message doesn't.
const MUSIC: f64 = 8.0;
/// After this long without any sound the screen is given back, so that it can go to sleep.
const SILENCE: f64 = 90.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Turn {
    Take,
    Give,
}

/// What it has to know, every picture.
#[derive(Clone, Copy, Debug, Default)]
pub struct Room {
    /// Seconds since the last touch of a key or the mouse.
    pub idle: f64,
    /// After how many minutes, or never.
    pub after: Option<u32>,
    /// Seconds of silence. None when nothing is listened to.
    pub silent: Option<f64>,
    /// Something else fills a screen.
    pub busy: bool,
    /// The picture has a screen already, because somebody asked for it.
    pub dark: bool,
}

#[derive(Default)]
pub struct Away {
    music: f64,
    /// It took the screen.
    pub has: bool,
    /// Somebody left it by hand, and has not touched anything since.
    refused: bool,
}

impl Away {
    pub fn step(&mut self, room: Room, dt: f64) -> Option<Turn> {
        let quiet = room.silent.is_none_or(|silent| silent > 2.0);
        self.music = if quiet { 0.0 } else { self.music + dt };
        if self.has {
            let over = room.idle < 1.0 || room.silent.is_none_or(|silent| silent > SILENCE);
            if !room.dark {
                // Escape has already done it.
                self.has = false;
                self.refused = true;
            } else if over {
                self.has = false;
                return Some(Turn::Give);
            }
            return None;
        }
        if room.idle < 1.0 {
            self.refused = false;
        }
        let long = room.after.is_some_and(|after| room.idle >= f64::from(after) * 60.0);
        if long && !self.refused && !room.busy && !room.dark && self.music >= MUSIC {
            self.has = true;
            return Some(Turn::Take);
        }
        None
    }
}

/// Seconds since somebody last touched the computer.
#[cfg(windows)]
pub fn idle() -> f64 {
    use windows::Win32::System::SystemInformation::GetTickCount;
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
    // A test says how long it has been, because the real one belongs to somebody who works here.
    #[cfg(feature = "rehearsal")]
    if let Some(idle) = super::rehearsal::idle() {
        return idle;
    }
    let mut last = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
    // SAFETY: only writes into `last`.
    unsafe {
        if !GetLastInputInfo(&raw mut last).as_bool() {
            return 0.0;
        }
        // The clock behind it starts again after 49 days.
        f64::from(GetTickCount().wrapping_sub(last.dwTime)) / 1000.0
    }
}

#[cfg(not(windows))]
pub fn idle() -> f64 {
    0.0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(away: &mut Away, room: Room, seconds: u32) -> Option<Turn> {
        (0..seconds * 10).find_map(|_| away.step(room, 0.1))
    }

    #[test]
    fn it_takes_the_screen_only_for_music_and_gives_it_back_at_a_touch() {
        let gone = Room { idle: 400.0, after: Some(5), silent: Some(0.0), busy: false, dark: false };
        let mut away = Away::default();
        assert_eq!(run(&mut away, gone, 5), None, "a short sound");
        assert_eq!(run(&mut away, gone, 5), Some(Turn::Take));
        let dark = Room { dark: true, ..gone };
        assert_eq!(run(&mut away, dark, 60), None);
        assert_eq!(away.step(Room { idle: 0.0, ..dark }, 0.1), Some(Turn::Give));
        assert_eq!(run(&mut away, Room { idle: 3.0, ..gone }, 60), None);
    }

    #[test]
    fn it_stays_away_from_films_games_silence_and_those_who_never_asked() {
        let gone = Room { idle: 4000.0, after: Some(2), silent: Some(0.0), busy: false, dark: false };
        for room in [
            Room { busy: true, ..gone },
            Room { after: None, ..gone },
            Room { silent: Some(5.0), ..gone },
            Room { silent: None, ..gone },
            Room { dark: true, ..gone },
        ] {
            assert_eq!(run(&mut Away::default(), room, 60), None, "{room:?}");
        }
    }

    #[test]
    fn a_long_silence_lets_the_screen_sleep_and_escape_is_respected() {
        let gone = Room { idle: 4000.0, after: Some(2), silent: Some(0.0), busy: false, dark: false };
        let mut away = Away::default();
        run(&mut away, gone, 20);
        assert_eq!(away.step(Room { dark: true, silent: Some(91.0), ..gone }, 0.1), Some(Turn::Give));
        let mut away = Away::default();
        run(&mut away, gone, 20);
        assert_eq!(run(&mut away, gone, 60), None, "somebody left it by hand");
        away.step(Room { idle: 0.0, ..gone }, 0.1);
        assert_eq!(run(&mut away, gone, 20), Some(Turn::Take));
    }
}
