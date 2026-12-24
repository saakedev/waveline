//! What can be listened to, and how that goes.

/// Sounds are asked for at this many samples a second; Windows converts whatever the device runs at.
pub const RATE: u32 = 48_000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Source {
    Everything,
    /// One tab of the browser. Only a page can be handed one.
    Tab,
    /// This very page, for what Spotify plays in it.
    Here,
    /// One app and everything it started, by the name of its program: `spotify.exe`.
    App(String),
    Microphone,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum State {
    #[default]
    Off,
    /// Asked for, and not there yet: the app is closed, or nothing is plugged in.
    Waiting,
    Hearing,
}

/// Why nothing is heard, where somebody has to be asked first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trouble {
    /// Nobody has been told yet what is about to be asked.
    First,
    /// Somebody said no, or the browser did.
    Refused,
    /// It came without its sound.
    Silent,
    /// There is no microphone.
    Missing,
    /// Another app has it.
    Taken,
    Failed,
    /// It was heard, and isn't any more.
    Ended,
}

/// An app that has a sound of its own open right now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Player {
    /// What people call it: `Spotify`.
    pub name: String,
    /// What Windows calls it, in small letters: `spotify.exe`.
    pub program: String,
    pub plays: bool,
}
