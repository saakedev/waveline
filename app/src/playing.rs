//! What there is to know about a song that is on, whoever plays it, and what can be asked of it.

use stage::lights::Light;
use std::sync::Arc;
use web_time::Instant;

/// Side of a cover, in dots.
pub const COVER: u32 = 160;

/// A cover, ready to be shown.
pub struct Cover {
    /// Red, green, blue and how solid, a byte each, [`COVER`] to a row.
    pub dots: Vec<u8>,
    pub light: Option<Light>,
}

#[derive(Clone)]
pub struct Song {
    /// Tells this song from another.
    pub id: String,
    pub title: String,
    pub artist: String,
    pub cover: Option<Arc<Cover>>,
    pub playing: bool,
    /// Where it was, in seconds, when it last said so.
    pub position: f64,
    pub since: Instant,
    pub duration: f64,
    /// Name shown on a button when this player can be brought forward.
    pub raise: Option<String>,
    pub toggles: bool,
    pub next: bool,
    pub previous: bool,
    pub seeks: bool,
    /// Waveline plays it itself.
    pub own: bool,
}

impl Song {
    /// A paused song from another app is shown only once everything else has gone quiet.
    pub fn shown_from_app(&self, silent: f64) -> bool {
        !self.own && (self.playing || silent > 1.5)
    }

    /// One that Waveline plays: where it is and how long it is, in seconds, and whether there are others.
    pub fn own(id: u64, title: String, artist: String, cover: Option<Arc<Cover>>, playing: bool, [position, duration]: [f64; 2], more: bool) -> Self {
        let id = format!("own {id}");
        // Its place is asked for with every picture, so nothing has to be added to it.
        Self {
            id,
            title,
            artist,
            cover,
            playing,
            position,
            since: Instant::now(),
            duration,
            raise: None,
            toggles: true,
            next: more,
            previous: true,
            seeks: true,
            own: true,
        }
    }

    /// `title/artist/seconds`, for tests; nothing for no song at all.
    #[cfg(feature = "rehearsal")]
    pub fn made_up(words: &str) -> Option<Self> {
        static BEGAN: std::sync::LazyLock<Instant> = std::sync::LazyLock::new(Instant::now);
        static COVERS: std::sync::LazyLock<Arc<Cover>> = std::sync::LazyLock::new(|| {
            let dots = (0..COVER * COVER)
                .flat_map(|i| if (i % COVER).abs_diff(80).pow(2) + (i / COVER).abs_diff(80).pow(2) < 1600 { [240, 60, 90, 255] } else { [30, 40, 150, 255] })
                .collect::<Vec<u8>>();
            Arc::new(Cover { light: studio::cover::light(&dots), dots })
        });
        let mut parts = words.split('/');
        let title = parts.next().filter(|title| !title.is_empty())?.to_string();
        let artist = parts.next().unwrap_or_default().to_string();
        let duration = parts.next().and_then(|seconds| seconds.parse().ok()).unwrap_or(0.0);
        Some(Self {
            id: words.to_string(),
            title,
            artist,
            cover: Some(COVERS.clone()),
            playing: true,
            position: 0.0,
            since: *BEGAN,
            duration,
            raise: Some("Spotify".into()),
            toggles: true,
            next: true,
            previous: true,
            seeks: true,
            own: false,
        })
    }

    /// Apps only say where they are now and then, so the time since then is added.
    pub fn position(&self) -> f64 {
        let at = self.position + if self.playing { self.since.elapsed().as_secs_f64() } else { 0.0 };
        if self.duration > 0.0 {
            at.min(self.duration)
        } else {
            at
        }
    }
}

/// How long a song stays after a pause while something else is still heard, in seconds.
const STAYS: f64 = 3.0;

/// The song another app played last. It stays where it is right after a pause: without it, the button that should play it
/// again would be the one that stops listening until all is quiet.
#[derive(Default)]
pub struct Just(Option<(String, Instant)>);

impl Just {
    /// Once a picture, with the song there is now and how long nothing has been heard.
    pub fn follow(&mut self, song: Option<&Song>, silent: f64, now: Instant) {
        match (song.filter(|song| song.playing), &self.0) {
            (Some(song), _) => self.0 = (!song.own).then(|| (song.id.clone(), now)),
            // Once it is quiet the song stays for as long as it is, so it never goes away and comes back.
            (None, Some((_, last))) if silent == 0.0 && now.saturating_duration_since(*last).as_secs_f64() > STAYS => self.0 = None,
            _ => {}
        }
    }

    pub fn paused(&self, song: &Song) -> bool {
        !song.own && self.0.as_ref().is_some_and(|(id, _)| *id == song.id)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Press {
    Toggle,
    Raise,
    /// On or off, for keys that say which.
    Play(bool),
    Next,
    Previous,
    Seek(f64),
    /// Only this app matters from now on, by the name of its program; nothing for all of them.
    Only(Option<String>),
}
