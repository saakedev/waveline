//! The little arithmetic that scenes share.

use crate::frame::ease;

pub type V2 = [f64; 2];
pub type V3 = [f64; 3];
pub type V4 = [f64; 4];

pub fn mix(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

/// Goes this part of the way to `aim`. What part that is comes from [`ease`].
pub fn toward(value: &mut f64, aim: f64, part: f64) {
    *value += (aim - *value) * part;
}

/// Glides to `aim`, taking so many seconds for most of the way up and so many for the way down.
pub fn glide(value: &mut f64, aim: f64, dt: f64, up: f64, down: f64) {
    toward(value, aim, ease(dt, if aim > *value { up } else { down }));
}

pub fn blend(a: V3, b: V3, t: f64) -> V3 {
    [mix(a[0], b[0], t), mix(a[1], b[1], t), mix(a[2], b[2], t)]
}

pub fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

pub fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

pub fn times(a: V3, by: f64) -> V3 {
    a.map(|value| value * by)
}

pub fn length(a: V3) -> f64 {
    (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt()
}

pub fn normal(a: V3) -> V3 {
    let long = length(a);
    if long == 0.0 {
        a
    } else {
        times(a, 1.0 / long)
    }
}

pub fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

/// From 0 at `a` to 1 at `b`, soft at both ends. `a` may be the larger one.
pub fn smoothstep(a: f64, b: f64, x: f64) -> f64 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// A number from 0 up to 1 that looks like chance and is always the same for the same `n`.
pub fn luck(n: f64) -> f64 {
    scatter(n * 127.1 + 311.7)
}

pub fn scatter(angle: f64) -> f64 {
    let x = angle.sin() * 43_758.545_3;
    x - x.floor()
}

/// The same angle, between half a turn back and half a turn on.
pub fn wrap(angle: f64) -> f64 {
    angle.sin().atan2(angle.cos())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shortest_way_round() {
        assert!((wrap(std::f64::consts::TAU + 0.5) - 0.5).abs() < 1e-9);
        assert!((wrap(-4.0) - (std::f64::consts::TAU - 4.0)).abs() < 1e-9);
    }

    #[test]
    fn nothing_has_no_direction() {
        assert_eq!(normal([0.0; 3]), [0.0; 3]);
        assert!((length(normal([3.0, -4.0, 12.0])) - 1.0).abs() < 1e-12);
    }

    #[test]
    fn a_step_may_run_backwards() {
        assert_eq!(smoothstep(0.85, 0.15, 1.0), 0.0);
        assert_eq!(smoothstep(0.85, 0.15, 0.0), 1.0);
    }
}
