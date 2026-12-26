//! Hears a tab, the whole computer or the microphone, through the browser, which asks somebody first every time.
//! Nothing is recorded or kept, and nothing leaves the page.

use super::js::{self, get, object, set};
use super::spotify;
use crate::sound::{Device, Player, Source, State, Trouble, RATE};
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::{Arc, Mutex, PoisonError};
use studio::hearing::{Tail, LONGEST};
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::{spawn_local, JsFuture};
use web_sys::{AnalyserNode, AudioContext, Event, GainNode, MediaDevices, MediaStream, MediaStreamConstraints, MediaStreamTrack};

/// The browser asks before anything is heard, so listening begins later than somebody asked for it, or not at all.
pub const ASKS: bool = true;
/// What there is to listen to first.
pub const USUAL: Source = Source::Tab;

/// Whether listening to this can begin without anybody being asked first. A browser always asks.
pub fn unasked(_: &Source) -> bool {
    false
}

/// What there is to listen to: where it comes from, what it is called, and what that means.
pub const REST: &[(Source, &str, &str)] = &[
    (Source::Here, "Spotify, right here", "Your playlists and liked songs, once you log in"),
    (Source::Tab, "A tab", "Spotify, YouTube, whatever plays in it"),
    (Source::Everything, "This whole computer", "Every app, if you share your screen with its sound"),
    (Source::Microphone, "Microphone", "The room you are in"),
];
/// Whether this browser can hand it over.
pub fn can(source: &Source) -> bool {
    match source {
        Source::Tab => shares_tabs(),
        Source::Here => shares_tabs() && spotify::ready(),
        Source::Everything => shares_computers(),
        _ => true,
    }
}

/// Said over the list.
pub const ABOUT: &str = "Your browser asks before anything is heard. Waveline takes the sound, drops the picture at once and saves nothing.";

/// A sound that is heard now.
struct Heard {
    context: AudioContext,
    stream: MediaStream,
    sides: [AnalyserNode; 2],
    /// The tab went quiet by itself and is heard through this page, as loud as is wished here.
    ours: Option<GainNode>,
    /// What is looked at, made as strong as if it were played at its loudest.
    lift: GainNode,
}

impl Drop for Heard {
    fn drop(&mut self) {
        stop(&self.stream);
        let _ = self.context.close();
    }
}

fn stop(stream: &MediaStream) {
    for track in stream.get_tracks().iter() {
        track.unchecked_into::<MediaStreamTrack>().stop();
    }
}

pub struct Ear {
    tail: Arc<Mutex<Tail>>,
    source: Option<Source>,
    now: Option<Heard>,
    /// What came of asking.
    answers: Rc<RefCell<Vec<Answer>>>,
    /// Counts the questions, so that only the last one matters.
    asked: u32,
    sides: [Vec<f32>; 2],
    /// When it was looked at last, on the clock of the sound.
    at: f64,
}

enum Answer {
    Heard(u32, Source, Heard),
    Refused(u32, Source, Trouble),
    Ended(u32),
}

/// Whether this browser can hand over the sound of a tab. The page found that out before the program was here, so that
/// nothing on it had to change its place.
pub fn shares_tabs() -> bool {
    js::document().document_element().is_some_and(|page| page.has_attribute("data-tabs"))
}

/// Whether it can hand over everything the computer plays.
pub fn shares_computers() -> bool {
    js::document().document_element().is_some_and(|page| page.has_attribute("data-computers"))
}

impl Ear {
    pub fn new() -> Self {
        Self { tail: Arc::new(Mutex::new(Tail::new(LONGEST * 4))), source: None, now: None, answers: Rc::default(), asked: 0, sides: [vec![], vec![]], at: 0.0 }
    }

    /// The sound itself, for whoever looks at it.
    pub fn share(&self) -> Arc<Mutex<Tail>> {
        self.tail.clone()
    }

    pub fn state(&self) -> State {
        if self.now.is_some() {
            State::Hearing
        } else {
            State::Off
        }
    }

    pub fn source(&self) -> Option<&Source> {
        self.source.as_ref()
    }

    /// Samples a second of what is heard.
    pub fn rate(&self) -> f64 {
        self.now.as_ref().map_or(f64::from(RATE), |now| f64::from(now.context.sample_rate()))
    }

    /// Whether how loud it is can be set here.
    pub fn has_volume(&self) -> bool {
        self.source == Some(Source::Here) || self.now.as_ref().is_some_and(|now| now.ours.is_some())
    }

