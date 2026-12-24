//! Shadows: a shadow play gone wrong. A swinging oil lamp throws pierced leather puppets onto a dark, taut cloth, and
//! coloured light pours through what is cut out of them. As the lamp sinks in a build-up the shadows stretch upwards until
//! one swallows the cloth. On the drop something real steps in front of the lamp: a hand with too many fingers, then a huge
//! horned head whose jaw eats the puppets in time with the music, and leaves a tear with an eye behind it.

use crate::frame::ease;
use crate::gl::Program;
use crate::math::{mix, toward};
use crate::{Kit, Scene};

struct Shadows {
    /// One picture for each part, each only as heavy as the puppets in it.
    parts: [Program; 5],
    part: Option<i64>,
    was: f64,
    since: f64,
    tear: f64,
    tear_at: [f64; 2],
    jerk: f64,
    low: f64,
    mid: f64,
    high: f64,
    rods: f64,
    march: f64,
    demon: [f64; 2],
    rider: [f64; 2],
    lamp: [f64; 3],
}

pub fn make(kit: &Kit) -> Box<dyn Scene> {
    let part = |source| Program::new(&kit.gl, None, source);
    Box::new(Shadows {
        parts: [
            part(shader!("shadows.0.frag")),
            part(shader!("shadows.1.frag")),
            part(shader!("shadows.2.frag")),
            part(shader!("shadows.3.frag")),
            part(shader!("shadows.4.frag")),
        ],
        part: None,
        was: 0.0,
        since: 99.0,
        tear: 0.0,
        tear_at: [0.42, 0.16],
        jerk: 0.0,
        low: 0.0,
        mid: 0.0,
        high: 0.0,
        rods: 0.0,
        march: 0.0,
        demon: [0.44, -0.05],
        rider: [-0.58, -0.06],
        lamp: [0.0, 0.18, 2.0],
    })
}

/// Which of the notes lies this far up, from 0 to 1.
fn bin(at: f64) -> usize {
    ((at * 63.0).floor() as usize).min(63)
}

