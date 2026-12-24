//! What the stage does with light that has already been. The last picture is moved a little, dimmed a little and laid
//! under the new one, over and over, the way a camera pointed at its own screen would. Old light only ever sits under
//! new light and never adds to it, so a trail cannot grow brighter than its scene.

pub struct Trail {
    pub id: &'static str,
    pub name: &'static str,
    /// How much is left after a second.
    pub keep: f64,
    /// Outward (+) or inward (-), per second.
    pub zoom: f64,
    /// Turns the picture, radians per second.
    pub turn: f64,
    /// Up (+) or down (-), in screen heights per second.
    pub rise: f64,
    /// How much slow currents pull it about.
    pub melt: f64,
    /// How far its colour turns, radians per second.
    pub hue: f64,
    /// Mirrors it around the middle this many times, 0 for not at all.
    pub folds: f64,
}

const STILL: Trail = Trail { id: "none", name: "None", keep: 0.0, zoom: 0.0, turn: 0.0, rise: 0.0, melt: 0.0, hue: 0.0, folds: 0.0 };

pub const TRAILS: [Trail; 8] = [
    STILL,
    Trail { id: "ghosts", name: "Ghosts", keep: 0.22, zoom: 0.09, melt: 0.03, ..STILL },
    Trail { id: "smoke", name: "Smoke", keep: 0.26, zoom: 0.03, rise: 0.19, melt: 0.24, ..STILL },
    Trail { id: "tunnel", name: "Tunnel", keep: 0.16, zoom: 0.8, turn: 0.12, hue: -0.7, ..STILL },
    Trail { id: "whirl", name: "Whirlpool", keep: 0.2, zoom: -0.4, turn: 1.1, hue: -0.8, ..STILL },
    Trail { id: "melt", name: "Melt", keep: 0.34, rise: -0.17, melt: 0.3, hue: -0.45, ..STILL },
    Trail { id: "rainbow", name: "Rainbow", keep: 0.24, zoom: 0.42, turn: -0.22, hue: 3.2, ..STILL },
    Trail { id: "mandala", name: "Mandala", keep: 0.2, zoom: 0.5, turn: 0.25, hue: -1.2, folds: 8.0, ..STILL },
];
