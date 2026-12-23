import assert from 'node:assert/strict';
import { afterEach, beforeEach, mock, test } from 'node:test';
import { createLibrary, filesFromDrop, isAudio, memoryStorage, naturalCompare, openStorage } from '../../core/library.js';
import { FakeIndexedDB } from './fake-indexeddb.mjs';

const DEMOS = [
  { id: 'tide', title: 'Tide', artist: 'Waveline', album: 'Demos', duration: 61, artwork: '' },
  { id: 'relay', title: 'Relay', artist: 'Waveline', duration: 48 },
];

const latin = text => Uint8Array.from(text, letter => letter.charCodeAt(0));
const song = (name, { size = 64, type = 'audio/mpeg', lastModified = 1000 } = {}) => new File([new Uint8Array(size)], name, { type, lastModified });

// An MP3 with a title, an artist and a cover.
function tagged(name, title, artist) {
  const frame = (id, body) => [...latin(id), 0, 0, body.length >> 8, body.length & 255, 0, 0, ...body];
  const cover = [0xff, 0xd8, 0xff, 0xe0, 1, 2, 3, 4];
  const body = [...frame('TIT2', latin(`\0${title}`)), ...frame('TPE1', latin(`\0${artist}`)), ...frame('APIC', [...latin('\0image/jpeg\0\x03\0'), ...cover])];
  return new File([Uint8Array.from([...latin('ID3\x03\0\0\0\0'), body.length >> 7, body.length & 127, ...body])], name, { type: 'audio/mpeg', lastModified: 5 });
}

// The same numbers in every run.
function dice(seed = 1) {
  return () => {
    seed = Math.imul(seed ^ seed >>> 15, 2246822519) + 3266489917 | 0;
    return (seed >>> 0) / 2 ** 32;
  };
}

const titles = library => library.tracks.map(({ title }) => title).join(' ');
const idOf = (library, title) => library.tracks.find(track => track.title === title).id;

function record(library) {
  const events = [];
  for (const event of ['change', 'current', 'mode', 'storage']) library.on(event, detail => events.push([event, detail]));
  return events;
}

async function filled(names, options = {}) {
  const library = createLibrary({ demos: DEMOS, random: dice(), ...options });
  await library.add([...names].map(name => song(`${name}.mp3`)));
  return library;
}

let revoked;
beforeEach(() => {
  Blob.prototype.bytes ??= async function () { return new Uint8Array(await this.arrayBuffer()); };
  revoked = [];
  mock.method(URL, 'revokeObjectURL', url => revoked.push(url));
});
afterEach(() => {
  mock.restoreAll();
  delete globalThis.indexedDB;
});

// ---------- Adding ----------

test('an empty queue answers everything calmly', async () => {
  const library = await createLibrary().ready;
  assert.deepEqual([library.tracks, library.current, library.index, library.hasNext], [[], null, -1, false]);
  assert.deepEqual([library.next(), library.next({ auto: true }), library.previous(), library.select('X'), library.remove('X')], [null, null, null, null, null]);
  assert.deepEqual([library.clear(), library.restore(), library.move('X', 0), library.setDuration('X', 3)], [[], [], false, false]);
  library.shuffle = true;
  library.repeat = 'all';
  assert.deepEqual([library.next(), library.previous(), library.hasNext], [null, null, false]);
  assert.deepEqual(await library.add([]), { added: [], duplicates: [], skipped: [] });
  assert.deepEqual(await library.add(undefined), { added: [], duplicates: [], skipped: [] });
});

test('a file becomes a track with its tags and cover', async () => {
  const library = createLibrary();
  const events = record(library);
  const file = tagged('01 x.mp3', 'Song', 'Artist');
  const { added: [track] } = await library.add([file]);
  assert.deepEqual({ ...track, id: '', addedAt: 0, artwork: '' }, {
    id: '', kind: 'file', title: 'Song', artist: 'Artist', album: '', artwork: '', duration: 0, file, demo: null, addedAt: 0,
  });
  assert.match(track.artwork, /^blob:/u);
  assert.equal(library.current, track);
  assert.deepEqual(events, [
    ['change', { type: 'add', tracks: [track] }],
    ['current', { track, previous: null, reason: 'add' }],
  ]);
});

test('without tags the file name gives title and artist', async () => {
  const library = createLibrary();
  await library.add([song('02 - Someone - Their Song.mp3')]);
  assert.deepEqual([library.current.title, library.current.artist], ['Their Song', 'Someone']);
});

test('what holds no sound is reported, not added', async () => {
  const library = createLibrary();
  const files = [
    song('notes.txt', { type: 'text/plain' }), song('empty.mp3', { size: 0 }), song('list.m3u', { type: 'audio/x-mpegurl' }),
    song('._good.mp3'), song('good.flac', { type: '' }), null, song('tune.mid', { type: 'audio/midi' }),
  ];
  const { added, skipped } = await library.add(files);
  assert.deepEqual(added.map(({ title }) => title), ['Good']);
  assert.deepEqual(skipped.map(({ name, reason }) => [name, reason]), [
    ['notes.txt', 'not-audio'], ['empty.mp3', 'empty'], ['list.m3u', 'not-audio'], ['._good.mp3', 'not-audio'], ['', 'not-audio'], ['tune.mid', 'not-audio'],
  ]);
  assert.equal(skipped[0].file, files[0]);
});

