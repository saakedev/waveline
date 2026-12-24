//! Saves fifteen seconds of the picture as a video. A song of one's own keeps its sound. What plays in a tab belongs to
//! somebody else, so a clip of that is silent, and there is no way in here for it to be anything else.

use super::js::{self, list};
use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::{spawn_local, JsFuture};
use web_sys::{
    AudioContext, AudioContextOptions, Blob, BlobEvent, Event, HtmlAnchorElement, HtmlCanvasElement, MediaRecorder, MediaRecorderOptions, MediaStream, Url,
};
use web_time::Instant;

pub const SECONDS: f64 = 15.0;
const KINDS: [&str; 6] = [
    "video/mp4;codecs=avc1.640033,mp4a.40.2",
    "video/mp4;codecs=avc1.640028,mp4a.40.2",
    "video/webm;codecs=vp9,opus",
    "video/webm;codecs=vp8,opus",
    "video/webm",
    "video/mp4",
];
const PACE: f64 = 60.0;
const BITS: u32 = 16_000_000;
/// The sound in an MP4 stops at this many samples a second. Some songs have more.
const MOST: f32 = 48_000.0;

/// A page has no folder it could open.
pub fn reveal(_: &Path) {}

struct Inside {
    began: Option<Instant>,
    /// Somebody ended it, perhaps before it began.
    given: bool,
    recorder: Option<MediaRecorder>,
    parts: js_sys::Array,
    done: Option<Result<(), String>>,
}

pub struct Clip {
    inside: Rc<RefCell<Inside>>,
    pub silent: bool,
}

fn film(canvas: &HtmlCanvasElement) -> Option<MediaStream> {
    let film: js_sys::Function = js::get(canvas, "captureStream").dyn_into().ok()?;
    film.call1(canvas, &PACE.into()).ok()?.dyn_into().ok()
}

/// Moving pictures of a canvas, for another window.
pub fn moving(canvas: &HtmlCanvasElement) -> Option<MediaStream> {
    film(canvas)
}

fn kinds() -> Vec<&'static str> {
    if js::has(&js::window(), "MediaRecorder") {
        KINDS.into_iter().filter(|kind| MediaRecorder::is_type_supported(kind)).collect()
    } else {
        vec![]
    }
}

fn recorder(stream: &MediaStream, kind: &str) -> Result<MediaRecorder, JsValue> {
    let how = MediaRecorderOptions::new();
    how.set_mime_type(kind);
    how.set_video_bits_per_second(BITS);
    MediaRecorder::new_with_media_stream_and_media_recorder_options(stream, &how)
}

/// Resolves when something of that name happens.
fn once(target: &web_sys::EventTarget, name: &str) -> js_sys::Promise {
    js_sys::Promise::new(&mut |done, _| {
        let _ = target.add_event_listener_with_callback(name, &done);
    })
}

fn wait(milliseconds: i32) -> js_sys::Promise {
    js_sys::Promise::new(&mut |done, _| {
        let _ = js::window().set_timeout_with_callback_and_timeout_and_arguments_0(&done, milliseconds);
    })
}

/// The first pictures an encoder is given get lost while it wakes up. They come from a recording nobody keeps. On a busy
/// computer waking takes seconds, so this waits for pictures to come out, not for a clock.
/// Says whether any came: the part of a graphics card that makes videos can be busy with something else, and then says
/// nothing at all.
async fn wake(film: &MediaStream, kind: &str) -> Result<bool, JsValue> {
    let spare = recorder(film, kind.split(',').next().unwrap_or(kind))?;
    let (began, size) = (Instant::now(), Rc::new(RefCell::new(0.0)));
    let (sum, enough) = (size.clone(), once(&spare, "stop"));
    js::on(&spare, "dataavailable", move |event: BlobEvent| *sum.borrow_mut() += event.data().map_or(0.0, |part| part.size()));
    spare.start_with_time_slice(200)?;
    // An MP4 opens with a few bytes at once, but what describes its pictures only follows the first of them.
    while began.elapsed().as_secs_f64() < 6.0 && (*size.borrow() < 400.0 || began.elapsed().as_secs_f64() < 1.2) {
        JsFuture::from(wait(100)).await?;
    }
    spare.stop()?;
    JsFuture::from(js_sys::Promise::race(&list([enough.into(), wait(2000).into()]))).await?;
    let came = *size.borrow() >= 400.0;
    Ok(came)
}

