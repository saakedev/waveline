//! The play queue: which songs there are, which one is current and what comes next.

use serde_json::{json, Value};

/// Where a song comes from.
#[derive(Clone, Debug, Hash, PartialEq, Eq)]
pub enum Kind {
    /// One that Waveline makes itself.
    Demo(String),
    /// A file, by where it is.
    File(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Track {
    pub id: u64,
    pub kind: Kind,
    pub title: String,
    pub artist: String,
    pub album: String,
    /// How long it is, or nothing for as long as nobody knows.
    pub seconds: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Repeat {
    #[default]
    Off,
    All,
    One,
}

impl Repeat {
    pub fn next(self) -> Self {
        match self {
            Self::Off => Self::All,
            Self::All => Self::One,
            Self::One => Self::Off,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::All => "all",
            Self::One => "one",
        }
    }
}

/// Where a song was when it was taken out, so that it can be put back.
struct Taken {
    track: Track,
    at: usize,
    turn: Option<usize>,
    /// Whether it had had its turn.
    played: bool,
}

pub struct Queue {
    tracks: Vec<Track>,
    current: Option<u64>,
    shuffle: bool,
    pub repeat: Repeat,
    /// While shuffled: every song once, in the order they play. Those before the current one have had their turn.
    round: Vec<u64>,
    removal: Option<(Vec<Taken>, Option<u64>)>,
    last_id: u64,
    chance: Box<dyn FnMut() -> f64>,
}

impl Queue {
    pub fn new(chance: Box<dyn FnMut() -> f64>) -> Self {
        let (tracks, round) = (vec![], vec![]);
        Self { tracks, current: None, shuffle: false, repeat: Repeat::Off, round, removal: None, last_id: 0, chance }
    }

    pub fn tracks(&self) -> &[Track] {
        &self.tracks
    }

    /// One is always chosen for as long as there are any.
    pub fn current(&self) -> Option<&Track> {
        self.current.and_then(|id| self.find(id))
    }

    pub fn find(&self, id: u64) -> Option<&Track> {
        self.tracks.iter().find(|track| track.id == id)
    }

    pub fn shuffle(&self) -> bool {
        self.shuffle
    }

    pub fn set_shuffle(&mut self, on: bool) {
        if on != self.shuffle {
            self.shuffle = on;
            self.round = if on { self.shuffled(self.current) } else { vec![] };
        }
    }

    /// What plays after this song, in that order. Repeating one song comes before this list.
    pub fn upcoming(&self) -> Vec<&Track> {
        if self.shuffle {
            let after = self.turn(&self.round).map_or(0, |turn| turn + 1);
            let left = &self.round[after..];
            // Near the end of a round, a few direct lookups cost less than
            // building an index of every song, including those already played.
            if left.len() <= 32 {
                return left.iter().filter_map(|id| self.find(*id)).collect();
            }
            // A round lists IDs in play order. Resolve them together instead of
            // walking the whole library for each row in the open queue.
            let by_id: std::collections::HashMap<_, _> = self.tracks.iter().map(|track| (track.id, track)).collect();
            return left.iter().filter_map(|id| by_id.get(id).copied()).collect();
        }
        let turn = self.tracks.iter().position(|track| Some(track.id) == self.current);
        let after = turn.map_or(0, |turn| turn + 1);
        let around = if self.repeat == Repeat::All { turn.unwrap_or(0) } else { 0 };
        self.tracks[after..].iter().chain(&self.tracks[..around]).collect()
    }

    /// Whether [`Queue::go_on`] has somewhere to go.
    pub fn has_next(&self) -> bool {
        let order = self.order();
        !order.is_empty() && (self.repeat != Repeat::Off || self.turn(&order).is_none_or(|turn| turn + 1 < order.len()))
    }

    /// Puts songs at the end. One that is there already stays where it is. Says which is which by their numbers.
    pub fn add(&mut self, new: Vec<Track>) -> Vec<u64> {
        // Adding one song needs just one search. For folders, index once
        // and remember the first ID even when a saved path occurs twice.
        let mut known = (new.len() >= 128).then(|| {
            let mut by_kind = std::collections::HashMap::with_capacity(self.tracks.len() + new.len());
            for track in &self.tracks {
                by_kind.entry(track.kind.clone()).or_insert(track.id);
            }
            by_kind
        });
        let (mut ids, mut added) = (Vec::with_capacity(new.len()), vec![]);
        for mut track in new {
            let there = match &known {
                Some(by_kind) => by_kind.get(&track.kind).copied(),
                None => self.tracks.iter().find(|there| there.kind == track.kind).map(|there| there.id),
            };
            if let Some(id) = there {
                ids.push(id);
                continue;
            }
            self.last_id += 1;
            track.id = self.last_id;
            if let Some(by_kind) = &mut known {
                by_kind.insert(track.kind.clone(), track.id);
            }
            ids.push(track.id);
            added.push(track.id);
            self.tracks.push(track);
        }
        self.current = self.current.or_else(|| self.tracks.first().map(|track| track.id));
        if self.shuffle {
            self.join_round(&added);
        }
        ids
    }

    /// Takes a song out. When it was current, the one that would have played next takes over.
    pub fn remove(&mut self, id: u64) -> bool {
        let Some(at) = self.tracks.iter().position(|track| track.id == id) else { return false };
        let order = self.order();
        let turn = order.iter().position(|other| *other == id).unwrap_or(0);
        let follower = order.get(turn + 1).or_else(|| turn.checked_sub(1).and_then(|before| order.get(before))).copied();
        self.removal = Some((vec![self.place(at)], self.current));
        self.tracks.remove(at);
        self.round.retain(|other| *other != id);
        if self.current == Some(id) {
            self.current = follower;
        }
        true
    }

    pub fn clear(&mut self) {
        self.removal = Some(((0..self.tracks.len()).map(|at| self.place(at)).collect(), self.current));
        self.tracks.clear();
        self.round.clear();
        self.current = None;
    }

    /// Undoes the last [`Queue::remove`] or [`Queue::clear`]. What is current now stays that.
    pub fn restore(&mut self) {
        let Some((items, current)) = self.removal.take() else { return };
        let mut back = vec![];
        for item in items {
            // The same song may have been added again since.
            if self.tracks.iter().all(|track| track.kind != item.track.kind) {
                self.tracks.insert(item.at.min(self.tracks.len()), item.track.clone());
                back.push(item);
            }
        }
        let Some(first) = back.first().map(|item| item.track.id) else { return };
        self.current = self.current.or_else(|| current.filter(|id| back.iter().any(|item| item.track.id == *id))).or(Some(first));
        if self.shuffle {
            self.take_turns_again(&mut back);
        }
    }

    /// Moves a song so that it ends up at `to`.
    pub fn shift(&mut self, id: u64, to: usize) {
        if let Some(from) = self.tracks.iter().position(|track| track.id == id) {
            let track = self.tracks.remove(from);
            self.tracks.insert(to.min(self.tracks.len()), track);
        }
    }

    pub fn select(&mut self, id: u64) -> bool {
        if self.find(id).is_none() {
            return false;
        }
        if self.shuffle && self.current != Some(id) {
            // It takes its turn now and the round goes on after it, so the others still play once each.
            self.round.retain(|other| *other != id);
            let after = self.round.iter().position(|other| Some(*other) == self.current).map_or(0, |turn| turn + 1);
            self.round.insert(after, id);
        }
        self.current = Some(id);
        true
    }

    /// Goes on to the next song. `ended` is for one that came to its end by itself: only then does repeating one song
    /// give the same again. False at the end of the queue, and the last song stays current.
    pub fn go_on(&mut self, ended: bool) -> bool {
        let order = self.order();
        if order.is_empty() {
            return false;
        }
        if ended && self.repeat == Repeat::One {
            return true;
        }
        if let Some(next) = order.get(self.turn(&order).map_or(0, |turn| turn + 1)) {
            self.current = Some(*next);
            return true;
        }
        if self.repeat == Repeat::Off {
            return false;
        }
        if self.shuffle {
            self.round = self.new_round();
        }
        self.current = self.order().first().copied();
        true
    }

    /// Goes back one song. At the start of the queue that is the last one when repeating, else the same again.
    pub fn go_back(&mut self) {
        let order = self.order();
        let turn = self.turn(&order).unwrap_or(0);
        if turn > 0 {
            self.current = Some(order[turn - 1]);
        } else if self.repeat != Repeat::Off && !self.shuffle {
            self.current = order.last().copied();
        }
    }

    /// Notes how long a song turned out to be, and what it is called when its file says so.
    pub fn learn(&mut self, id: u64, with: impl FnOnce(&mut Track)) {
        if let Some(track) = self.tracks.iter_mut().find(|track| track.id == id) {
            with(track);
        }
    }

    // ---------- The order of play ----------

    fn order(&self) -> Vec<u64> {
        if self.shuffle {
            self.round.clone()
        } else {
            self.tracks.iter().map(|track| track.id).collect()
        }
    }

    fn turn(&self, order: &[u64]) -> Option<usize> {
        order.iter().position(|id| Some(*id) == self.current)
    }

    fn pick(&mut self, count: usize) -> usize {
        (((self.chance)() * count as f64) as usize).min(count.saturating_sub(1))
    }

    fn shuffled(&mut self, first: Option<u64>) -> Vec<u64> {
        let mut rest: Vec<u64> = self.tracks.iter().map(|track| track.id).filter(|id| Some(*id) != first).collect();
        for i in (1..rest.len()).rev() {
            let j = self.pick(i + 1);
            rest.swap(i, j);
        }
        first.into_iter().chain(rest).collect()
    }

    /// Starting over never plays the same song twice in a row.
    fn new_round(&mut self) -> Vec<u64> {
        let mut round = self.shuffled(None);
        if round.len() > 1 && round.first().copied() == self.current {
            let j = 1 + self.pick(round.len() - 1);
            round.swap(0, j);
        }
        round
    }

    /// Gives songs a turn by chance among those still to come.
    fn join_round(&mut self, ids: &[u64]) {
        if self.round.is_empty() {
            self.round.extend(self.current);
        }
        if ids.is_empty() {
            return;
        }
        // Each insertion is after the current song, so the first available place stays put.
        let start = self.turn(&self.round).map_or(0, |turn| turn + 1);
        // A folder can bring thousands of songs. Check membership once for the batch,
        // but keep the allocation-free search for a small addition.
        let mut seen = (ids.len() >= 128).then(|| self.round.iter().copied().collect::<std::collections::HashSet<_>>());
        for &id in ids {
            let new = match &mut seen {
                Some(seen) => seen.insert(id),
                None => !self.round.contains(&id),
            };
            if new {
                let at = start + self.pick(self.round.len() - start + 1);
                self.round.insert(at, id);
            }
        }
    }

    /// Puts songs back in the round: behind the current one if they had played, else ahead.
    fn take_turns_again(&mut self, items: &mut [Taken]) {
        if self.round.is_empty() {
            self.round.extend(self.current);
        }
        items.sort_by_key(|item| item.turn);
        for item in items.iter() {
            let Some(turn) = item.turn.filter(|_| !self.round.contains(&item.track.id)) else { continue };
            let now = self.round.iter().position(|id| Some(*id) == self.current).unwrap_or(0);
            let at = if item.played { turn.min(now) } else { turn.max(now + 1) };
            self.round.insert(at.min(self.round.len()), item.track.id);
        }
        // They may have been taken out before anything was shuffled.
        let all: Vec<u64> = items.iter().map(|item| item.track.id).collect();
        self.join_round(&all);
    }

    fn place(&self, at: usize) -> Taken {
        let track = self.tracks[at].clone();
        let turn = self.round.iter().position(|id| *id == track.id);
        Taken { played: turn.is_some() && turn <= self.turn(&self.round), track, at, turn }
    }

    // ---------- Between two visits ----------

    pub fn write(&self) -> String {
        let tracks: Vec<Value> = self
            .tracks
            .iter()
            .map(|track| {
                let (kind, from) = match &track.kind {
                    Kind::Demo(id) => ("demo", id),
                    Kind::File(path) => ("file", path),
                };
                json!({ "id": track.id, "kind": kind, "from": from, "title": track.title, "artist": track.artist, "album": track.album, "seconds": track.seconds })
            })
            .collect();
        // Move the finished track objects into the document. Passing them
        // through json! again would serialize every object a second time.
        let mut saved = json!({ "tracks": null, "current": self.current, "shuffle": self.shuffle, "repeat": self.repeat.name(), "round": self.round });
        saved["tracks"] = Value::Array(tracks);
        saved.to_string()
    }

    /// A damaged document is different from an empty queue. Keep the usable tracks in a partial list.
    pub fn read(&mut self, text: &str) -> bool {
        let Ok(saved) = serde_json::from_str::<Value>(text) else { return false };
        let Some(tracks) = saved["tracks"].as_array() else { return false };
        let words = |value: &Value, name: &str| value[name].as_str().unwrap_or_default().to_string();
        // Keep the first valid track for each ID, including ones already in the queue.
        let mut ids: std::collections::HashSet<u64> = self.tracks.iter().map(|track| track.id).collect();
        for value in tracks {
            let from = words(value, "from");
            let kind = match value["kind"].as_str() {
                Some("demo") => Kind::Demo(from),
                Some("file") if !from.is_empty() => Kind::File(from),
                _ => continue,
            };
            let Some(id) = value["id"].as_u64().filter(|id| ids.insert(*id)) else { continue };
            self.last_id = self.last_id.max(id);
            let seconds = value["seconds"].as_f64().filter(|seconds| *seconds > 0.0).unwrap_or(0.0);
            self.tracks.push(Track { id, kind, title: words(value, "title"), artist: words(value, "artist"), album: words(value, "album"), seconds });
        }
        let first = self.tracks.first().map(|track| track.id);
        self.current = saved["current"].as_u64().filter(|id| ids.contains(id)).or(first);
        self.repeat = [Repeat::All, Repeat::One].into_iter().find(|repeat| saved["repeat"] == repeat.name()).unwrap_or_default();
        self.shuffle = saved["shuffle"] == true;
        if self.shuffle {
            let mut seen: std::collections::HashSet<u64> = self.round.iter().copied().collect();
            for id in saved["round"].as_array().into_iter().flatten().filter_map(Value::as_u64) {
                if ids.contains(&id) && seen.insert(id) {
                    self.round.push(id);
                }
            }
            if let Some(current) = self.current.filter(|id| seen.insert(*id)) {
                self.round.insert(0, current);
            }
            // In a complete round there is nothing left to shuffle. Reinsert
            // missing tracks in library order so they take the same turns.
            let missing: Vec<u64> = self.tracks.iter().map(|track| track.id).filter(|id| !seen.contains(id)).collect();
            self.join_round(&missing);
        }
        true
    }
}

/// The name of a file, without where it is.
pub fn name(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().unwrap_or(path)
}

/// What a clip of a song is called: `waveline-night-bus.mp4`.
pub fn file_name(title: &str) -> String {
    let mut name = String::from("waveline");
    let mut gap = true;
    for letter in title.to_lowercase().chars().take(80) {
        if letter.is_alphanumeric() {
            if std::mem::take(&mut gap) {
                name.push('-');
            }
            name.push(letter);
        } else {
            gap = true;
        }
    }
    if name == "waveline" {
        name.push_str("-clip");
    }
    name
}

pub fn clock(seconds: f64) -> String {
    let seconds = seconds.max(0.0) as u64;
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

/// `2 b` comes before `10 a`.
pub fn natural(name: &str) -> String {
    let (mut out, mut digits) = (String::new(), String::new());
    for letter in name.to_lowercase().chars().chain([' ']) {
        if letter.is_ascii_digit() {
            digits.push(letter);
            continue;
        }
        if !digits.is_empty() {
            out.push_str(&format!("{digits:0>12}"));
            digits.clear();
        }
        out.push(letter);
    }
    out
}

/// What a file is called when it doesn't say so itself: `03 - Artist - Song.mp3`.
pub fn called(path: &str) -> (String, String) {
    let file = name(path);
    let stem = file.rsplit_once('.').map_or(file, |(stem, _)| stem);
    let spaced = if stem.contains(' ') { stem.to_string() } else { stem.replace('_', " ") };
    let whole = spaced.split_whitespace().collect::<Vec<_>>().join(" ");
    // A number in front counts the songs of an album; `99 Problems` is a name.
    let digits = whole.chars().take_while(char::is_ascii_digit).count();
    let rest = whole[digits..].trim_start();
    let counted = (1..=3).contains(&digits) && (rest.starts_with(['-', '.', ')', '_', '–', '—']) || (whole.starts_with('0') && !rest.is_empty()));
    let title = if counted { rest.trim_start_matches(['-', '.', ')', '_', '–', '—', ' ']) } else { &whole };
    let title = if title.is_empty() { &whole } else { title };
    let parts: Vec<&str> = [" - ", " – ", " — "].iter().find(|dash| title.contains(**dash)).map_or(vec![title], |dash| title.split(dash).collect());
    let parts: Vec<&str> = parts.into_iter().map(str::trim).filter(|part| !part.is_empty()).collect();
    match parts[..] {
        [] => ("Untitled".into(), String::new()),
        [title] => (title.into(), String::new()),
        [artist, ref rest @ ..] => {
            // Artist - Album - 05 - Song
            let number = rest[..rest.len() - 1].iter().rposition(|part| part.len() <= 3 && part.chars().all(|letter| letter.is_ascii_digit()));
            (rest[number.map_or(0, |at| at + 1)..].join(" - "), artist.into())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn song(name: &str) -> Track {
        Track { id: 0, kind: Kind::File(name.into()), title: name.into(), artist: String::new(), album: String::new(), seconds: 0.0 }
    }

    fn queue(names: &[&str]) -> Queue {
        let mut state = 7u64;
        let mut queue = Queue::new(Box::new(move || {
            state = state.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            (state >> 11) as f64 / (1u64 << 53) as f64
        }));
        queue.add(names.iter().map(|name| song(name)).collect());
        queue
    }

    fn names(queue: &Queue) -> Vec<&str> {
        queue.tracks().iter().map(|track| track.title.as_str()).collect()
    }
    fn now(queue: &Queue) -> &str {
        queue.current().map_or("", |track| track.title.as_str())
    }

    #[test]
    fn a_clip_is_named_after_its_song() {
        assert_eq!(file_name("Night Bus (Live!)"), "waveline-night-bus-live");
        assert_eq!(file_name("  Ça va?  "), "waveline-ça-va");
        assert_eq!(file_name("../../etc"), "waveline-etc");
        assert_eq!(file_name("***"), "waveline-clip");
    }

    #[test]
    fn numbers_count_the_way_people_count() {
        let mut names = ["10 a.mp3", "2 b.mp3", "1.mp3", "Track 9", "track 10"];
        names.sort_by_cached_key(|name| natural(name));
        assert_eq!(names, ["1.mp3", "2 b.mp3", "10 a.mp3", "Track 9", "track 10"]);
    }

    #[test]
    fn plays_from_top_to_bottom_and_stops() {
        let mut queue = queue(&["a", "b", "c"]);
        assert_eq!(now(&queue), "a");
        assert!(queue.go_on(true) && queue.go_on(false) && now(&queue) == "c");
        assert!(!queue.has_next() && !queue.go_on(true) && now(&queue) == "c");
        queue.repeat = Repeat::One;
        assert!(queue.go_on(true) && now(&queue) == "c");
        assert!(queue.go_on(false) && now(&queue) == "a");
        queue.go_back();
        assert_eq!(now(&queue), "c");
    }

    #[test]
    fn the_same_file_is_there_once() {
        let mut queue = queue(&["a", "b"]);
        assert_eq!(queue.add(vec![song("b"), song("c")]), [2, 3]);
        assert_eq!(names(&queue), ["a", "b", "c"]);
    }

    #[test]
    fn adding_a_folder_gives_the_same_ids_and_turns_as_adding_its_songs_one_at_a_time() {
        let mut batch = queue(&[]);
        let mut single = queue(&[]);
        for list in [&mut batch, &mut single] {
            list.read(r#"{"tracks":[{"kind":"file","from":"a","id":5},{"kind":"file","from":"a","id":2}]}"#);
            list.set_shuffle(true);
        }
        let mut files = vec![song("a"), Track { kind: Kind::Demo("a".into()), ..song("a") }];
        files.extend((0..128).map(|i| Track { title: format!("copy {i}"), ..song(&format!("song {}", i % 53)) }));
        let ids = batch.add(files.clone());
        let expected: Vec<_> = files.into_iter().map(|file| single.add(vec![file])[0]).collect();
        assert_eq!(ids, expected);
        assert_eq!(&ids[..3], [5, 6, 7]);
        assert_eq!(batch.write(), single.write());
        assert_eq!(batch.add(vec![song("another")]), single.add(vec![song("another")]));
        assert_eq!(batch.round, single.round);
    }

    #[test]
    fn a_folder_joins_a_partly_played_round_in_the_same_order_as_single_additions() {
        let mut batch = queue(&["a", "b", "c", "d"]);
        let mut single = queue(&["a", "b", "c", "d"]);
        for list in [&mut batch, &mut single] {
            list.set_shuffle(true);
            assert!(list.go_on(false));
            assert!(list.go_on(false));
        }
        let played = batch.round[..3].to_vec();
        let files: Vec<_> = (0..256).map(|i| song(&format!("track {}", i % 192))).collect();
        let ids = batch.add(files.clone());
        assert_eq!(ids, files.into_iter().map(|file| single.add(vec![file])[0]).collect::<Vec<_>>());
        assert_eq!(&batch.round[..3], played);
        assert_eq!(batch.round, single.round);
        batch.clear();
        batch.restore();
        assert_eq!(batch.write(), single.write());
        // Restoring tracks that already have a turn must not draw any more random numbers.
        for list in [&mut batch, &mut single] {
            list.add(vec![song("next")]);
        }
        assert_eq!(batch.round, single.round);
    }

    #[test]
    fn shuffled_everything_plays_once_a_round() {
        let mut queue = queue(&["a", "b", "c", "d", "e"]);
        queue.repeat = Repeat::All;
        queue.set_shuffle(true);
        assert_eq!(now(&queue), "a");
        for _ in 0..20 {
            let mut heard = vec![now(&queue).to_string()];
            for _ in 0..4 {
                queue.go_on(true);
                heard.push(now(&queue).to_string());
            }
            let last = heard[4].clone();
            heard.sort();
            assert_eq!(heard, ["a", "b", "c", "d", "e"]);
            queue.go_on(true);
            assert_ne!(now(&queue), last);
        }
    }

    #[test]
    fn what_comes_next_wraps_only_in_an_unshuffled_repeat_all() {
        let mut list = queue(&[]);
        assert!(list.upcoming().is_empty());
        list.add(vec![song("a")]);
        list.repeat = Repeat::All;
        assert!(list.upcoming().is_empty());
        list.add(vec![song("b"), song("c"), song("d")]);
        list.select(3);
        let ids = |list: &Queue| list.upcoming().into_iter().map(|track| track.id).collect::<Vec<_>>();
        assert_eq!(ids(&list), [4, 1, 2]);
        list.repeat = Repeat::One;
        assert_eq!(ids(&list), [4]);
        list.shift(4, 0);
        assert!(list.upcoming().is_empty());
        list.repeat = Repeat::All;
        list.set_shuffle(true);
        let round = list.round.clone();
        assert_eq!(ids(&list), round[1..]);
        list.go_on(false);
        assert_eq!(ids(&list), round[2..]);
        list.remove(round[2]);
        assert_eq!(ids(&list), round[3..]);
        list.restore();
        assert_eq!(ids(&list), round[2..]);
        list.go_on(false);
        list.go_on(false);
        assert!(list.upcoming().is_empty());
    }

    #[test]
    fn a_long_shuffled_queue_keeps_the_order_of_the_round_even_after_a_move() {
        let mut list = queue(&[]);
        list.add((0..100).map(|i| song(&i.to_string())).collect());
        list.set_shuffle(true);
        list.select(8);
        list.shift(3, 9);
        let upcoming: Vec<_> = list.upcoming().into_iter().map(|track| track.id).collect();
        assert_eq!(upcoming, list.round[2..]);
    }

    #[test]
    fn a_song_that_was_chosen_takes_its_turn_now() {
        let mut queue = queue(&["a", "b", "c", "d"]);
        queue.set_shuffle(true);
        queue.go_on(false);
        let before = now(&queue).to_string();
        let last = queue.upcoming().last().map(|track| track.id).unwrap_or_default();
        queue.select(last);
        assert_eq!(queue.upcoming().len(), 1);
        queue.go_back();
        assert_eq!(now(&queue), before);
    }

    #[test]
    fn taking_out_can_be_undone() {
        let mut queue = queue(&["a", "b", "c"]);
        queue.select(2);
        assert!(queue.remove(2) && now(&queue) == "c");
        queue.restore();
        assert_eq!((names(&queue), now(&queue)), (vec!["a", "b", "c"], "c"));
        queue.clear();
        assert!(queue.current().is_none() && !queue.go_on(true));
        queue.restore();
        assert_eq!((names(&queue), now(&queue)), (vec!["a", "b", "c"], "c"));
        queue.shift(3, 0);
        assert_eq!(names(&queue), ["c", "a", "b"]);
    }

    #[test]
    fn a_partial_saved_round_keeps_the_first_valid_track_and_only_shuffles_missing_ids() {
        let calls = std::rc::Rc::new(std::cell::Cell::new(0));
        let counter = calls.clone();
        let mut list = Queue::new(Box::new(move || {
            counter.set(counter.get() + 1);
            0.0
        }));
        list.add(vec![song("already here")]);
        list.read(
            r#"{"current":9,"shuffle":true,"round":[3,99,3,1],"tracks":[
            {"kind":"file","from":"","id":9},
            {"kind":"file","from":"a","id":9,"title":"chosen"},
            {"kind":"demo","from":"b","id":9,"title":"duplicate"},
            {"kind":"file","from":"c","id":1},
            {"kind":"file","from":"a","id":3,"title":"same path"},
            {"kind":"demo","from":"d","id":7,"title":"missing"}
        ]}"#,
        );
        assert_eq!(names(&list), ["already here", "chosen", "same path", "missing"]);
        assert_eq!(now(&list), "chosen");
        assert_eq!(list.round, [9, 7, 3, 1]);
        assert_eq!(calls.get(), 1);
        list.read(&list.write());
        assert_eq!(list.round, [9, 7, 3, 1]);
        assert_eq!(calls.get(), 1);
        assert_eq!(list.add(vec![song("next")]), [10]);
    }

    #[test]
    fn comes_back_as_it_was() {
        let mut first = queue(&["a", "b", "c"]);
        first.add(vec![Track { kind: Kind::Demo("low-tide".into()), ..song("d") }]);
        first.repeat = Repeat::All;
        first.set_shuffle(true);
        first.go_on(false);
        let mut second = queue(&[]);
        second.read(&first.write());
        assert_eq!(second.write(), first.write());
        assert_eq!(second.tracks(), first.tracks());
        second.add(vec![song("e")]);
        assert_eq!(second.tracks()[4].id, 5);
        let mut third = queue(&[]);
        assert!(!third.read(r#"{"tracks": 5, "current": 9}"#));
        assert!(third.read(r#"{"tracks":[]}"#));
        assert!(third.tracks().is_empty() && third.current().is_none());
    }

    #[test]
    fn files_say_what_they_are() {
        for (path, title, artist) in [
            ("C:\\Music\\03 - Massive Attack - Angel.mp3", "Angel", "Massive Attack"),
            ("/home/me/99 Problems.flac", "99 Problems", ""),
            ("07. Porcelain.m4a", "Porcelain", ""),
            ("Air - Moon Safari - 05 - Talisman.ogg", "Talisman", "Air"),
            ("my_own_song.wav", "my own song", ""),
            ("12.wav", "12", ""),
        ] {
            assert_eq!(called(path), (title.to_string(), artist.to_string()), "{path}");
        }
    }
}