test('audio is known by its name or its type', () => {
  const yes = [['a.MP3', ''], ['a.opus', 'application/octet-stream'], ['a.m4a', 'video/mp4'], ['noname', 'audio/wav'], ['a.ogg', 'application/ogg'], ['clip.webm', 'video/webm'], ['a.xyz', 'audio/mpeg; codecs=mp3']];
  const no = [['a.jpg', 'image/jpeg'], ['a.zip', ''], ['a.avi', 'video/x-msvideo'], ['a.pls', 'audio/x-scpls'], ['folder', '']];
  for (const [name, type] of yes) assert.equal(isAudio(song(name, { type })), true, name);
  for (const [name, type] of no) assert.equal(isAudio(song(name, { type })), false, name);
  assert.equal(isAudio(undefined), false);
});

test('the same file twice is a duplicate', async () => {
  const library = await filled('AB');
  const again = song('B.mp3');
  const twice = [song('C.mp3'), song('C.mp3')];
  const { added, duplicates } = await library.add([again, song('B.mp3', { lastModified: 2 }), song('B.mp3', { size: 65 }), ...twice]);
  assert.equal(added.length, 3);
  assert.deepEqual(duplicates.map(({ file, track }) => [file, track.title]), [[again, 'B'], [twice[1], 'C']]);
  const [first, second] = await Promise.all([library.add([song('D.mp3')]), library.add([song('D.mp3')])]);
  assert.deepEqual([first.added.length, second.added.length, second.duplicates.length], [1, 0, 1]);
  // Blobs without a name could be anything.
  const blob = new Blob([new Uint8Array(9)], { type: 'audio/wav' });
  assert.equal((await library.add([blob, blob])).added.length, 2);
});

test('files go where they were dropped, in their order', async () => {
  const library = await filled('ABC');
  await library.add([...'123456789'].map(name => song(`${name}x.mp3`)).concat(song('last.mp3')), { at: 1 });
  assert.equal(titles(library), 'A 1x 2x 3x 4x 5x 6x 7x 8x 9x Last B C');
  await library.add([song('front.mp3')], { at: -5 });
  await library.add([song('end.mp3')], { at: 999 });
  assert.equal(library.tracks[0].title, 'Front');
  assert.equal(library.tracks.at(-1).title, 'End');
});

test('a list that changes while files are read keeps them together', async () => {
  const library = await filled('AB');
  let isMoved = false;
  library.on('change', ({ type }) => {
    if (type !== 'add' || isMoved) return;
    isMoved = true;
    library.move(idOf(library, 'B'), 0);
  });
  await library.add([...'0123456789'].map(name => song(`${name}y.mp3`)), { at: 1 });
  assert.equal(titles(library), 'B A 0y 1y 2y 3y 4y 5y 6y 7y 8y 9y');
});

test('select makes the first usable file current, even one that is there already', async () => {
  const library = await filled('AB');
  assert.equal(library.current.title, 'A');
  await library.add([song('x.txt', { type: 'text/plain' }), song('C.mp3'), song('D.mp3')], { select: true });
  assert.equal(library.current.title, 'C');
  await library.add([song('B.mp3'), song('E.mp3')], { select: true });
  assert.equal(library.current.title, 'B');
  await library.add([song('F.mp3')]);
  assert.equal(library.current.title, 'B');
});

test('clearing stops an import that is still reading', async () => {
  const library = createLibrary();
  library.on('change', ({ type }) => type === 'add' && library.clear());
  const { added } = await library.add(Array.from({ length: 30 }, (_, i) => song(`${i}.mp3`)));
  assert.equal(added.length, 8);
  assert.equal(library.tracks.length, 0);
  assert.equal((await library.add([song('20.mp3')])).added.length, 1);
});

test('a file that cannot be read still becomes a track', async () => {
  const library = createLibrary();
  const file = song('Artist - Gone.mp3');
  file.slice = () => ({ arrayBuffer: async () => { throw new Error('gone'); } });
  assert.equal((await library.add([file])).added[0].title, 'Gone');
});

test('built-in tracks join once', async () => {
  const library = await createLibrary({ demos: DEMOS }).ready;
  const tide = library.addDemo('tide');
  assert.deepEqual({ ...tide, id: '', addedAt: 0 }, {
    id: '', kind: 'demo', title: 'Tide', artist: 'Waveline', album: 'Demos', artwork: '', duration: 61, file: null, demo: 'tide', addedAt: 0,
  });
  const relay = library.addDemo('relay', { at: 0, select: true });
  assert.equal(titles(library), 'Relay Tide');
  assert.equal(library.current, relay);
  assert.equal(library.addDemo('tide', { select: true }), tide);
  assert.equal(library.current, tide);
  assert.equal(library.tracks.length, 2);
  assert.equal(library.addDemo('missing'), null);
  assert.equal(library.addDemo(undefined), null);
});

