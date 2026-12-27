//! What weight does to a planet. It hangs in a well of gravity and is as heavy as it looks: a bass note moves all of it, a
//! kick runs through its ground as a wave, whatever is thrown up falls back, and a drop leaves it on another orbit. When
//! nothing plays it comes to rest. Everything goes in steps of a fixed length, so a screen of 60 pictures a second and one
//! of 180 see the same planet. Nothing is drawn here.

use crate::frame::{ease, Frame};
use crate::math::{add, cross, normal, times, toward, V3, V4};

/// Seconds in one step.
pub const STEP: f64 = 1.0 / 240.0;
/// So many waves are on the ground at once, and so many clouds of dust in the air.
pub const WAVES: usize = 8;
pub const CLOUDS: usize = 10;
/// Seconds until a wave is over.
pub const LASTS: f64 = 3.2;
/// Nothing happened yet.
const LONG_AGO: f64 = 99.0;

/// Something on a spring that has weight: it overshoots, and then it settles.
#[derive(Clone, Copy, Default)]
pub struct Swing {
    pub at: f64,
    pub speed: f64,
}

impl Swing {
    /// `often` is how many times a second it would swing for ever, `rub` how soon it stops, 1 for no overshooting.
    pub fn step(&mut self, aim: f64, often: f64, rub: f64) {
        let pull = std::f64::consts::TAU * often;
        self.speed += ((aim - self.at) * pull * pull - self.speed * 2.0 * rub * pull) * STEP;
        self.at += self.speed * STEP;
    }
}

/// Where something was struck, as a direction from the middle, how many seconds ago, and how hard. A drum strikes wide.
#[derive(Clone, Copy)]
pub struct Wave {
    pub from: V3,
    pub ago: f64,
    pub hard: f64,
    pub wide: f64,
}

/// Dust that was thrown up: how long ago, how hard, and a number of its own.
#[derive(Clone, Copy)]
pub struct Cloud {
    pub ago: f64,
    pub hard: f64,
    pub seed: f64,
}

/// Notices when a value jumps up, whatever the time between two pictures.
#[derive(Clone, Copy, Default)]
struct Edge {
    low: f64,
    since: f64,
}

impl Edge {
    /// How hard, if it did just now.
    fn rises(&mut self, value: f64, dt: f64) -> Option<f64> {
        self.since += dt;
        // What was struck only fades, so any way up is a new one.
        let up = value > self.low + 0.12 && value > 0.2 && self.since > 0.045;
        self.low = value;
        if up {
            self.since = 0.0;
        }
        up.then_some(value)
    }
}

pub struct Body {
    /// Time that is not yet a whole step.
    left: f64,
    /// How far all of it has been pushed from where it hangs.
    pub place: [Swing; 3],
    /// How flat it is: below nought it stands tall.
    pub squash: Swing,
    /// How large it is, next to how large it is at rest. Gravity wins while something builds up.
    pub size: Swing,
    /// How far it has turned, and how fast, in turns of one radian.
    pub angle: f64,
    pub spin: f64,
    /// Which way its axis leans, sideways and towards whoever looks. It is a top: pushed one way it goes the other.
    pub lean: [Swing; 2],
    /// The same for the rings, which follow what they hang on.
    pub rings: [Swing; 2],
    /// How far the innermost ring has gone round, and how far apart the rings are.
    pub round: f64,
    pub reach: Swing,
    /// Where it is on the orbit a drop has thrown it on.
    pub orbit: [Swing; 2],
    way: f64,
    pub waves: [Wave; WAVES],
    pub clouds: [Cloud; CLOUDS],
    /// Seconds since the last snare went through the rings, and since the last kick did, and how hard they were.
    pub shaken: [[f64; 2]; 2],
    /// How much of the sound is noise, which roughens the ground.
    pub rough: f64,
    edges: [Edge; 5],
    next: [usize; 2],
    count: f64,
    drop: f64,
    side: f64,
}

