//! The small pictures of the scenes and skins, fetched one after another the first time they are looked at.

use super::js;
use crate::playing::{Cover, COVER};
use egui::ColorImage;
use stage::scenes::SCENES;
use stage::skins::SKINS;
use std::sync::mpsc::{channel, Receiver};
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::{spawn_local, JsFuture};
use web_sys::{Blob, CanvasRenderingContext2d, HtmlCanvasElement, ImageBitmap, Response};

pub fn unpack() -> Receiver<(String, ColorImage)> {
    let (send, coming) = channel();
    spawn_local(async move {
        let scenes = SCENES.iter().map(|scene| format!("scenes/{}", scene.id));
        let trails = stage::trails::TRAILS.iter().map(|t| format!("trails/{}", t.id));
        let textures = stage::textures::TEXTURES.iter().map(|t| format!("textures/{}", t.id));
        for id in scenes.chain(SKINS.iter().map(|skin| format!("skins/{}", skin.id))).chain(trails).chain(textures) {
            let Ok(bytes) = fetch(&format!("{id}.webp")).await else { continue };
            let Ok((size, dots)) = unfold(&bytes, None).await else { continue };
            if send.send((id, ColorImage::from_rgba_unmultiplied(size, &dots))).is_err() {
                return;
            }
        }
    });
    coming
}

/// The dots of a picture, in whatever way it was packed: the browser knows them all. A square of that side out of its
/// middle, if one is asked for.
async fn unfold(bytes: &[u8], square: Option<u32>) -> Result<([usize; 2], Vec<u8>), JsValue> {
    let parts = js::list([js_sys::Uint8Array::from(bytes).into()]);
    let picture = js::window().create_image_bitmap_with_blob(&Blob::new_with_u8_array_sequence(&parts)?)?;
    let picture: ImageBitmap = JsFuture::from(picture).await?.unchecked_into();
    let [wide, high] = [picture.width(), picture.height()].map(f64::from);
    let to = square.map_or([wide, high], |side| [f64::from(side); 2]);
    let part = square.map_or([wide, high], |_| [wide.min(high); 2]);
    let paper: HtmlCanvasElement = js::document().create_element("canvas")?.unchecked_into();
    paper.set_width(to[0] as u32);
    paper.set_height(to[1] as u32);
    let pen: CanvasRenderingContext2d = paper.get_context("2d")?.ok_or(JsValue::NULL)?.unchecked_into();
    pen.set_image_smoothing_enabled(true);
    js::set(&pen, "imageSmoothingQuality", "high");
    let (x, y) = ((wide - part[0]) / 2.0, (high - part[1]) / 2.0);
    pen.draw_image_with_image_bitmap_and_sw_and_sh_and_dx_and_dy_and_dw_and_dh(&picture, x, y, part[0], part[1], 0.0, 0.0, to[0], to[1])?;
    picture.close();
    Ok((to.map(|side| side as usize), pen.get_image_data(0.0, 0.0, to[0], to[1])?.data().0))
}

/// The cover of a song, small and square.
pub async fn cover(bytes: &[u8]) -> Option<Cover> {
    let (_, dots) = unfold(bytes, Some(COVER)).await.ok()?;
    Some(Cover { light: studio::cover::light(&dots), dots })
}

/// A file that lies beside the page.
pub async fn fetch(place: &str) -> Result<Vec<u8>, JsValue> {
    let answer: Response = JsFuture::from(js::window().fetch_with_str(place)).await?.unchecked_into();
    if !answer.ok() {
        return Err(JsValue::NULL);
    }
    let bytes = JsFuture::from(answer.array_buffer()?).await?;
    Ok(js_sys::Uint8Array::new(&bytes).to_vec())
}