// ---------- In order ----------

test('next and previous walk the list and stop at its ends', async () => {
  const library = await filled('ABC');
  assert.equal(library.next().title, 'B');
  assert.equal(library.next({ auto: true }).title, 'C');
  assert.equal(library.hasNext, false);
  assert.equal(library.next({ auto: true }), null);
  assert.equal(library.next(), null);
  assert.equal(library.current.title, 'C');
  assert.equal(library.previous().title, 'B');
  assert.equal(library.previous().title, 'A');
  assert.equal(library.previous().title, 'A');
  assert.equal(library.index, 0);
});

test('repeat all goes round', async () => {
  const library = await filled('AB');
  library.repeat = 'all';
  assert.equal(library.previous().title, 'B');
  assert.equal(library.hasNext, true);
  assert.equal(library.next({ auto: true }).title, 'A');
});

test('repeat one holds a track that ended, but next still goes on', async () => {
  const library = await filled('AB');
  library.repeat = 'one';
  assert.equal(library.next({ auto: true }).title, 'A');
  assert.equal(library.next().title, 'B');
  assert.equal(library.next({ auto: true }).title, 'B');
  assert.equal(library.next().title, 'A');
});

test('one track on its own', async () => {
  for (const shuffle of [false, true]) {
    const library = await filled('A');
    library.shuffle = shuffle;
    const events = record(library);
    assert.equal(library.next({ auto: true }), null);
    assert.equal(library.previous(), library.current);
    library.repeat = 'all';
    assert.equal(library.next({ auto: true }), library.current);
    assert.equal(library.next(), library.current);
    library.repeat = 'one';
    assert.equal(library.next({ auto: true }), library.current);
    assert.deepEqual(events.map(([event]) => event), ['mode', 'mode']);
  }
});

test('events say what happened, and only when something did', async () => {
  const library = await filled('ABC');
  const [a, b] = library.tracks;
  const events = record(library);
  library.next();
  library.select(b.id);
  library.next({ auto: true });
  library.previous();
  library.select(a.id);
  library.shuffle = false;
  library.shuffle = true;
  library.repeat = 'off';
  library.repeat = 'one';
  library.setDuration(a.id, 12.5);
  library.setDuration(a.id, 12.5);
  library.setDuration(a.id, Infinity);
  library.setDuration(a.id, NaN);
  assert.deepEqual(events.filter(([event]) => event === 'current').map(([, { track, previous, reason }]) => [previous.title, track.title, reason]), [
    ['A', 'B', 'next'], ['B', 'C', 'auto'], ['C', 'B', 'previous'], ['B', 'A', 'select'],
  ]);
  assert.deepEqual(events.filter(([event]) => event === 'mode').map(([, detail]) => detail), [{ shuffle: true, repeat: 'off' }, { shuffle: true, repeat: 'one' }]);
  assert.deepEqual(events.filter(([event]) => event === 'change'), [['change', { type: 'duration', tracks: [a] }]]);
  assert.equal(a.duration, 12.5);
  assert.throws(() => { library.repeat = 'twice'; }, TypeError);
  assert.throws(() => library.on('changed', () => {}), TypeError);
});

test('a handler can be taken off again, and plain listeners work too', async () => {
  const library = await filled('AB');
  const seen = [];
  const stop = library.on('current', ({ track }) => seen.push(track.title));
  library.addEventListener('current', event => seen.push(event.detail.reason));
  library.next();
  stop();
  library.previous();
  assert.deepEqual(seen, ['B', 'next', 'previous']);
});

// ---------- Moving ----------

test('moving keeps the current track current', async () => {
  const library = await filled('ABCDE');
  library.select(idOf(library, 'C'));
  const move = (title, to) => {
    library.move(idOf(library, title), to);
    return `${titles(library)} ${library.index}`;
  };
  const events = record(library);
  assert.equal(move('A', 3), 'B C D A E 1');
  assert.equal(move('E', 0), 'E B C D A 2');
  assert.equal(move('C', 4), 'E B D A C 4');
  assert.equal(move('C', -3), 'C E B D A 0');
  assert.equal(move('C', 99), 'E B D A C 4');
  assert.equal(library.move(library.current.id, 4), false);
  assert.equal(library.move(library.current.id, NaN), false);
  assert.equal(library.current.title, 'C');
  assert.deepEqual([...new Set(events.map(([event]) => event))], ['change']);
  assert.equal(library.next(), null);
});

