//! How loud the music is meant to be. A song that is turned down is the same song, and so is one that comes across a room.
//! But a room without music is not music, however far it is turned up: noise and hum stay as they are, and music moves.

/// As loud as a finished song usually is, in decibels.
const USUAL: f64 = -16.0;
/// The most a quiet song is lifted, and a loud one held back.
const MOST: f64 = 40.0;
const LEAST: f64 = -6.0;
/// Anything quieter is silence.
const SILENCE: f64 = -72.0;
/// Parts of the sound whose coming and going shows whether anything plays.
pub const PARTS: usize = 6;

fn ease(hop: f64, seconds: f64) -> f64 {
    1.0 - (-hop / seconds).exp()
}

pub struct Loud {
    quick: f64,
    /// How loud this song is when it is loud.
    song: f64,
    heard: f64,
    smooth: [f64; PARTS],
    middle: [f64; PARTS],
    moved: f64,
    /// How sure it is that this is music, 0 to 1.
    pub music: f64,
    /// And that there was some, not long ago: a beat goes on through a quiet part, but not through a fan.
    pub lately: f64,
}

impl Default for Loud {
    fn default() -> Self {
        Self { quick: 0.0, song: -120.0, heard: 0.0, smooth: [0.0; PARTS], middle: [0.0; PARTS], moved: 0.0, music: 0.0, lately: 0.0 }
    }
}

impl Loud {
    pub fn forget(&mut self) {
        *self = Self::default();
    }

    /// One hop: the power of the whole sound as ears weigh it, and that of a few parts of it.
    pub fn push(&mut self, power: f64, parts: [f64; PARTS], hop: f64) {
        self.quick += (power - self.quick) * ease(hop, 0.12);
        let now = 10.0 * (self.quick + 1e-14).log10();
        if now < SILENCE {
            self.music *= 1.0 - ease(hop, 0.4);
            self.lately *= 1.0 - ease(hop, 0.4);
            return;
        }
        // That it begins is no music yet.
        if self.heard < 0.15 {
            (self.smooth, self.middle) = (parts.map(level), parts.map(level));
        }
        self.heard += hop;
        let mut far = 0.0;
        for ((smooth, middle), part) in self.smooth.iter_mut().zip(&mut self.middle).zip(parts) {
            *smooth += (level(part) - *smooth) * ease(hop, 0.05);
            far += (*smooth - *middle).abs() / PARTS as f64;
            *middle += (*smooth - *middle) * ease(hop, 1.2);
        }
        self.moved += (far - self.moved) * ease(hop, if far > self.moved { 0.25 } else { 2.5 });
        // Noise wanders by a decibel or so, a hum not at all. The softest pad does more, and a song far more.
        let music = ((self.moved - 1.1) / 1.4).clamp(0.0, 1.0);
        self.music += (music - self.music) * ease(hop, if music > self.music { 0.15 } else { 1.5 });
        self.lately = self.music.max(self.lately * (1.0 - ease(hop, 6.0)));
        // Up at once, down over half a minute: a quiet verse is meant to be quiet, a quiet song is not.
        let pace = if now > self.song {
            if self.heard < 1.5 {
                0.05
            } else {
                0.8
            }
        } else {
            18.0
        };
        self.song = self.song.max(now - 26.0);
        self.song += (now - self.song) * ease(hop, pace);
    }

    /// How many decibels are missing to what a song usually has.
    pub fn missing(&self) -> f64 {
        let missing = (USUAL - self.song).clamp(LEAST, MOST);
        if missing > 6.0 {
            6.0 + (missing - 6.0) * self.music
        } else {
            missing
        }
    }

    pub fn is_silent(&self) -> bool {
        10.0 * (self.quick + 1e-14).log10() < SILENCE
    }
}

fn level(power: f64) -> f64 {
    10.0 * (power + 1e-9).log10()
}
