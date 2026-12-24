//! A skin dresses any scene: a light, a texture laid over it and what happens to old light.
//! Each is meant to feel like a different place, not another shade of the last one.

pub struct Skin {
    pub id: &'static str,
    pub name: &'static str,
    pub light: &'static str,
    pub texture: &'static str,
    pub trail: &'static str,
    /// Only for whoever asked to be frightened.
    pub spooky: bool,
}

const fn skin(id: &'static str, name: &'static str, light: &'static str, texture: &'static str, trail: &'static str) -> Skin {
    Skin { id, name, light, texture, trail, spooky: false }
}

const fn spooky(id: &'static str, name: &'static str, light: &'static str, texture: &'static str, trail: &'static str) -> Skin {
    Skin { spooky: true, ..skin(id, name, light, texture, trail) }
}

pub static SKINS: [Skin; 31] = [
    skin("bare", "Bare", "heat", "clean", "none"),
    skin("meltdown", "Meltdown", "turns", "clean", "melt"),
    spooky("haunted", "Haunted", "silver", "clean", "ghosts"),
    skin("acid", "Acid trip", "acid", "clean", "rainbow"),
    skin("temple", "Temple", "gold", "clean", "mandala"),
    skin("wormhole", "Wormhole", "black", "clean", "tunnel"),
    spooky("seance", "Séance", "silver", "film", "smoke"),
    skin("window", "Rose window", "oil", "mirror", "none"),
    skin("poster", "Blacklight poster", "black", "print", "none"),
    spooky("drowned", "Drowned", "deep", "clean", "smoke"),
    skin("glasshouse", "Behind glass", "turns", "glass", "none"),
    spooky("autopsy", "Autopsy", "blood", "etch", "none"),
    skin("drain", "Down the drain", "candy", "clean", "whirl"),
    spooky("curse", "Cursed tape", "infra", "tape", "ghosts"),
    skin("north", "Northern sky", "aurora", "clean", "ghosts"),
    skin("reactor", "Reactor", "venom", "tube", "ghosts"),
    spooky("afterlife", "Afterlife", "ice", "ghost", "none"),
    spooky("slaughter", "Bloodbath", "blood", "clean", "melt"),
    skin("stadium", "Stadium", "turns", "wall", "none"),
    skin("runes", "Runes", "gold", "glyph", "none"),
    skin("kaleido", "Kaleidoscope", "acid", "mirror", "tunnel"),
    skin("heatcam", "Heat camera", "heat", "thermal", "none"),
    skin("loom", "Loom", "candy", "thread", "none"),
    skin("prism", "Broken prism", "ice", "prism", "ghosts"),
    skin("arcade", "Arcade", "venom", "bitmap", "none"),
    skin("pelt", "Pelt", "gold", "fur", "smoke"),
    spooky("infested", "Infested", "venom", "insects", "none"),
    skin("pool", "Black pool", "deep", "water", "smoke"),
    skin("copper", "Beaten copper", "heat", "relief", "none"),
    skin("slick", "Oil slick", "oil", "oil", "rainbow"),
    spooky("tissue", "Living tissue", "infra", "cells", "none"),
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lights::lights;
    use crate::textures::TEXTURES;
    use crate::trails::TRAILS;

    #[test]
    fn a_skin_only_wears_what_there_is() {
        for skin in &SKINS {
            assert!(lights().iter().any(|light| light.id == skin.light), "{} wants the light {}", skin.id, skin.light);
            assert!(TEXTURES.iter().any(|texture| texture.id == skin.texture), "{} wants the texture {}", skin.id, skin.texture);
            assert!(TRAILS.iter().any(|trail| trail.id == skin.trail), "{} wants the trail {}", skin.id, skin.trail);
        }
    }
}