test('the list is replaced, never changed under a reader', async () => {
  const library = await filled('AB');
  const before = library.tracks;
  library.move(before[0].id, 1);
  assert.equal(before.map(({ title }) => title).join(), 'A,B');
  assert.notEqual(library.tracks, before);
  assert.throws(() => library.tracks.push({}), TypeError);
});

// ---------- Shuffle ----------

function playThrough(library, limit = 100) {
  const played = [library.current.title];
  while (played.length < limit) {
    const track = library.next({ auto: true });
    if (!track) break;
    played.push(track.title);
  }
  return played;
}

test('shuffle starts from the current track and plays each one once', async () => {
  const library = await filled('ABCDEFGH');
  library.select(idOf(library, 'D'));
  library.shuffle = true;
  assert.equal(library.current.title, 'D');
  assert.equal(titles(library), 'A B C D E F G H');
  const played = playThrough(library);
  assert.equal(played[0], 'D');
  assert.equal([...played].sort().join(''), 'ABCDEFGH');
  assert.notEqual(played.join(''), 'DEFGHABC');
  assert.equal(library.hasNext, false);
  assert.equal(library.previous().title, played.at(-2));
});

test('every order is about as likely as any other', async () => {
  const counts = {};
  const random = dice(3);
  const library = await filled('ABCD', { random });
  for (let i = 0; i < 6000; i++) {
    library.select(library.tracks[0].id);
    library.shuffle = false;
    library.shuffle = true;
    const order = playThrough(library).join('');
    counts[order] = (counts[order] ?? 0) + 1;
  }
  assert.equal(Object.keys(counts).length, 6);
  for (const count of Object.values(counts)) assert.ok(Math.abs(count - 1000) < 150, `${count}`);
});

test('a repeated shuffle finishes each round before the next, and never repeats at the seam', async () => {
  for (let seed = 1; seed < 40; seed++) {
    const library = await filled('ABCD', { random: dice(seed) });
    library.repeat = 'all';
    library.shuffle = true;
    const played = playThrough(library, 40);
    for (let i = 0; i < 40; i += 4) assert.equal(played.slice(i, i + 4).sort().join(''), 'ABCD');
    for (let i = 1; i < 40; i++) assert.notEqual(played[i], played[i - 1]);
  }
});

test('picking a track in a shuffled round costs no other track its turn', async () => {
  const library = await filled('ABCDEF');
  library.shuffle = true;
  library.next();
  const before = library.current;
  const picked = library.tracks.find(track => track !== before && track.title !== 'A');
  library.select(picked.id);
  assert.equal(library.previous(), before);
  assert.equal(library.next(), picked);
  const rest = playThrough(library);
  assert.equal(new Set(['A', before.title, ...rest]).size, 6);
  assert.equal(rest.length, 4);
  // One that had its turn plays again, the others still come once.
  library.select(idOf(library, 'A'));
  assert.equal(library.next(), null);
});

test('tracks added to a shuffled round are still to come', async () => {
  for (let seed = 1; seed < 30; seed++) {
    const library = await filled('ABCD', { random: dice(seed) });
    library.shuffle = true;
    const heard = [library.current.title, library.next().title];
    await library.add([song('X.mp3'), song('Y.mp3')]);
    library.addDemo('tide');
    const rest = playThrough(library).slice(1);
    assert.equal([...heard, ...rest].sort().join(' '), 'A B C D Tide X Y');
  }
});

test('shuffle can be on before there is anything to play', async () => {
  const library = await createLibrary({ random: dice() }).ready;
  library.shuffle = true;
  await library.add([...'ABCDE'].map(name => song(`${name}.mp3`)));
  assert.equal(library.current.title, 'A');
  assert.equal(playThrough(library).sort().join(''), 'ABCDE');
});

test('switching shuffle off goes on from the current place in the list', async () => {
  const library = await filled('ABCDE');
  library.shuffle = true;
  library.select(idOf(library, 'C'));
  library.shuffle = false;
  assert.equal(library.current.title, 'C');
  assert.deepEqual([library.next().title, library.next().title, library.next()], ['D', 'E', null]);
});

test('moving tracks leaves a shuffled round alone', async () => {
  const plain = await filled('ABCDEF');
  const moved = await filled('ABCDEF');
  for (const library of [plain, moved]) library.shuffle = true;
  moved.move(moved.current.id, 5);
  moved.move(idOf(moved, 'C'), 0);
  assert.deepEqual(playThrough(moved), playThrough(plain));
});

// ---------- Removing and undo ----------

test('removing the current track hands over to the next one', async () => {
  const library = await filled('ABC');
  library.next();
  const events = record(library);
  const b = library.current;
  assert.equal(library.remove(b.id), b);
  assert.equal(library.current.title, 'C');
  assert.deepEqual(events.map(([event, detail]) => [event, detail.type ?? detail.reason]), [['change', 'remove'], ['current', 'remove']]);
  library.remove(library.current.id);
  assert.equal(library.current.title, 'A');
  library.remove(library.current.id);
  assert.deepEqual([library.current, library.index, library.tracks.length], [null, -1, 0]);
  assert.equal(library.remove(b.id), null);
});

