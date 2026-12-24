//! Work that takes longer than a picture may. It is done by a second copy of Waveline that runs beside the page (see
//! `work.rs`); this is the end of the line that the page holds.

use super::js::{self, list};
use super::player::Supply;
use super::shelf;
use crate::songs::{Coming, Found};
use js_sys::{Array, Uint8Array};
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, VecDeque};
use std::sync::Arc;
use studio::queue::{Kind, Track};
use studio::survey::Shape;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::spawn_local;
use web_sys::{File, MessageEvent, Worker, WorkerOptions, WorkerType};

/// A song somebody gave the page.
#[derive(Clone)]
pub struct Place {
    file: File,
    /// Tells it from others of the same name, and ends in that name.
    path: String,
}

impl Place {
    pub fn new(file: File) -> Self {
        let within = js::text(&js::get(&file, "webkitRelativePath"));
        Self::within(file, &within)
    }

    /// One out of a folder, with its place in there.
    pub fn within(file: File, place: &str) -> Self {
        let name = if place.is_empty() { file.name() } else { place.to_string() };
        let path = format!("{:x}-{:x}/{name}", file.size() as u64, file.last_modified() as u64);
        Self { file, path }
    }
}

struct Hand {
    worker: Worker,
    /// What was asked before it was there.
    waits: Option<Vec<Array>>,
}

thread_local! {
    static HAND: RefCell<Option<Hand>> = const { RefCell::new(None) };
    static INBOX: RefCell<VecDeque<Coming>> = const { RefCell::new(VecDeque::new()) };
    static FILES: RefCell<HashMap<String, File>> = RefCell::new(HashMap::new());
    /// Songs that are being unwound, by the number they have there.
    static SUPPLIES: RefCell<HashMap<u32, Arc<Supply>>> = RefCell::new(HashMap::new());
    static LAST: Cell<u32> = const { Cell::new(0) };
    static SCRIPT: RefCell<String> = const { RefCell::new(String::new()) };
}

/// Where the script is that opens the copy beside the page.
pub fn script(address: String) {
    SCRIPT.set(address);
}

pub fn ask(what: Array) {
    HAND.with_borrow_mut(|hand| {
        if hand.is_none() {
            let how = WorkerOptions::new();
            how.set_type(WorkerType::Module);
            let Ok(worker) = SCRIPT.with_borrow(|script| Worker::new_with_options(script, &how)) else { return };
            js::on(&worker, "message", |event: MessageEvent| hear(&event.data().unchecked_into()));
            *hand = Some(Hand { worker, waits: Some(vec![]) });
        }
        match hand {
            Some(Hand { waits: Some(waits), .. }) => waits.push(what),
            Some(hand) => {
                let _ = hand.worker.post_message(&what);
            }
            None => {}
        }
    });
}

fn tell(coming: Coming) {
    INBOX.with_borrow_mut(|inbox| inbox.push_back(coming));
}

