use super::looks::Look;
use super::Feeler;
use crate::tail::Tail;
use stage::frame::Hits;
use stage::Frame;
use std::f64::consts::TAU;

const RATE: usize = 48_000;

/// Something to hear, a sound at every place it is struck.
struct Song {
    sound: Vec<f64>,
    seed: u64,
    rate: f64,
}

impl Song {
    fn new(seconds: f64) -> Self {
        Self::at(RATE as f64, seconds)
    }

    fn at(rate: f64, seconds: f64) -> Self {
        Self { sound: vec![0.0; (seconds * rate) as usize], seed: 5, rate }
    }

    fn noise(&mut self) -> f64 {
        self.seed = self.seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (self.seed >> 33) as f64 / (1u64 << 30) as f64 - 1.0
    }

    fn add(&mut self, at: f64, seconds: f64, make: impl Fn(f64, f64) -> f64) {
        let from = (at * self.rate) as usize;
        for i in 0..(seconds * self.rate) as usize {
            let noise = self.noise();
            if let Some(to) = self.sound.get_mut(from + i) {
                *to += make(i as f64 / self.rate, noise);
            }
        }
    }

    fn kick(&mut self, at: f64) {
        self.add(at, 0.3, |t, _| ((48.0 * t + 2.2 * (1.0 - (-t / 0.018).exp())) * TAU).sin() * (-t / 0.11).exp() * 0.7);
    }

    fn snare(&mut self, at: f64) {
        self.add(at, 0.3, |t, noise| (t * 190.0 * TAU).sin() * (-t / 0.05).exp() * 0.3 + noise * (-t / 0.08).exp() * 0.3);
    }

    /// A note with overtones.
    fn sing(&mut self, at: f64, seconds: f64, hertz: f64) {
        let shape = move |t: f64| (t / 0.02).min(1.0) * ((seconds - t) / 0.05).clamp(0.0, 1.0);
        self.add(at, seconds, move |t, _| (1..8).map(|n| (t * hertz * f64::from(n) * TAU).sin() / f64::from(n)).sum::<f64>() * shape(t) * 0.15);
    }

    /// What a scene reads of it at so many pictures a second.
    fn seen(&self, pictures: f64, mut look: impl FnMut(f64, &Frame)) {
        let mut feeler = Feeler::new(self.rate);
        let mut tail = Tail::new(feeler.needs() * 4);
        let mut frame = Frame { dt: 1.0 / pictures, ..Frame::default() };
        let mut fed = 0;
        for picture in 1..=(self.sound.len() as f64 / self.rate * pictures) as usize {
            let at = picture as f64 / pictures;
            let until = ((at * self.rate) as usize).min(self.sound.len());
            self.sound[fed..until].iter().for_each(|value| tail.push(*value as f32, *value as f32));
            fed = until;
            feeler.read(&tail, &mut frame, at * 1000.0);
            look(at, &frame);
        }
    }

    /// How often something was struck.
    fn struck(&self, pictures: f64, which: fn(&Hits) -> f64) -> usize {
        let (mut last, mut count) = (0.0, 0);
        self.seen(pictures, |_, frame| {
            let now = which(&frame.hits);
            count += usize::from(now > last + 0.2);
            last = now;
        });
        count
    }

    fn beats(&self, pictures: f64) -> Vec<f64> {
        let mut beats = vec![];
        self.seen(pictures, |at, frame| {
            if frame.beat {
                beats.push(at);
            }
        });
        beats
    }
}

/// Eight seconds at 120 beats a minute, kick and snare in turns.
fn drums() -> Song {
    drums_at(RATE as f64)
}