test('removing the current track in a shuffled round goes on with the round', async () => {
  const library = await filled('ABCDEF');
  library.shuffle = true;
  const heard = [library.current.title, library.next().title];
  library.remove(library.current.id);
  const rest = playThrough(library);
  assert.equal([...heard, ...rest].sort().join(''), 'ABCDEF');
});

test('removing another track does not touch the current one', async () => {
  const library = await filled('ABC');
  library.next();
  const events = record(library);
  library.remove(idOf(library, 'A'));
  assert.deepEqual([library.current.title, library.index], ['B', 0]);
  assert.deepEqual(events.map(([event]) => event), ['change']);
});

test('undo puts a track back where it was and lets the music play on', async () => {
  const library = await filled('ABCD');
  library.next();
  const b = library.current;
  library.remove(b.id);
  assert.deepEqual(library.removed, [b]);
  assert.deepEqual(library.restore('something else'), []);
  assert.deepEqual(library.restore(b.id), [b]);
  assert.equal(titles(library), 'A B C D');
  assert.equal(library.current.title, 'C');
  assert.deepEqual(library.restore(), []);
  assert.deepEqual(library.removed, []);
});

test('undo of the only track selects it again', async () => {
  const library = await filled('A');
  const { current } = library;
  library.remove(current.id);
  const events = record(library);
  library.restore();
  assert.equal(library.current, current);
  assert.deepEqual(events.map(([event, detail]) => [event, detail.type ?? detail.reason]), [['change', 'restore'], ['current', 'restore']]);
});

test('undo of a clear brings back list, current track and shuffled round', async () => {
  for (const shuffle of [false, true]) {
    const library = await filled('ABCDEF');
    const twin = await filled('ABCDEF');
    for (const each of [library, twin]) {
      each.shuffle = shuffle;
      each.next();
      each.next();
    }
    const { current } = library;
    assert.equal(library.clear().length, 6);
    assert.deepEqual([library.tracks.length, library.current, library.next()], [0, null, null]);
    assert.equal(library.restore().length, 6);
    assert.equal(titles(library), 'A B C D E F');
    assert.equal(library.current, current);
    assert.deepEqual(playThrough(library), playThrough(twin));
    assert.equal(library.previous().title, twin.previous().title);
  }
});

test('undo after a clear and new songs keeps both', async () => {
  const library = await filled('ABC');
  library.clear();
  await library.add([song('N.mp3'), song('B.mp3')]);
  assert.deepEqual(library.restore().map(({ title }) => title), ['A', 'C']);
  assert.equal([...titles(library)].sort().join('').trim(), 'ABCN');
  assert.equal(library.current.title, 'N');
});

test('undo of something that was added again changes nothing', async () => {
  const library = await filled('AB');
  library.addDemo('tide');
  for (const [title, addAgain] of [['Tide', () => library.addDemo('tide')], ['A', () => library.add([song('A.mp3')])]]) {
    library.remove(idOf(library, title));
    await addAgain();
    const before = library.tracks;
    assert.deepEqual(library.restore(), []);
    assert.equal(library.tracks, before);
  }
});

test('undo in a shuffled round gives a track its turn, unless it had one', async () => {
  for (let seed = 1; seed < 30; seed++) {
    const library = await filled('ABCDEF', { random: dice(seed) });
    library.shuffle = true;
    const heard = [library.current, library.next()];
    const waiting = library.tracks.find(track => !heard.includes(track));
    library.remove(waiting.id);
    library.next();
    const now = library.current;
    library.restore();
    const rest = playThrough(library);
    assert.equal(rest.filter(title => title === waiting.title).length, 1);
    assert.equal(new Set([...heard.map(({ title }) => title), now.title, ...rest]).size, 6);

    library.remove(heard[0].id);
    library.restore();
    assert.equal(library.next(), null);
  }
});

test('undo works across a change of shuffle', async () => {
  const library = await filled('ABCD');
  library.remove(idOf(library, 'C'));
  library.shuffle = true;
  library.restore();
  assert.equal(playThrough(library).sort().join(''), 'ABCD');
});

test('covers are let go when a track leaves for good, not before', async () => {
  const library = createLibrary();
  const { added: [a, b, c] } = await library.add([tagged('1.mp3', 'A', ''), tagged('2.mp3', 'B', ''), tagged('3.mp3', 'C', '')]);
  const urls = [a, b, c].map(({ artwork }) => artwork);
  library.remove(a.id);
  assert.deepEqual(revoked, []);
  library.remove(b.id);
  assert.deepEqual(revoked, [urls[0]]);
  library.restore();
  library.forget();
  assert.deepEqual(revoked, [urls[0]]);
  library.clear();
  library.forget();
  assert.deepEqual(revoked, urls);
  assert.equal(b.artwork, '');
  assert.deepEqual(library.restore(), []);
});