    pub fn volume(&self, volume: f64) {
        if let Some(now) = self.now.as_ref().filter(|_| self.source == Some(Source::Here)) {
            spotify::loud(volume);
            // It arrives as loud as it is played, and a quiet evening must not dim the picture.
            now.lift.gain().set_value((1.0 / volume.max(0.05)).min(6.0) as f32);
        }
        if let Some(Heard { ours: Some(gain), context, .. }) = &self.now {
            let _ = gain.gain().set_target_at_time((volume * volume) as f32, context.current_time(), 0.02);
        }
    }

    pub fn stop(&mut self) {
        self.asked += 1;
        self.hush();
        (self.source, self.now, self.at) = (None, None, 0.0);
        self.tail.lock().unwrap_or_else(PoisonError::into_inner).forget();
    }

    /// What Spotify plays on this page is only heard as long as Waveline listens to it.
    fn hush(&self) {
        if self.source == Some(Source::Here) {
            spotify::hush();
        }
    }

    /// Asks. Has to run inside a tap or a key press, or the browser won't.
    pub fn listen(&mut self, source: Source) {
        self.asked += 1;
        let (mine, answers) = (self.asked, self.answers.clone());
        // The browser's own window is confusing the first time, so it is explained before it opens.
        if source == Source::Tab && super::store::read("guided").is_none() {
            return answers.borrow_mut().push(Answer::Refused(mine, source, Trouble::First));
        }
        let promise = ask(&source);
        spawn_local(async move {
            let answer = match open(promise, &source).await {
                Ok(heard) => {
                    // Whoever stops sharing in the browser's own bar ends it here too.
                    for track in heard.stream.get_audio_tracks().iter() {
                        let answers = answers.clone();
                        js::on(&track.unchecked_into(), "ended", move |_: Event| answers.borrow_mut().push(Answer::Ended(mine)));
                    }
                    Answer::Heard(mine, source, heard)
                }
                Err(trouble) => Answer::Refused(mine, source, trouble),
            };
            answers.borrow_mut().push(answer);
        });
    }

    /// What came of asking since the last time.
    pub fn answer(&mut self) -> Option<Result<Source, (Source, Trouble)>> {
        let answers = self.answers.take();
        let mut last = None;
        for answer in answers {
            match answer {
                Answer::Heard(which, source, heard) if which == self.asked => {
                    if source == Source::Here {
                        spotify::begin();
                    } else {
                        self.hush();
                    }
                    (self.source, self.now) = (Some(source.clone()), Some(heard));
                    last = Some(Ok(source));
                }
                Answer::Refused(which, source, trouble) if which == self.asked => last = Some(Err((source, trouble))),
                Answer::Ended(which) if which == self.asked => {
                    if let Some(source) = self.source.clone() {
                        self.stop();
                        last = Some(Err((source, Trouble::Ended)));
                    }
                }
                // Something else was asked for since.
                _ => {}
            }
        }
        last
    }

    /// Before every picture: looks at what sounds right now.
    pub fn tend(&mut self) {
        let Some(now) = &self.now else { return };
        for (node, side) in now.sides.iter().zip(&mut self.sides) {
            side.resize(node.fft_size() as usize, 0.0);
            node.get_float_time_domain_data(side);
        }
        let time = now.context.current_time();
        let about = ((time - self.at) * f64::from(now.context.sample_rate())).round().max(0.0) as usize;
        self.at = time;
        self.tail.lock().unwrap_or_else(PoisonError::into_inner).follow(&self.sides[0], &self.sides[1], about);
    }
}

/// The browser would turn the voice up and the music down.
fn untouched() -> js_sys::Object {
    object([("echoCancellation", false.into()), ("noiseSuppression", false.into()), ("autoGainControl", false.into())])
}

/// Whether a shared tab can go quiet by itself, so that this page can say how loud it is.
fn takes_over(devices: &MediaDevices) -> bool {
    js::has(&devices.get_supported_constraints(), "suppressLocalAudioPlayback")
}