#[test]
fn the_stage_hears_bass_return_in_live_samples_without_a_file_forecast() {
    // Two steady upper tones carry on across a break in the low tones.
    // No precomputed drop times, metadata or playback device.
    for rate in [44_100.0, 48_000.0] {
        let mut input = Song::at(rate, 7.5);
        input.add(0.0, 7.5, |t, _| {
            let low = if (4.4..6.0).contains(&t) { 0.008 } else { 0.24 };
            let phase = t.rem_euclid(0.5);
            let kick = if (4.4..6.0).contains(&t) { 0.0 } else { (-phase * 11.0).exp() * 0.18 };
            let tone = |hz: f64| (t * hz * TAU).sin();
            0.20 * tone(680.0) + 0.10 * tone(2200.0) + low * (tone(74.0) + 0.5 * tone(117.0)) + kick * (phase * 47.0 * TAU).sin()
        });
        let mut sense = stage::sense::Sense::new();
        let mut picture = Frame { signal: true, ..Frame::default() };
        let mut returns = vec![];
        input.seen(60.0, |at, heard| {
            let last = picture.drop;
            picture.spectrum = heard.spectrum;
            picture.hits = heard.hits;
            picture.knows_hits = heard.knows_hits;
            picture.level = heard.level;
            picture.bpm = heard.bpm;
            sense.read(&mut picture, heard.dt);
            if picture.drop > last + 0.25 {
                returns.push(at);
            }
        });
        assert_eq!(returns.len(), 1, "{rate} Hz: {returns:?}");
        assert!((6.0..6.30).contains(&returns[0]), "{rate} Hz: {returns:?}");
    }
}

/// The drops a scene is told of in live sound at 120 beats a minute, where `low` says when there is any bass: when each
/// comes and how heavy it is.
fn drops(seconds: f64, low: fn(f64) -> bool) -> Vec<(f64, f64)> {
    let mut input = Song::new(seconds);
    input.add(0.0, seconds, |t, _| {
        let tone = |hertz: f64| (t * hertz * TAU).sin();
        let bass = if low(t) { 0.26 } else { 0.006 };
        0.16 * tone(680.0) + 0.10 * tone(2200.0) + bass * (tone(62.0) + 0.6 * tone(93.0)) + 0.08 * tone(4400.0) * (-(t % 0.5) * 20.0).exp()
    });
    let (mut sense, mut picture, mut found) = (stage::sense::Sense::new(), Frame { signal: true, ..Frame::default() }, vec![]);
    input.seen(60.0, |at, heard| {
        let last = picture.drop;
        (picture.spectrum, picture.hits, picture.knows_hits) = (heard.spectrum, heard.hits, heard.knows_hits);
        (picture.level, picture.bass, picture.bpm) = (heard.level, heard.bass, heard.bpm);
        sense.read(&mut picture, heard.dt);
        if picture.drop > last + 0.25 {
            found.push((at, picture.heavy));
        }
    });
    found
}

#[test]
fn in_live_samples_a_resting_bass_is_a_groove_and_a_long_break_lands_harder() {
    // One long note in every bar, over and over.
    let groove = drops(16.0, |t| t % 2.0 < 0.7);
    assert!(groove.len() <= 1 && groove.iter().all(|(at, _)| *at < 6.5), "{groove:?}");
    let short = drops(9.0, |t| !(5.0..6.5).contains(&t));
    let long = drops(16.0, |t| !(5.0..13.0).contains(&t));
    assert!(short.len() == 1 && (6.5..6.8).contains(&short[0].0), "{short:?}");
    assert!(long.len() == 1 && (13.0..13.3).contains(&long[0].0), "{long:?}");
    assert!(long[0].1 > short[0].1 + 0.15, "{short:?} {long:?}");
}

fn drums_at(rate: f64) -> Song {
    let mut song = Song::at(rate, 12.0);
    for beat in 0..24 {
        let at = 0.25 + f64::from(beat) * 0.5;
        if beat % 2 == 0 {
            song.kick(at)
        } else {
            song.snare(at)
        }
    }
    song
}

#[test]
fn a_kick_is_no_snare_and_a_snare_no_kick() {
    let song = drums();
    assert!((11..=13).contains(&song.struck(60.0, |hits| hits.low)), "{} kicks", song.struck(60.0, |hits| hits.low));
    assert!((11..=13).contains(&song.struck(60.0, |hits| hits.mid)), "{} snares", song.struck(60.0, |hits| hits.mid));
}