test('no mix of changes loses a track, a turn or the current track', async () => {
  for (let seed = 1; seed < 60; seed++) {
    const random = dice(seed);
    const library = await filled('ABCDEF', { random });
    const any = () => library.tracks[Math.floor(random() * library.tracks.length)]?.id;
    const changes = [
      () => library.next(), () => library.next({ auto: true }), () => library.previous(), () => library.select(any()),
      () => library.remove(any()), () => library.remove(library.current?.id), () => library.restore(), () => library.clear(), () => library.restore(),
      () => library.move(any(), Math.floor(random() * 7)), () => { library.shuffle = !library.shuffle; }, () => library.addDemo('tide'), () => library.addDemo('relay', { at: 1 }),
    ];
    for (let step = 0; step < 150; step++) {
      library.repeat = ['off', 'all', 'one'][Math.floor(random() * 3)];
      changes[Math.floor(random() * changes.length)]();
      assert.equal(library.tracks.length > 0, library.current !== null);
      assert.equal(library.tracks.includes(library.current), library.current !== null);
      assert.equal(new Set(library.tracks.map(({ id }) => id)).size, library.tracks.length);
    }
    if (!library.current) library.restore();
    library.shuffle = true;
    library.repeat = 'off';
    for (let before = null; before !== library.current;) {
      before = library.current;
      library.previous();
    }
    assert.equal(playThrough(library).length, library.tracks.length);
  }
});

// ---------- Saving ----------

const reopened = async (storage, options) => createLibrary({ demos: DEMOS, storage, random: dice(9), ...options }).ready;

function onDevice() {
  globalThis.indexedDB = new FakeIndexedDB();
  return globalThis.indexedDB;
}

const kinds = {
  memory: () => {
    const storage = memoryStorage();
    return () => storage;
  },
  IndexedDB: () => {
    onDevice();
    return () => openStorage();
  },
  // As in Safari's private windows. Newer blobs have a method called bytes, which must not confuse it.
  'IndexedDB without files': () => {
    onDevice().onlyBytes = true;
    return () => openStorage();
  },
};

for (const [kind, prepare] of Object.entries(kinds)) {
  test(`the queue comes back from ${kind}`, async () => {
    const open = prepare();
    const library = await reopened(open());
    await library.add([tagged('1.mp3', 'One', 'Me'), song('two.mp3'), song('three.mp3')]);
    library.addDemo('tide', { at: 1 });
    library.select(idOf(library, 'Two'));
    library.setDuration(library.current.id, 99);
    library.move(idOf(library, 'Three'), 0);
    library.repeat = 'all';
    library.shuffle = true;
    library.next();
    await library.flush();

    const again = await reopened(open());
    assert.equal(titles(again), 'Three One Tide Two');
    assert.deepEqual([again.current.id, again.shuffle, again.repeat], [library.current.id, true, 'all']);
    const [, one, tide, two] = again.tracks;
    assert.deepEqual([one.artist, one.file.name, one.file.type, two.duration, tide.demo, tide.duration], ['Me', '1.mp3', 'audio/mpeg', 99, 'tide', 61]);
    const bytes = async ({ file }) => [...new Uint8Array(await file.arrayBuffer())];
    assert.deepEqual(await bytes(one), await bytes(library.tracks.find(({ title }) => title === 'One')));
    assert.match(one.artwork, /^blob:/u);
    // The same round goes on.
    assert.deepEqual([again.next().id, again.next().id], [library.next().id, library.next().id]);
    // Known files are still duplicates.
    assert.equal((await again.add([song('two.mp3')])).duplicates[0].track, two);
  });

  test(`removed tracks are gone from ${kind} on the next visit`, async () => {
    const open = prepare();
    const library = await reopened(open());
    await library.add([...'ABC'].map(name => song(`${name}.mp3`)));
    await library.flush();
    library.remove(idOf(library, 'A'));
    await library.flush();
    const again = await reopened(open());
    assert.equal(titles(again), 'B C');
    await again.flush();
    assert.equal((await open().load()).tracks.length, 2);
  });

  test(`switching keep off empties ${kind}, and on fills it again`, async () => {
    const open = prepare();
    const library = await reopened(open());
    await library.add([song('A.mp3')]);
    library.repeat = 'one';
    await library.flush();
    const events = record(library);
    assert.equal(await library.setKeep(false), true);
    assert.deepEqual(library.storage, { keep: false, persistent: false, reason: 'off' });
    assert.deepEqual(events, [['storage', { keep: false, persistent: false, reason: 'off' }]]);
    assert.equal(titles(library), 'A');
    await library.add([song('B.mp3')]);
    await library.flush();
    const between = await reopened(open());
    assert.deepEqual([between.tracks.length, between.storage.keep, between.repeat], [0, false, 'one']);
    assert.equal(await library.setKeep(true), true);
    assert.equal(titles(await reopened(open())), 'A B');
  });
}

