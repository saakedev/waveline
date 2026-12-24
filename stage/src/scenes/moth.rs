//! A moth made of dust. Every beat is one stroke of its wings, a build-up makes it hold them still, and on a drop it
//! comes straight over whoever watches.

use crate::frame::ease;
use crate::gl::Program;
use crate::math::{toward, V3};
use crate::{Kit, Scene};
use std::f64::consts::PI;

const GRAINS: i32 = 120_000;

struct Moth {
    grains: Program,
    since: f64,
    long: f64,
    power: f64,
    strong: f64,
    was: f64,
    rush: f64,
    last: f64,
    at: V3,
    speed: V3,
}

pub fn make(kit: &Kit) -> Box<dyn Scene> {
    Box::new(Moth {
        grains: Program::new(&kit.gl, Some(shader!("moth.vert")), shader!("moth.frag")),
        since: 9.0,
        long: 0.55,
        power: 0.4,
        strong: 0.4,
        was: 0.0,
        rush: 99.0,
        last: 0.0,
        at: [0.0; 3],
        speed: [0.0; 3],
    })
}

/// One wingbeat of so long: forward quickly, back past the middle, and open again.
fn stroke(seconds: f64, long: f64) -> f64 {
    let x = seconds / long;
    if x <= 0.0 || x >= 1.0 {
        0.0
    } else if x < 0.42 {
        (x / 0.42 * PI).sin().max(0.0).powf(1.4)
    } else {
        -0.42 * ((x - 0.42) / 0.58 * PI).sin()
    }
}

impl Scene for Moth {
    fn draw(&mut self, kit: &Kit) {
        let frame = &kit.frame;
        let (dt, travel, energy, drop, tension) = (frame.dt, frame.travel, frame.energy, frame.drop, frame.tension);
        self.since += dt;
        self.rush += dt;
        if drop > self.was + 0.3 {
            self.rush = 0.0;
        }
        self.was = drop;
        if frame.beat && self.since > 0.2 {
            self.long = ((frame.time - self.last) * 0.96).clamp(0.3, 0.8);
            self.last = frame.time;
            self.since = 0.0;
            self.strong = 0.3 + energy * 0.75;
            self.speed[1] += 0.45 * self.strong;
            self.speed[2] += 0.5 * self.strong;
        } else if self.since > 1.4 {
            (self.long, self.since, self.strong) = (1.3, 0.0, 0.26);
            self.speed[1] += 0.12;
        }
        toward(&mut self.power, self.strong, ease(dt, 0.08));
        // On the drop it comes straight over whoever watches, and is found again far off, turning back.
        let rush = self.rush;
        let over = if rush < 0.55 { (rush / 0.55).powi(2) } else { 0.0 };
        let away = if (0.55..9.0).contains(&rush) { (-(rush - 0.55) / 1.5).exp() } else { 0.0 };
        let calm = 1.0 - tension * 0.92;
        let wide = (0.12 + energy * 0.4) * calm * (1.0 - frame.rest * 0.8);
        let goal = [
            wide * 1.1 * (travel * 0.37).sin() + 0.2 * wide * (travel * 0.91).sin(),
            wide * 0.5 * (travel * 0.53 + 1.0).sin(),
            -0.25 - wide * 0.9 * (0.5 + 0.5 * (travel * 0.29 + 2.0).sin()) + tension * 0.5,
        ];
        for i in 0..3 {
            self.speed[i] += ((goal[i] - self.at[i]) * 7.0 - self.speed[i] * 3.6) * dt;
            self.at[i] += self.speed[i] * dt;
        }
        let flap = stroke(self.since, self.long) * self.power * 1.35 * calm;
        let tip = stroke(self.since - 0.055, self.long) * self.power * 1.6 * calm;
        kit.select(&self.grains)
            .v2("wings", [flap - over * 0.45 + away * 0.2, tip - over * 0.7 + away * 0.2])
            .v3(
                "bank",
                [
                    0.62 * wide * (travel * 0.37 + 1.2).sin() + away * 0.9 * (rush * 1.7).sin(),
                    -0.35 * flap - 0.3 * wide * (travel * 0.53).sin() - over * 0.5 + away * 0.25,
                    -self.speed[0] * 0.55 - away * 0.5 * (rush * 1.7).cos(),
                ],
            )
            .v3("place", [self.at[0], self.at[1] - over * 0.25 + away * 0.1, self.at[2] + over * 1.75 - away * 2.6]);
        kit.add();
        kit.points(GRAINS);
    }
}
