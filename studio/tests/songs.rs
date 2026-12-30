//! Every kind of file a song comes in, each the same five steps: 300 Hz in the first second, 500 in the next, and so on.
#![cfg(feature = "files")]

use std::fs::File;
use std::path::Path;
use studio::reel::{is_song, Reel};

fn open(name: &str) -> Reel {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/songs").join(name);
    assert!(is_song(name), "{name}");
    Reel::open(File::open(path).expect("the file is there"), name).unwrap_or_else(|why| panic!("{name}: {why}"))
}

/// How often a second the wave rises through the middle.
fn pitch(sound: &[[f32; 2]], rate: u32) -> f64 {
    let rises = sound.windows(2).filter(|pair| pair[0][0] < 0.0 && pair[1][0] >= 0.0).count();
    rises as f64 * f64::from(rate) / sound.len() as f64
}

/// `count` frames from where the reel is.
fn take(reel: &mut Reel, count: usize) -> (u64, Vec<[f32; 2]>) {
    let (mut from, mut sound) = (None, vec![]);
    while sound.len() < count {
        let Some((at, piece)) = reel.next() else { break };
        from.get_or_insert(at);
        sound.extend_from_slice(piece);
    }
    sound.truncate(count);
    (from.unwrap_or(0), sound)
}

fn steps(name: &str, tagged: bool, covered: bool) {
    let mut reel = open(name);
    let about = reel.about();
    if tagged {
        assert_eq!((about.title.as_str(), about.artist.as_str(), about.album.as_str()), ("Señal", "Tester", "Steps"), "{name}");
    }
    assert_eq!(about.cover.is_some(), covered, "{name}");
    let rate = reel.rate();
    let second = rate as usize;
    let (from, whole) = take(&mut reel, second * 20);
    assert_eq!(from, 0, "{name}");
    let long = whole.len() as f64 / f64::from(rate);
    assert!((long - 5.0).abs() < 0.12, "{name} is {long} s long");
    assert!((about.seconds - long).abs() < 0.12, "{name} says {} s", about.seconds);
    for step in 0..5 {
        let heard = pitch(&whole[step * second + second / 4..step * second + second * 3 / 4], rate);
        assert!((heard - (300 + 200 * step) as f64).abs() < 6.0, "{name}: {heard} Hz in second {step}");
    }
    // Jumps go where they are meant to, forward and back.
    for step in [3, 1, 4, 0] {
        assert!(reel.seek(step as f64 + 0.25), "{name}");
        let (at, heard) = take(&mut reel, second / 2);
        assert!((at as f64 / f64::from(rate) - (step as f64 + 0.25)).abs() < 0.03, "{name}: asked for {step}.25 and got frame {at}");
        let heard = pitch(&heard, rate);
        assert!((heard - (300 + 200 * step) as f64).abs() < 8.0, "{name}: {heard} Hz after a jump to second {step}");
    }
}

#[test]
fn mp3() {
    steps("steps.mp3", true, true);
}

#[test]
fn flac() {
    steps("steps.flac", true, true);
}

#[test]
fn m4a() {
    steps("steps.m4a", true, true);
    steps("alac.m4a", true, false);
}

#[test]
fn he_aac_keeps_its_speed() {
    steps("steps-he.m4a", false, false);
}

#[test]
fn ogg() {
    steps("steps.ogg", true, false);
    steps("steps.opus", true, false);
}

#[test]
fn plain() {
    steps("steps.wav", true, false);
    steps("steps.aiff", false, false);
    steps("steps.aac", false, false);
}