test('files are written once, and the disk is not touched for every change', async () => {
  const device = onDevice();
  const library = await reopened(openStorage());
  await library.add([song('A.mp3'), song('B.mp3')]);
  await library.flush();
  const { puts } = device.databases.get('waveline');
  puts.length = 0;
  library.setDuration(library.current.id, 5);
  library.next();
  library.previous();
  const [a] = library.tracks;
  library.remove(a.id);
  library.restore();
  await library.flush();
  assert.deepEqual(puts, [['tracks', a.id], ['settings', 'state']]);
});

test('changes are saved by themselves after a moment', async () => {
  const device = onDevice();
  const library = await reopened(openStorage());
  await library.add([song('A.mp3')]);
  assert.equal(device.databases.get('waveline').puts.length, 0);
  await new Promise(resolve => setTimeout(resolve, 600));
  assert.equal(device.databases.get('waveline').stores.get('files').size, 1);
});

test('a blocked, broken or silent database leaves a queue for this visit', async () => {
  for (const mood of ['blocked', 'refused', 'missing']) {
    onDevice().mood = mood;
    if (mood === 'missing') delete globalThis.indexedDB;
    const library = createLibrary({ demos: DEMOS, storage: openStorage() });
    const events = record(library);
    await library.ready;
    assert.deepEqual(library.storage, { keep: true, persistent: false, reason: 'unavailable' }, mood);
    assert.equal(events.filter(([event]) => event === 'storage').length, 1);
    await library.add([song('A.mp3'), song('B.mp3')]);
    library.next();
    await library.flush();
    assert.equal(library.current.title, 'B');
    // Files of an earlier visit may still be there, so nobody may say that they were deleted.
    assert.equal(await library.setKeep(false), false);
    assert.equal(library.storage.keep, true);
  }
});

test('a database that never answers is given up on', async () => {
  mock.timers.enable({ apis: ['setTimeout'] });
  onDevice().mood = 'silent';
  const library = createLibrary({ storage: openStorage() });
  await Promise.resolve();
  await Promise.resolve();
  mock.timers.tick(5000);
  await library.ready;
  mock.timers.reset();
  assert.equal(library.storage.reason, 'unavailable');
});

test('what fits is kept when the disk is full, and the rest once there is room', async () => {
  const device = onDevice();
  device.room = 250;
  const library = await reopened(openStorage());
  const events = record(library);
  await library.add([song('A.mp3', { size: 100 }), song('huge.mp3', { size: 200 }), song('B.mp3', { size: 100 })]);
  await library.flush();
  assert.deepEqual(library.storage, { keep: true, persistent: false, reason: 'full' });
  assert.equal(titles(await reopened(openStorage())), 'A B');
  library.next();
  await library.flush();
  assert.equal(library.storage.reason, 'full');
  library.remove(idOf(library, 'A'));
  library.remove(idOf(library, 'B'));
  library.forget();
  await library.flush();
  assert.deepEqual(library.storage, { keep: true, persistent: true, reason: '' });
  assert.equal(titles(await reopened(openStorage())), 'Huge');
  assert.deepEqual(events.filter(([event]) => event === 'storage').map(([, { reason }]) => reason), ['full', '']);
});

test('a deletion that failed is not claimed, and is tried again', async () => {
  const device = onDevice();
  const library = await reopened(openStorage());
  await library.add([song('A.mp3'), song('B.mp3')]);
  await library.flush();
  device.breaks = names => names.includes('files');
  assert.equal(await library.setKeep(false), false);
  assert.equal(library.storage.keep, true);
  library.remove(idOf(library, 'A'));
  library.forget();
  await library.flush();
  assert.equal(library.storage.reason, 'unavailable');
  device.breaks = null;
  library.repeat = 'all';
  await library.flush();
  assert.deepEqual(library.storage, { keep: true, persistent: true, reason: '' });
  assert.equal(device.databases.get('waveline').stores.get('files').size, 1);
});

test('a database that goes away in the middle of a visit', async () => {
  const device = onDevice();
  const library = await reopened(openStorage());
  await library.add([song('A.mp3')]);
  await library.flush();
  device.databases.get('waveline').onversionchange();
  assert.equal(library.storage.reason, 'unavailable');
  await library.add([song('B.mp3')]);
  await library.flush();
  assert.equal(titles(library), 'A B');
});

test('two tabs do not lose each other their songs', async () => {
  onDevice();
  const first = await reopened(openStorage());
  await first.add([song('A.mp3')]);
  await first.flush();
  const second = await reopened(openStorage());
  await second.add([song('B.mp3')]);
  await second.flush();
  first.repeat = 'all';
  await first.flush();
  assert.equal(titles(await reopened(openStorage())), 'A B');
});

