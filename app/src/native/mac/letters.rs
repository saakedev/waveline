//! Songs come in every script. What Mona Sans cannot write, a Mac writes with the fonts it would pick itself for that
//! script and for the language it is set to.

use std::sync::{Arc, LazyLock};

use egui::epaint::text::FontProvider;
use egui_system_font_provider::SystemFontProvider;

/// The same one for every window, because looking through all the fonts of a Mac takes a moment.
pub fn elsewhere() -> Arc<dyn FontProvider> {
    static ALL: LazyLock<Arc<SystemFontProvider>> = LazyLock::new(|| Arc::new(SystemFontProvider::new()));
    let all: Arc<SystemFontProvider> = Arc::clone(&ALL);
    all
}
