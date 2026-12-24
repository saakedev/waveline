//! The copy of Waveline beside the page. It draws nothing: it opens songs, makes the demos and reads whole songs ahead,
//! a little at a time, so that whatever is needed first always comes first.

use super::js::{self, list};
use js_sys::{Array, Float32Array, Uint8Array};
use std::cell::RefCell;
use std::collections::VecDeque;
use std::io::{Error, Read, Result, Seek, SeekFrom};
use studio::beat::Tempo;
use studio::demo::{self, Making};
use studio::queue::natural;
use studio::reel::{is_song, Reel};
use studio::survey::Survey;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Blob, DedicatedWorkerGlobalScope, FileReaderSync, MessageChannel, MessageEvent, MessagePort};

/// How many seconds of a file are unwound before they are needed.
const AHEAD: f64 = 5.0;
/// How long it may work before it listens again, in milliseconds.
const TURN: f64 = 12.0;
/// So many bytes of a file are fetched at once.
const BLOCK: u64 = 1 << 18;

/// A file that is read where it lies, so a long one never has to fit into memory.
struct Blobs {
    file: Blob,
    reader: FileReaderSync,
    size: u64,
    at: u64,
    block: Vec<u8>,
    from: u64,
}

// SAFETY: nothing here ever leaves the one thread there is.
unsafe impl Send for Blobs {}
unsafe impl Sync for Blobs {}

impl Blobs {
    fn new(file: Blob) -> std::result::Result<Self, String> {
        let reader = FileReaderSync::new().map_err(|_| "gone")?;
        Ok(Self { size: file.size() as u64, file, reader, at: 0, block: vec![], from: 0 })
    }
}

impl Read for Blobs {
    fn read(&mut self, into: &mut [u8]) -> Result<usize> {
        if self.at >= self.size {
            return Ok(0);
        }
        let inside = |at: u64, from: u64, block: &[u8]| at >= from && at < from + block.len() as u64;
        if !inside(self.at, self.from, &self.block) {
            let gone = |_| Error::other("gone");
            let part = self.file.slice_with_f64_and_f64(self.at as f64, (self.at + BLOCK).min(self.size) as f64).map_err(gone)?;
            self.block = Uint8Array::new(self.reader.read_as_array_buffer(&part).map_err(gone)?.as_ref()).to_vec();
            self.from = self.at;
            if self.block.is_empty() {
                return Err(Error::other("gone"));
            }
        }
        let here = &self.block[(self.at - self.from) as usize..];
        let count = here.len().min(into.len());
        into[..count].copy_from_slice(&here[..count]);
        self.at += count as u64;
        Ok(count)
    }
}

impl Seek for Blobs {
    fn seek(&mut self, to: SeekFrom) -> Result<u64> {
        let to = match to {
            SeekFrom::Start(to) => i128::from(to),
            SeekFrom::End(by) => i128::from(self.size) + i128::from(by),
            SeekFrom::Current(by) => i128::from(self.at) + i128::from(by),
        };
        self.at = u64::try_from(to).map_err(|_| Error::other("before the start"))?;
        Ok(self.at)
    }
}

fn open(file: JsValue, path: &str) -> std::result::Result<Reel, String> {
    Reel::open(Blobs::new(file.unchecked_into())?, path)
}

/// A file that is played: unwound a few seconds ahead of what is heard.
struct Unwind {
    which: u32,
    reel: Reel,
    /// Counts the jumps, so that what was sent before one is not taken for what comes after it.
    turn: u32,
    made: u64,
    heard: u64,
    over: bool,
}

struct Make {
    which: u32,
    making: Making,
    survey: Survey,
    bpm: f64,
}

struct Reading {
    which: u32,
    reel: Reel,
    survey: Survey,
}

/// Files somebody gave that nobody has looked into yet.
struct Find {
    left: VecDeque<(String, JsValue)>,
    songs: Array,
    broken: Array,
    others: u32,
    play: bool,
}

#[derive(Default)]
struct Hands {
    unwinds: Vec<Unwind>,
    makes: Vec<Make>,
    covers: VecDeque<(f64, String, JsValue)>,
    finds: VecDeque<Find>,
    reads: VecDeque<Reading>,
    /// Calls the page while nobody sees it.
    calls: Option<i32>,
    call: Option<Closure<dyn FnMut()>>,
}

fn scope() -> DedicatedWorkerGlobalScope {
    js_sys::global().unchecked_into()
}

fn say(what: Array) {
    let _ = scope().post_message(&what);
}

