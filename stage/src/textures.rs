//! What the finished picture is printed on: film, glass, cloth, fur. A pass over the whole screen, over any scene.

pub struct Texture {
    pub id: &'static str,
    pub name: &'static str,
    /// Nothing for the one that leaves the picture alone.
    pub(crate) source: Option<&'static str>,
}

const fn texture(id: &'static str, name: &'static str, source: &'static str) -> Texture {
    Texture { id, name, source: Some(source) }
}

pub static TEXTURES: [Texture; 21] = [
    Texture { id: "clean", name: "Clean", source: None },
    texture("film", "Film", shader!("textures/film.frag")),
    texture("tube", "Tube", shader!("textures/tube.frag")),
    texture("tape", "Tape", shader!("textures/tape.frag")),
    texture("wall", "Wall", shader!("textures/wall.frag")),
    texture("print", "Print", shader!("textures/print.frag")),
    texture("etch", "Etch", shader!("textures/etch.frag")),
    texture("glyph", "Glyph", shader!("textures/glyph.frag")),
    texture("glass", "Glass", shader!("textures/glass.frag")),
    texture("mirror", "Mirror", shader!("textures/mirror.frag")),
    texture("prism", "Prism", shader!("textures/prism.frag")),
    texture("thermal", "Thermal", shader!("textures/thermal.frag")),
    texture("thread", "Thread", shader!("textures/thread.frag")),
    texture("ghost", "Ghost", shader!("textures/ghost.frag")),
    texture("bitmap", "Bitmap", shader!("textures/bitmap.frag")),
    texture("fur", "Fur", shader!("textures/fur.frag")),
    texture("insects", "Insects", shader!("textures/insects.frag")),
    texture("water", "Pool", shader!("textures/water.frag")),
    texture("relief", "Relief", shader!("textures/relief.frag")),
    texture("oil", "Oil", shader!("textures/oil.frag")),
    texture("cells", "Cells", shader!("textures/cells.frag")),
];
