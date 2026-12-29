//! How the controls look. Black is the dark of the room: no light, so no colour. The controls are white light at
//! different strengths, and every hue comes from the sound or from the light that was chosen.

use egui::epaint::text::VariationCoords;
use egui::text::{LayoutJob, TextFormat, TextWrapping};
use egui::{Color32, FontData, FontDefinitions, FontFamily, FontId};
use stage::lights::{Rgb, Stops};
use std::sync::Arc;

pub const WHITE: Color32 = Color32::from_rgb(255, 248, 238);
pub const INK: Color32 = Color32::from_rgb(10, 8, 7);
pub const SOFT: Color32 = Color32::from_rgba_premultiplied(184, 179, 171, 184);
pub const FAINT: Color32 = Color32::from_rgba_premultiplied(128, 124, 119, 128);

/// White light at some strength, 0 to 1.
pub fn film(strength: f32) -> Color32 {
    WHITE.gamma_multiply(strength)
}

/// Light as it leaves the stage, for a screen.
pub fn colour(light: Rgb) -> Color32 {
    let part = |value: f64| {
        let value = value.clamp(0.0, 1.0);
        ((if value <= 0.003_130_8 { value * 12.92 } else { 1.055 * value.powf(1.0 / 2.4) - 0.055 }) * 255.0).round() as u8
    };
    Color32::from_rgb(part(light[0]), part(light[1]), part(light[2]))
}

/// The colour of a pitch, 0 low to 1 high.
pub fn sample(stops: &Stops, at: f64) -> Color32 {
    let x = at.clamp(0.0, 0.9999) * 4.0;
    let (low, high) = (stops[x as usize], stops[x as usize + 1]);
    colour(std::array::from_fn(|i| low[i] + (high[i] - low[i]) * x.fract()))
}

/// A voice of the one typeface: its size, how heavy, how wide, and how far its letters stand apart.
#[derive(Clone, Copy)]
pub struct Voice {
    pub size: f32,
    pub weight: f32,
    pub width: f32,
    /// In parts of the size.
    pub spacing: f32,
    /// In parts of the size; how high a line is.
    pub line: f32,
}

pub const fn voice(size: f32, weight: f32, width: f32, spacing: f32) -> Voice {
    Voice { size, weight, width, spacing, line: 1.4 }
}

impl Voice {
    pub const fn line(self, line: f32) -> Self {
        Self { line, ..self }
    }

    pub fn format(self, colour: Color32) -> TextFormat {
        TextFormat {
            font_id: FontId::proportional(self.size),
            extra_letter_spacing: self.spacing * self.size,
            line_height: Some(self.size * self.line),
            coords: VariationCoords::new([(b"wght", self.weight), (b"wdth", self.width)]),
            color: colour,
            ..TextFormat::default()
        }
    }

    pub fn job(self, text: &str, colour: Color32) -> LayoutJob {
        #[cfg(target_arch = "wasm32")]
        let text = &studio::arabic::join(text);
        let mut job = LayoutJob::default();
        job.append(text, 0.0, self.format(colour));
        job
    }

    /// One line that ends in dots where the room does.
    pub fn cut(self, text: &str, colour: Color32, room: f32) -> LayoutJob {
        let mut job = self.job(text, colour);
        job.wrap = TextWrapping { max_width: room.max(1.0), max_rows: 1, break_anywhere: true, overflow_character: Some('…') };
        job
    }

    pub fn wrapped(self, text: &str, colour: Color32, room: f32) -> LayoutJob {
        let mut job = self.job(text, colour);
        job.wrap.max_width = room.max(1.0);
        job
    }
}

pub const BODY: Voice = voice(15.0, 420.0, 100.0, 0.0);
pub const SMALL: Voice = voice(13.0, 420.0, 100.0, 0.0).line(1.45);
pub const LABEL: Voice = voice(14.0, 520.0, 100.0, 0.0);
pub const HEAD: Voice = voice(26.0, 640.0, 114.0, -0.035).line(1.1);

/// The one typeface, in as many files as it takes.
#[cfg(not(target_arch = "wasm32"))]
pub fn fonts(context: &egui::Context) {
    let own: [(&str, &[u8]); 3] = [
        ("Mona Sans", include_bytes!("../fonts/MonaSans.ttf")),
        ("Mona Sans, more", include_bytes!("../fonts/MonaSans-more.ttf")),
        ("Mona Sans, Vietnamese", include_bytes!("../fonts/MonaSans-vietnamese.ttf")),
    ];
    dress(context, own.map(|(name, bytes)| (name, FontData::from_static(bytes))).into_iter());
}

