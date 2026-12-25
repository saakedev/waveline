//! Only the Spotify song in the player can ask for a cover. The player may change while either request is away.

use crate::playing::Cover;
use std::sync::Arc;

#[derive(Default)]
pub(super) struct Art {
    shown: Option<String>,
    asked: bool,
    cover: Option<Arc<Cover>>,
}

impl Art {
    pub fn show(&mut self, id: Option<&str>) {
        if self.shown.as_deref() != id {
            *self = Self { shown: id.map(str::to_owned), ..Self::default() };
        }
    }

    pub fn showing(&self, id: &str) -> bool {
        self.shown.as_deref() == Some(id)
    }

    pub fn ask(&mut self, id: &str) -> bool {
        if self.asked || !self.showing(id) {
            return false;
        }
        self.asked = true;
        true
    }

    pub fn finish(&mut self, id: &str, cover: Cover) {
        if self.showing(id) {
            self.cover = Some(Arc::new(cover));
        }
    }

    pub fn for_song(&self, id: &str) -> Option<Arc<Cover>> {
        self.cover.clone().filter(|_| self.showing(id))
    }
}

/// Only a Spotify track or episode can be put in the public request.
pub(super) fn known(track: &str) -> bool {
    let name = track.strip_prefix("spotify:track:").or_else(|| track.strip_prefix("spotify:episode:"));
    name.is_some_and(|name| !name.is_empty() && name.len() < 64 && name.bytes().all(|letter| letter.is_ascii_alphanumeric()))
}

pub(super) fn picture(track: &str, mut get: impl FnMut(&str) -> Option<Vec<u8>>) -> Option<Vec<u8>> {
    if !known(track) {
        return None;
    }
    let about = get(&format!("https://open.spotify.com/oembed?url={track}"))?;
    let about: serde_json::Value = serde_json::from_slice(&about).ok()?;
    let url = about.get("thumbnail_url")?.as_str()?;
    if !studio::spotify::trusted_picture(url) {
        return None;
    }
    get(url)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_local_file_or_a_hidden_paused_song_never_asks_for_art() {
        let mut song = crate::playing::Song::own(1, String::new(), String::new(), None, true, [0.0, 1.0], false);
        assert!(!song.shown_from_app(2.0));
        song.own = false;
        assert!(song.shown_from_app(0.0));
        song.playing = false;
        assert!(!song.shown_from_app(1.5));
        assert!(song.shown_from_app(1.6));
    }

    #[test]
    fn only_the_song_in_the_player_can_ask_and_only_once() {
        let mut art = Art::default();
        assert!(!art.ask("hidden"));
        art.show(Some("first"));
        assert!(!art.ask("another"));
        assert!(art.ask("first"));
        art.show(Some("first"));
        assert!(!art.ask("first"));
        art.show(None);
        assert!(!art.showing("first") && !art.ask("second"));
        art.show(Some("second"));
        assert!(art.ask("second"));
        art.finish("second", Cover { dots: vec![2], light: None });
        art.finish("first", Cover { dots: vec![1], light: None });
        assert_eq!(art.for_song("second").unwrap().dots, [2]);
        assert!(art.for_song("first").is_none());
    }

    #[test]
    fn only_spotify_gets_the_requests() {
        for bad in ["spotify:local:private", "spotify:track:x&url=y", "spotify:episode:", ""] {
            assert!(picture(bad, |_| panic!("invalid track")).is_none());
        }
        for url in ["http://i.scdn.co/x", "https://i.scdn.co.evil.test/x", "https://i.scdn.co@evil.test/x", "https://i.scdn.co/image/x"] {
            let mut calls = Vec::new();
            let bytes = picture("spotify:episode:xyz", |address| {
                calls.push(address.to_owned());
                if calls.len() == 1 {
                    Some(serde_json::json!({"thumbnail_url": url}).to_string().into_bytes())
                } else {
                    Some(vec![42])
                }
            });
            assert_eq!(calls[0], "https://open.spotify.com/oembed?url=spotify:episode:xyz");
            if url == "https://i.scdn.co/image/x" {
                assert_eq!(calls[1], url);
                assert_eq!(bytes.unwrap(), [42]);
            } else {
                assert!(bytes.is_none() && calls.len() == 1);
            }
        }
    }
}