#[test]
fn every_file_sounds_the_same_however_many_samples_it_has() {
    for rate in [32_000.0, 44_100.0, 88_200.0, 96_000.0, 192_000.0] {
        let song = drums_at(rate);
        for (name, which) in [("kicks", (|hits| hits.low) as fn(&Hits) -> f64), ("snares", |hits| hits.mid)] {
            assert!((11..=13).contains(&song.struck(60.0, which)), "{} {name} at {rate}", song.struck(60.0, which));
        }
    }
    // An old recording has nothing where hats and snares hiss, but its kicks are there, and nothing breaks.
    for rate in [8000.0, 11_025.0, 22_050.0] {
        assert!(drums_at(rate).struck(60.0, |hits| hits.low) >= 11, "{rate}");
    }
}

#[test]
fn a_voice_is_no_drum() {
    let mut song = Song::new(8.0);
    for (n, hertz) in [440.0, 523.0, 494.0, 392.0, 330.0, 392.0, 440.0, 659.0].into_iter().enumerate() {
        song.sing(0.3 + n as f64 * 0.9, 0.8, hertz);
    }
    assert!(song.struck(60.0, |hits| hits.tune) >= 7);
    assert!(song.struck(60.0, |hits| hits.mid) <= 1);
}

#[test]
fn a_slow_screen_and_a_fast_one_see_the_same_song() {
    let song = drums();
    for which in [(|hits| hits.low) as fn(&Hits) -> f64, |hits| hits.mid] {
        assert_eq!(song.struck(30.0, which), song.struck(180.0, which));
    }
    assert!(song.beats(30.0).len().abs_diff(song.beats(180.0).len()) <= 1);
}

#[test]
fn a_song_that_is_turned_down_is_the_same_song() {
    let loud = drums();
    let mut quiet = drums();
    quiet.sound.iter_mut().for_each(|value| *value *= 0.01);
    assert_eq!(loud.struck(60.0, |hits| hits.low), quiet.struck(60.0, |hits| hits.low));
    let level = |song: &Song| {
        let mut sum = 0.0;
        song.seen(60.0, |at, frame| sum += if at > 4.0 { frame.level } else { 0.0 });
        sum
    };
    assert!((level(&quiet) / level(&loud) - 1.0).abs() < 0.1);
}

#[test]
fn a_fan_a_hum_and_silence_play_nothing() {
    let (mut fan, mut hum) = (Song::new(10.0), Song::new(10.0));
    fan.add(0.0, 10.0, |_, noise| noise * 0.03);
    hum.add(0.0, 10.0, |t, _| (t * 50.0 * TAU).sin() * 0.02);
    for song in [fan, hum, Song::new(10.0)] {
        assert_eq!(song.beats(60.0), Vec::<f64>::new());
        assert_eq!(song.struck(60.0, |hits| hits.low.max(hits.mid).max(hits.high)), 0);
    }
}

#[test]
fn the_beat_goes_on_when_the_drums_leave() {
    let mut song = Song::new(14.0);
    (0..16).for_each(|beat| song.kick(0.25 + f64::from(beat) * 0.5));
    // Nobody drums any more, and one long note stays.
    song.sing(8.0, 6.0, 220.0);
    let beats: Vec<f64> = song.beats(60.0).into_iter().filter(|at| (8.5..11.0).contains(at)).collect();
    assert!((4..=6).contains(&beats.len()), "{beats:?}");
    for at in beats {
        let off = ((at - 0.25) / 0.5 + 0.5).rem_euclid(1.0) - 0.5;
        assert!(off.abs() < 0.2, "a beat at {at}");
    }
}

#[test]
fn a_song_without_drums_still_knocks_on_the_beat() {
    let mut song = Song::new(14.0);
    for beat in 0..27 {
        song.sing(0.25 + f64::from(beat) * 0.5, 0.4, [440.0, 523.0, 659.0, 494.0][beat as usize % 4]);
    }
    let (mut knocks, mut last) = (0, 0.0);
    song.seen(60.0, |at, frame| {
        knocks += usize::from(at > 8.0 && at < 13.0 && frame.kick > 0.6 && last <= 0.6);
        last = frame.kick;
    });
    assert!((9..=11).contains(&knocks), "{knocks} in ten beats");
}

