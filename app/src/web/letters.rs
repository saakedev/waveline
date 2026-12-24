//! Songs come in every script. Whatever Mona Sans cannot write, the browser draws with what the computer has.

use super::js;
use egui::epaint::text::{has_emoji_presentation, GlyphBitmap, GlyphRasterizer, GlyphRasterizerRequest, RasterizedGlyph};
use egui::{vec2, ColorImage};
use wasm_bindgen::JsCast;
use web_sys::{CanvasRenderingContext2d, HtmlCanvasElement};

pub fn elsewhere() -> GlyphRasterizer {
    GlyphRasterizer::new("the browser's letters", draw)
}

fn pen() -> Option<(HtmlCanvasElement, CanvasRenderingContext2d)> {
    let paper: HtmlCanvasElement = js::document().create_element("canvas").ok()?.unchecked_into();
    let pen = paper.get_context("2d").ok()??.unchecked_into();
    Some((paper, pen))
}

fn draw(asked: &GlyphRasterizerRequest<'_>) -> Option<RasterizedGlyph> {
    thread_local! {
        static PEN: Option<(HtmlCanvasElement, CanvasRenderingContext2d)> = pen();
    }
    PEN.with(|pen| {
        let (paper, pen) = pen.as_ref()?;
        let font = format!("420 {}px system-ui, sans-serif", asked.font_size_px);
        pen.set_font(&font);
        let size = pen.measure_text(asked.cluster).ok()?;
        // Some signs reach out of the room they take.
        let left = size.actual_bounding_box_left().max(0.0).ceil() + 1.0;
        let up = size.actual_bounding_box_ascent().max(0.0).ceil() + 1.0;
        let wide = left + size.actual_bounding_box_right().max(0.0).ceil() + 2.0;
        let high = up + size.actual_bounding_box_descent().max(0.0).ceil() + 1.0;
        paper.set_width(wide as u32);
        paper.set_height(high as u32);
        // A canvas that changed its size has forgotten how to write.
        pen.set_font(&font);
        pen.set_fill_style_str("#fff");
        pen.fill_text(asked.cluster, left + f64::from(asked.subpixel_offset_px), up).ok()?;
        let dots = pen.get_image_data(0.0, 0.0, wide, high).ok()?.data().0;
        let bitmap = GlyphBitmap {
            image: ColorImage::from_rgba_unmultiplied([wide as usize, high as usize], &dots),
            offset_px: vec2(-left as f32, -up as f32),
            is_color: has_emoji_presentation(asked.cluster),
        };
        Some(RasterizedGlyph { bitmap, advance_px: size.width() as f32 })
    })
}
