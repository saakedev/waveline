// The play queue: which tracks there are, which one is current, what comes next,
// and a copy on this device so the queue is still there on the next visit.
import { AUDIO_NAME, readTags, titleFromName } from './tags.js';

const SAVE_DELAY = 400;
const TAG_TIMEOUT = 8000;
const OPEN_TIMEOUT = 4000;
const TAGS_AT_ONCE = 8;
const MAX_DEPTH = 32;
const REPEATS = ['off', 'all', 'one'];
const EVENTS = ['change', 'current', 'mode', 'storage'];

// ---------- Files ----------

// Playlists and MIDI files have audio types but hold no sound.
const NO_SOUND = /mpegurl|scpls|midi?$/iu;
const SOUND_TYPE = /^(?:audio\/|video\/(?:mp4|webm|ogg|quicktime)$|application\/ogg$)/iu;

export function isAudio(file) {
  const name = file?.name ?? '';
  const type = (file?.type ?? '').split(';')[0].trim();
  // macOS leaves a `._song.mp3` next to each song on foreign drives. It holds no sound.
  if (typeof file?.slice !== 'function' || name.startsWith('._') || NO_SOUND.test(type)) return false;
  return AUDIO_NAME.test(name) || SOUND_TYPE.test(type);
}

const collator = new Intl.Collator(undefined, { numeric: true, sensitivity: 'base' });
const withoutExtension = name => name.replace(/\.[^.\s]{1,5}$/u, '');

// Orders paths the way people number them: `2 b.mp3` before `10 a.mp3`, folder by folder.
export function naturalCompare(first, second) {
  const a = first.split('/');
  const b = second.split('/');
  for (let i = 0; i < Math.min(a.length, b.length); i++) {
    const order = collator.compare(withoutExtension(a[i]), withoutExtension(b[i])) || collator.compare(a[i], b[i]);
    if (order) return order;
  }
  return a.length - b.length || (first < second ? -1 : first > second ? 1 : 0);
}

const callback = start => new Promise((resolve, reject) => start(resolve, reject));

async function walk(entry, depth, found) {
  try {
    if (!entry.isDirectory) {
      // Covers, logs and other company of the songs in a folder are left behind without a word.
      if (entry.name.startsWith('.') || !AUDIO_NAME.test(entry.name)) return;
      found.push({ path: entry.fullPath, file: await callback((resolve, reject) => entry.file(resolve, reject)) });
      return;
    }
    if (depth > MAX_DEPTH) return;
    const reader = entry.createReader();
    // Chrome hands out at most 100 entries at a time; an empty batch is the end.
    for (;;) {
      const batch = await callback((resolve, reject) => reader.readEntries(resolve, reject));
      if (!batch.length) return;
      await Promise.all(batch.map(child => walk(child, depth + 1, found)));
    }
  } catch {
    // An unreadable file or folder is left out, the rest still loads.
  }
}

// Every file in a drop. Folders are searched for audio; files dropped by hand are all returned,
// so `add` can say which ones it skipped.
export async function filesFromDrop(dataTransfer) {
  // The browser empties the drop once this function waits, so everything is picked up first.
  const items = [...dataTransfer.items ?? []].filter(item => item.kind === 'file');
  const plain = [...dataTransfer.files ?? []];
  const roots = items.map(item => ({ entry: item.webkitGetAsEntry?.() ?? null, file: item.getAsFile?.() ?? null }));
  if (!roots.length) return plain;
  const found = [];
  await Promise.all(roots.map(({ entry, file }) => {
    if (entry?.isDirectory) return walk(entry, 0, found);
    if (file) found.push({ path: entry?.fullPath ?? `/${file.name}`, file });
  }));
  return found.sort((a, b) => naturalCompare(a.path, b.path)).map(({ file }) => file);
}

// ---------- Queue ----------

let made = 0;
// crypto.randomUUID is missing on plain http.
const newId = () => `${Date.now().toString(36)}-${(++made).toString(36)}-${Math.random().toString(36).slice(2, 8)}`;
// Two files are the same file when these agree. Blobs without a name are never compared.
const fileKey = file => file?.name ? `${file.name}\n${file.size}\n${file.lastModified ?? 0}` : '';

