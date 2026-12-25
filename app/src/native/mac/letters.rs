//! Songs come in every script. What Mona Sans cannot write, a Mac writes with the fonts it would pick itself for that
//! script and for the language it is set to.

use std::sync::{Arc, LazyLock};

use egui::epaint::text::FontProvider;
use egui::{FontFamily, FontId, Id, Ui};
use egui_system_font_provider::SystemFontProvider;

/// The same one for every window, because looking through all the fonts of a Mac takes a moment.
pub fn elsewhere() -> Arc<dyn FontProvider> {
    static ALL: LazyLock<Arc<SystemFontProvider>> = LazyLock::new(|| Arc::new(SystemFontProvider::new()));
    let all: Arc<SystemFontProvider> = Arc::clone(&ALL);
    all
}

/// Looks up the fonts for Russian and Greek before anything else needs one, once for every window. The fonts of
/// China, Japan and Korea have those letters as well, each as wide as a sign of their own, and whichever font was
/// found first would write them: a Russian name after a Japanese one came out as a row of letters far apart.
pub fn first(ui: &Ui) {
    let done = Id::unique("the first letters are looked up");
    if ui.data_mut(|kept| std::mem::replace(kept.get_temp_mut_or_default::<bool>(done), true)) {
        return;
    }
    ui.fonts_mut(|fonts| {
        for family in [FontFamily::Proportional, FontFamily::Monospace] {
            for letter in ['Я', 'Ω'] {
                fonts.has_glyph(&FontId::new(14.0, family.clone()), letter);
            }
        }
    });
}
