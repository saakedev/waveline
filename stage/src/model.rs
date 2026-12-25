//! A shape that was made in Blender, as `models/pack.py` writes it: triangles whose corners know their place, the way
//! their surface faces and four numbers of their own; pieces, four decimals each; and places a scene needs to know,
//! such as a hinge. x goes right, y up and z towards whoever looks.

/// The models that come with the program, by name. A page fetches each one when a scene first needs it.
#[cfg(not(target_arch = "wasm32"))]
const BUILT_IN: &[(&str, &[u8])] = &[("people", include_bytes!("../../public/models/people.bin"))];
#[cfg(target_arch = "wasm32")]
const BUILT_IN: &[(&str, &[u8])] = &[];

pub(crate) fn built_in(name: &str) -> Option<&'static [u8]> {
    BUILT_IN.iter().find(|(known, _)| *known == name).map(|(_, bytes)| *bytes)
}

/// The models a scene cannot begin without.
pub fn needed(scene: &str) -> &'static [&'static str] {
    match scene {
        "crowd" => &["people"],
        _ => &[],
    }
}

pub struct Model {
    /// Three numbers for every corner.
    pub places: Vec<f32>,
    /// Which way the surface faces there, three numbers.
    pub facing: Vec<f32>,
    /// Four numbers that the scene uses as it likes, as they are in the file: whole, from 0 to 255.
    pub more: Vec<f32>,
    pub triangles: Vec<u32>,
    pub pieces: Vec<[f32; 4]>,
    pub marks: Vec<[f32; 3]>,
}

/// Reads numbers off the front of what is left of a file.
struct Rest<'a>(&'a [u8]);

impl Rest<'_> {
    fn bytes(&mut self, count: usize) -> Option<&[u8]> {
        let (now, rest) = self.0.split_at_checked(count)?;
        self.0 = rest;
        Some(now)
    }
    fn whole(&mut self) -> Option<usize> {
        Some(u32::from_le_bytes(self.bytes(4)?.try_into().ok()?) as usize)
    }
    fn decimals<const N: usize>(&mut self) -> Option<[f32; N]> {
        let mut all = [0.0; N];
        for one in &mut all {
            *one = f32::from_le_bytes(self.bytes(4)?.try_into().ok()?);
        }
        Some(all)
    }
}

impl Model {
    /// None when it is not a model, or not a whole one.
    pub fn read(bytes: &[u8]) -> Option<Self> {
        let mut rest = Rest(bytes);
        if rest.bytes(4)? != b"WLM1" {
            return None;
        }
        let (corners, listed, pieces, marks) = (rest.whole()?, rest.whole()?, rest.whole()?, rest.whole()?);
        let (low, high): ([f32; 3], [f32; 3]) = (rest.decimals()?, rest.decimals()?);
        let (mut places, mut facing, mut more) = (Vec::with_capacity(corners * 3), Vec::with_capacity(corners * 3), Vec::with_capacity(corners * 4));
        for corner in rest.bytes(corners.checked_mul(12)?)?.chunks_exact(12) {
            for i in 0..3 {
                let part = f32::from(u16::from_le_bytes([corner[i * 2], corner[i * 2 + 1]])) / 65535.0;
                places.push(low[i] + (high[i] - low[i]) * part);
            }
            facing.extend(unfold(f32::from(corner[6] as i8) / 127.0, f32::from(corner[7] as i8) / 127.0));
            more.extend(corner[8..].iter().map(|one| f32::from(*one)));
        }
        let wide = if corners <= 65536 { 2 } else { 4 };
        let triangles: Vec<u32> = rest
            .bytes(listed.checked_mul(wide)?)?
            .chunks_exact(wide)
            .map(|one| if wide == 2 { u32::from(u16::from_le_bytes([one[0], one[1]])) } else { u32::from_le_bytes([one[0], one[1], one[2], one[3]]) })
            .collect();
        if triangles.iter().any(|corner| *corner as usize >= corners) {
            return None;
        }
        let pieces = (0..pieces).map(|_| rest.decimals()).collect::<Option<_>>()?;
        let marks = (0..marks).map(|_| rest.decimals()).collect::<Option<_>>()?;
        Some(Self { places, facing, more, triangles, pieces, marks })
    }
}

/// A direction from the two numbers it was folded into: the eight sides of a diamond, laid flat on a square.
fn unfold(x: f32, y: f32) -> [f32; 3] {
    let z = 1.0 - x.abs() - y.abs();
    let (x, y) = if z < 0.0 { ((1.0 - y.abs()) * x.signum(), (1.0 - x.abs()) * y.signum()) } else { (x, y) };
    let long = (x * x + y * y + z * z).sqrt().max(1e-9);
    [x / long, y / long, z / long]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One triangle, written out by hand the way `models/pack.py` would.
    fn file() -> Vec<u8> {
        let mut file = b"WLM1".to_vec();
        for count in [3u32, 3, 1, 1] {
            file.extend(count.to_le_bytes());
        }
        for edge in [-1.0f32, 0.0, 0.0, 1.0, 2.0, 0.0] {
            file.extend(edge.to_le_bytes());
        }
        for (place, facing, more) in
            [([0u16, 0, 0], [0i8, 0], [255u8, 0, 1, 0]), ([65535, 0, 0], [127, 0], [0, 1, 1, 128]), ([0, 65535, 0], [0, -127], [51, 3, 1, 255])]
        {
            place.iter().for_each(|one| file.extend(one.to_le_bytes()));
            file.extend(facing.map(|one| one as u8));
            file.extend(more);
        }
        for corner in [0u16, 1, 2] {
            file.extend(corner.to_le_bytes());
        }
        for number in [0.5f32, 0.25, 0.0, 2.0, 0.0, 1.5, -0.5] {
            file.extend(number.to_le_bytes());
        }
        file
    }

    #[test]
    fn a_model_comes_back_as_it_was_packed() {
        let model = Model::read(&file()).expect("a model");
        assert_eq!(model.places, [-1.0, 0.0, 0.0, 1.0, 0.0, 0.0, -1.0, 2.0, 0.0]);
        assert_eq!(model.triangles, [0, 1, 2]);
        assert_eq!(model.more[..4], [255.0, 0.0, 1.0, 0.0]);
        assert_eq!(model.more[8..], [51.0, 3.0, 1.0, 255.0]);
        assert_eq!(model.pieces, [[0.5, 0.25, 0.0, 2.0]]);
        assert_eq!(model.marks, [[0.0, 1.5, -0.5]]);
    }

    #[test]
    fn half_a_file_is_no_model() {
        let whole = file();
        assert!(Model::read(&whole[..whole.len() - 3]).is_none());
        assert!(Model::read(b"not a model at all").is_none());
    }

    #[test]
    fn a_triangle_cannot_name_a_corner_that_is_not_there() {
        let mut broken = file();
        let at = 4 + 16 + 24 + 36;
        broken[at..at + 2].copy_from_slice(&9u16.to_le_bytes());
        assert!(Model::read(&broken).is_none());
    }

    #[test]
    fn a_facing_unfolds_to_where_it_pointed() {
        assert_eq!(unfold(0.0, 0.0), [0.0, 0.0, 1.0]);
        assert_eq!(unfold(1.0, 0.0), [1.0, 0.0, 0.0]);
        let back = unfold(0.0, -1.0);
        assert!((back[1] + 1.0).abs() < 1e-6 && back[2].abs() < 1e-6);
        // Past the edge of the diamond the direction looks away.
        let away = unfold(0.75, 0.75);
        assert!(away[2] < 0.0);
    }
}