/// Sent without being copied, because there is a lot of it.
fn send(what: Array, sound: &Float32Array) {
    let _ = scope().post_message_with_transfer(&what, &list([sound.buffer().into()]));
}

fn paired(piece: &[[f32; 2]]) -> Float32Array {
    Float32Array::from(piece.as_flattened())
}

fn shape(which: u32, survey: Survey, written: Option<f64>) {
    let shape = survey.finish(|| false);
    let tempo = shape.tempo.or(written.map(|bpm| Tempo { bpm, confidence: 1.0 }));
    let drops: Vec<f32> = shape.drops.iter().map(|drop| *drop as f32).collect();
    say(list([
        "shape".into(),
        which.into(),
        Float32Array::from(shape.loud.as_slice()).into(),
        Float32Array::from(shape.bright.as_slice()).into(),
        Float32Array::from(drops.as_slice()).into(),
        tempo.as_ref().map_or(0.0, |tempo| tempo.bpm).into(),
        tempo.as_ref().map_or(0.0, |tempo| tempo.confidence).into(),
        shape.seconds.into(),
    ]));
}

impl Hands {
    fn take(&mut self, said: &Array) {
        let which = js::number(&said.get(1)) as u32;
        match js::text(&said.get(0)).as_str() {
            "find" => {
                let mut find = Find { left: VecDeque::new(), songs: Array::new(), broken: Array::new(), others: 0, play: said.get(2).is_truthy() };
                for one in said.get(1).unchecked_into::<Array>().iter() {
                    let one: Array = one.unchecked_into();
                    find.left.push_back((js::text(&one.get(0)), one.get(1)));
                }
                // Folders come in any order.
                find.left.make_contiguous().sort_by_cached_key(|(path, _)| natural(path.split_once('/').map_or(path, |(_, name)| name)));
                self.finds.push_back(find);
            }
            "cover" => self.covers.push_back((js::number(&said.get(1)), js::text(&said.get(2)), said.get(3))),
            "file" => {
                let path = js::text(&said.get(3));
                match open(said.get(4), &path) {
                    Ok(reel) => {
                        say(list(["opened".into(), which.into(), said.get(2), reel.rate().into(), reel.seconds().into(), false.into()]));
                        self.unwinds.push(Unwind { which, reel, turn: 0, made: 0, heard: 0, over: false });
                        if let Ok(reel) = open(said.get(4), &path) {
                            // The song that was opened last is the one somebody looks at.
                            self.reads.push_front(Reading { which, survey: Survey::new(f64::from(reel.rate())), reel });
                        }
                    }
                    Err(why) => say(list(["opened".into(), which.into(), said.get(2), why.into()])),
                }
            }
            "demo" => {
                let Some(demo) = demo::find(&js::text(&said.get(3))) else {
                    return say(list(["opened".into(), which.into(), said.get(2), "gone".into()]));
                };
                let rate = f64::from(crate::sound::RATE);
                say(list(["opened".into(), which.into(), said.get(2), rate.into(), demo.seconds().into(), true.into()]));
                self.makes.push(Make { which, making: Making::new(demo, rate), survey: Survey::new(rate), bpm: demo.bpm });
            }
            "jump" => {
                if let Some(unwind) = self.unwinds.iter_mut().find(|unwind| unwind.which == which) {
                    let to = js::number(&said.get(3));
                    unwind.reel.seek(to / f64::from(unwind.reel.rate()));
                    (unwind.turn, unwind.made, unwind.heard, unwind.over) = (js::number(&said.get(2)) as u32, to as u64, to as u64, false);
                }
            }
            "heard" => {
                if let Some(unwind) = self.unwinds.iter_mut().find(|unwind| unwind.which == which) {
                    unwind.heard = unwind.heard.max(js::number(&said.get(2)) as u64);
                }
            }
            "call" => {
                if let Some(calls) = self.calls.take() {
                    scope().clear_interval_with_handle(calls);
                }
                let every = js::number(&said.get(1)) as i32;
                if every > 0 {
                    let call = self.call.get_or_insert_with(|| Closure::new(|| say(list(["tick".into()]))));
                    self.calls = scope().set_interval_with_callback_and_timeout_and_arguments_0(call.as_ref().unchecked_ref(), every).ok();
                }
            }
            "drop" => {
                self.unwinds.retain(|one| one.which != which);
                self.makes.retain(|one| one.which != which);
                self.reads.retain(|one| one.which != which);
            }
            _ => {}
        }
    }

