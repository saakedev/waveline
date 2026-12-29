//! Work that takes longer than a picture may, each piece on a thread of its own: looking through folders, opening
//! songs, fetching covers.

use super::pictures;
use super::player::Supply;
use crate::songs::{Coming, Found};
use std::collections::HashSet;
use std::fs::File;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, Sender};
use studio::queue::{natural, Kind, Track};
use studio::reel::{is_song, Reel};

/// How deep a folder is looked through.
const DEEPEST: usize = 32;

/// Where a song or a folder of them is.
pub type Place = PathBuf;

pub struct Crew {
    sender: Sender<Coming>,
    inbox: Receiver<Coming>,
}

impl Crew {
    pub fn new() -> Self {
        let (sender, inbox) = channel();
        Self { sender, inbox }
    }

    fn work(&self, name: &str, work: impl FnOnce() -> Coming + Send + 'static) {
        let sender = self.sender.clone();
        let _ = std::thread::Builder::new().name(name.into()).spawn(move || {
            let _ = sender.send(work());
        });
    }

    /// What has been finished since the last time, one after another.
    pub fn done(&self) -> Option<Coming> {
        self.inbox.try_recv().ok()
    }

    pub fn find(&self, places: Vec<Place>, play: bool) {
        self.work("find", move || {
            let (mut songs, mut found, mut seen) = (vec![], Found { play, ..Found::default() }, HashSet::new());
            for place in &places {
                gather(place, 0, &mut songs, &mut found.others, &mut seen);
            }
            for path in songs {
                match read(&path) {
                    Some(track) => found.songs.push(track),
                    None => found.broken.push(path.to_string_lossy().into_owned()),
                }
            }
            Coming::Found(found)
        });
    }

    pub fn open(&self, id: u64, kind: Kind) {
        self.work("open", move || Coming::Opened(id, careful(|| Supply::open(&kind)).unwrap_or_else(|| Err("broken".into()))));
    }

    pub fn cover(&self, id: u64, path: String) {
        self.work("cover", move || {
            let cover = careful(|| {
                let bytes = Reel::open(File::open(&path).ok()?, &path).ok()?.about().cover?;
                pictures::cover(&bytes)
            });
            Coming::Cover(id, cover.flatten())
        });
    }
}

/// Does it, or gives nothing when a file is broken in a way nobody thought of. One such file must not take the rest of a
/// folder with it.
pub fn careful<T>(work: impl FnOnce() -> T) -> Option<T> {
    catch_unwind(AssertUnwindSafe(work)).ok()
}

/// The songs in a place, folder by folder, in the order people number them. `seen` are the folders that were looked
/// through already: a link may lead back to one of them, over and over.
fn gather(place: &Path, depth: usize, songs: &mut Vec<PathBuf>, others: &mut usize, seen: &mut HashSet<PathBuf>) {
    if place.is_dir() {
        if depth > DEEPEST || !seen.insert(place.canonicalize().unwrap_or_else(|_| place.to_path_buf())) {
            return;
        }
        let mut inside: Vec<PathBuf> = std::fs::read_dir(place).into_iter().flatten().flatten().map(|entry| entry.path()).collect();
        inside.sort_by_cached_key(|path| natural(&path.to_string_lossy()));
        // Covers, notes and other company of the songs in a folder are left behind without a word.
        let mut company = 0;
        inside.iter().for_each(|path| gather(path, depth + 1, songs, &mut company, seen));
    } else if is_song(&place.to_string_lossy()) && place.is_file() {
        songs.push(place.to_path_buf());
    } else {
        *others += 1;
    }
}

/// What a song is called and how long it is, or nothing when it can't be opened.
fn read(path: &Path) -> Option<Track> {
    let words = path.to_string_lossy().into_owned();
    careful(|| Some(Reel::open(File::open(path).ok()?, &words).ok()?.about().track(words))).flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_songs_in_folders_and_leaves_the_rest() {
        let folder = std::env::temp_dir().join(format!("waveline-find-{}", std::process::id()));
        std::fs::create_dir_all(folder.join("CD 2")).expect("a folder to test with");
        for name in ["10 last.mp3", "2 first.mp3", "cover.jpg", "CD 2/1 more.flac"] {
            std::fs::write(folder.join(name), b"x").expect("a file to test with");
        }
        let (mut songs, mut others) = (vec![], 0);
        gather(&folder, 0, &mut songs, &mut others, &mut HashSet::new());
        let names: Vec<_> = songs.iter().filter_map(|path| path.file_name()).map(|name| name.to_string_lossy().into_owned()).collect();
        assert_eq!((names, others), (vec!["2 first.mp3".to_string(), "10 last.mp3".into(), "1 more.flac".into()], 0));
        gather(&folder.join("cover.jpg"), 0, &mut songs, &mut others, &mut HashSet::new());
        assert_eq!((songs.len(), others), (3, 1));
        assert!(read(&songs[0]).is_none());
        let _ = std::fs::remove_dir_all(folder);
    }

    #[cfg(unix)]
    #[test]
    fn a_link_back_is_followed_once() {
        let folder = std::env::temp_dir().join(format!("waveline-links-{}", std::process::id()));
        std::fs::create_dir_all(folder.join("A")).expect("a folder to test with");
        std::fs::write(folder.join("A/1.mp3"), b"x").expect("a file to test with");
        for name in ["A/back", "A/again"] {
            std::os::unix::fs::symlink(&folder, folder.join(name)).expect("a link");
        }
        let (mut songs, mut others) = (vec![], 0);
        gather(&folder, 0, &mut songs, &mut others, &mut HashSet::new());
        let _ = std::fs::remove_dir_all(folder);
        assert_eq!(songs.len(), 1, "{songs:?}");
    }

    #[test]
    fn knows_a_song_by_its_tags() {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../studio/tests/songs");
        let track = read(&folder.join("steps.mp3")).expect("a song");
        assert_eq!((track.title.as_str(), track.artist.as_str(), track.seconds.round()), ("Señal", "Tester", 5.0));
        assert_eq!(read(&folder.join("steps.aac")).expect("a song").title, "steps");
    }
}
