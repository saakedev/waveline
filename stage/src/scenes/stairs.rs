//! Stairs: a square stairwell with no bottom. Its steps are the notes, and what was just played runs down them into the
//! dark. Hooded figures wind down it with lamps. In the build-up they stop and look up at you while the whole well is
//! wrung like a cloth; on the drop it lets go and you fall. Afterwards they stand on the undersides, head down, watching.

use crate::frame::ease;
use crate::gl::Program;
use crate::math::{blend, cross, mix, normal, V3};
use crate::{Kit, Scene};

struct Stairs {
    prog: Program,
    part: i64,
    mode: i64,
    was_drop: f64,
    fallen: bool,
    fall: f64,
    speed: f64,
    height: f64,
    march: f64,
    look: f64,
    wring: f64,
    wringing: f64,
    spin: f64,
    over: f64,
    open: f64,
    deep: f64,
    gaze: [f64; 2],
    ahead: V3,
    top: V3,
    at: V3,
}

pub fn make(kit: &Kit) -> Box<dyn Scene> {
    Box::new(Stairs {
        prog: Program::new(&kit.gl, None, shader!("stairs.frag")),
        part: -1,
        mode: 0,
        was_drop: 0.0,
        fallen: false,
        fall: 0.0,
        speed: 0.0,
        height: 0.0,
        march: 40.0,
        look: 0.0,
        wring: 0.05,
        wringing: 0.0,
        spin: 0.0,
        over: 1.0,
        open: 0.0,
        deep: 30.0,
        gaze: [0.0; 2],
        ahead: [0.0, -1.0, 0.0],
        top: [0.0, 0.0, 1.0],
        at: [0.4, 0.0, 0.2],
    })
}

