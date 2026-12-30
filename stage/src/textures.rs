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

#[cfg(test)]
mod tests {
    /// `hash` of `common.glsl`, in the numbers a graphics card has.
    fn hash(x: f32, y: f32) -> f32 {
        let [x, y] = [(x * 123.34).fract(), (y * 456.21).fract()];
        let more = x * (x + 45.32) + y * (y + 45.32);
        ((x + more) * (y + more)).fract()
    }

    #[test]
    fn the_bubbles_of_the_pool_differ_after_a_day_too() {
        let source = shader!("textures/water.frag");
        assert!(source.contains("hash(mod(bc, 97.) + fi * 31.7)"));
        let row = (86_400.0f32 * 48.0 / 74.0).floor();
        let values = |wraps: bool| {
            let all = (0..40).map(|n| if wraps { (row + n as f32).rem_euclid(97.0) } else { row + n as f32 });
            let mut all: Vec<u32> = all.map(|y| hash(5.0 + 31.7, y + 31.7).to_bits()).collect();
            all.sort_unstable();
            all.dedup();
            all.len()
        };
        assert!(values(true) > 30, "{}", values(true));
        // That is why.
        assert!(values(false) < 10, "{}", values(false));
    }

    #[test]
    fn nothing_that_can_be_below_zero_is_squared_with_pow() {
        for source in [shader!("melt.0.frag"), shader!("melt.1.frag"), shader!("melt.2.frag")] {
            let squared = source.lines().find(|line| line.contains("pow(") && line.contains(", 2.)"));
            assert_eq!(squared, None);
        }
    }
}