#[test]
fn one_broken_sample_does_not_end_the_hearing() {
    let song = drums();
    let hear = |broken: &[(usize, f32)]| {
        let mut feeler = Feeler::new(RATE as f64);
        let (mut tail, mut frame) = (Tail::new(feeler.needs() * 4), Frame { dt: 1.0 / 60.0, ..Frame::default() });
        for picture in 0..60 * 6 {
            for at in picture * RATE / 60..(picture + 1) * RATE / 60 {
                let value = broken.iter().find(|(place, _)| *place == at).map_or(song.sound[at] as f32, |(_, value)| *value);
                tail.push(value, value);
            }
            feeler.read(&tail, &mut frame, picture as f64 * 1000.0 / 60.0);
        }
        frame
    };
    let whole = hear(&[]);
    let broken = hear(&[(RATE * 2, f32::NAN), (RATE * 2 + 500, f32::INFINITY), (RATE * 2 + 900, f32::MAX)]);
    assert!((whole.level - broken.level).abs() < 0.05 && whole.level > 0.01, "{} and {}", whole.level, broken.level);
    let far = whole.spectrum.iter().zip(broken.spectrum).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max);
    assert!(far < 0.1 && broken.spectrum.iter().all(|value| value.is_finite()), "{far}");
}

#[test]
fn it_begins_anew_with_another_song() {
    let mut feeler = Feeler::new(RATE as f64);
    let mut tail = Tail::new(feeler.needs() * 4);
    let mut frame = Frame { dt: 0.01, ..Frame::default() };
    let song = drums();
    for (n, piece) in song.sound.chunks_exact(RATE / 100).enumerate() {
        piece.iter().for_each(|value| tail.push(*value as f32, *value as f32));
        feeler.read(&tail, &mut frame, n as f64 * 10.0);
    }
    let tempo = feeler.tempo();
    assert!((tempo.unwrap_or(0.0) - 120.0).abs() < 4.0);
    // Paused for half a minute, it still is the same song.
    let paused = song.sound.len() as f64 / RATE as f64 * 1000.0;
    (0..1800).for_each(|n| feeler.read(&tail, &mut frame, paused + n as f64 * 1000.0 / 60.0));
    assert!((feeler.tempo().unwrap_or(0.0) - 120.0).abs() < 4.0, "{tempo:?} became {:?}", feeler.tempo());
    feeler.forget();
    assert!(feeler.tempo().is_none());
}

#[test]
fn it_tells_notes_from_noise_and_knows_where_in_the_beat_it_is() {
    let (mut voice, mut sea) = (Song::new(4.0), Song::new(4.0));
    voice.sing(0.0, 4.0, 330.0);
    sea.add(0.0, 4.0, |t, noise| noise * 0.2 * (1.0 + (t * 6.0).sin()));
    let tonal = |song: &Song| {
        let mut last = 0.0;
        song.seen(60.0, |at, frame| last = if at < 3.5 { frame.tonal } else { last });
        last
    };
    assert!(tonal(&voice) > 0.7, "{}", tonal(&voice));
    assert!(tonal(&sea) < 0.25, "{}", tonal(&sea));
    drums().seen(60.0, |at, frame| {
        if (6.0..11.0).contains(&at) && frame.sure > 0.5 {
            // The two go round together, and the end of one beat is the beginning of the next.
            let off = ((at - 0.25) / 0.5 - frame.phase + 0.5).rem_euclid(1.0) - 0.5;
            assert!(off.abs() < 0.2, "at {at} it says {}", frame.phase);
        }
    });
}

#[test]
fn every_pitch_is_as_strong_as_it_was_played() {
    for size in [256, 1024, 4096] {
        let mut look = Look::new(size, 0.0);
        let (a, b) = (size / 16, size / 5);
        let wave = |at: usize, pitch: usize| (at as f64 * pitch as f64 / size as f64 * TAU).sin();
        let sound: Vec<f32> = (0..size).map(|i| (0.8 * wave(i, a) + 0.1 * wave(i, b)) as f32).collect();
        look.look(&sound);
        for (pitch, strong) in look.strong.iter().enumerate().skip(1) {
            // A tone reaches half as strong into the one on either side.
            let true_one = [(a, 0.8), (b, 0.1)].iter().map(|(at, much)| [1.0, 0.5, 0.0][pitch.abs_diff(*at).min(2)] * much).sum::<f64>();
            assert!((f64::from(*strong) - true_one).abs() < 0.001, "{size}: {strong} at {pitch}, not {true_one}");
        }
    }
}
