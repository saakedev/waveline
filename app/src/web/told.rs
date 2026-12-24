//! Tells the browser which song Waveline plays, so that the keys for music, headphones and the lock screen work.

use super::js::{self, object};
use crate::playing::{Press, Song};
use std::cell::RefCell;
use std::rc::Rc;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::{JsCast, JsValue};
use web_time::{Duration, Instant};

/// How often the place in the song is told again.
const OFTEN: Duration = Duration::from_secs(4);

pub struct Told {
    session: JsValue,
    pressed: Rc<RefCell<Vec<Press>>>,
    song: Option<String>,
    playing: Option<bool>,
    /// The place that was told last, and when.
    place: (f64, Instant),
}

impl Told {
    pub fn new() -> Option<Self> {
        let navigator: JsValue = js::window().navigator().into();
        let session = js::get(&navigator, "mediaSession");
        if session.is_undefined() {
            return None;
        }
        let pressed: Rc<RefCell<Vec<Press>>> = Rc::default();
        for name in ["play", "pause", "previoustrack", "nexttrack", "seekto"] {
            let pressed = pressed.clone();
            let run = Closure::<dyn FnMut(JsValue)>::new(move |about: JsValue| {
                pressed.borrow_mut().push(match name {
                    "play" => Press::Play(true),
                    "pause" => Press::Play(false),
                    "previoustrack" => Press::Previous,
                    "nexttrack" => Press::Next,
                    _ => Press::Seek(js::number(&js::get(&about, "seekTime"))),
                });
            });
            // Older browsers know fewer of these, and say so by throwing.
            let set: js_sys::Function = js::get(&session, "setActionHandler").dyn_into().ok()?;
            let _ = set.call2(&session, &name.into(), run.as_ref());
            run.forget();
        }
        Some(Self { session, pressed, song: None, playing: None, place: (0.0, Instant::now()) })
    }

    pub fn pressed(&self) -> Vec<Press> {
        self.pressed.take()
    }

    /// Once a picture. Without a song of its own Waveline leaves the keys to whoever plays.
    pub fn tell(&mut self, song: Option<&Song>) {
        let Some(song) = song else {
            if self.song.take().is_some() {
                js::set(&self.session, "metadata", JsValue::NULL);
                js::set(&self.session, "playbackState", "none");
                self.playing = None;
            }
            return;
        };
        if self.song.as_ref() != Some(&song.id) {
            self.song = Some(song.id.clone());
            let words = object([("title", song.title.as_str().into()), ("artist", song.artist.as_str().into())]);
            let kind = js::get(&js::window(), "MediaMetadata").dyn_into::<js_sys::Function>();
            if let Ok(about) = kind.and_then(|kind| js_sys::Reflect::construct(&kind, &js::list([words.into()]))) {
                js::set(&self.session, "metadata", about);
            }
            self.playing = None;
        }
        let at = song.position();
        let expected = self.place.0 + if song.playing { self.place.1.elapsed().as_secs_f64() } else { 0.0 };
        let moved = (at - expected).abs() > 1.0 || self.place.1.elapsed() > OFTEN;
        if self.playing != Some(song.playing) || moved {
            self.playing = Some(song.playing);
            self.place = (at, Instant::now());
            js::set(&self.session, "playbackState", if song.playing { "playing" } else { "paused" });
            let tell = js::get(&self.session, "setPositionState").dyn_into::<js_sys::Function>().ok().filter(|_| song.duration > 0.0);
            if let Some(tell) = tell {
                let _ = tell.call1(&self.session, &object([("duration", song.duration.into()), ("position", at.min(song.duration).into())]));
            }
        }
    }
}
