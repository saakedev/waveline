//! Another window with nothing but the picture and the name of the song, for a TV.

use super::{clip, js};
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Element, HtmlCanvasElement, HtmlVideoElement, KeyboardEvent, Window};

const PAGE: &str = "<!doctype html><title>Waveline on another screen</title><style>
html, body { margin: 0; height: 100%; background: #000; overflow: hidden; }
video { width: 100%; height: 100%; object-fit: cover; display: block; }
:fullscreen { cursor: none; }
div { position: absolute; inset: auto 5vw 8vh; color: #fff8ee; font-family: 'Mona Sans', system-ui, sans-serif; opacity: 0; transition: opacity 1s; }
div[data-on] { opacity: 1; }
h1 { margin: 0; font-size: clamp(38px, 9vw, 190px); font-weight: 620; font-stretch: 122%; line-height: .92; letter-spacing: -.05em; }
p { margin: 14px 0 0; font-size: clamp(22px, 2.6vw, 52px); color: rgb(255 248 238 / .72); }
</style><video muted autoplay playsinline></video><div><h1 dir=\"auto\"></h1><p dir=\"auto\"></p></div>";

pub struct Wall {
    window: Window,
    words: Element,
    said: String,
}

impl Wall {
    /// Has to run inside a tap or a key press, or the browser won't open anything.
    pub fn open(canvas: &HtmlCanvasElement) -> Option<Self> {
        let window = js::window().open_with_url_and_target_and_features("", "waveline-wall", "popup,width=960,height=540").ok()??;
        let page = window.document()?;
        page.document_element()?.set_inner_html(PAGE);
        let video: HtmlVideoElement = page.query_selector("video").ok()??.unchecked_into();
        video.set_src_object(clip::moving(canvas).as_ref());
        let _ = video.play();
        let there = window.clone();
        js::on(&window, "keydown", move |event: KeyboardEvent| {
            let Some(page) = there.document() else { return };
            let full = page.fullscreen_element().is_some();
            match event.key().as_str() {
                "f" | "F" if full => page.exit_fullscreen(),
                "f" | "F" => drop(page.document_element().map(|all| all.request_fullscreen())),
                "Escape" if !full => drop(there.close()),
                _ => {}
            }
        });
        // A click fills the screen as well, for whoever has no keyboard at the TV.
        let there = window.clone();
        js::on(&window, "dblclick", move |_: JsValue| {
            if let Some(all) = there.document().and_then(|page| page.document_element()) {
                let _ = all.request_fullscreen();
            }
        });
        let words = page.query_selector("div").ok()??;
        Some(Self { window, words, said: String::new() })
    }

    pub fn is_open(&self) -> bool {
        !self.window.closed().unwrap_or(true)
    }

    /// The name of a song while it begins, or nothing.
    pub fn say(&mut self, song: Option<(&str, &str)>) {
        let said = song.map_or(String::new(), |(title, artist)| format!("{title}\n{artist}"));
        if said == self.said {
            return;
        }
        if let Some((title, artist)) = song {
            for (part, text) in [("h1", title), ("p", artist)] {
                if let Ok(Some(part)) = self.words.query_selector(part) {
                    part.set_text_content(Some(text));
                }
            }
            let _ = self.words.set_attribute("data-on", "");
        } else {
            let _ = self.words.remove_attribute("data-on");
        }
        self.said = said;
    }
}

impl Drop for Wall {
    fn drop(&mut self) {
        let _ = self.window.close();
    }
}
