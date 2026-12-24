//! Wrath: a carved temple guardian hanging in true black, unfolded out of itself. Behind it shoulders a larger one, and
//! out of its open mouth peers a smaller one. In a build-up every face shuts its eyes, the lacquer sinks into the dark
//! and a crack runs through the wood. On the drop the mask in front splits along it, and you are pushed through into the
//! one behind, which is awake, while the broken halves hang at the edges until the next part.

use crate::frame::ease;
use crate::gl::Program;
use crate::math::{glide, luck, mix, smoothstep, toward, V3, V4};
use crate::{Kit, Scene};

#[derive(Clone)]
struct Mask {
    seed: f64,
    jaw: f64,
    jawing: f64,
    shut: f64,
    tongue: f64,
    brow: f64,
    tusk: f64,
    third: f64,
    look: [f64; 2],
    side: [f64; 2],
    yaw: f64,
    pitch: f64,
}

impl Mask {
    fn new(seed: f64) -> Self {
        Self {
            seed,
            jaw: 0.22,
            jawing: 0.0,
            shut: 0.0,
            tongue: 0.0,
            brow: 0.2,
            tusk: 0.15,
            third: 0.2,
            look: [0.0; 2],
            side: [(luck(seed * 3.1) - 0.5) * 0.7, (luck(seed * 5.7) - 0.5) * 0.35 + 0.16],
            yaw: (luck(seed * 7.9) - 0.5) * 0.55,
            pitch: (luck(seed * 11.3) - 0.5) * 0.18,
        }
    }

    /// The jaw hangs on a spring.
    fn chew(&mut self, aim: f64, stiff: f64, dt: f64) {
        let steps = (dt / 0.016).ceil().max(1.0);
        let h = dt / steps;
        for _ in 0..steps as i32 {
            self.jawing += ((aim - self.jaw) * stiff - self.jawing * 8.2) * h;
            self.jaw = (self.jaw + self.jawing * h).clamp(0.0, 1.05);
        }
    }

    /// Eyes that roll about, or are fixed on whoever watches.
    fn stare(&mut self, travel: f64, speed: f64, phase: f64, fixed: f64, dt: f64) {
        let x = (travel * speed + phase).sin() * 0.58 + 0.18 * (travel * speed * 2.13).sin();
        let y = (travel * speed * 0.83 + phase * 1.7).cos() * 0.38;
        let part = ease(dt, if fixed > 0.5 { 0.06 } else { 0.22 });
        toward(&mut self.look[0], mix(x, 0.0, fixed), part);
        toward(&mut self.look[1], mix(y, 0.0, fixed), part);
    }

    fn acts(&self) -> V4 {
        [self.jaw, self.shut, self.tongue, self.brow]
    }
    fn extra(&self) -> V4 {
        [self.tusk, self.third, self.look[0], self.look[1]]
    }
}

/// How a part of the song looks at it.
struct View {
    eye: V3,
    aim: V3,
    zoom: f64,
    roll: f64,
    folding: i32,
    behind: [f64; 2],
    light: f64,
}

const VIEWS: [View; 5] = [
    View { eye: [0.08, -0.06, 3.05], aim: [-0.14, 0.04, 0.0], zoom: 2.05, roll: 0.0, folding: 0, behind: [-1.42, 0.42], light: -1.18 },
    View { eye: [-0.08, -0.46, 2.92], aim: [0.12, 0.18, 0.0], zoom: 1.95, roll: 0.0, folding: 1, behind: [1.38, 0.52], light: 1.15 },
    View { eye: [0.46, 0.10, 3.02], aim: [0.08, 0.04, 0.0], zoom: 1.76, roll: 0.0, folding: 2, behind: [1.44, -0.18], light: -1.12 },
    View { eye: [-0.30, 0.02, 2.78], aim: [-0.02, 0.12, 0.0], zoom: 3.7, roll: -0.16, folding: 0, behind: [-1.32, -0.14], light: 1.24 },
    View { eye: [0.22, 0.24, 3.12], aim: [0.10, -0.02, 0.0], zoom: 2.0, roll: 0.07, folding: 0, behind: [1.35, 0.44], light: -1.26 },
];

struct Wrath {
    picture: Program,
    seed: f64,
    hero: Mask,
    back: Mask,
    child: Mask,
    /// The mask that broke, and how long ago.
    broken: Option<f64>,
    broken_seed: f64,
    split: f64,
    push: f64,
    was: f64,
    beat: i64,
    sustain: f64,
    part: i64,
    eye: V3,
    aim: V3,
    roll: f64,
    zoom: f64,
    spin: f64,
    dim: f64,
    fixed: f64,
}