impl Scene for Stairs {
    fn draw(&mut self, kit: &Kit) {
        let frame = &kit.frame;
        let (dt, travel, tension, drop, kick, energy, rest) = (frame.dt, frame.travel, frame.tension, frame.drop, frame.kick, frame.energy, frame.rest);
        let ease = |seconds: f64| ease(dt, seconds);
        if drop > self.was_drop + 0.22 {
            (self.part, self.fallen, self.speed) = (frame.chapters, true, 13.0);
        } else if self.part < 0 || (frame.chapters != self.part && drop < 0.25) {
            (self.part, self.mode, self.fallen) = (frame.chapters, frame.chapters.rem_euclid(4), false);
        }
        self.was_drop = drop;
        let (fallen, mode) = (self.fallen, self.mode);
        self.fall += (if fallen { 1.0 } else { 0.0 } - self.fall) * ease(if fallen { 0.12 } else { 0.6 });
        let fall = self.fall;

        // The well is wrung in the build-up. Letting go, it swings past straight and back like a spring.
        let want_wring = tension * 0.55 + (travel * 0.17).sin() * 0.09 + if fallen { (travel * 0.23).sin() * 0.24 } else { 0.09 };
        self.wringing += ((want_wring - self.wring) * 26.0 - self.wringing * 3.4) * dt;
        self.wring = (self.wring + self.wringing * dt).clamp(-0.5, 0.7);
        let hold = ((tension - 0.04) / 0.3).clamp(0.0, 1.0);
        self.look += (hold.max(fall) - self.look) * ease(0.35);
        self.march -= dt * (0.09 + energy * 0.13 + kick * 0.12) * (1.0 - hold) * (1.0 - fall * 0.75) * (1.0 - rest * 0.7);
        // They change feet while you fall and cannot see it.
        if fallen && self.speed < 11.0 {
            self.over = -1.0;
        } else if !fallen && fall < 0.5 {
            self.over = 1.0;
        }

        let steady = match mode {
            1 => 0.28,
            3 => -0.2,
            _ => -0.24,
        };
        let want_speed = if fallen {
            -(1.5 + energy * 1.6 + kick * 1.2)
        } else {
            steady * (0.6 + energy) * (1.0 - hold * 0.9) - if mode == 1 { -1.0 } else { 1.0 } * kick * 0.25
        };
        if fallen && self.speed > 1.6 {
            self.speed *= (-dt / 1.6).exp();
        }
        self.height += dt * if fallen && self.speed > 1.6 { -self.speed } else { want_speed };
        self.spin += dt * ((0.05 + energy * 0.06) * (1.0 - hold * 0.8) + fall * (0.10 + 0.05 * self.speed));

        // The eye at the end: a slit while they walk, wide in the build-up, and on the drop you fall at it.
        let way = if mode == 1 || mode == 3 { mix(1.0, -1.0, fall) } else { -1.0 };
        let blink = ((travel * 0.47).sin() * (travel * 0.31 + 1.0).sin() * 6.0 - 4.6).max(0.0);
        let wide = (0.16 + 0.10 * (travel * 0.21).sin() + hold * 0.75 + fall * (0.62 + 0.3 * (travel * 0.33).sin())).clamp(0.03, 1.0);
        self.open += (wide * (1.0 - blink.min(0.96)) - self.open) * ease(if fallen { 0.25 } else { 0.7 });
        let below = 7.6 + 2.3 * (travel * 0.29 + 2.0).sin() + 1.2 * (travel * 0.17).sin() - kick * 0.9;
        self.deep += (mix(mix(22.0, 13.0, hold), below, fall) - self.deep) * ease(if fallen { 0.6 } else { 1.4 });
        let deep = self.deep;
        let stray = ((travel * 0.53).sin() * 3.0 - 1.2).clamp(0.0, 1.0);
        let glance = (travel * 0.6).floor();
        self.gaze[0] += (0.30 * stray * (glance * 2.4).sin() + 0.04 * (travel * 0.91).sin() - self.gaze[0]) * ease(0.07);
        self.gaze[1] += (0.22 * stray * (glance * 1.7).cos() + 0.03 * (travel * 0.7).cos() - self.gaze[1]) * ease(0.07);
        let sway = [(travel * 0.11).sin() * 2.2 + (travel * 0.041).sin() * 1.5, (travel * 0.087).cos() * 2.2];
        let bend = deep * deep / (34.0 + 1.6 * deep);

        let (s, c) = ((travel * 0.13).sin(), (travel * 0.103).cos());
        let (mut want_at, mut want_ahead, mut want_top, mut zoom): (V3, V3, V3, f64) = match mode {
            1 => ([0.5 + 0.2 * s, 0.0, -0.35 + 0.2 * c], [-0.25 + s * 0.14, 1.0, 0.22 * c], [0.0, 0.0, 1.0], 1.0),
            2 => ([-0.95, 0.0, 0.1 * s], [1.0, -0.34 + c * 0.12, 0.35 + 0.2 * s], [0.0, 1.0, 0.2 * s], 1.0),
            3 => ([-0.7, 0.0, 0.5 * c], [0.75, 0.62, 0.3 * s], [0.2 * s, -1.0, 0.0], 0.95),
            _ => ([0.42 + 0.2 * s, 0.0, 0.3 * c], [-0.16 + s * 0.10, -1.0, 0.12 * c], [0.0, 0.0, 1.0], 0.8),
        };
        want_ahead = blend(want_ahead, [0.15 * s, -1.0, 0.15 * c], fall);
        want_top = blend(want_top, [0.0, 0.0, 1.0], fall);
        want_at = blend(want_at, [0.5 * s, 0.0, 0.5 * c], fall);
        // In the build-up you lean over the rail, and see what is down there.
        if mode == 0 {
            want_ahead = blend(want_ahead, [0.0, -1.0, 0.0], hold);
            want_at = blend(want_at, [0.12 * s, 0.0, 0.12 * c], hold);
        }
        let aimed = [sway[0] * bend - self.at[0], way * deep, sway[1] * bend - self.at[2]];
        if mode < 2 || fall > 0.3 {
            let much = (fall * (0.72 + 0.26 * (travel * 0.41 + 1.0).sin())).max(if mode == 0 { hold * 0.9 } else { 0.0 });
            want_ahead = blend(want_ahead, normal(aimed), much);
        }
        zoom = mix(mix(zoom, zoom * 1.25, hold), 1.28 + 0.22 * (travel * 0.19).sin(), fall) + kick * 0.05;
        self.ahead = normal(blend(self.ahead, want_ahead, ease(0.5)));
        self.top = blend(self.top, want_top, ease(0.5));
        self.at = blend(self.at, want_at, ease(0.7));
        let right = normal(cross(self.ahead, self.top));
        let up = cross(right, self.ahead);
        if frame.width < frame.height {
            zoom *= 1.1;
        }

        kit.select(&self.prog)
            .v4("orb", [sway[0] * bend - self.at[0], way * deep, sway[1] * bend - self.at[2], 3.0])
            .f("lid", self.open)
            .v2("gaze", self.gaze)
            .v3("eye", [self.at[0], self.height, self.at[2]])
            .v3("ahead_", self.ahead)
            .v3("right", right)
            .v3("up", up)
            .f("zoom", zoom)
            .f("wring", self.wring)
            .f("spin", self.spin)
            .f("march", self.march)
            .f("look", self.look)
            .f("over", self.over)
            .f("slide", 0.55)
            .v2("sway", sway);
        kit.solid();
        kit.walk(&self.prog, None, false);
    }
}