impl Default for Body {
    fn default() -> Self {
        Self {
            left: 0.0,
            place: [Swing::default(); 3],
            squash: Swing::default(),
            size: Swing { at: 1.0, speed: 0.0 },
            angle: 0.0,
            spin: 0.12,
            lean: [Swing::default(); 2],
            rings: [Swing::default(); 2],
            round: 0.0,
            reach: Swing { at: 1.0, speed: 0.0 },
            orbit: [Swing::default(); 2],
            way: 0.0,
            waves: [Wave { from: [0.0, 1.0, 0.0], ago: LONG_AGO, hard: 0.0, wide: 0.0 }; WAVES],
            clouds: [Cloud { ago: LONG_AGO, hard: 0.0, seed: 0.0 }; CLOUDS],
            shaken: [[LONG_AGO, 0.0]; 2],
            rough: 0.3,
            edges: [Edge::default(); 5],
            next: [0; 2],
            count: 0.0,
            drop: 0.0,
            side: 1.0,
        }
    }
}

impl Body {
    /// One picture. What is heard pushes it, and then as much time goes by as there is between two pictures.
    pub fn read(&mut self, frame: &Frame) {
        // After a long pause it goes on where it was.
        let dt = frame.dt.clamp(0.0, 0.1);
        if dt == 0.0 {
            return;
        }
        let hits = [frame.hits.low, frame.hits.mid, frame.hits.high, frame.hits.bass, frame.hits.tune];
        let mut struck = [None; 5];
        for (to, (edge, value)) in struck.iter_mut().zip(self.edges.iter_mut().zip(hits)) {
            *to = edge.rises(value, dt).filter(|_| frame.signal);
        }
        let [kick, snare, hat, bass, tune] = struck;
        if let Some(hard) = kick {
            // The low end is struck, and all of the ground gives way.
            self.strike([0.0, -1.0, 0.0], hard, 1.0);
            self.squash.speed += 2.1 * hard;
            self.place[2].speed += 0.55 * hard;
            self.shaken[1] = [0.0, hard];
        }
        if let Some(hard) = snare {
            self.shaken[0] = [0.0, hard];
            self.squash.speed -= 0.7 * hard;
        }
        if let Some(hard) = hat {
            self.count += 1.0;
            self.clouds[self.next[1]] = Cloud { ago: 0.0, hard, seed: (self.count * 0.618).fract() };
            self.next[1] = (self.next[1] + 1) % CLOUDS;
        }
        if let Some(hard) = bass {
            // All of it, now to this side and now to that.
            self.side = -self.side;
            self.place[0].speed += 0.62 * hard * self.side;
            self.place[1].speed -= 0.85 * hard;
            self.lean[0].speed += 0.75 * hard * self.side;
        }
        if let Some(hard) = tune {
            // Every circle of latitude is a pitch. The note strikes where it lives, on the side that can be seen.
            let loudest = || (22..60).max_by(|a, b| frame.lift[*a].total_cmp(&frame.lift[*b])).unwrap_or(32) as f64 / 63.0;
            let pitch = frame.hits.finger.unwrap_or_else(loudest);
            let up = (pitch * 2.0 - 1.0) * 0.92;
            self.count += 1.0;
            let around = 1.57 + ((self.count * 0.382).fract() - 0.5) * 1.9 + self.angle;
            let belt = (1.0 - up * up).sqrt();
            self.strike([around.cos() * belt, up, around.sin() * belt], hard, 0.0);
        }
        if frame.drop > self.drop + 0.3 {
            // Thrown out of the well, on another way round than the last time.
            self.way += 2.4;
            let (sin, cos) = self.way.sin_cos();
            self.orbit[0].speed += 2.5 * cos.signum() * (0.6 + 0.4 * cos.abs());
            self.orbit[1].speed += 3.4;
            self.lean[1].speed += 2.2 * sin.signum();
            self.reach.speed += 5.5;
            self.spin += 2.4;
        }
        self.drop = frame.drop;

        let quiet = 1.0 - frame.rest;
        toward(&mut self.rough, (1.0 - frame.tonal) * quiet, ease(dt, 0.5));
        // It turns once in four bars, as far as anybody knows how long these are.
        let pace = if frame.bpm > 0.0 { (frame.bpm / 120.0).clamp(0.6, 1.5) } else { 1.0 };
        let turns = 0.10 + quiet * pace * (0.16 + 0.62 * frame.energy + 0.5 * frame.drop);
        // Just before a beat it draws itself in.
        let draws = frame.sure * quiet * 0.02 * ((frame.phase - 0.7).max(0.0) / 0.3).powi(2);
        let size = 1.0 - 0.17 * frame.tension - draws + 0.03 * frame.energy * quiet;
        let flat = 0.05 + 0.10 * frame.bass * quiet;
        self.left += dt;
        while self.left >= STEP {
            self.left -= STEP;
            // What is small turns faster, as long as nobody holds it.
            let was = self.size.at;
            self.size.step(size, 0.9, 0.5);
            self.spin *= (was / self.size.at).powi(2);
            self.spin += (turns - self.spin) * ease(STEP, 2.2);
            self.angle += self.spin * STEP;
            self.squash.step(flat + self.spin * self.spin * 0.015, 1.9, 0.2);
            for place in &mut self.place {
                place.step(0.0, 0.85, 0.32);
            }
            // The two ways of leaning push each other, the harder the faster it turns.
            let [a, b] = [self.lean[0].speed, self.lean[1].speed];
            let push = 2.6 * (0.5 + self.spin) * STEP;
            self.lean[0].speed -= b * push;
            self.lean[1].speed += a * push;
            for (lean, rings) in self.lean.iter_mut().zip(&mut self.rings) {
                lean.step(0.0, 0.33, 0.22);
                rings.step(lean.at, 0.7, 0.3);
            }
            for orbit in &mut self.orbit {
                orbit.step(0.0, 0.17, 0.2);
            }
            self.reach.step(1.0 - 0.16 * frame.tension, 0.45, 0.24);
            self.round += (0.22 + 1.5 * self.spin) * STEP;
        }
        self.waves.iter_mut().for_each(|wave| wave.ago = (wave.ago + dt).min(LONG_AGO));
        self.clouds.iter_mut().for_each(|cloud| cloud.ago = (cloud.ago + dt).min(LONG_AGO));
        self.shaken.iter_mut().for_each(|shaken| shaken[0] = (shaken[0] + dt).min(LONG_AGO));
    }