fn hear(said: &Array) {
    let number = |i: u32| js::number(&said.get(i));
    let supply = || SUPPLIES.with_borrow(|supplies| supplies.get(&(number(1) as u32)).cloned());
    match js::text(&said.get(0)).as_str() {
        "tick" => super::window::tick(),
        "ready" => {
            let waits = HAND.with_borrow_mut(|hand| hand.as_mut().and_then(|hand| hand.waits.take()));
            waits.into_iter().flatten().for_each(ask);
        }
        "found" => {
            let texts = |i: u32| said.get(i).unchecked_into::<Array>();
            let all = texts(1);
            let songs = all.iter().map(|song| {
                let part = |i: u32| song.unchecked_ref::<Array>().get(i);
                let [path, title, artist, album] = [0, 1, 2, 3].map(|i| js::text(&part(i)));
                Track { id: 0, kind: Kind::File(path), title, artist, album, seconds: js::number(&part(4)) }
            });
            let broken: Vec<String> = texts(2).iter().map(|path| js::text(&path)).collect();
            FILES.with_borrow_mut(|files| broken.iter().for_each(|path| drop(files.remove(path))));
            let songs: Vec<Track> = songs.collect();
            keep(&songs);
            tell(Coming::Found(Found { songs, broken, others: number(3) as usize, play: said.get(4).is_truthy() }));
        }
        "cover" => {
            let (id, bytes) = (number(1) as u64, said.get(2).dyn_into::<Uint8Array>().ok().map(|bytes| bytes.to_vec()));
            spawn_local(async move {
                let cover = match bytes {
                    Some(bytes) => super::pictures::cover(&bytes).await,
                    None => None,
                };
                tell(Coming::Cover(id, cover));
            });
        }
        "opened" => {
            let (id, which) = (number(2) as u64, number(1) as u32);
            let supply = match said.get(3).as_f64() {
                Some(rate) => {
                    let supply = Supply::new(which, rate as u32, number(4), said.get(5).is_truthy());
                    SUPPLIES.with_borrow_mut(|supplies| supplies.insert(which, supply.clone()));
                    Ok(supply)
                }
                None => Err(js::text(&said.get(3))),
            };
            tell(Coming::Opened(id, supply));
        }
        "piece" => {
            if let Some(supply) = supply() {
                supply.fill(number(2) as u32, &js::numbers(&said.get(3)));
            }
        }
        "over" => {
            if let Some(supply) = supply() {
                supply.end(number(2) as u32);
            }
        }
        "shape" => {
            if let Some(supply) = supply() {
                let tempo = (number(5) > 0.0).then(|| studio::beat::Tempo { bpm: number(5), confidence: number(6) });
                let drops = js::numbers(&said.get(4)).into_iter().map(f64::from).collect();
                let shape = Shape { loud: js::numbers(&said.get(2)), bright: js::numbers(&said.get(3)), drops, tempo, seconds: number(7) };
                supply.learn(shape);
            }
        }
        _ => {}
    }
}

/// Puts the files where the next visit finds them.
fn keep(songs: &[Track]) {
    for song in songs {
        if let Kind::File(path) = &song.kind {
            let Some(file) = FILES.with_borrow(|files| files.get(path).cloned()) else { continue };
            let path = path.clone();
            spawn_local(async move {
                shelf::put(&path, &file).await;
            });
        }
    }
}

/// Lets go of the files of songs that are no longer in the queue.
pub fn tidy(queue: Vec<String>) {
    spawn_local(async move {
        let _ = shelf::tidy(|path| queue.iter().any(|kept| kept == path)).await;
    });
}

/// Has the page called from beside it, so many milliseconds apart, or not at all. A browser lets a page that nobody sees
/// call itself only once a second.
pub fn call_every(milliseconds: i32) {
    ask(list(["call".into(), milliseconds.into()]));
}

pub fn forget(which: u32) {
    SUPPLIES.with_borrow_mut(|supplies| supplies.remove(&which));
    ask(list(["drop".into(), which.into()]));
}

/// The file of a song, from this visit or an earlier one.
async fn file(path: &str) -> Option<File> {
    if let Some(file) = FILES.with_borrow(|files| files.get(path).cloned()) {
        return Some(file);
    }
    let file = shelf::get(path).await?;
    FILES.with_borrow_mut(|files| files.insert(path.to_string(), file.clone()));
    Some(file)
}

pub struct Crew;

impl Crew {
    pub fn new() -> Self {
        Self
    }

    /// What has been finished since the last time, one after another.
    pub fn done(&self) -> Option<Coming> {
        INBOX.with_borrow_mut(VecDeque::pop_front)
    }

    pub fn find(&self, places: Vec<Place>, play: bool) {
        let all: Array = places.iter().map(|place| list([place.path.clone().into(), place.file.clone().into()])).collect();
        FILES.with_borrow_mut(|files| files.extend(places.into_iter().map(|place| (place.path, place.file))));
        ask(list(["find".into(), all.into(), play.into()]));
    }

    pub fn open(&self, id: u64, kind: Kind) {
        let which = LAST.get() + 1;
        LAST.set(which);
        let id = id as f64;
        match kind {
            Kind::Demo(name) => ask(list(["demo".into(), which.into(), id.into(), name.into()])),
            Kind::File(path) => spawn_local(async move {
                match file(&path).await {
                    Some(file) => ask(list(["file".into(), which.into(), id.into(), path.into(), file.into()])),
                    None => tell(Coming::Opened(id as u64, Err("gone".into()))),
                }
            }),
        }
    }

    pub fn cover(&self, id: u64, path: String) {
        spawn_local(async move {
            match file(&path).await {
                Some(file) => ask(list(["cover".into(), (id as f64).into(), path.into(), JsValue::from(file)])),
                None => tell(Coming::Cover(id, None)),
            }
        });
    }
}