function within(promise, time, otherwise) {
  let timer = 0;
  const late = new Promise(resolve => {
    timer = setTimeout(() => resolve(otherwise), time);
  });
  return Promise.race([promise, late]).finally(() => clearTimeout(timer));
}

class Library extends EventTarget {
  #store;
  #demos;
  #random;
  #tracks = Object.freeze([]);
  #current = null;
  #shuffle = false;
  #repeat = 'off';
  // While shuffled: every track once, in the order they play. Tracks before the current one have had their turn.
  #round = [];
  // What a track needs besides its public fields: { key, cover, url }.
  #notes = new Map();
  // The last removal, for undo: { items: [{ track, at, turn, played }], current }.
  #removal = null;
  // Counts how often the queue was cleared, so files still being read then are dropped.
  #clears = 0;
  #reading = new Set();
  #unsaved = new Set();
  #gone = new Set();
  #isChanged = false;
  #timer = 0;
  #writing;

  constructor({ storage = memoryStorage(), demos = [], random = Math.random } = {}) {
    super();
    this.#store = storage;
    this.#random = random;
    this.#demos = new Map(Object.values(demos).map(demo => [demo.id, demo]));
    storage.addEventListener('storage', () => this.#emit('storage', this.storage));
    // Resolves once the saved queue is in place. Never rejects.
    this.ready = this.#load().catch(() => {}).then(() => this);
    this.#writing = this.ready;
  }

  // The queue in list order. A new frozen array after every change.
  get tracks() { return this.#tracks; }
  // Something is always selected while the queue holds a track.
  get current() { return this.#current; }
  get index() { return this.#tracks.indexOf(this.#current); }
  // Whether `next()` has a track to go to.
  get hasNext() {
    return this.#repeat !== 'off' && this.#tracks.length > 0 || this.#order.indexOf(this.#current) < this.#order.length - 1;
  }
  // What `restore()` would bring back.
  get removed() { return this.#removal?.items.map(({ track }) => track) ?? []; }
  // { keep, persistent, reason }: reason is '' | 'off' | 'full' | 'unavailable'.
  get storage() { return this.#store.status; }

  // What plays after this song, in the order it will play. Repeating one song comes before this list.
  get upcoming() {
    const order = this.#order;
    const turn = order.indexOf(this.#current);
    const rest = order.slice(turn + 1);
    return this.#repeat === 'all' && !this.#shuffle && turn > 0 ? [...rest, ...order.slice(0, turn)] : rest;
  }
  get shuffle() { return this.#shuffle; }
  set shuffle(on) {
    if (Boolean(on) === this.#shuffle) return;
    this.#shuffle = Boolean(on);
    this.#round = this.#shuffle ? this.#shuffled(this.#current) : [];
    this.#emit('mode', { shuffle: this.#shuffle, repeat: this.#repeat });
    this.#save();
  }

  get repeat() { return this.#repeat; }
  set repeat(mode) {
    if (!REPEATS.includes(mode)) throw new TypeError(`Repeat is off, all or one, not ${mode}`);
    if (mode === this.#repeat) return;
    this.#repeat = mode;
    this.#emit('mode', { shuffle: this.#shuffle, repeat: this.#repeat });
    this.#save();
  }

  // Calls `handler(detail)` on an event and returns a function that stops it.
  on(event, handler) {
    if (!EVENTS.includes(event)) throw new TypeError(`The library has no ${event} event`);
    const listener = ({ detail }) => handler(detail);
    this.addEventListener(event, listener);
    return () => this.removeEventListener(event, listener);
  }

  // Add audio files at a place in the list (the end by default). They show up as their tags are read.
  // `select` makes the first usable file current, also when it is in the queue already.
  // Resolves to { added: [track], duplicates: [{ file, track }], skipped: [{ file, name, reason }] }
  // where reason is 'not-audio' or 'empty'.
  async add(files, { at, select = false } = {}) {
    await this.ready;
    const clears = this.#clears;
    const result = { added: [], duplicates: [], skipped: [] };
    const wanted = [];
    const known = this.#byKey();
    let first = null;
    for (const file of Array.from(files ?? [])) {
      const reason = !isAudio(file) ? 'not-audio' : !file.size ? 'empty' : '';
      if (reason) {
        result.skipped.push({ file, name: file?.name ?? '', reason });
        continue;
      }
      first ??= file;
      const key = fileKey(file);
      if (key && (known.has(key) || this.#reading.has(key))) {
        result.duplicates.push({ file, track: null });
        continue;
      }
      if (key) this.#reading.add(key);
      wanted.push(file);
    }

    const waiting = select && first;
    if (waiting && wanted[0] !== first) this.select(known.get(fileKey(first))?.id);
    try {
      let last = null;
      for (let from = 0; from < wanted.length; from += TAGS_AT_ONCE) {
        const batch = wanted.slice(from, from + TAGS_AT_ONCE);
        const tags = await Promise.all(batch.map(file => within(readTags(file), TAG_TIMEOUT, {})));
        if (clears !== this.#clears) break;
        const tracks = batch.map((file, i) => this.#fromFile(file, tags[i]));
        // The list may have changed while the tags were read, so follow the last track added.
        const lastAt = this.#tracks.indexOf(last);
        this.#insert(tracks, lastAt < 0 ? at : lastAt + 1);
        result.added.push(...tracks);
        last = tracks.at(-1);
        if (waiting && batch[0] === first) this.select(tracks[0].id);
      }
    } finally {
      for (const file of wanted) this.#reading.delete(fileKey(file));
    }
    const present = this.#byKey();
    for (const duplicate of result.duplicates) duplicate.track = present.get(fileKey(duplicate.file)) ?? null;
    return result;
  }

  // Add a built-in track, or find it when the queue has it already. Returns null for an unknown one.
  addDemo(id, { at, select = false } = {}) {
    let track = this.#tracks.find(({ demo }) => demo === id && id !== null);
    if (!track) {
      if (!this.#demos.has(id)) return null;
      track = this.#fromDemo(this.#demos.get(id));
      this.#insert([track], at);
    }
    if (select) this.select(track.id);
    return track;
  }

  // Take a track out. When it was current, the one that would have played next takes over.
  // Returns the track, or null for an unknown id. `restore()` undoes the last removal.
  remove(id) {
    const track = this.#find(id);
    if (!track) return null;
    this.forget();
    const order = this.#order;
    const turn = order.indexOf(track);
    const successor = order[turn + 1] ?? order[turn - 1] ?? null;
    this.#removal = { items: [this.#place(track)], current: this.#current };
    this.#tracks = Object.freeze(this.#tracks.filter(other => other !== track));
    this.#round = this.#round.filter(other => other !== track);
    const previous = this.#current;
    if (previous === track) this.#current = successor;
    this.#changed('remove', [track], previous);
    return track;
  }

  // Empty the queue. `restore()` brings all of it back. Returns the tracks taken out.
  clear() {
    this.#clears++;
    const tracks = [...this.#tracks];
    if (!tracks.length) return tracks;
    this.forget();
    this.#removal = { items: tracks.map(track => this.#place(track)), current: this.#current };
    this.#tracks = Object.freeze([]);
    this.#round = [];
    const previous = this.#current;
    this.#current = null;
    this.#changed('clear', tracks, previous);
    return tracks;
  }

  // Undo the last `remove` or `clear`. With an id, only if that track was part of it.
  // What is playing now goes on. Returns the tracks brought back.
  restore(id) {
    const removal = this.#removal;
    if (!removal || id !== undefined && !removal.items.some(({ track }) => track.id === id)) return [];
    this.#removal = null;
    const list = [...this.#tracks];
    const known = this.#byKey();
    const back = [];
    for (const item of removal.items) {
      // The same song may have been added again since.
      if (known.has(this.#notes.get(item.track.id).key)) {
        this.#discard(item.track);
        continue;
      }
      list.splice(item.at, 0, item.track);
      back.push(item);
    }
    const tracks = back.map(({ track }) => track);
    if (!tracks.length) {
      this.#save();
      return tracks;
    }
    this.#tracks = Object.freeze(list);
    const previous = this.#current;
    this.#current ??= tracks.includes(removal.current) ? removal.current : tracks[0];
    if (this.#shuffle) this.#takeTurnsAgain(back);
    this.#changed('restore', tracks, previous);
    return tracks;
  }

  // Make the last removal final. Call it when the undo offer goes away.
  forget() {
    const removal = this.#removal;
    if (!removal) return;
    this.#removal = null;
    for (const { track } of removal.items) this.#discard(track);
    this.#save();
  }

  // Move a track so that it ends up at `toIndex`. The current track stays current.
  move(id, toIndex) {
    const from = this.#tracks.findIndex(track => track.id === id);
    const to = Math.max(0, Math.min(Math.trunc(toIndex), this.#tracks.length - 1));
    if (from < 0 || !(to >= 0) || from === to) return false;
    const list = [...this.#tracks];
    const [track] = list.splice(from, 1);
    list.splice(to, 0, track);
    this.#tracks = Object.freeze(list);
    this.#changed('move', [track], this.#current);
    return true;
  }

  // Make a track current. Returns it, or null for an unknown id.
  select(id) {
    const track = this.#find(id);
    if (!track) return null;
    if (this.#shuffle && track !== this.#current) {
      // It takes its turn now and the round goes on after it, so the others still play once each.
      this.#round = this.#round.filter(other => other !== track);
      this.#round.splice(this.#round.indexOf(this.#current) + 1, 0, track);
    }
    return this.#go(track, 'select');
  }

  // Go on to the next track and return it. `auto` is for a track that ended by itself: only then
  // does repeat one give the same track again. Returns null at the end of the queue with repeat
  // off, so playback can stop; the last track stays current.
  next({ auto = false } = {}) {
    const order = this.#order;
    if (!order.length) return null;
    const reason = auto ? 'auto' : 'next';
    if (auto && this.#repeat === 'one') return this.#current;
    const following = order[order.indexOf(this.#current) + 1];
    if (following) return this.#go(following, reason);
    if (this.#repeat === 'off') return null;
    if (this.#shuffle) this.#round = this.#newRound();
    return this.#go(this.#order[0], reason);
  }

  // Go back one track and return it. At the start of the queue that is the last track when
  // repeating, else the current one again. A shuffled round has nothing before its first track.
  previous() {
    const order = this.#order;
    const before = order[order.indexOf(this.#current) - 1];
    if (before) return this.#go(before, 'previous');
    if (this.#repeat === 'off' || this.#shuffle || !order.length) return this.#current;
    return this.#go(order.at(-1), 'previous');
  }

  // Note how long a track turned out to be.
  setDuration(id, seconds) {
    const track = this.#find(id);
    if (!track || !(seconds > 0 && seconds < Infinity) || track.duration === seconds) return false;
    track.duration = seconds;
    this.#changed('duration', [track], this.#current);
    return true;
  }

  // Keep the queue on this device, or delete what is stored and stop storing it.
  // Resolves to false when the browser would not do it.
  async setKeep(keep) {
    await this.ready;
    const isDone = await this.#store.setKeep(Boolean(keep));
    this.#save(keep ? this.#tracks : []);
    await this.flush();
    return isDone;
  }

  // Write waiting changes now. The page does this by itself when it is hidden.
  flush() {
    clearTimeout(this.#timer);
    this.#timer = 0;
    this.#writing = this.#writing.then(() => this.#write()).catch(() => {});
    return this.#writing;
  }

  // ---------- Order of play ----------

  get #order() { return this.#shuffle ? this.#round : this.#tracks; }

  #shuffled(first) {
    const rest = this.#tracks.filter(track => track !== first);
    for (let i = rest.length - 1; i > 0; i--) {
      const j = Math.floor(this.#random() * (i + 1));
      [rest[i], rest[j]] = [rest[j], rest[i]];
    }
    return first ? [first, ...rest] : rest;
  }

  // Starting over never plays the same track twice in a row.
  #newRound() {
    const round = this.#shuffled(null);
    if (round.length > 1 && round[0] === this.#current) {
      const j = 1 + Math.floor(this.#random() * (round.length - 1));
      [round[0], round[j]] = [round[j], round[0]];
    }
    return round;
  }

  // Give tracks a random turn among those still to come.
  #joinRound(tracks) {
    if (!this.#round.length) this.#round = [this.#current];
    for (const track of tracks) {
      if (this.#round.includes(track)) continue;
      const start = this.#round.indexOf(this.#current) + 1;
      this.#round.splice(start + Math.floor(this.#random() * (this.#round.length - start + 1)), 0, track);
    }
  }

  // Put restored tracks back in the round: behind the current one if they had played, else ahead.
  #takeTurnsAgain(items) {
    if (!this.#round.length) this.#round = [this.#current];
    for (const { track, turn, played } of items.filter(item => item.turn >= 0).sort((a, b) => a.turn - b.turn)) {
      if (this.#round.includes(track)) continue;
      const now = this.#round.indexOf(this.#current);
      this.#round.splice(played ? Math.min(turn, now) : Math.max(turn, now + 1), 0, track);
    }
    // Shuffle was off when these were removed.
    this.#joinRound(items.map(({ track }) => track));
  }

  // Where a track is now, so an undo can put it back.
  #place(track) {
    const turn = this.#round.indexOf(track);
    return { track, at: this.#tracks.indexOf(track), turn, played: turn >= 0 && turn <= this.#round.indexOf(this.#current) };
  }

  // ---------- Tracks ----------

  #find(id) { return this.#tracks.find(track => track.id === id) ?? null; }

  // The tracks by what tells their files apart.
  #byKey() {
    const tracks = new Map(this.#tracks.map(track => [this.#notes.get(track.id).key, track]));
    tracks.delete('');
    return tracks;
  }

  #fromFile(file, { title, artist, album = '', picture = null }) {
    const named = titleFromName(file.name ?? '');
    // A tagged title without an artist still trusts a file name that agrees with it.
    const agrees = !title || title.toLowerCase() === named.title.toLowerCase();
    return this.#remember({
      id: newId(), kind: 'file', title: title || named.title, artist: artist || (agrees ? named.artist : ''), album,
      artwork: '', duration: 0, file, demo: null, addedAt: Date.now(),
    }, fileKey(file), picture && new Blob([picture.bytes], { type: picture.mime }));
  }

  #fromDemo(demo, saved = {}) {
    return this.#remember({
      id: saved.id ?? newId(), kind: 'demo', title: demo.title ?? '', artist: demo.artist ?? '', album: demo.album ?? '',
      artwork: demo.artwork ?? '', duration: demo.duration ?? saved.duration ?? 0, file: null, demo: demo.id, addedAt: saved.addedAt ?? Date.now(),
    }, `demo ${demo.id}`, null);
  }

  #fromRecord(record) {
    if (record.kind === 'demo') return this.#demos.has(record.demo) ? this.#fromDemo(this.#demos.get(record.demo), record) : null;
    if (!record.file) return null;
    const { id, title, artist, album, duration, file, addedAt, key = '', artwork } = record;
    return this.#remember({ id, kind: 'file', title, artist, album, artwork: '', duration, file, demo: null, addedAt }, key, artwork);
  }

  #remember(track, key, cover) {
    const url = cover ? URL.createObjectURL(cover) : '';
    if (url) track.artwork = url;
    this.#notes.set(track.id, { key, cover, url });
    return track;
  }

  // A track that can no longer come back lets go of its picture and its stored copy.
  #discard(track) {
    const { url } = this.#notes.get(track.id);
    if (url) {
      URL.revokeObjectURL(url);
      track.artwork = '';
    }
    this.#notes.delete(track.id);
    this.#unsaved.delete(track);
    this.#gone.add(track.id);
  }

  #insert(tracks, at) {
    const list = [...this.#tracks];
    const place = Number.isFinite(at) ? Math.max(0, Math.trunc(at)) : list.length;
    list.splice(place, 0, ...tracks);
    this.#tracks = Object.freeze(list);
    const previous = this.#current;
    this.#current ??= tracks[0];
    if (this.#shuffle) this.#joinRound(tracks);
    this.#changed('add', tracks, previous);
  }

  #go(track, reason) {
    const previous = this.#current;
    if (track === previous) return track;
    this.#current = track;
    this.#emit('current', { track, previous, reason });
    this.#save();
    return track;
  }

  #changed(type, tracks, previous) {
    this.#save(type === 'move' || type === 'remove' || type === 'clear' ? [] : tracks);
    this.#emit('change', { type, tracks });
    // A listener may have picked another track by now, and that was announced on its own.
    if (previous !== this.#current) this.#emit('current', { track: this.#current, previous, reason: type });
  }

  #emit(type, detail) {
    this.dispatchEvent(new CustomEvent(type, { detail }));
  }

  // ---------- Saving ----------

  #save(tracks = []) {
    for (const track of tracks) this.#unsaved.add(track);
    this.#isChanged = true;
    if (this.#timer) return;
    this.#timer = setTimeout(() => this.flush(), SAVE_DELAY);
    // Node waits for timers before it exits.
    this.#timer.unref?.();
  }

  async #write() {
    if (!this.#isChanged) return;
    const queued = new Set(this.#tracks);
    const put = [...this.#unsaved].filter(track => queued.has(track)).map(track => this.#record(track));
    const remove = [...this.#gone];
    this.#unsaved.clear();
    this.#gone.clear();
    this.#isChanged = false;
    const ids = tracks => tracks.map(track => track.id);
    await this.#store.write({
      put,
      remove,
      state: {
        order: ids(this.#tracks), round: ids(this.#round), current: this.#current?.id ?? null,
        shuffle: this.#shuffle, repeat: this.#repeat,
        // Still stored for an undo. The next visit deletes them.
        removed: ids(this.removed),
      },
    });
  }

  #record({ id, kind, title, artist, album, duration, file, demo, addedAt }) {
    const { key, cover } = this.#notes.get(id);
    return { id, kind, title, artist, album, duration, file, demo, addedAt, key, artwork: cover };
  }

  async #load() {
    const { tracks: records, state } = await this.#store.load();
    const saved = new Map(records.sort((a, b) => a.addedAt - b.addedAt).map(record => [record.id, record]));
    const removed = new Set(state.removed);
    // Tracks that were added without waiting for this go behind the saved ones.
    const early = this.#tracks;
    const isEarly = record => record.kind === 'demo' && early.some(({ demo }) => demo === record.demo);
    // A second tab may have stored tracks that this order does not know. They go to the end.
    const restored = new Map();
    for (const id of new Set([...state.order ?? [], ...saved.keys()])) {
      const record = saved.get(id);
      if (!record) continue;
      const track = removed.has(id) || isEarly(record) ? null : this.#fromRecord(record);
      if (track) restored.set(id, track);
      else this.#gone.add(id);
    }

    const tracks = [...restored.values(), ...early];
    this.#tracks = Object.freeze(tracks);
    const previous = this.#current;
    this.#current ??= restored.get(state.current) ?? tracks[0] ?? null;
    this.#repeat = REPEATS.includes(state.repeat) ? state.repeat : 'off';
    this.#shuffle = Boolean(state.shuffle);
    if (this.#shuffle && tracks.length) {
      this.#round = [...new Set(state.round)].filter(id => restored.has(id)).map(id => restored.get(id));
      if (!this.#round.includes(this.#current)) this.#round.unshift(this.#current);
      this.#joinRound(tracks);
    }
    if (this.#gone.size) this.#save();
    if (this.#shuffle || this.#repeat !== 'off') this.#emit('mode', { shuffle: this.#shuffle, repeat: this.#repeat });
    if (tracks.length) {
      this.#emit('change', { type: 'load', tracks });
      if (!previous) this.#emit('current', { track: this.#current, previous, reason: 'load' });
    }
  }
}

// `demos` lists the built-in tracks: { id, title, artist, album, duration, artwork }.
// Wait for `library.ready` before changing anything.
export function createLibrary(options) {
  const library = new Library(options);
  if (typeof document !== 'undefined') {
    document.addEventListener('visibilitychange', () => document.hidden && library.flush());
    window.addEventListener('pagehide', () => library.flush());
  }
  return library;
}

// ---------- Storage ----------
// Both kinds have the same interface:
//   status            { keep, persistent, reason }
//   load()            { tracks: [record], state }
//   write({ put: [record], remove: [id], state })
//   setKeep(keep)     false deletes the stored tracks; resolves to whether it worked
//   'storage' event   status changed

const modesOf = ({ shuffle, repeat } = {}) => ({ shuffle, repeat });

// Forgets everything when the page closes.
class MemoryStorage extends EventTarget {
  #keep = true;
  #tracks = new Map();
  #state = {};

  get status() { return { keep: this.#keep, persistent: false, reason: this.#keep ? 'unavailable' : 'off' }; }

  async load() {
    return { tracks: [...this.#tracks.values()].map(record => ({ ...record })), state: structuredClone(this.#state) };
  }

  async write({ put = [], remove = [], state }) {
    for (const id of remove) this.#tracks.delete(id);
    if (this.#keep) for (const record of put) this.#tracks.set(record.id, { ...record });
    if (state) this.#state = structuredClone(this.#keep ? state : modesOf(state));
  }

  async setKeep(keep) {
    if (keep === this.#keep) return true;
    this.#keep = keep;
    if (!keep) {
      this.#tracks.clear();
      this.#state = modesOf(this.#state);
    }
    this.dispatchEvent(new Event('storage'));
    return true;
  }
}

export const memoryStorage = () => new MemoryStorage();

// Files and pictures have stores of their own, so noting a duration does not copy a whole song.
const STORES = ['tracks', 'files', 'artwork', 'settings'];

const answer = request => callback((resolve, reject) => {
  request.onsuccess = () => resolve(request.result);
  request.onerror = () => reject(request.error);
});

function openDatabase(name) {
  return callback((resolve, reject) => {
    // Private windows and blocked site data make even this line throw.
    const request = globalThis.indexedDB.open(name, 1);
    let isLate = false;
    // Safari has shipped versions where opening never answers.
    const timer = setTimeout(() => {
      isLate = true;
      reject(new Error('Storage did not answer'));
    }, OPEN_TIMEOUT);
    request.onupgradeneeded = () => {
      request.result.createObjectStore('tracks', { keyPath: 'id' });
      for (const store of STORES.slice(1)) request.result.createObjectStore(store);
    };
    request.onsuccess = () => {
      clearTimeout(timer);
      if (isLate) request.result.close();
      else resolve(request.result);
    };
    request.onerror = () => {
      clearTimeout(timer);
      reject(request.error);
    };
  });
}

// Runs `work(store)` in one transaction, where store(name) gives an object store.
function transact(database, names, mode, work) {
  return callback((resolve, reject) => {
    const transaction = database.transaction(names, mode);
    let result;
    transaction.oncomplete = () => resolve(result);
    // A full disk shows up here, after every request seemed to work.
    transaction.onabort = () => reject(transaction.error ?? new Error('Storage stopped'));
    try {
      result = work(name => transaction.objectStore(name));
      // An aborted read is reported by the transaction.
      result?.catch(() => {});
    } catch (error) {
      reject(error);
      transaction.abort();
    }
  });
}

// Safari's private windows store bytes but no files, so a refused file is stored as its bytes.
const pack = async file => file && { bytes: await file.arrayBuffer(), name: file.name, type: file.type, lastModified: file.lastModified };
function unpack(value) {
  // Blobs have a bytes method of their own.
  if (!(value?.bytes instanceof ArrayBuffer)) return value ?? null;
  const { bytes, name, type, lastModified } = value;
  return name === undefined ? new Blob([bytes], { type }) : new File([bytes], name, { type, lastModified });
}

class DeviceStorage extends EventTarget {
  #name;
  #database = null;
  #keep = true;
  #reason = '';
  // Tracks whose file and picture are stored.
  #stored = new Set();
  // Records that were not stored, for another try.
  #refused = new Map();
  // Deletions that failed.
  #leftover = new Set();
  #queue = Promise.resolve();

  constructor(name) {
    super();
    this.#name = name;
  }

  get status() {
    return { keep: this.#keep, persistent: this.#keep && !this.#reason, reason: this.#keep ? this.#reason : 'off' };
  }

  load() {
    return this.#enqueue(async () => {
      try {
        this.#database = await openDatabase(this.#name);
        // Another tab wants to upgrade or delete the database, which waits for this one.
        this.#database.onversionchange = () => this.#lose();
        this.#database.onclose = () => this.#lose();
        return await this.#read();
      } catch {
        this.#lose();
        return { tracks: [], state: {} };
      }
    });
  }

  write(batch) { return this.#enqueue(() => this.#write(batch)); }

  setKeep(keep) {
    const before = this.status;
    // Takes effect at once, so files that wait to be written are not.
    this.#keep = keep;
    return this.#enqueue(async () => {
      let isDone = false;
      try {
        await transact(this.#database, STORES, 'readwrite', store => {
          store('settings').put(keep, 'keep');
          if (keep) return;
          for (const name of ['tracks', 'files', 'artwork']) store(name).clear();
          store('settings').delete('state');
        });
        isDone = true;
        if (!keep) {
          this.#stored.clear();
          this.#refused.clear();
          this.#leftover.clear();
          this.#reason = '';
        }
      } catch {
        // Never claim that tracks were deleted when they were not.
        this.#keep = before.keep;
      }
      this.#announce(before);
      return isDone;
    });
  }

  async #read() {
    const requests = await transact(this.#database, STORES, 'readonly', store => Promise.all([
      answer(store('settings').get('keep')), answer(store('settings').get('state')), answer(store('tracks').getAll()),
      answer(store('files').getAllKeys()), answer(store('files').getAll()),
      answer(store('artwork').getAllKeys()), answer(store('artwork').getAll()),
    ]));
    const [keep, state = {}, tracks, fileIds, files, pictureIds, pictures] = requests;
    this.#keep = keep !== false;
    if (!this.#keep) return { tracks: [], state: modesOf(state) };
    const fileOf = new Map(fileIds.map((id, i) => [id, files[i]]));
    const pictureOf = new Map(pictureIds.map((id, i) => [id, pictures[i]]));
    this.#stored = new Set(tracks.map(({ id }) => id));
    return { tracks: tracks.map(track => ({ ...track, file: unpack(fileOf.get(track.id)), artwork: unpack(pictureOf.get(track.id)) })), state };
  }

  async #write({ put = [], remove = [], state }) {
    if (!this.#database) return;
    const before = this.status;
    let trouble = '';
    const attempt = async work => {
      try {
        await work();
        return true;
      } catch (error) {
        trouble = error?.name === 'QuotaExceededError' ? 'full' : 'unavailable';
        return false;
      }
    };

    for (const id of remove) {
      this.#refused.delete(id);
      this.#leftover.add(id);
    }
    // A full disk is only worth another try once something was deleted.
    const isWorthRetrying = remove.length > 0 || this.#reason !== 'full';
    if (this.#leftover.size && await attempt(() => this.#delete([...this.#leftover]))) this.#leftover.clear();

    // One transaction each, so a song that does not fit leaves the others alone.
    const records = new Map([...isWorthRetrying ? this.#refused : [], ...put.map(record => [record.id, record])]);
    for (const [id, record] of records) {
      if (!this.#keep) break;
      if (await attempt(() => this.#put(record))) this.#refused.delete(id);
      else this.#refused.set(id, record);
    }

    if (state) {
      await attempt(() => transact(this.#database, ['settings'], 'readwrite', store => {
        store('settings').put(this.#keep ? state : modesOf(state), 'state');
      }));
    }
    this.#reason = trouble || (this.#refused.size ? this.#reason : '');
    this.#announce(before);
  }

  async #put(record) {
    try {
      await this.#store(record);
    } catch (error) {
      const { file, artwork } = record;
      if (error?.name === 'QuotaExceededError' || this.#stored.has(record.id) || !(file || artwork)) throw error;
      await this.#store({ ...record, file: await pack(file), artwork: await pack(artwork) });
    }
  }

  async #store({ file, artwork, ...track }) {
    const isNew = !this.#stored.has(track.id);
    await transact(this.#database, isNew ? ['tracks', 'files', 'artwork'] : ['tracks'], 'readwrite', store => {
      store('tracks').put(track);
      if (isNew && file) store('files').put(file, track.id);
      if (isNew && artwork) store('artwork').put(artwork, track.id);
    });
    this.#stored.add(track.id);
  }

  async #delete(ids) {
    await transact(this.#database, ['tracks', 'files', 'artwork'], 'readwrite', store => {
      for (const name of ['tracks', 'files', 'artwork']) for (const id of ids) store(name).delete(id);
    });
    for (const id of ids) this.#stored.delete(id);
  }

  // From here on the queue lives in memory only.
  #lose() {
    const before = this.status;
    this.#database?.close();
    this.#database = null;
    this.#reason = 'unavailable';
    this.#announce(before);
  }

  #enqueue(job) {
    const result = this.#queue.then(job);
    this.#queue = result.catch(() => {});
    return result;
  }

  #announce(before) {
    const { keep, reason } = this.status;
    if (keep !== before.keep || reason !== before.reason) this.dispatchEvent(new Event('storage'));
  }
}

// Keeps the queue in IndexedDB. Where that is blocked, broken or full, the page goes on with
// what it holds in memory, and `status` says that it will not be there next time.
export const openStorage = (name = 'waveline') => new DeviceStorage(name);