    fn strike(&mut self, from: V3, hard: f64, wide: f64) {
        self.waves[self.next[0]] = Wave { from, ago: 0.0, hard, wide };
        self.next[0] = (self.next[0] + 1) % WAVES;
    }

    /// Which way the axis points when it leans by so much.
    fn axis(lean: [Swing; 2], at: f64) -> V3 {
        let [side, near] = lean.map(|lean| (lean.at * 0.55).clamp(-0.5, 0.5));
        // At rest it leans to the left and a little towards whoever looks, as it always did.
        normal([-0.41 + side, 0.87, 0.30 + near + 0.05 * (at * 0.13).sin()])
    }

    /// Three directions to lay the ground along, turned as far as it is: right, up, and near.
    pub fn stands(&self, at: f64) -> [V3; 3] {
        let up = Self::axis(self.lean, at);
        let right = normal(cross(up, [0.0, 0.0, 1.0]));
        let near = cross(right, up);
        let (sin, cos) = self.angle.sin_cos();
        [add(times(right, cos), times(near, -sin)), up, add(times(right, sin), times(near, cos))]
    }

    /// The same for the rings. They do not turn as one, so this only says which way they lie.
    pub fn lies(&self, at: f64) -> [V3; 3] {
        let up = Self::axis(self.rings, at);
        let right = normal(cross(up, [0.0, 0.0, 1.0]));
        [right, up, cross(right, up)]
    }

    /// Where its middle is, and nearer than usual by how much.
    pub fn hangs(&self) -> V4 {
        let [x, y, z] = self.place.map(|place| place.at);
        let [side, near] = self.orbit.map(|orbit| orbit.at);
        [x * 0.30 + side * 0.30, y * 0.24 + side * 0.08, (z * 0.42 + near * 0.32).clamp(-0.6, 0.62), 0.0]
    }
}