pub fn make(kit: &Kit) -> Box<dyn Scene> {
    Box::new(Wrath {
        picture: Program::new(&kit.gl, None, shader!("wrath.frag")),
        seed: 1.7 + 3.17 + 5.43,
        hero: Mask::new(1.7),
        back: Mask::new(1.7 + 3.17),
        child: Mask::new(1.7 + 3.17 + 5.43),
        broken: None,
        broken_seed: 0.0,
        split: 99.0,
        push: 0.0,
        was: 0.0,
        beat: -1,
        sustain: 0.0,
        part: 0,
        eye: [0.24, -0.06, 3.05],
        aim: [0.02, 0.04, 0.0],
        roll: 0.0,
        zoom: 1.78,
        spin: 0.0,
        dim: 0.2,
        fixed: 0.0,
    })
}

impl Wrath {
    fn next(&mut self, on: f64) -> Mask {
        self.seed += on;
        Mask::new(self.seed)
    }
}

impl Scene for Wrath {
    fn draw(&mut self, kit: &Kit) {
        let frame = &kit.frame;
        let (dt, time, travel, kick, tension, drop) = (frame.dt, frame.time, frame.travel, frame.kick, frame.tension, frame.drop);
        let (energy, bass, rest, chapters) = (frame.energy, frame.bass, frame.rest, frame.chapters);
        let ease = |seconds: f64| ease(dt, seconds);
        let view = &VIEWS[chapters.rem_euclid(VIEWS.len() as i64) as usize];
        // The mean of the notes from here to there.
        let notes = |from: f64, to: f64| {
            let some = &frame.lift[(from * 63.0).floor() as usize..=((to * 63.0).ceil() as usize).min(63)];
            some.iter().map(|lift| f64::from(*lift)).sum::<f64>() / some.len() as f64
        };
        if chapters != self.part {
            self.part = chapters;
            if self.broken.is_some_and(|age| age > 2.0) {
                self.broken = None;
            }
        }
        self.split += dt;
        self.broken = self.broken.map(|age| age + dt);
        let hit = drop > self.was + 0.25 && self.split > 1.8;
        self.was = drop;
        if hit {
            self.broken_seed = self.hero.seed;
            (self.broken, self.split, self.push) = (Some(0.0), 0.0, 1.0);
            self.hero = Mask { jaw: 0.96, jawing: 3.4, shut: 0.0, third: 0.95, ..self.back.clone() };
            self.back = self.next(4.31);
            self.child = self.next(2.71);
            self.fixed = 2.8;
        }
        // Through and in the middle within three quarters of a second.
        self.push = (self.push - dt * 1.35).max(0.0);
        let push = self.push;
        let sustain = if (frame.level > 0.28 || bass > 0.30) && rest < 0.4 { 1.0 } else { 0.0 };
        toward(&mut self.sustain, sustain, ease(if sustain > 0.0 { 0.55 } else { 0.35 }));
        let tongue = if rest > 0.5 { 0.0 } else { ((self.sustain - 0.18) * 1.45 * (0.45 + 0.55 * frame.mid + 0.45 * energy)).clamp(0.0, 1.0) };
        if frame.beat && frame.beats != self.beat {
            self.beat = frame.beats;
            if kick > 0.30 || luck(frame.beats as f64 * 7.1) > 0.55 {
                self.fixed = 0.72;
            }
            self.hero.jawing += 4.6 * kick + 1.4;
            self.back.jawing += 2.4 * kick;
            self.child.jawing += 3.4 * kick;
        }
        self.fixed = (self.fixed - dt).max(0.0);
        let (low, mid, high) = (notes(0.04, 0.26), notes(0.28, 0.60), notes(0.64, 0.94));
        let (hero, back, child) = (&mut self.hero, &mut self.back, &mut self.child);

        let jaw = if rest > 0.5 {
            0.06 + 0.05 * (time * 0.95).sin()
        } else {
            (0.26 + bass * 0.42 + energy * 0.26 + if tension > 0.45 { tension * 0.16 } else { 0.0 } + push * 0.48).clamp(0.0, 1.0)
        };
        hero.chew(jaw, 68.0, dt);
        back.chew((jaw * 0.75 + 0.14 * (travel * 0.9).sin()).clamp(0.0, 1.0), 44.0, dt);
        child.chew((0.32 + mid * 0.8 + push * 0.4).clamp(0.0, 1.0), 54.0, dt);

        let shut = if rest > 0.5 {
            1.0
        } else if tension > 0.22 {
            smoothstep(0.20, 0.76, tension)
        } else {
            0.0
        };
        glide(&mut hero.shut, shut, dt, 0.36, 0.12);
        toward(&mut back.shut, shut, ease(0.40));
        toward(&mut child.shut, shut, ease(0.30));
        glide(&mut hero.tongue, tongue, dt, 0.32, 0.26);
        toward(&mut back.tongue, tongue * 0.35, ease(0.45));
        toward(&mut hero.brow, (0.18 + mid * 1.45 + frame.treble * 0.35 + tension * 0.45).clamp(0.0, 1.2), ease(0.09));
        toward(&mut back.brow, (0.22 + mid * 1.1).clamp(0.0, 1.2), ease(0.14));
        toward(&mut child.brow, (0.35 + high * 1.2).clamp(0.0, 1.2), ease(0.12));
        toward(&mut hero.tusk, (low * 1.6 + bass * 0.5).clamp(0.0, 1.2), ease(0.08));
        toward(&mut back.tusk, (low * 1.3 + bass * 0.4).clamp(0.0, 1.2), ease(0.12));
        child.tusk = (low * 1.1).clamp(0.0, 1.0);
        let third = (if chapters % 3 == 2 { 0.90 } else { 0.32 } + mid * 0.9 + drop * 0.85).clamp(0.0, 1.0) * (1.0 - shut);
        toward(&mut hero.third, third, ease(0.22));
        toward(&mut back.third, third * 0.9, ease(0.25));
        child.third = 0.0;

        // Fixed on you on the beat, in the build-up and on the drop, and rolling wildly in between.
        let fixed: f64 = if self.fixed > 0.0 || tension > 0.35 || drop > 0.15 { 1.0 } else { 0.0 };
        hero.stare(travel, 1.15, 0.3, fixed, dt);
        back.stare(travel, 0.78, 2.4, fixed.max(0.45), dt);
        child.stare(travel, 1.65, 4.9, fixed * 0.9, dt);

        let dim = if rest > 0.5 { 0.58 } else { (tension * 0.88).clamp(0.0, 0.92) };
        glide(&mut self.dim, dim, dt, 0.34, 0.16);
        let (aside, under) = (rest * -0.45, rest * -0.14);
        let tall = if frame.width < frame.height { 0.18 } else { 0.0 };
        let eye = [
            view.eye[0] + aside + (travel * 0.17).sin() * 0.18 * (1.0 - rest * 0.7),
            view.eye[1] + under + (travel * 0.13).cos() * 0.10 * (1.0 - rest * 0.7),
            (view.eye[2] + tall - tension * 0.48 - kick * 0.16 + push * 0.24) * (1.0 + rest * 0.14),
        ];
        let aim = [view.aim[0] + aside * 0.65, view.aim[1] + under * 0.55, view.aim[2]];
        for i in 0..3 {
            toward(&mut self.eye[i], eye[i], ease(if push > 0.3 { 0.16 } else { 1.1 }));
            toward(&mut self.aim[i], aim[i], ease(if push > 0.3 { 0.16 } else { 1.1 }));
        }
        toward(&mut self.roll, view.roll + (travel * 0.11).sin() * 0.045 * (1.0 - rest), ease(1.2));
        toward(&mut self.zoom, view.zoom, ease(0.35));
        let sweep = view.light + (travel * 0.21).sin() * 0.42 + (travel * 0.087).sin() * 0.18;
        let lamp = [sweep.sin() * 2.85, -1.28 + (travel * 0.19).cos() * 0.24 - tension * 0.25, 1.64 + 0.22 * (travel * 0.14).sin()];

        let come = smoothstep(0.0, 1.0, 1.0 - push);
        let resting = |value: f64, other: f64| if rest > 0.5 { value } else { other };
        let place = [
            (travel * 0.29).sin() * 0.06 * (1.0 - rest * 0.8) + resting(0.12, 0.0),
            (travel * 0.23).cos() * 0.05 * (1.0 - rest * 0.8) + resting(0.06, 0.0) - kick * 0.03,
            mix(-0.62, 0.0, come) + kick * 0.09 + (time * 0.85).sin() * 0.04 * rest,
        ];
        let size = mix(0.76, 1.05, come) * (1.0 + 0.03 * (time * 0.9).sin() * rest);
        let yaw = (travel * 0.21).sin() * 0.16 * (1.0 - rest * 0.6) + resting(-0.18, 0.14 * view.light.signum());
        let pitch = (travel * 0.17).sin() * 0.07 + resting(0.08, -0.04) + kick * 0.06;

        let back_there = if rest < 0.72 { smoothstep(0.85, 0.15, rest) * (0.76 + 0.24 * energy) } else { 0.0 };
        let back_x = view.behind[0] + back.side[0] * 0.22 + (travel * 0.18 + 1.2).sin() * 0.18;
        let back_y = view.behind[1] + back.side[1] * 0.16 + (travel * 0.15 + 2.1).cos() * 0.16;
        let back_yaw = -back_x.signum() * 0.42 + back.yaw * 0.4 + (travel * 0.16 + 1.7).sin() * 0.12;

        let out = ((hero.jaw - 0.10) * 1.25).clamp(0.0, 1.0) * (1.0 - smoothstep(0.3, 0.85, rest));
        let child_place =
            [place[0] + (travel * 0.33).sin() * 0.03, place[1] - 0.32 - hero.jaw * 0.08, place[2] + mix(-0.04, 0.30, out) + kick * 0.07, mix(0.22, 0.36, out)];

        // The broken halves hang at the left and the right until the next part.
        let open = self.broken.map_or(0.0, |age| smoothstep(0.0, 0.55, age));
        let there = self.broken.map_or(0.0, |age| smoothstep(0.0, 0.06, age) * (1.0 - smoothstep(0.3, 0.9, rest))) * 0.92;
        let flash = if self.split < 1.2 { (-self.split * 5.0).exp() } else { 0.0 };
        self.spin += dt * (0.05 + energy * 0.16 + kick * 0.22 + drop * 0.3 - tension * 0.22);

        let set = kit.select(&self.picture);
        set.v3("camPos", self.eye)
            .v3("camAim", self.aim)
            .f("camZoom", self.zoom)
            .f("camRoll", self.roll)
            .f("folding", if rest > 0.6 { 0.0 } else { f64::from(view.folding) })
            .f("spin", self.spin)
            .v3("keyPos", lamp)
            .f("keyDim", self.dim)
            .f("dropFlash", flash)
            .f("skullBeat", high * 0.9 + frame.treble * 0.4)
            .f("buildCrack", smoothstep(0.55, 0.95, tension) * (1.0 - drop));
        let hung = [0.45, 0.18, 0.0, 0.5];
        // Place and size; how it is turned, and which one it is; what its face does, twice; how it is split.
        let masks: [[V4; 5]; 5] = [
            [
                [place[0], place[1], place[2], size],
                [yaw, pitch, (travel * 0.14).sin() * 0.05, hero.seed],
                hero.acts(),
                hero.extra(),
                [0.0, 0.0, 1.0, flash * 0.25],
            ],
            [
                [back_x, back_y, -2.05, 1.72 + 0.18 * (travel * 0.13).sin()],
                [back_yaw, 0.08 + back.pitch, (travel * 0.12 + 1.0).sin() * 0.08, back.seed],
                back.acts(),
                back.extra(),
                [0.0, 0.0, back_there, 0.0],
            ],
            [
                child_place,
                [(travel * 0.41 + 3.0).sin() * 0.22, -0.08, (travel * 0.27).sin() * 0.10, child.seed],
                child.acts(),
                child.extra(),
                [0.0, 0.0, smoothstep(0.05, 0.22, out), 0.0],
            ],
            [
                [-0.68 - open * 0.62 + (time * 0.38).sin() * 0.04, -0.18 - open * 0.12 + (time * 0.34).cos() * 0.05, 0.28 + open * 0.44, 0.86],
                [-0.40 - open * 0.26, 0.10 + open * 0.12, 0.14 + open * 0.16, self.broken_seed],
                hung,
                [0.4, 0.4, -0.35, 0.2],
                [open, -1.0, there, flash],
            ],
            [
                [0.84 + open * 0.62 + (time * 0.35 + 1.4).sin() * 0.04, 0.20 + open * 0.14 + (time * 0.39 + 2.1).cos() * 0.05, 0.36 + open * 0.50, 0.84],
                [0.46 + open * 0.26, -0.08 - open * 0.12, -0.16 - open * 0.18, self.broken_seed],
                hung,
                [0.4, 0.4, 0.45, -0.1],
                [open, 1.0, there, flash],
            ],
        ];
        for (i, mask) in masks.iter().enumerate() {
            for (name, value) in ["mPos", "mRot", "mAct", "mExt", "mSpl"].iter().zip(mask) {
                set.v4(&format!("{name}{i}"), *value);
            }
        }
        kit.solid();
        // Rings of masks look every way at once, so there each pixel walks by itself.
        kit.walk(&self.picture, None, rest <= 0.6 && view.folding == 2);
    }
}