fn ask(source: &Source) -> Result<js_sys::Promise, JsValue> {
    let devices = js::window().navigator().media_devices()?;
    let sound = untouched();
    if *source == Source::Microphone {
        return devices.get_user_media_with_constraints(&object([("audio", sound.into())]).unchecked_into::<MediaStreamConstraints>());
    }
    let wish = object([("systemAudio", "include".into()), ("selfBrowserSurface", "exclude".into())]);
    if *source == Source::Here {
        set(&wish, "selfBrowserSurface", "include");
        set(&wish, "preferCurrentTab", true);
        set(&wish, "video", true);
    } else if *source == Source::Tab {
        set(&sound, "suppressLocalAudioPlayback", takes_over(&devices));
        set(&wish, "video", true);
        set(&wish, "surfaceSwitching", "include");
    } else {
        set(&wish, "video", object([("displaySurface", "monitor".into())]));
        set(&wish, "monitorTypeSurfaces", "include");
    }
    set(&wish, "audio", sound);
    // The page stays in front, instead of the tab that was chosen.
    let controller = get(&js::window(), "CaptureController");
    if let Ok(controller) = controller.dyn_into::<js_sys::Function>().and_then(|kind| js_sys::Reflect::construct(&kind, &js_sys::Array::new())) {
        if let Ok(focus) = get(&controller, "setFocusBehavior").dyn_into::<js_sys::Function>() {
            let _ = focus.call1(&controller, &"no-focus-change".into());
            set(&wish, "controller", controller);
        }
    }
    devices.get_display_media_with_constraints(&wish.unchecked_into())
}

async fn open(promise: Result<js_sys::Promise, JsValue>, source: &Source) -> Result<Heard, Trouble> {
    let trouble = |error: JsValue| match js::name_of(&error).as_str() {
        "NotAllowedError" => Trouble::Refused,
        "NotFoundError" => Trouble::Missing,
        "NotReadableError" => Trouble::Taken,
        _ => Trouble::Failed,
    };
    let stream: MediaStream = JsFuture::from(promise.map_err(trouble)?).await.map_err(trouble)?.unchecked_into();
    let Some(track) = stream.get_audio_tracks().iter().next().map(JsCast::unchecked_into::<MediaStreamTrack>) else {
        stop(&stream);
        return Err(Trouble::Silent);
    };
    // Only the sound is wanted, so the picture stops as soon as it arrives.
    let mut surface = String::new();
    for video in stream.get_video_tracks().iter() {
        let video: MediaStreamTrack = video.unchecked_into();
        surface = js::text(&get(&video.get_settings(), "displaySurface"));
        video.stop();
    }
    // Only a tab that really went quiet may be played here. A whole screen would hear itself and howl.
    let quiet = *source == Source::Tab && surface == "browser" && get(&track.get_settings(), "suppressLocalAudioPlayback").is_truthy();
    wire(stream, quiet).map_err(|_| Trouble::Failed)
}

fn wire(stream: MediaStream, quiet: bool) -> Result<Heard, JsValue> {
    let context = AudioContext::new()?;
    let _ = context.resume();
    let alone = MediaStream::new()?;
    stream.get_audio_tracks().iter().for_each(|track| alone.add_track(track.unchecked_ref()));
    let heard = context.create_media_stream_source(&alone)?;
    // One microphone counts for both ears.
    let both = context.create_gain()?;
    both.set_channel_count(2);
    set(&both, "channelCountMode", "explicit");
    heard.connect_with_audio_node(&both)?;
    let split = context.create_channel_splitter_with_number_of_outputs(2)?;
    both.connect_with_audio_node(&split)?;
    // Goes nowhere, but without a way out the browser may not work it out at all.
    let nowhere = context.create_gain()?;
    nowhere.gain().set_value(0.0);
    nowhere.connect_with_audio_node(&context.destination())?;
    let more = 1 << (f64::from(context.sample_rate()) / 48_000.0).log2().round().max(0.0) as u32;
    let side = |number: u32| -> Result<AnalyserNode, JsValue> {
        let node = context.create_analyser()?;
        // Twice what is looked at, so that nothing is missed when a picture takes long.
        node.set_fft_size((LONGEST as u32 * 2 * more).min(32_768));
        split.connect_with_audio_node_and_output(&node, number)?;
        node.connect_with_audio_node(&nowhere)?;
        Ok(node)
    };
    let sides = [side(0)?, side(1)?];
    let ours = if quiet {
        let gain = context.create_gain()?;
        both.connect_with_audio_node(&gain)?;
        gain.connect_with_audio_node(&context.destination())?;
        Some(gain)
    } else {
        None
    };
    Ok(Heard { context, stream, sides, ours, lift: both })
}

/// A page can't see which apps there are, or what is plugged in.
#[derive(Default)]
pub struct Players;

impl Players {
    pub fn look(&mut self) -> Vec<Player> {
        vec![]
    }

    pub fn known(&self) -> Vec<Player> {
        vec![]
    }

    pub fn devices(&self) -> Vec<Device> {
        vec![]
    }
}