/// Sound that a recorder takes, whatever speed the song has.
fn fitted(sound: MediaStream) -> Result<MediaStream, JsValue> {
    let rate = sound.get_audio_tracks().iter().next().map_or(0.0, |track| {
        let settings = track.unchecked_ref::<web_sys::MediaStreamTrack>().get_settings();
        js::number(&js::get(&settings, "sampleRate")) as f32
    });
    if rate <= MOST {
        return Ok(sound);
    }
    let how = AudioContextOptions::new();
    how.set_sample_rate(MOST);
    let slower = AudioContext::new_with_context_options(&how)?;
    let out = slower.create_media_stream_destination()?;
    slower.create_media_stream_source(&sound)?.connect_with_audio_node(&out)?;
    Ok(out.stream())
}

impl Clip {
    /// Starts one, unless this browser can't. `sound` is what is heard of a song of one's own.
    pub fn new(canvas: &HtmlCanvasElement, sound: Option<MediaStream>, title: String) -> Option<Self> {
        let (film, kinds) = (film(canvas)?, kinds());
        kinds.first()?;
        let silent = sound.is_none();
        let inside = Rc::new(RefCell::new(Inside { began: None, given: false, recorder: None, parts: js_sys::Array::new(), done: None }));
        let mine = inside.clone();
        spawn_local(async move {
            let mut good = vec![];
            for kind in kinds {
                if mine.borrow().given {
                    mine.borrow_mut().done = Some(Err(String::new()));
                    return;
                }
                if wake(&film, kind).await == Ok(true) {
                    good.push(kind);
                    break;
                }
            }
            if let Some(sound) = sound.and_then(|sound| fitted(sound).ok()) {
                sound.get_audio_tracks().iter().for_each(|track| film.add_track(track.unchecked_ref()));
            }
            let made = good.iter().find_map(|kind| {
                let recorder = recorder(&film, kind).ok()?;
                let parts = mine.borrow().parts.clone();
                js::on(&recorder, "dataavailable", move |event: BlobEvent| {
                    if let Some(part) = event.data().filter(|part| part.size() > 0.0) {
                        parts.push(&part);
                    }
                });
                recorder.start_with_time_slice(1000).ok()?;
                Some((recorder, *kind))
            });
            let Some((recorder, kind)) = made else {
                mine.borrow_mut().done = Some(Err("this browser makes no videos".into()));
                return;
            };
            let over = mine.clone();
            js::on(&recorder, "stop", move |_: Event| {
                for track in film.get_tracks().iter() {
                    track.unchecked_into::<web_sys::MediaStreamTrack>().stop();
                }
                let parts = over.borrow().parts.clone();
                let done =
                    if parts.length() == 0 { Err("it came out empty".to_string()) } else { save(&parts, kind, &title).map_err(|error| js::name_of(&error)) };
                over.borrow_mut().done = Some(done);
            });
            let mut inside = mine.borrow_mut();
            (inside.recorder, inside.began) = (Some(recorder), Some(Instant::now()));
        });
        Some(Self { inside, silent })
    }

    /// Seconds that are still to come, or none while it is being finished.
    pub fn left(&self) -> Option<f64> {
        let inside = self.inside.borrow();
        (!inside.given).then(|| (SECONDS - inside.began.map_or(0.0, |began| began.elapsed().as_secs_f64())).max(0.0))
    }

    pub fn finish(&self) {
        let recorder = {
            let mut inside = self.inside.borrow_mut();
            if std::mem::replace(&mut inside.given, true) {
                return;
            }
            inside.recorder.clone()
        };
        if let Some(recorder) = recorder {
            let _ = recorder.stop();
        }
    }

    /// What came of it, once.
    pub fn done(&self) -> Option<Result<(), String>> {
        self.inside.borrow_mut().done.take()
    }
}

fn save(parts: &js_sys::Array, kind: &str, title: &str) -> Result<(), JsValue> {
    let kind = kind.split(';').next().unwrap_or(kind);
    let how = web_sys::BlobPropertyBag::new();
    how.set_type(kind);
    let video = Blob::new_with_blob_sequence_and_options(parts, &how)?;
    let address = Url::create_object_url_with_blob(&video)?;
    let link: HtmlAnchorElement = js::document().create_element("a")?.unchecked_into();
    link.set_href(&address);
    link.set_download(&format!("{}.{}", studio::queue::file_name(title), if kind == "video/mp4" { "mp4" } else { "webm" }));
    link.click();
    js::after(60_000, move || {
        let _ = Url::revoke_object_url(&address);
    });
    Ok(())
}