    /// Does the next small piece of work. Says whether there was any.
    fn step(&mut self) -> bool {
        let wants = |one: &&mut Unwind| !one.over && ((one.made - one.heard.min(one.made)) as f64) < AHEAD * f64::from(one.reel.rate());
        if let Some(unwind) = self.unwinds.iter_mut().find(wants) {
            let mut piece = vec![];
            while piece.len() < 8192 && !unwind.over {
                match unwind.reel.next() {
                    Some((_, more)) => piece.extend_from_slice(more),
                    None => unwind.over = true,
                }
            }
            unwind.made += piece.len() as u64;
            let sound = paired(&piece);
            send(list(["piece".into(), unwind.which.into(), unwind.turn.into(), sound.clone().into()]), &sound);
            if unwind.over {
                say(list(["over".into(), unwind.which.into(), unwind.turn.into()]));
            }
            return true;
        }
        if let Some(make) = self.makes.last_mut() {
            let [left, right] = make.making.step();
            let piece: Vec<[f32; 2]> = left.iter().zip(right).map(|(left, right)| [*left, *right]).collect();
            make.survey.take(piece.iter().copied());
            let sound = paired(&piece);
            send(list(["piece".into(), make.which.into(), 0.into(), sound.clone().into()]), &sound);
            if make.making.done() {
                say(list(["over".into(), make.which.into(), 0.into()]));
                if let Some(make) = self.makes.pop() {
                    // A slow song without beats still has the tempo it was written in.
                    shape(make.which, make.survey, Some(make.bpm));
                }
            }
            return true;
        }
        if let Some(find) = self.finds.front_mut() {
            match find.left.pop_front() {
                Some((path, file)) => look(find, &path, file),
                None => {
                    if let Some(find) = self.finds.pop_front() {
                        say(list(["found".into(), find.songs.into(), find.broken.into(), find.others.into(), find.play.into()]));
                    }
                }
            }
            return true;
        }
        if let Some((id, path, file)) = self.covers.pop_front() {
            let cover = open(file, &path).ok().and_then(|mut reel| reel.about().cover);
            say(list(["cover".into(), id.into(), cover.map_or(JsValue::NULL, |cover| Uint8Array::from(cover.as_slice()).into())]));
            return true;
        }
        if let Some(read) = self.reads.front_mut() {
            for _ in 0..8 {
                let Some((_, piece)) = read.reel.next() else {
                    if let Some(read) = self.reads.pop_front() {
                        shape(read.which, read.survey, None);
                    }
                    break;
                };
                read.survey.take(piece.iter().copied());
            }
            return true;
        }
        false
    }
}

fn look(find: &mut Find, path: &str, file: JsValue) {
    if !is_song(path) {
        // Covers, notes and other company of the songs in a folder are left behind without a word.
        if path.matches('/').count() < 2 {
            find.others += 1;
        }
        return;
    }
    let Ok(about) = open(file, path).map(|mut reel| reel.about()) else {
        find.broken.push(&path.into());
        return;
    };
    let track = about.track(path.to_string());
    find.songs.push(&list([path.into(), track.title.into(), track.artist.into(), track.album.into(), track.seconds.into()]));
}

/// Starts it, and never ends.
pub fn work() {
    js::own_up();
    thread_local! {
        static HANDS: RefCell<Hands> = RefCell::default();
        static BUSY: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    }
    // Asking itself is the quickest way to be called again after whatever else has come in.
    let Ok(again) = MessageChannel::new() else { return };
    let (bell, ring): (MessagePort, MessagePort) = (again.port1(), again.port2());
    let clock = js_sys::Reflect::get(&js_sys::global(), &"performance".into()).map(JsCast::unchecked_into::<web_sys::Performance>);
    let Ok(clock) = clock else { return };
    let ringer = ring.clone();
    js::on(&bell, "message", move |_: MessageEvent| {
        let until = clock.now() + TURN;
        let more = HANDS.with_borrow_mut(|hands| {
            while hands.step() {
                if clock.now() > until {
                    return true;
                }
            }
            false
        });
        BUSY.set(more);
        if more {
            let _ = ringer.post_message(&JsValue::NULL);
        }
    });
    bell.start();
    js::on(&scope(), "message", move |event: MessageEvent| {
        HANDS.with_borrow_mut(|hands| hands.take(&event.data().unchecked_into()));
        if !BUSY.replace(true) {
            let _ = ring.post_message(&JsValue::NULL);
        }
    });
    say(list(["ready".into()]));
}
