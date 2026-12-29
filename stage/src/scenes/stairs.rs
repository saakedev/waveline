//! Stairs: a square stairwell with no bottom. Its steps are the notes, and what was just played runs down them into the
//! dark. Hooded figures wind down it with lamps. In the build-up they stop and look up at you while the whole well is
//! wrung like a cloth, and one flight after another goes dark. On the drop light runs down the well, and you fall after
//! it: a long way when the song has waited long, and only a floor or two when it has not. Afterwards they stand on the undersides, head down, watching.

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
    /// How fast the drop made it, and seconds since then.
    plunge: f64,
    dropped: f64,
    /// How dark the steps are.
    dusk: f64,
    height: f64,
    march: f64,
    look: f64,
    wring: f64,
    wringing: f64,
    spin: f64,
    over: f64,
    open: f64,
    deep: f64,
    chase: f64,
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
        plunge: 13.0,
        dropped: 60.0,
        dusk: 0.0,
        height: 0.0,
        march: 40.0,
        look: 0.0,
        wring: 0.05,
        wringing: 0.0,
        spin: 0.0,
        over: 1.0,
        open: 0.0,
        deep: 30.0,
        chase: 0.0,
        ahead: [0.0, -1.0, 0.0],
        top: [0.0, 0.0, 1.0],
        at: [0.4, 0.0, 0.2],
    })
}

/// The first moment of a fall, while it is still getting faster.
fn fallen_now(since: f64) -> bool {
    since < 0.18
}

impl Scene for Stairs {
    fn draw(&mut self, kit: &Kit) {
        let frame = &kit.frame;
        let (dt, travel, tension, drop, kick, energy, rest) = (frame.dt, frame.travel, frame.tension, frame.drop, frame.kick, frame.energy, frame.rest);
        let ease = |seconds: f64| ease(dt, seconds);
        let motion = if kit.reduced_motion { 0.18 } else { 1.0 };
        if drop > self.was_drop + 0.22 {
            (self.part, self.fallen) = (frame.chapters, true);
            (self.plunge, self.dropped) = (4.0 + 9.0 * frame.heavy, 0.0);
        } else if self.part < 0 || (frame.chapters != self.part && drop < 0.25) {
            (self.part, self.mode, self.fallen) = (frame.chapters, frame.chapters.rem_euclid(4), false);
        }
        self.was_drop = drop;
        self.dropped = (self.dropped + dt).min(60.0);
        // A fall begins with a pull and not with a jerk. It is as fast as it gets a tenth of a second after the beat.
        if fallen_now(self.dropped) {
            self.speed += (self.plunge - self.speed) * ease(0.045);
        }
        let gathers = frame.owed.max(((tension - 0.15) / 0.6).clamp(0.0, 1.0));
        crate::math::glide(&mut self.dusk, gathers, dt, 0.5, 0.10);
        let (fallen, mode) = (self.fallen, self.mode);
        self.fall += (if fallen { 1.0 } else { 0.0 } - self.fall) * ease(if fallen { 0.12 } else { 0.6 });
        let fall = self.fall;

        // The well is wrung in the build-up. Letting go, it swings past straight and back like a spring.
        let want_wring = (tension * 0.49 + (travel * 0.17).sin() * 0.085 + if fallen { (travel * 0.23).sin() * 0.24 } else { 0.09 }) * motion;
        self.wringing += ((want_wring - self.wring) * 26.0 - self.wringing * 3.4) * dt;
        self.wring = (self.wring + self.wringing * dt).clamp(-0.5, 0.7);
        let hold = ((tension - 0.04) / 0.3).clamp(0.0, 1.0);
        self.look += (hold.max(fall) - self.look) * ease(0.35);
        self.march -= dt * (0.09 + energy * 0.13 + kick * 0.12) * (1.0 - hold) * (1.0 - fall * 0.75) * (1.0 - rest * 0.7);
        // They change feet while you fall and cannot see it.
        if fallen && self.dropped > 0.35 {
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
        if fallen && self.speed > 1.6 && !fallen_now(self.dropped) {
            self.speed *= (-dt / 1.6).exp();
        }
        self.height += dt * motion * if fallen && self.speed > 1.6 { -self.speed } else { want_speed };
        self.spin += dt * motion * ((0.05 + energy * 0.06) * (1.0 - hold * 0.8) + fall * (0.10 + 0.05 * self.speed));

        // A succession of lit landings keeps going beyond the last floor.
        // Each beat sends a band of light down the steps towards it.
        let way = if mode == 1 || mode == 3 { mix(1.0, -1.0, fall) } else { -1.0 };
        let rate = if frame.bpm > 30.0 { frame.bpm / 60.0 } else { 1.5 };
        self.chase += dt * rate;
        self.chase += ((frame.phase - self.chase + 0.5).rem_euclid(1.0) - 0.5) * frame.sure * ease(0.18);
        self.open += (0.32 + hold * 0.36 + fall * 0.22 + kick * 0.18 - self.open) * ease(0.16);
        let below = 7.6 + 2.3 * (travel * 0.29 + 2.0).sin() + 1.2 * (travel * 0.17).sin() - kick * 0.9;
        self.deep += (mix(mix(22.0, 13.0, hold), below, fall) - self.deep) * ease(if fallen { 0.6 } else { 1.4 });
        let deep = self.deep;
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
        if kit.reduced_motion {
            self.ahead = normal([0.08, -1.0, 0.12]);
            self.top = [0.0, 0.0, 1.0];
            self.at = [0.18, 0.0, 0.15];
            zoom = 0.92;
        }
        let right = normal(cross(self.ahead, self.top));
        let up = cross(right, self.ahead);
        if frame.width < frame.height {
            zoom *= 1.1;
        }

        kit.select(&self.prog)
            .v4("orb", [sway[0] * bend - self.at[0], way * deep, sway[1] * bend - self.at[2], 3.0])
            .f("dusk", self.dusk)
            .v2("shock", [self.dropped, frame.heavy])
            .f("lid", self.open)
            .f("chase", self.chase.rem_euclid(8.0))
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
            .f("slide", (0.30 + 0.31 * frame.bass + 0.17 * kick) * motion)
            .v2("sway", sway);
        kit.solid();
        kit.walk(&self.prog, None, false);
    }
}