test('odd saved data does not stop the page', async () => {
  const record = { kind: 'file', title: 'X', artist: '', album: '', duration: 0, demo: null, key: '', artwork: null };
  const load = (tracks, state) => createLibrary({
    demos: DEMOS, storage: Object.assign(memoryStorage(), { load: async () => ({ tracks, state }) }),
  }).ready;
  assert.equal((await load(null, null)).tracks.length, 0);
  const library = await load(
    [{ ...record, id: '1', file: song('X.mp3'), addedAt: 2 }, { ...record, id: '2', file: null, addedAt: 1 }, { ...record, id: '3', kind: 'demo', demo: 'retired', addedAt: 1 }],
    { order: ['9', '2', '1', '1'], round: ['9'], current: '9', shuffle: true, repeat: 'sometimes' },
  );
  assert.deepEqual([library.tracks.length, library.current.id, library.repeat, library.shuffle, library.next()], [1, '1', 'off', true, null]);
  const broken = await createLibrary({ storage: Object.assign(memoryStorage(), { load: async () => { throw new Error('broken'); } }) }).ready;
  assert.equal((await broken.add([song('A.mp3')])).added.length, 1);
});

test('a demo added before the saved queue arrives stays', async () => {
  const storage = memoryStorage();
  const before = await reopened(storage);
  before.addDemo('tide');
  await before.add([song('A.mp3')]);
  await before.flush();
  const library = createLibrary({ demos: DEMOS, storage });
  const tide = library.addDemo('tide');
  await library.ready;
  assert.equal(titles(library), 'A Tide');
  assert.equal(library.current, tide);
});

// ---------- Folders ----------

test('names sort the way people number them', () => {
  const sorted = ['/b/1.mp3', '/a/10 x.mp3', '/a/9 x.mp3', '/a b/1.mp3', '/a/Song 2.mp3', '/a/Song.mp3', '/a/song 10.mp3', '/a/1/z.mp3'].sort(naturalCompare);
  assert.deepEqual(sorted, ['/a/1/z.mp3', '/a/9 x.mp3', '/a/10 x.mp3', '/a/Song.mp3', '/a/Song 2.mp3', '/a/song 10.mp3', '/a b/1.mp3', '/b/1.mp3']);
  assert.equal(naturalCompare('v1.9', 'v1.10') < 0, true);
  assert.equal(naturalCompare('a', 'a'), 0);
});

// A drop whose items stop answering once the handler has returned, like in a browser.
function drop(roots) {
  let isLive = true;
  const entryOf = (node, path) => {
    const fullPath = `${path}/${node.name}`;
    const base = { name: node.name, fullPath, isDirectory: Array.isArray(node.children), isFile: !node.children };
    if (!node.children) return { ...base, file: (resolve, reject) => node.isLocked ? reject(new Error('locked')) : resolve(song(node.name)) };
    return {
      ...base,
      createReader: () => {
        let at = 0;
        return {
          readEntries: (resolve, reject) => {
            if (node.isLocked) return reject(new Error('locked'));
            const batch = node.children.slice(at, at += 100).map(child => entryOf(child, fullPath));
            setTimeout(() => resolve(batch), 0);
          },
        };
      },
    };
  };
  const items = roots.map(root => ({
    kind: 'file',
    webkitGetAsEntry: () => isLive ? entryOf(root, '') : null,
    getAsFile: () => isLive ? song(root.name) : null,
  }));
  Promise.resolve().then(() => { isLive = false; });
  return { items: [{ kind: 'string' }, ...items], files: roots.map(root => song(root.name)) };
}

const file = (name, isLocked = false) => ({ name, isLocked });
const folder = (name, children, isLocked = false) => ({ name, children, isLocked });

test('dropped folders are read to the end, in natural order', async () => {
  const many = Array.from({ length: 250 }, (_, i) => file(`${250 - i}.mp3`));
  const files = await filesFromDrop(drop([
    file('z.mp3'), folder('Album', [folder('CD 10', [file('1 last.mp3')]), folder('CD 2', many), file('cover.jpg'), file('.hidden.mp3'), file('._1.mp3')]), file('notes.txt'),
  ]));
  const names = files.map(({ name }) => name);
  assert.equal(names.length, 253);
  assert.deepEqual([names[0], names[1], names[249]], ['1.mp3', '2.mp3', '250.mp3']);
  assert.deepEqual(names.slice(250), ['1 last.mp3', 'notes.txt', 'z.mp3']);
});

test('what cannot be opened in a folder is left out', async () => {
  const files = await filesFromDrop(drop([folder('A', [file('1.mp3'), file('2.mp3', true), folder('B', [file('3.mp3')], true), folder('C', [])])]));
  assert.deepEqual(files.map(({ name }) => name), ['1.mp3']);
});

test('a drop without entries falls back to its files', async () => {
  const [a, b] = [song('a.mp3'), song('b.mp3')];
  assert.deepEqual(await filesFromDrop({ files: [a, b] }), [a, b]);
  assert.deepEqual(await filesFromDrop({ items: [{ kind: 'file', getAsFile: () => a }], files: [a] }), [a]);
  assert.deepEqual(await filesFromDrop({}), []);
});
