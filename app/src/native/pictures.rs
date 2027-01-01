//! The small pictures of the scenes and skins, unpacked away from the stage the first time they are looked at.

use crate::playing::{Cover, COVER};
use egui::ColorImage;
use std::sync::mpsc::{channel, Receiver};

macro_rules! pictures {
    ($folder:literal: $($id:literal)*) => { [$((concat!($folder, "/", $id), include_bytes!(concat!("../../../public/", $folder, "/", $id, ".webp")) as &[u8])),*] };
}
static OF_SCENES: [(&str, &[u8]); 5] = pictures!("scenes": "planet" "crowd" "strings" "melt" "stairs");
static OF_SKINS: [(&str, &[u8]); 31] = pictures!("skins": "bare" "meltdown" "haunted" "acid" "temple" "wormhole" "seance" "window" "poster" "drowned" "glasshouse" "autopsy" "drain" "curse" "north" "reactor" "afterlife" "slaughter" "stadium" "runes" "kaleido" "heatcam" "loom" "prism" "arcade" "pelt" "infested" "pool" "copper" "slick" "tissue");

static OF_TRAILS: [(&str, &[u8]); 8] = pictures!("trails": "ghosts" "mandala" "melt" "none" "rainbow" "smoke" "tunnel" "whirl");
static OF_TEXTURES: [(&str, &[u8]); 21] = pictures!("textures": "bitmap" "cells" "clean" "etch" "film" "fur" "ghost" "glass" "glyph" "insects" "mirror" "oil" "print" "prism" "relief" "tape" "thermal" "thread" "tube" "wall" "water");
pub fn unpack() -> Receiver<(String, ColorImage)> {
    let (send, coming) = channel();
    let _ = std::thread::Builder::new().name("pictures".into()).spawn(move || {
        for (id, bytes) in OF_SCENES.iter().chain(&OF_SKINS).chain(&OF_TRAILS).chain(&OF_TEXTURES) {
            let Ok(picture) = image::load_from_memory(bytes) else { continue };
            let picture = picture.to_rgba8();
            let size = [picture.width() as usize, picture.height() as usize];
            if send.send(((*id).to_string(), ColorImage::from_rgba_unmultiplied(size, &picture))).is_err() {
                return;
            }
        }
    });
    coming
}

/// The cover of a song, small and square.
pub fn cover(bytes: &[u8]) -> Option<Cover> {
    let picture = image::load_from_memory(bytes).ok()?.resize_to_fill(COVER, COVER, image::imageops::FilterType::Triangle).to_rgba8();
    let dots = picture.into_raw();
    Some(Cover { light: studio::cover::light(&dots), dots })
}

#[cfg(test)]
mod tests {
    use super::*;
    use stage::scenes::SCENES;
    use stage::skins::SKINS;

    #[test]
    fn everything_has_its_picture() {
        assert!(SCENES.iter().all(|scene| OF_SCENES.iter().any(|(id, _)| id.strip_prefix("scenes/") == Some(scene.id))));
        assert!(SKINS.iter().all(|skin| OF_SKINS.iter().any(|(id, _)| id.strip_prefix("skins/") == Some(skin.id))));
        assert!(OF_SCENES.iter().chain(&OF_SKINS).chain(&OF_TRAILS).chain(&OF_TEXTURES).all(|(_, bytes)| image::load_from_memory(bytes).is_ok()));
    }
}