/// How the ground moves after it was struck, for every angle away from there (across) and every moment since (down): a wave
/// on a deep sea that covers a whole planet, as the sum of all the ways in which a ball can ring. It runs round to the far
/// side, comes together there, and runs back. The first number is for a note, which strikes one place, the second for a
/// drum. Four numbers to a place, because that is what a picture has.
pub fn rings(wide: usize, high: usize) -> Vec<f32> {
    const TONES: usize = 44;
    let mut all = vec![0.0f32; wide * high * 4];
    let mut most = [1e-9f64; 2];
    let parts: Vec<[f64; 5]> = (1..TONES)
        .map(|tone| {
            let l = tone as f64;
            // Long waves run at one speed, short ones a little ahead of them, and those are the first to go.
            let fast = 1.75 * (l * (l + 1.0) * (1.0 + 0.0012 * l * l)).sqrt();
            let gone = 0.45 + 0.0065 * l * l;
            let size = |spread: f64| (l + 0.5) * (-(l * spread).powi(2) / 2.0).exp();
            [l, fast, gone, size(0.10), size(0.30)]
        })
        .collect();
    for x in 0..wide {
        let cos = (std::f64::consts::PI * x as f64 / (wide - 1) as f64).cos();
        let mut legendre = [1.0, cos];
        let mut shape = vec![];
        for [l, ..] in &parts {
            shape.push(legendre[1]);
            legendre = [legendre[1], ((2.0 * l + 1.0) * cos * legendre[1] - l * legendre[0]) / (l + 1.0)];
        }
        for y in 0..high {
            let t = LASTS * y as f64 / (high - 1) as f64;
            let mut sums = [0.0; 2];
            for ([_, fast, gone, note, drum], shape) in parts.iter().zip(&shape) {
                // It is pushed in, and comes up again as a ring.
                let now = shape * (fast * t).sin() * (-gone * t).exp();
                sums[0] += note * now;
                sums[1] += drum * now;
            }
            // Nothing is left when it is taken away.
            let end = ((LASTS - t) / 0.6).clamp(0.0, 1.0);
            for (side, sum) in sums.iter().enumerate() {
                all[(y * wide + x) * 4 + side] = (sum * end) as f32;
                most[side] = most[side].max(sum.abs());
            }
        }
    }
    for place in all.chunks_exact_mut(4) {
        (place[0], place[1]) = (place[0] / most[0] as f32, place[1] / most[1] as f32);
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frame::Hits;

    /// A song of numbers: kicks, notes and hats, a climb and a drop, and then nothing.
    fn play(pictures: f64, mut look: impl FnMut(f64, &Body)) {
        let mut body = Body::default();
        for picture in 1..=(20.0 * pictures) as usize {
            let t = picture as f64 / pictures;
            let on = t < 12.0;
            let since = |every: f64, from: f64| if on { (-((t - from).rem_euclid(every)) / 0.2).exp() } else { 0.0 };
            let mut frame = Frame { dt: 1.0 / pictures, time: t, signal: on, rest: if on { 0.0 } else { 1.0 }, ..Frame::default() };
            frame.hits =
                Hits { low: since(0.5, 0.0), mid: since(1.0, 0.5), high: since(0.25, 0.0), bass: since(0.75, 0.2), tune: since(0.6, 0.1), finger: None };
            (frame.energy, frame.bpm, frame.level) = (if on { 0.6 } else { 0.1 }, 120.0, 0.5);
            frame.tension = if (5.0..8.0).contains(&t) { (t - 5.0) / 3.0 } else { 0.0 };
            frame.drop = if t >= 8.0 { (-(t - 8.0) / 2.6).exp() } else { 0.0 };
            body.read(&frame);
            look(t, &body);
        }
    }

    fn numbers(body: &Body) -> [f64; 14] {
        let [x, y, z, _] = body.hangs();
        let [side, up, _] = body.stands(0.0);
        let [_, lies, _] = body.lies(0.0);
        [x, y, z, body.squash.at, body.size.at, body.reach.at, body.angle * 0.1, body.round * 0.1, side[0], side[2], up[0], up[2], lies[0], lies[2]]
    }

    #[test]
    fn a_fast_screen_sees_the_same_planet() {
        let film = |pictures: f64| {
            let mut seen = vec![];
            play(pictures, |t, body| {
                if (t * 10.0 + 1e-6).fract() < 10.0 / pictures * 0.9 {
                    seen.push(numbers(body));
                }
            });
            seen
        };
        let (slow, fast) = (film(60.0), film(180.0));
        assert_eq!(slow.len(), fast.len());
        let mut ranges = [[f64::MAX, f64::MIN]; 14];
        slow.iter().for_each(|now| ranges.iter_mut().zip(now).for_each(|(range, now)| *range = [range[0].min(*now), range[1].max(*now)]));
        // What is struck is only noticed with the next picture, so they are a hundredth of a second apart.
        for (i, [low, high]) in ranges.into_iter().enumerate() {
            let off = slow.iter().zip(&fast).map(|(a, b)| (a[i] - b[i]).abs()).fold(0.0, f64::max);
            assert!(high - low > 0.02, "{i} never moves");
            assert!(off < 0.08 * (high - low), "{i} is off by {off:.4} of {:.4}", high - low);
        }
    }

    #[test]
    fn every_screen_sees_what_fingers_strike_and_where() {
        for pictures in [30.0, 60.0, 120.0, 180.0, 240.0] {
            let (mut greets, mut touch, mut body, mut frame) = (crate::song::greeting(), crate::song::Touch::default(), Body::default(), Frame::default());
            (frame.dt, frame.signal) = (1.0 / pictures, true);
            let (mut waves, mut taps) = (vec![], [(5.0, 0.03), (5.6, 0.97), (6.2, 0.5)].into_iter().peekable());
            for picture in 1..=(12.0 * pictures) as usize {
                let t = picture as f64 / pictures;
                greets(&mut frame, t * 1000.0);
                if let Some((_, pitch)) = taps.next_if(|(at, _)| t >= *at) {
                    touch.strike(pitch);
                }
                touch.lay(&mut frame, t * 1000.0);
                body.read(&frame);
                waves.extend(body.waves.iter().filter(|wave| wave.ago > 0.0 && wave.ago < 1.5 / pictures).map(|wave| wave.from[1]));
            }
            // The start screen strikes at 3.6 and 8.4 s, and in between three taps: one low, one high, one in the middle.
            assert_eq!(waves.len(), 5, "{waves:?} at {pictures}");
            assert!(waves[1] < -0.8 && waves[2] > 0.8 && waves[3].abs() < 0.1, "{waves:?} at {pictures}");
        }
    }

    #[test]
    fn it_swings_and_comes_to_rest() {
        let (mut most, mut last) = ([0.0f64; 3], [9.0; 3]);
        play(60.0, |t, body| {
            let moves = [body.place[1].at.abs(), body.squash.speed.abs(), body.orbit[0].at.abs()];
            if t < 12.0 {
                most = std::array::from_fn(|i| most[i].max(moves[i]));
            }
            last = moves;
        });
        assert!(most.iter().all(|most| *most > 0.05), "{most:?}");
        assert!(last.iter().zip(most).all(|(last, most)| *last < most * 0.08), "{last:?} of {most:?}");
    }

    #[test]
    fn a_climb_makes_it_small_and_quick() {
        let mut seen = vec![];
        play(60.0, |t, body| seen.push((t, body.size.at, body.spin)));
        let at = |t: f64| seen.iter().find(|(at, ..)| *at >= t).copied().unwrap_or_default();
        assert!(at(7.9).1 < at(4.9).1 - 0.1, "it does not shrink");
        assert!(at(7.9).2 > at(4.9).2 * 1.1, "it does not turn faster");
    }

    #[test]
    fn a_wave_runs_to_the_far_side_and_dies() {
        let (wide, high) = (64, 128);
        let table = rings(wide, high);
        let row = |t: f64| (t / LASTS * (high - 1) as f64) as usize;
        let top = |t: f64| (0..wide).max_by(|a, b| table[(row(t) * wide + a) * 4].total_cmp(&table[(row(t) * wide + b) * 4])).unwrap_or(0);
        assert!(top(0.4) > 4 && top(0.8) > top(0.4) + 8 && top(1.2) > top(0.8) + 8, "{} {} {}", top(0.4), top(0.8), top(1.2));
        assert!(table[..wide * 4].iter().all(|value| value.abs() < 1e-3), "it begins with a jump");
        assert!(table[(high - 1) * wide * 4..].iter().all(|value| value.abs() < 1e-3), "it is cut off");
        assert!(table.iter().all(|value| value.abs() <= 1.0));
    }
}
