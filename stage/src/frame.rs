//! What the music is doing right now, as every scene reads it.

/// How much is left of what was struck last: up at once, and then it only fades.
#[derive(Clone, Copy, Default)]
pub struct Hits {
    pub low: f64,
    pub mid: f64,
    pub high: f64,
    /// A bass note, and a note of the tune.
    pub bass: f64,
    pub tune: f64,
    /// Where the tune was struck, from the lowest pitch at 0 to the highest at 1, if a finger did it.
    pub finger: Option<f64>,
}

/// What a soft song gives a scene to work with where no drum carries it: everything here is 0 while one does, so it can
/// simply be added to what moves with the beat.
#[derive(Clone, Copy, Default)]
pub struct Quiet {
    /// How much of this moment is only voice, keys or strings.
    pub amount: f64,
    /// How strongly the voice or the leading line sounds, and how high it is, 0 low to 1 high. It glides from note to note
    /// and stays where it was while the line rests.
    pub voice: f64,
    pub line: f64,
    /// Every key that is touched and every string that is plucked: up at once, then it fades.
    pub touch: f64,
    /// Rises while the line rests between two phrases, and is gone as soon as it goes on.
    pub breath: f64,
}

#[derive(Clone)]
pub struct Frame {
    pub time: f64,
    pub dt: f64,
    pub width: f64,
    pub height: f64,
    /// The scale for line widths: 1 when the picture is 900 high.
    pub unit: f64,
    pub signal: bool,
    /// Fast low-end power below 90 Hz, before the longer pitch analysis settles.
    pub sub: f64,
    pub bass: f64,
    pub mid: f64,
    pub treble: f64,
    pub level: f64,
    pub energy: f64,
    pub kick: f64,
    pub beat: bool,
    pub beats: i64,
    pub bpm: f64,
    /// Where in the beat it is, 0 to 1 and round again, and how sure that is, 0 to 1. Ahead of a beat it is near 1.
    pub phase: f64,
    pub sure: f64,
    /// 1 when the sound is made of notes, 0 when it is all noise and drums.
    pub tonal: f64,
    pub spectrum: [f32; 64],
    pub wave: [f32; 1024],
    pub left: [f32; 1024],
    pub right: [f32; 1024],
    /// How far each pitch stands out from the rest of the sound and from the last second or two.
    pub lift: [f32; 64],
    pub hits: Hits,
    pub quiet: Quiet,
    /// Whoever hears the music knows the hits too. Otherwise they are guessed from the pitches.
    pub knows_hits: bool,
    pub calm: f64,
    /// Where the weight of the sound is, 0 low to 1 high, and a cue that glides to the next whole number every bar.
    pub centre: f64,
    pub cue: f64,
    /// 1 while nothing plays, gliding to 0 when the music starts.
    pub rest: f64,
    /// The song's story. `tension` rises through a build-up, `drop` jumps to 1 when it breaks and takes about five
    /// seconds to fade, `chapter` glides to the next whole number when a new part begins (`chapters` is that number at
    /// once). `travel` only ever grows, faster in loud parts: move along it instead of time, and the music drives.
    pub tension: f64,
    pub drop: f64,
    pub chapter: f64,
    pub chapters: i64,
    pub travel: f64,
    /// Seconds until the next drop, when the song is known well enough to tell. Otherwise never.
    pub ahead: f64,
    /// The bass a song owes: 0 while it plays the way it usually does, and up to 1 the longer it stays away while the
    /// rest of the song goes on. Rests that belong to the groove are not counted.
    pub owed: f64,
    /// How much was let go in the last drop, 0 to 1. A bass that rested for two beats is not one that was gone for
    /// sixteen bars, so what falls, bursts or is thrown should do it this hard.
    pub heavy: f64,
    /// How much the floor should go with the low note that began [`Frame::slam_age`] ago, 0 to 1, held until the next:
    /// from [`crate::story::STRONG`] on everything goes, below it somebody may hop. It is told within a few pictures
    /// and may still grow for a fifth of a second. It never falls and is never taken back.
    pub slam: f64,
    /// Seconds since that note, zero on its first picture and infinite before it.
    pub slam_age: f64,
    /// How far the planet lies from where it usually hangs, because it is looked at from somewhere else: right, up and
    /// nearer. See [`crate::camera`].
    pub view: [f64; 3],
}

impl Default for Frame {
    fn default() -> Self {
        Self {
            time: 0.0,
            dt: 0.0,
            width: 1.0,
            height: 1.0,
            unit: 1.0,
            signal: false,
            sub: 0.0,
            bass: 0.0,
            mid: 0.0,
            treble: 0.0,
            level: 0.0,
            energy: 0.0,
            kick: 0.0,
            beat: false,
            beats: 0,
            bpm: 0.0,
            phase: 0.0,
            sure: 0.0,
            tonal: 0.0,
            spectrum: [0.0; 64],
            wave: [0.0; 1024],
            left: [0.0; 1024],
            right: [0.0; 1024],
            lift: [0.0; 64],
            hits: Hits::default(),
            quiet: Quiet::default(),
            knows_hits: false,
            calm: 1.0,
            centre: 0.35,
            cue: 0.0,
            rest: 1.0,
            tension: 0.0,
            drop: 0.0,
            chapter: 0.0,
            chapters: 0,
            travel: 0.0,
            ahead: f64::INFINITY,
            owed: 0.0,
            heavy: 1.0,
            slam: 0.0,
            slam_age: f64::INFINITY,
            view: [0.0; 3],
        }
    }
}

impl Frame {
    /// Nothing plays: a slow breath moves through the light, so the stage waits instead of dying.
    pub fn idle(&mut self, seconds: f64) {
        let hump = |x: f64, centre: f64, width: f64| (-((x - centre) / width).powi(2)).exp();
        for i in 0..64 {
            let x = i as f64 / 63.0;
            let value = 0.42 * hump(x, 0.12 + 0.05 * (seconds * 0.4).sin(), 0.1) * (0.6 + 0.4 * (seconds * 0.9).sin())
                + 0.4 * hump(x, 0.45 + 0.22 * (seconds * 0.27).sin(), 0.12) * (0.6 + 0.4 * (seconds * 1.1 + 2.0).sin())
                + 0.36 * hump(x, 0.8 + 0.12 * (seconds * 0.33 + 1.0).sin(), 0.1) * (0.6 + 0.4 * (seconds * 1.4 + 4.0).sin());
            self.spectrum[i] = value.max(0.0) as f32;
            self.lift[i] = (value * 0.5).max(0.0) as f32;
        }
        self.wave.fill(0.0);
        self.left.fill(0.0);
        self.right.fill(0.0);
        (self.bass, self.mid, self.treble, self.level, self.energy) = (0.16, 0.14, 0.1, 0.16, 0.16);
        (self.kick, self.beat, self.calm) = (0.0, false, 1.0);
        (self.hits, self.quiet) = (Hits::default(), Quiet::default());
        self.guess(0.0);
        self.sure = 0.0;
    }

    /// Nobody listens, and the music is made up: the hits have to be guessed, only the beat is known.
    pub fn guess(&mut self, phase: f64) {
        self.sub = 0.0;
        self.knows_hits = false;
        (self.phase, self.sure, self.tonal) = (phase, 1.0, 0.5);
    }
}

/// How much of the way to go in this much time, when `seconds` is how long it takes to go most of it.
pub fn ease(dt: f64, seconds: f64) -> f64 {
    1.0 - (-dt / seconds).exp()
}