impl Scene for Shadows {
    fn draw(&mut self, kit: &Kit) {
        let frame = &kit.frame;
        let (dt, time, travel, tension, drop) = (frame.dt, frame.time, frame.travel, frame.tension, frame.drop);
        let (kick, energy, rest, chapters) = (frame.kick, frame.energy, frame.rest, frame.chapters);
        let ease = |seconds: f64| ease(dt, seconds);
        let lift = |at: usize| f64::from(frame.lift[at]);
        if self.part.is_some_and(|part| part != chapters) {
            self.tear *= 0.25;
        }
        self.part = Some(chapters);
        if drop > self.was + 0.22 {
            self.since = 0.0;
            let n = chapters as f64;
            self.tear_at = [0.38 + (n * 2.17 + time * 1.3).sin() * 0.10, 0.16 + (n * 1.73 + time * 0.9).cos() * 0.08];
        }
        self.was = drop;
        self.since += dt;
        let since = self.since;

        toward(&mut self.jerk, if frame.beat { kick.max(0.85) } else { 0.0 }, ease(if frame.beat { 0.028 } else { 0.14 }));
        toward(&mut self.low, frame.bass.max(kick * 0.9), ease(0.13));
        toward(&mut self.mid, frame.mid.max(frame.hits.mid), ease(0.085));
        toward(&mut self.high, frame.treble.max(frame.hits.high), ease(0.075));
        let (jerk, mid, high) = (self.jerk, self.mid, self.high);
        let quiet = ((energy - 0.08) / 0.45).clamp(0.12, 1.0);
        self.rods += dt * (0.14 + energy * 1.45 * quiet) * (1.0 - rest * 0.8);
        self.march += dt * (0.14 + energy * 0.92 + drop * 0.65) * (1.0 - tension * 0.45) * (1.0 - rest * 0.9);
        let rods = self.rods;

        let (mut arms, mut elbows) = ([0.0; 6], [0.0; 6]);
        for i in 0..6 {
            let (n, side) = (i as f64, if i < 3 { -1.0 } else { 1.0 });
            let (k, at) = ((i % 3) as f64, bin(0.08 + n * 0.16));
            arms[i] = side * (0.32 + k * 0.22) + (rods * (0.85 + k * 0.35) + n * 1.9).sin() * 0.25 + lift(at) * 0.65 * side + jerk * 0.28 * side;
            elbows[i] = arms[i] + side * (0.32 + f64::from(frame.spectrum[at]) * 0.68 + lift(at) * 0.45);
        }
        let dragon: [[f64; 2]; 7] = std::array::from_fn(|i| {
            let n = i as f64;
            let heard = lift(bin(0.08 + n / 6.0 * 0.8));
            [-0.58 + n * 0.20, 0.06 + (rods * 1.25 - n * 0.95).sin() * 0.16 + heard * 0.18 * (n * 2.1 + time * 3.2).sin()]
        });

        let swing = (travel * 0.23).sin() * 0.30 + (travel * 0.11 + 1.4).sin() * 0.14 + jerk * 0.12 * (time * 7.3).sin();
        let lamp = if rest > 0.5 {
            [0.52, 0.02, 2.15]
        } else {
            [
                swing * (1.0 - tension * 0.72),
                mix(0.22 + (travel * 0.17 + 0.7).sin() * 0.08, -0.82, tension * tension),
                mix(2.0 + 0.20 * (travel * 0.13).sin(), 0.96, tension * 0.92),
            ]
        };
        for (now, aim) in self.lamp.iter_mut().zip(lamp) {
            toward(now, aim, ease(0.6));
        }

        let hand_in = if since < 1.9 { (since / 0.14).clamp(0.0, 1.0) * ((1.9 - since) / 0.6).clamp(0.0, 1.0) } else { 0.0 };
        let hand = [
            0.04 + (since * 2.4).sin() * 0.16,
            -0.02 + (since / 0.6).clamp(0.0, 1.0) * 0.16,
            -0.20 + (since * 1.9).sin() * 0.24 + jerk * 0.22,
            mix(1.08, 1.44, since.clamp(0.0, 1.0)),
        ];
        let beast_in = if since > 0.85 && since < 6.4 { ((since - 0.85) / 0.42).clamp(0.0, 1.0) * ((6.4 - since) / 1.3).clamp(0.0, 1.0) } else { 0.0 };
        let eaten = ((since - 1.2) / 2.2).clamp(0.0, 1.0);
        let jaw = (0.24 + (since * 3.8).sin().abs() * 0.58 + kick * 0.55 + mid * 0.35).clamp(0.0, 1.0);
        let beast = [mix(-1.28, -0.50, beast_in), -0.08 + (time * 1.5).sin() * 0.05, jaw, eaten];

        if since > 1.15 && since < 1.8 {
            toward(&mut self.tear, 1.0, ease(0.16));
        } else if self.tear > 0.001 && since < 90.0 {
            self.tear = self.tear.max(0.96);
        } else {
            self.tear = (self.tear - dt * 0.45).max(0.0);
        }

        let pull = beast_in * 0.55;
        let demon = [mix(0.46 + (rods * 0.65).sin() * 0.07 + jerk * 0.09, 0.0, pull.max(tension * 0.75)), -0.04 + jerk * 0.22 + (rods * 1.1).sin() * 0.03];
        toward(&mut self.demon[0], demon[0], ease(0.12));
        toward(&mut self.demon[1], demon[1], ease(0.10));
        toward(&mut self.rider[0], mix(-0.68 + (rods * 0.55).cos() * 0.08 - jerk * 0.08, -0.18, pull), ease(0.14));
        toward(&mut self.rider[1], -0.06 + jerk * 0.18, ease(0.11));

        // How far each puppet is held from the cloth.
        let demon_off = (0.14 + (travel * 0.29).sin() * 0.10 + tension * 0.48 + jerk * 0.12).clamp(0.04, 0.85);
        let rider_off = (0.32 + (travel * 0.21 + 1.2).cos() * 0.14 + tension * 0.22).clamp(0.08, 0.92);
        let many_off = (0.16 + (travel * 0.19 + 0.5).sin() * 0.10 + tension * 0.44 + jerk * 0.10).clamp(0.05, 0.88);
        let dragon_off = (0.72 + (travel * 0.15 + 2.1).sin() * 0.20).clamp(0.28, 1.05);
        let demon_size = mix(0.96, 1.24, jerk * 0.45 + tension * 0.52) * (1.0 - beast_in * 0.35 * eaten);
        let rider_size = 0.74 * (1.0 - beast_in * 0.42 * eaten);

        let part = if rest > 0.55 { 0 } else { chapters.rem_euclid(5) as usize };
        kit.select(&self.parts[part])
            .v3("lamp", self.lamp)
            .f("build", tension)
            .f("handIn", hand_in)
            .v4("handPose", hand)
            .f("beastIn", beast_in)
            .v4("beastPose", beast)
            .f("tearOpen", self.tear)
            .v2("tearAt", self.tear_at)
            .f("beatJerk", jerk)
            .f("lowPulse", self.low)
            .f("midNote", mid)
            .f("highNote", high)
            .f("rodSway", rods)
            .f("march", self.march)
            .f("restRight", rest)
            .v4("demonPose", [self.demon[0], self.demon[1], demon_size, demon_off])
            .v4(
                "demonLimb",
                [
                    -0.18 + (rods * 1.15).sin() * 0.22 - mid * 0.7 - jerk * 0.62,
                    0.16 + (rods * 0.95).cos() * 0.22 + high * 0.66 + jerk * 0.58,
                    (frame.bass * 0.45 + mid * 0.55 + tension * 0.35).clamp(0.0, 1.0),
                    (rods * 0.75).sin() * 0.12 - jerk * 0.16,
                ],
            )
            .v4("riderPose", [self.rider[0], self.rider[1], rider_size, rider_off])
            .v4("riderLimb", [0.18 + jerk * 0.55, -0.15 + mid * 0.58, 0.12 + high * 0.68, self.march * 5.2])
            .v4("manyPose", [mix(-0.08, 0.0, tension * 0.85), -0.04 + jerk * 0.08, 0.98 + tension * 0.28, many_off])
            .list1("manyAng", &arms)
            .list1("manyBend", &elbows)
            .v4("dragonPose", [0.18 + (travel * 0.14).sin() * 0.18, 0.38, 0.98, dragon_off])
            .list2("dragPt", &dragon)
            .f("portrait", if frame.width < frame.height { 1.0 } else { 0.0 });
        kit.solid();
        kit.full();
    }
}