/// Songs come in every script, so whatever Mona Sans cannot write is looked for among the fonts of the system.
pub fn dress(context: &egui::Context, own: impl Iterator<Item = (&'static str, FontData)>) {
    let mut fonts = FontDefinitions::empty();
    for (name, font) in own {
        fonts.font_data.insert(name.into(), Arc::new(font));
        for family in [FontFamily::Proportional, FontFamily::Monospace] {
            fonts.families.entry(family).or_default().push(name.into());
        }
    }
    context.set_fonts(fonts);
    #[cfg(not(target_os = "macos"))]
    context.set_font_providers(vec![Arc::new(elsewhere)]);
    #[cfg(target_os = "macos")]
    context.set_font_providers(vec![crate::native::mac::letters::elsewhere()]);
}

/// Fontconfig knows which font of this computer has a letter. It is asked once for every font that is missing.
#[cfg(target_os = "linux")]
fn elsewhere(request: &egui::epaint::text::FallbackRequest<'_>) -> Option<egui::epaint::text::FontInsert> {
    use egui::epaint::text::{FontInsert, FontPriority, InsertFontFamily};
    let letter = u32::from(request.cluster.chars().next()?);
    let said = std::process::Command::new("fc-match").args(["-f", "%{file}|%{index}", &format!("sans-serif:charset={letter:x}")]).output().ok()?;
    let (file, index) = found(std::str::from_utf8(&said.stdout).ok()?)?;
    let font = FontData { index, ..FontData::from_owned(std::fs::read(file).ok()?) };
    let families = vec![InsertFontFamily { family: request.family.clone(), priority: FontPriority::Lowest }];
    Some(FontInsert::new(&format!("{file} {index}"), font, families))
}

/// The file fontconfig names, and which of the fonts in it. What it says above that is which weight of a font with many.
#[cfg(target_os = "linux")]
fn found(said: &str) -> Option<(&str, u32)> {
    let (file, index) = said.trim().rsplit_once('|')?;
    (!file.is_empty()).then_some((file, index.parse::<u32>().ok()? & 0xffff))
}

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
fn elsewhere(request: &egui::epaint::text::FallbackRequest<'_>) -> Option<egui::epaint::text::FontInsert> {
    use egui::epaint::text::{FontInsert, FontPriority, InsertFontFamily};
    let letter = u32::from(request.cluster.chars().next()?);
    let file = match letter {
        0x1100..=0x11ff | 0x3130..=0x318f | 0xac00..=0xd7ff => "malgun.ttf",
        0x3040..=0x30ff => "YuGothM.ttc",
        0x2e80..=0x9fff | 0xf900..=0xfaff | 0xff00..=0xffef | 0x20000..=0x3ffff => "msyh.ttc",
        0x0900..=0x0dff => "Nirmala.ttc",
        0x0e00..=0x0eff => "LeelawUI.ttf",
        0x2190..=0x2bff | 0x1f000..=0x1faff => "seguisym.ttf",
        _ => "segoeui.ttf",
    };
    let folder = std::path::PathBuf::from(std::env::var_os("SystemRoot")?).join("Fonts");
    let bytes = std::fs::read(folder.join(file)).or_else(|_| std::fs::read(folder.join("segoeui.ttf"))).ok()?;
    let families = vec![InsertFontFamily { family: request.family.clone(), priority: FontPriority::Lowest }];
    Some(FontInsert::new(file, FontData::from_owned(bytes), families))
}

/// The mark's own light: from violet through pink and gold to red.
pub fn mix_light(at: f32) -> Color32 {
    const STOPS: [(f32, Color32); 4] = [
        (0.0, Color32::from_rgb(107, 60, 255)),
        (0.3, Color32::from_rgb(212, 63, 156)),
        (0.62, Color32::from_rgb(255, 197, 82)),
        (1.0, Color32::from_rgb(255, 77, 12)),
    ];
    let next = STOPS.iter().position(|(stop, _)| *stop >= at).unwrap_or(3).max(1);
    let ((from, a), (to, b)) = (STOPS[next - 1], STOPS[next]);
    a.lerp_to_gamma(b, (at - from) / (to - from))
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;

    #[test]
    fn fontconfig_is_understood() {
        assert_eq!(found("/fonts/NotoSansCJK-Regular.ttc|1"), Some(("/fonts/NotoSansCJK-Regular.ttc", 1)));
        assert_eq!(found("/fonts/Variable.ttf|65536"), Some(("/fonts/Variable.ttf", 0)));
        assert_eq!(found("|0"), None);
        assert_eq!(found(""), None);
    }
}
