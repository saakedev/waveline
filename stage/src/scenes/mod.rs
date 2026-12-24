//! The scenes. Each is one file that never knows what else is drawn.

mod bloom;
mod carousel;
mod cobra;
mod crawl;
mod crowd;
mod dolls;
mod fever;
mod lure;
mod medusa;
mod melt;
mod moth;
mod mushrooms;
mod planet;
mod shadows;
mod skull;
mod stairs;
mod strings;
mod swarm;
mod throat;
mod vessels;
mod wrath;

use crate::{Kit, Scene};

pub struct Entry {
    pub id: &'static str,
    pub name: &'static str,
    /// How loud a stretch of music it suits, 0 to 1.
    pub energy: [f64; 2],
    /// What it feels like, so that two alike do not follow each other.
    pub mood: &'static [&'static str],
    /// Only for whoever asked to be frightened.
    pub spooky: bool,
    /// The colours it opens in.
    pub light: &'static str,
    /// The skins it looks best in; the autopilot leans on these.
    pub wears: &'static [&'static str],
    pub make: fn(&Kit) -> Box<dyn Scene>,
}

pub static SCENES: [Entry; 5] = [
    Entry {
        id: "planet",
        name: "Planet",
        energy: [0.15, 1.0],
        mood: &["body", "space"],
        spooky: false,
        light: "heat",
        wears: &["bare", "meltdown", "temple", "haunted", "wormhole", "acid"],
        make: planet::make,
    },
    Entry {
        id: "crowd",
        name: "Crowd",
        energy: [0.2, 1.0],
        mood: &["face", "fear", "body"],
        spooky: false,
        light: "acid",
        wears: &["bare", "heatcam", "afterlife", "poster", "haunted", "stadium"],
        make: crowd::make,
    },
    Entry {
        id: "strings",
        name: "Strings",
        energy: [0.1, 1.0],
        mood: &["face", "fear", "wave"],
        spooky: false,
        light: "turns",
        wears: &["bare", "haunted", "meltdown", "north", "slaughter", "reactor", "autopsy"],
        make: strings::make,
    },
    Entry {
        id: "melt",
        name: "Melt",
        energy: [0.1, 1.0],
        mood: &["face", "wave"],
        spooky: false,
        light: "black",
        wears: &["acid", "meltdown", "poster", "bare", "slick", "kaleido"],
        make: melt::make,
    },
    Entry {
        id: "stairs",
        name: "Stairs",
        energy: [0.05, 1.0],
        mood: &["fall", "fear"],
        spooky: true,
        light: "infra",
        wears: &["bare", "meltdown", "haunted", "wormhole", "curse", "poster"],
        make: stairs::make,
    },
];

/// Scenes that are not good enough to show anybody yet. Only the bench films them. One that has been made again moves up
/// into [`SCENES`].
pub static RESTING: [Entry; 16] = [
    Entry {
        id: "fever",
        name: "Fever",
        energy: [0.3, 1.0],
        mood: &["fall", "plant"],
        spooky: false,
        light: "acid",
        wears: &["bare", "haunted", "window", "poster", "autopsy", "stadium"],
        make: fever::make,
    },
    Entry {
        id: "skull",
        name: "Skull",
        energy: [0.3, 1.0],
        mood: &["face", "fear"],
        spooky: true,
        light: "infra",
        wears: &["haunted", "seance", "meltdown", "drowned", "reactor", "slaughter", "curse"],
        make: skull::make,
    },
    Entry {
        id: "lure",
        name: "Lure",
        energy: [0.0, 0.6],
        mood: &["sea", "fear"],
        spooky: true,
        light: "deep",
        wears: &["drowned", "window", "bare", "haunted", "reactor"],
        make: lure::make,
    },
    Entry {
        id: "swarm",
        name: "Swarm",
        energy: [0.35, 1.0],
        mood: &["dust", "storm"],
        spooky: false,
        light: "black",
        wears: &["poster", "acid", "meltdown", "north", "kaleido"],
        make: swarm::make,
    },
    Entry {
        id: "medusa",
        name: "Medusa",
        energy: [0.0, 0.65],
        mood: &["sea", "body"],
        spooky: false,
        light: "aurora",
        wears: &["drowned", "north", "seance", "bare", "temple"],
        make: medusa::make,
    },
    Entry {
        id: "throat",
        name: "Throat",
        energy: [0.1, 0.9],
        mood: &["fall", "fear", "body"],
        spooky: true,
        light: "heat",
        wears: &["bare", "autopsy", "north", "poster", "heatcam", "window"],
        make: throat::make,
    },
    Entry {
        id: "moth",
        name: "Moth",
        energy: [0.1, 0.8],
        mood: &["dust", "body"],
        spooky: false,
        light: "silver",
        wears: &["haunted", "bare", "curse", "runes", "temple"],
        make: moth::make,
    },
    Entry {
        id: "cobra",
        name: "Cobra",
        energy: [0.15, 1.0],
        mood: &["fear", "face"],
        spooky: true,
        light: "venom",
        wears: &["bare", "acid", "wormhole", "drowned", "poster", "drain", "temple", "curse"],
        make: cobra::make,
    },
    Entry {
        id: "bloom",
        name: "Bloom",
        energy: [0.05, 0.9],
        mood: &["plant", "face"],
        spooky: false,
        light: "candy",
        wears: &["bare", "haunted", "acid", "north", "wormhole", "drowned", "curse"],
        make: bloom::make,
    },
    Entry {
        id: "dolls",
        name: "Dolls",
        energy: [0.05, 0.85],
        mood: &["face", "fear"],
        spooky: true,
        light: "ice",
        wears: &["haunted", "bare", "curse", "afterlife", "copper", "seance"],
        make: dolls::make,
    },
    Entry {
        id: "crawl",
        name: "Crawl",
        energy: [0.15, 1.0],
        mood: &["fear", "body"],
        spooky: true,
        light: "acid",
        wears: &["bare", "slaughter", "infested", "copper", "reactor", "slick"],
        make: crawl::make,
    },
    Entry {
        id: "vessels",
        name: "Heart",
        energy: [0.05, 1.0],
        mood: &["body", "fear"],
        spooky: true,
        light: "heat",
        wears: &["slaughter", "bare", "tissue", "curse", "pool", "autopsy"],
        make: vessels::make,
    },
    Entry {
        id: "shadows",
        name: "Shadows",
        energy: [0.05, 0.8],
        mood: &["fear", "dust"],
        spooky: true,
        light: "gold",
        wears: &["bare", "temple", "haunted", "pelt", "runes", "seance"],
        make: shadows::make,
    },
    Entry {
        id: "wrath",
        name: "Wrath",
        energy: [0.2, 1.0],
        mood: &["face", "fear"],
        spooky: true,
        light: "turns",
        wears: &["bare", "temple", "copper", "slaughter", "acid", "slick"],
        make: wrath::make,
    },
    Entry {
        id: "mushrooms",
        name: "Mushrooms",
        energy: [0.05, 0.9],
        mood: &["plant", "fall"],
        spooky: false,
        light: "candy",
        wears: &["bare", "acid", "pool", "meltdown", "haunted", "slick", "temple"],
        make: mushrooms::make,
    },
    Entry {
        id: "carousel",
        name: "Carousel",
        energy: [0.1, 1.0],
        mood: &["fear", "fall"],
        spooky: true,
        light: "oil",
        wears: &["bare", "window", "kaleido", "heatcam", "poster", "curse"],
        make: carousel::make,
    },
];

pub fn find(id: &str) -> &'static Entry {
    SCENES.iter().find(|entry| entry.id == id).unwrap_or(&SCENES[0])
}
