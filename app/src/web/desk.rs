//! Which song plays somewhere else. A browser doesn't tell a page that, but Spotify does, once somebody has logged in.

use super::spotify;
use crate::playing::{Press, Song};

pub struct Desk;

impl Desk {
    pub fn new() -> Self {
        Self
    }

    pub fn now(&self) -> Option<Song> {
        spotify::now()
    }

    pub fn press(&self, what: Press) {
        spotify::press(&what);
    }
}
