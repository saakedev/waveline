//! What stands out in the music right now. A finished mix fills every band most of the time, so its spectrum is nearly
//! flat and nearly still; pictures that follow it alone look asleep. This listens for what rises above the rest of the
//! sound and above the last second or two.

use crate::frame::{ease, Frame, Hits, Quiet};

const BANDS: usize = 64;
const NEAR: usize = 6;
const PARTS: [(usize, usize); 3] = [(0, 15), (20, 42), (46, 64)];

#[derive(Clone, Copy, Default)]
struct Part {
    usual: f64,
    best: f64,
}

pub struct Ear {
    usual: [f32; BANDS],
    parts: [Part; 3],
    slow: f64,
    drums: f64,
    quiet: Quiet,
    /// The loudest it was lately, and how long it has been resting.
    lead: f64,
    resting: f64,
    awake: bool,
}

impl Ear {
    pub fn new() -> Self {
        Self { usual: [0.0; BANDS], parts: [Part::default(); 3], slow: 0.0, drums: 0.0, quiet: Quiet::default(), lead: 0.0, resting: 0.0, awake: false }
    }

    pub fn reset(&mut self) {
        self.awake = false;
    }

    /// Fills `lift`, `hits` and `calm`, all 0 to 1.
    pub fn update(&mut self, frame: &mut Frame, dt: f64) {
        if !self.awake {
            self.usual = frame.spectrum;
            self.slow = frame.level;
            self.drums = 0.0;
            (self.quiet, self.lead, self.resting) = (Quiet::default(), 0.0, 0.0);
        }
        let heard = |i: usize| f64::from(frame.spectrum[i]);
        let mut sum: f64 = (0..NEAR).map(heard).sum();
        let mut count = NEAR as f64;
        for i in 0..BANDS {
            if i + NEAR < BANDS {
                sum += heard(i + NEAR);
                count += 1.0;
            }
            if i > NEAR {
                sum -= heard(i - NEAR - 1);
                count -= 1.0;
            }
            let value = heard(i);
            let usual = f64::from(self.usual[i]);
            let over_others = (value - sum / count).max(0.0);
            let over_usual = (value - usual).max(0.0);
            frame.lift[i] = (value * 0.22 + over_others * 1.9 + over_usual * 1.7).clamp(0.0, 1.0) as f32;
            self.usual[i] = (usual + (value - usual) * ease(dt, 1.2)) as f32;
        }
        let mut hits = [0.0; 3];
        for (n, (from, to)) in PARTS.into_iter().enumerate() {
            let part = &mut self.parts[n];
            let mut value: f64 = (from..to).map(|i| heard(i) / (to - from) as f64).sum();
            if n == 0 {
                value = value * 0.4 + frame.level * 0.6;
            }
            if !self.awake {
                part.usual = value;
            }
            let rise = (value - part.usual).max(0.0);
            part.usual += (value - part.usual) * ease(dt, if value > part.usual { 0.16 } else { 0.09 });
            // The strongest hits of the last few seconds set the scale, so soft drums count too.
            part.best = rise.max(part.best * (-dt / 3.5).exp()).max(0.035);
            hits[n] = (rise / part.best).clamp(0.0, 1.0);
        }
        if !frame.knows_hits {
            let mean = |from: usize, to: usize| frame.lift[from..to].iter().map(|value| f64::from(*value)).sum::<f64>() / (to - from) as f64;
            frame.hits = Hits {
                low: (hits[0] * (frame.level * 2.0).clamp(0.0, 1.0)).max(frame.kick),
                mid: hits[1],
                high: hits[2],
                bass: mean(2, 15),
                tune: mean(22, 45),
                finger: None,
            };
        }
        // The broad bass meter also contains the lower notes of a voice. In
        // sparse passages follow the line and the touch of individual notes
        // above and below the recent level, without inventing drum hits.
        if frame.knows_hits {
            let deep = f64::from(frame.spectrum[..9].iter().copied().fold(0.0, f32::max));
            self.drums = deep.max(frame.hits.low).max(self.drums - dt * 0.5);
            let sparse = ((0.62 - self.drums) * 3.0).clamp(0.0, 1.0) * ((frame.tonal - 0.35) * 3.0).clamp(0.0, 1.0);
            let phrase = (frame.level - self.slow) * 0.8 + frame.hits.tune * 0.18;
            frame.energy = (frame.energy + sparse * phrase).clamp(0.0, 1.0);
            self.follow(frame, sparse, dt);
        } else {
            frame.quiet = Quiet::default();
        }
        self.awake = true;
        self.slow += (frame.level - self.slow) * ease(dt, if frame.level > self.slow { 0.5 } else { 1.4 });
        frame.calm = (1.0 - self.slow * 1.7).clamp(0.0, 1.0);
    }

    /// The line of a soft song: who sings or plays it, where it goes, and where it breathes.
    fn follow(&mut self, frame: &mut Frame, sparse: f64, dt: f64) {
        // From about 150 to 2000 Hz, where voices and the right hand are.
        let bands = &frame.spectrum[14..42];
        let peak = f64::from(bands.iter().copied().fold(0.0, f32::max));
        // A room holds every pitch up between two phrases. How loud it is as a whole tells them apart.
        self.lead = frame.level.max(self.lead * (-dt / 8.0).exp()).max(0.06);
        let strong = ((frame.level / self.lead - 0.15) / 0.6).clamp(0.0, 1.0);
        let quiet = &mut self.quiet;
        quiet.amount += (sparse - quiet.amount) * ease(dt, if sparse > quiet.amount { 0.5 } else { 0.1 });
        quiet.voice += (strong - quiet.voice) * ease(dt, if strong > quiet.voice { 0.03 } else { 0.15 });
        if strong > 0.25 && peak > 0.1 {
            let (mut sum, mut weighed) = (1e-9, 0.0);
            for (i, band) in bands.iter().enumerate() {
                let weight = (f64::from(*band) / peak).powi(12);
                sum += weight;
                weighed += weight * i as f64 / (bands.len() - 1) as f64;
            }
            quiet.line += (weighed / sum - quiet.line) * ease(dt, 0.07);
        }
        self.resting = if quiet.voice < 0.35 { self.resting + dt } else { 0.0 };
        let breath = ((self.resting - 0.05) / 0.35).clamp(0.0, 1.0);
        quiet.breath += (breath - quiet.breath) * ease(dt, 0.06);
        quiet.touch = frame.hits.tune.max(frame.hits.bass);
        let amount = quiet.amount;
        frame.quiet = Quiet { amount, voice: quiet.voice * amount, line: quiet.line, touch: quiet.touch * amount, breath: quiet.breath * amount };
    }
}
