import assert from 'node:assert/strict';
import { test } from 'node:test';
import { readTags, titleFromName } from '../../core/tags.js';

// ---------- Building files ----------

const latin = text => Uint8Array.from(text, letter => letter.charCodeAt(0));
const utf8 = text => new TextEncoder().encode(text);
const utf16 = (text, bigEndian = false) => Uint8Array.from([...Array(text.length * 2).keys()], i => {
  const unit = text.charCodeAt(i >> 1);
  return (i % 2 === 0) === bigEndian ? unit >> 8 : unit & 255;
});
const big = (value, size = 4) => Uint8Array.from({ length: size }, (_, i) => Math.floor(value / 256 ** (size - 1 - i)) & 255);
const little = (value, size = 4) => big(value, size).reverse();
const syncsafe = value => Uint8Array.from([value >> 21 & 127, value >> 14 & 127, value >> 7 & 127, value & 127]);

function join(...parts) {
  const arrays = parts.map(part => typeof part === 'string' ? latin(part) : typeof part === 'number' ? Uint8Array.of(part) : Uint8Array.from(part));
  const whole = new Uint8Array(arrays.reduce((size, part) => size + part.length, 0));
  let at = 0;
  for (const part of arrays) {
    whole.set(part, at);
    at += part.length;
  }
  return whole;
}

const noise = size => Uint8Array.from({ length: size }, (_, i) => i * 73 + (i >> 5) & 255);
const jpeg = (size = 40) => join([0xff, 0xd8, 0xff, 0xe0, 0, 16], 'JFIF', noise(size));
const png = (size = 40) => join([0x89], 'PNG\r\n\x1a\n', noise(size));
const AUDIO = join([0xff, 0xfb, 0x90, 0x64], new Uint8Array(400));

const id3 = (version, flags, body, padding = 20) => join('ID3', version, 0, flags, syncsafe(body.length + padding), body, new Uint8Array(padding));
const frame22 = (name, content) => join(name, big(content.length, 3), content);
const frame23 = (name, content, flags = 0) => join(name, big(content.length), 0, flags, content);
const frame24 = (name, content, flags = 0) => join(name, syncsafe(content.length), 0, flags, content);
const apic = (image, { mime = 'image/jpeg', kind = 3, encoding = 0, description = [0] } = {}) => join(encoding, mime, 0, kind, description, image);
const id3v1 = ({ title = '', artist = '', album = '', year = '', track = 0 }) => join(
  'TAG', ...[[title, 30], [artist, 30], [album, 30], [year, 4]].map(([text, size]) => join(text, new Uint8Array(size - text.length))),
  new Uint8Array(28), 0, track, 255,
);

const comments = entries => join(little(4), 'test', little(entries.length), ...entries.flatMap(entry => {
  const bytes = typeof entry === 'string' ? utf8(entry) : entry;
  return [little(bytes.length), bytes];
}));
const flacPicture = (image, kind = 3) => join(big(kind), big(10), 'image/jpeg', big(5), 'cover', new Uint8Array(16), big(image.length), image);
const flacBlock = (kind, content, last = false) => join(kind | (last ? 128 : 0), big(content.length, 3), content);
const flac = (...blocks) => join('fLaC', flacBlock(0, new Uint8Array(34)), ...blocks, flacBlock(1, new Uint8Array(8), true), AUDIO);
const base64 = bytes => Buffer.from(bytes).toString('base64');

// Split a packet over pages with at most `segments` lacing values each.
function oggPages(serial, packets, { segments = 255, first = false } = {}) {
  const lacing = packets.flatMap(packet => [...Array(Math.floor(packet.length / 255)).fill(255), packet.length % 255]);
  const content = join(...packets);
  const pages = [];
  let at = 0;
  for (let from = 0; from < lacing.length; from += segments) {
    const part = lacing.slice(from, from + segments);
    const size = part.reduce((sum, length) => sum + length, 0);
    const flags = (from ? 1 : 0) | (first && !from ? 2 : 0);
    pages.push(join('OggS', 0, flags, new Uint8Array(8), little(serial), little(0), little(0), part.length, part, content.subarray(at, at + size)));
    at += size;
  }
  return pages;
}

const atom = (name, ...content) => {
  const body = join(...content);
  return join(big(body.length + 8), name, body);
};
const mp4Text = (name, text) => atom(name, atom('data', big(1), big(0), utf8(text)));
const mp4Items = (...items) => atom('moov', atom('mvhd', new Uint8Array(100)), atom('udta', atom('meta', big(0), atom('hdlr', new Uint8Array(25)), atom('ilst', ...items))));

const chunk = (name, content) => join(name, little(content.length), content, content.length % 2 ? 0 : []);
const wav = (...chunks) => {
  const body = join('WAVE', chunk('fmt ', new Uint8Array(16)), ...chunks);
  return join('RIFF', little(body.length), body);
};
const bigChunk = (name, content) => join(name, big(content.length), content, content.length % 2 ? 0 : []);
const aiff = (...chunks) => {
  const body = join('AIFF', bigChunk('COMM', new Uint8Array(18)), ...chunks);
  return join('FORM', big(body.length), body);
};

// A blob of any size that is zero outside the given parts, and counts what is read from it.
class Sparse {
  read = 0;
  reads = 0;

  constructor(size, parts) {
    this.size = size;
    this.parts = parts;
  }

  slice(from, to) {
    return {
      arrayBuffer: async () => {
        this.reads++;
        this.read += to - from;
        const out = new Uint8Array(to - from);
        for (const [at, bytes] of this.parts) {
          for (let i = Math.max(0, from - at); i < bytes.length && at + i < to; i++) out[at + i - from] = bytes[i];
        }
        return out.buffer;
      },
    };
  }
}

const NOTHING = { title: '', artist: '', album: '', year: '', track: '', picture: null };
const read = (...parts) => readTags(new Blob([join(...parts)]));

// ---------- ID3 ----------

test('ID3v2.2', async () => {
  const image = png();
  const tags = await read(id3(2, 0, join(
    frame22('TT2', latin('\0Song\0')), frame22('TP1', latin('\0Artist')), frame22('TAL', latin('\0Album')),
    frame22('TYE', latin('\x001998')), frame22('TRK', latin('\x0007/12')),
    frame22('PIC', join(0, 'PNG', 3, 'front', 0, image)),
  )), AUDIO);
  assert.deepEqual(tags, { title: 'Song', artist: 'Artist', album: 'Album', year: '1998', track: '7', picture: { mime: 'image/png', bytes: image } });
});

test('ID3v2.3 with UTF-16 text in both byte orders', async () => {
  const image = jpeg(5000);
  const tags = await read(id3(3, 0, join(
    frame23('TIT2', join(1, 0xff, 0xfe, utf16('Дорога 旅 🎧'), 0, 0)), frame23('TPE1', join(1, 0xfe, 0xff, utf16('Björk', true))),
    frame23('TALB', join(1, utf16('No mark'))), frame23('TYER', latin('\x002004')), frame23('TDAT', latin('\x000105')),
    frame23('APIC', apic(image, { encoding: 1, description: join(0xff, 0xfe, utf16('Cover'), 0, 0) })),
  )), AUDIO);
  assert.deepEqual(tags, { title: 'Дорога 旅 🎧', artist: 'Björk', album: 'No mark', year: '2004', track: '', picture: { mime: 'image/jpeg', bytes: image } });
});

test('ID3v2.4 with all four text encodings', async () => {
  const body = join(
    frame24('TIT2', join(3, utf8('Señorita 日本'))), frame24('TPE1', join(0, latin('Beyonc\xe9'))),
    frame24('TALB', join(2, utf16('Größe', true), 0, 0)), frame24('TRCK', join(1, 0xff, 0xfe, utf16('3/9'))), frame24('TDRC', join(3, '2013-12-13')),
  );
  assert.deepEqual(await read(id3(4, 0, body), AUDIO), { title: 'Señorita 日本', artist: 'Beyoncé', album: 'Größe', year: '2013', track: '3', picture: null });
});

test('UTF-8 in a field that claims to be Latin-1', async () => {
  assert.equal((await read(id3(3, 0, frame23('TIT2', join(0, utf8('ਪੰਜਾਬੀ गीत')))), AUDIO)).title, 'ਪੰਜਾਬੀ गीत');
});

test('several values in one text, each once', async () => {
  const tags = await read(id3(4, 0, join(
    frame24('TPE1', join(3, 'One\0Two\0One\0')), frame24('TIT2', join(3, 'Main\0Other')), frame24('TPE2', join(3, 'Band')),
  )), AUDIO);
  assert.equal(tags.artist, 'One, Two');
  assert.equal(tags.title, 'Main');
  assert.equal((await read(id3(3, 0, frame23('TPE1', join(0, 'AC/DC'))), AUDIO)).artist, 'AC/DC');
});

test('the album artist and the original year stand in when the better frame is missing', async () => {
  const tags = await read(id3(4, 0, join(frame24('TPE2', join(3, 'Band')), frame24('TDOR', join(3, '1971')))), AUDIO);
  assert.equal(tags.artist, 'Band');
  assert.equal(tags.year, '1971');
});

test('unsynchronised ID3v2.3 tag', async () => {
  const image = join([0xff, 0xd8, 0xff, 0xe0], noise(300), [0xff, 0, 0xff, 0, 0, 0xff, 0xf0, 1]);
  const body = join(frame23('APIC', apic(image)), frame23('TIT2', join(1, 0xff, 0xfe, utf16('After the picture'))));
  const scrambled = Uint8Array.from([...body].flatMap((byte, i) => byte === 0xff && (body[i + 1] === 0 || body[i + 1] >= 0xe0) ? [byte, 0] : [byte]));
  const tags = await read(id3(3, 0x80, scrambled), AUDIO);
  assert.equal(tags.title, 'After the picture');
  assert.deepEqual(tags.picture.bytes, image);
});

test('unsynchronised ID3v2.4 frames with a data length', async () => {
  const image = join([0xff, 0xd8, 0xff, 0xe0], noise(300));
  const content = apic(image);
  const scrambled = Uint8Array.from([...content].flatMap((byte, i) => byte === 0xff && (!content[i + 1] || content[i + 1] >= 0xe0) ? [byte, 0] : [byte]));
  const tags = await read(id3(4, 0x80, join(
    frame24('APIC', join(syncsafe(content.length), scrambled), 0x03), frame24('TIT2', join(3, 'Still here')),
  )), AUDIO);
  assert.equal(tags.title, 'Still here');
  assert.deepEqual(tags.picture.bytes, image);
});

test('a tag that says it is unsynchronised but is not', async () => {
  const image = join([0xff, 0xd8, 0xff, 0xe0], [0xff, 0, 0xff, 0], noise(100));
  for (const [version, frame] of [[3, frame23], [4, frame24]]) {
    assert.deepEqual((await read(id3(version, 0x80, frame('APIC', apic(image))), AUDIO)).picture.bytes, image);
  }
});

test('extended headers', async () => {
  const old = join(big(6), 0, 0, big(0), frame23('TIT2', join(0, 'Three')));
  assert.equal((await read(id3(3, 0x40, old), AUDIO)).title, 'Three');
  const newer = join(syncsafe(6), 1, 0, frame24('TIT2', join(3, 'Four')));
  assert.equal((await read(id3(4, 0x40, newer), AUDIO)).title, 'Four');
  assert.equal((await read(id3(4, 0x40, frame24('TIT2', join(3, 'Flag only'))), AUDIO)).title, 'Flag only');
});

test('frame sizes written in the wrong notation', async () => {
  const image = jpeg(700);
  const itunes = join(frame23('APIC', apic(image)), frame23('TIT2', join(3, 'After')));
  const first = await read(id3(4, 0, itunes), AUDIO);
  assert.equal(first.title, 'After');
  assert.deepEqual(first.picture.bytes, image);
  const second = await read(id3(3, 0, join(frame24('APIC', apic(image)), frame24('TIT2', join(3, 'After')))), AUDIO);
  assert.equal(second.title, 'After');
  assert.deepEqual(second.picture.bytes, image);
});

test('ID3v2.2 names inside a later version', async () => {
  assert.equal((await read(id3(3, 0, join(frame23('TT2\0', join(0, 'Padded')), frame23('TP1 ', join(0, 'Too')))), AUDIO)).title, 'Padded');
});

test('frames with group, encryption and compression flags', async () => {
  const grouped = await read(id3(3, 0, frame23('TIT2', join(7, 0, 'Grouped'), 0x20)), AUDIO);
  assert.equal(grouped.title, 'Grouped');
  const sealed = await read(id3(4, 0, join(frame24('TIT2', join(1, 2, 3, 4, 5), 0x04), frame24('TALB', join(3, 'Open')))), AUDIO);
  assert.deepEqual([sealed.title, sealed.album], ['', 'Open']);
});

test('the front cover beats other pictures and icons', async () => {
  const [icon, back, front] = [png(10), jpeg(20), jpeg(30)];
  const pictures = [apic(icon, { kind: 1 }), apic(back, { kind: 4 }), apic(front)].map(content => frame23('APIC', content));
  assert.deepEqual((await read(id3(3, 0, join(...pictures)), AUDIO)).picture.bytes, front);
  assert.deepEqual((await read(id3(3, 0, join(...pictures.slice(0, 2))), AUDIO)).picture.bytes, back);
  assert.deepEqual((await read(id3(3, 0, pictures[0]), AUDIO)).picture.bytes, icon);
});

test('picture types come from the bytes, and what is no picture is left out', async () => {
  const picture = async (...content) => (await read(id3(3, 0, frame23('APIC', join(...content))), AUDIO)).picture;
  assert.equal((await picture(apic(png(), { mime: 'image/jpg' }))).mime, 'image/png');
  assert.equal((await picture(apic(join('GIF89a', noise(20)), { mime: '' }))).mime, 'image/gif');
  assert.equal((await picture(apic(join('RIFF', little(30), 'WEBPVP8 ', noise(20))))).mime, 'image/webp');
  assert.equal((await picture(apic(join('BM', noise(60))))).mime, 'image/bmp');
  assert.equal(await picture(apic(latin('https://example.com/cover.jpg'), { mime: '-->' })), null);
  assert.equal(await picture(apic(latin('<svg xmlns="http://www.w3.org/2000/svg"/>'), { mime: 'image/svg+xml' })), null);
  // A UTF-16 description that ends with a single zero.
  const image = join([0xff, 0xd8, 0xff, 0xe0, 0, 16], 'JFIF', [1, 1, 1, 0, 0], noise(50));
  assert.deepEqual((await picture(apic(image, { encoding: 1 }))).bytes, image);
});

test('ID3v1 on its own and filling the gaps of ID3v2', async () => {
  const old = id3v1({ title: 'Old title', artist: 'Old artist', album: 'Old album', year: '1995', track: 9 });
  assert.deepEqual(await read(AUDIO, old), { title: 'Old title', artist: 'Old artist', album: 'Old album', year: '1995', track: '9', picture: null });
  const both = await read(id3(3, 0, frame23('TIT2', join(0, 'New title'))), AUDIO, old);
  assert.deepEqual([both.title, both.artist, both.track], ['New title', 'Old artist', '9']);
});

test('text is one clean line of a sensible length', async () => {
  const tags = await read(id3(4, 0, join(
    frame24('TIT2', join(3, '  Two\r\n\tlines \x07 ')), frame24('TALB', join(3, 'x'.repeat(9000))), frame24('TRCK', join(3, 'A1')), frame24('TPE1', join(3, '   ')),
  )), AUDIO);
  assert.equal(tags.title, 'Two lines');
  assert.equal(tags.album.length, 500);
  assert.equal(tags.track, 'A1');
  assert.equal(tags.artist, '');
});

// ---------- FLAC and Ogg ----------

test('FLAC comments and picture', async () => {
  const image = jpeg(90000);
  const tags = await read(flac(
    flacBlock(4, comments(['title=Lower case key', 'ARTIST=First', 'Artist=Second', 'ALBUM=Größe=Größe', 'DATE=2019-05-04', 'TRACKNUMBER=02'])),
    flacBlock(6, flacPicture(png(), 1)), flacBlock(6, flacPicture(image)),
  ));
  assert.deepEqual(tags, { title: 'Lower case key', artist: 'First, Second', album: 'Größe=Größe', year: '2019', track: '2', picture: { mime: 'image/jpeg', bytes: image } });
});

test('FLAC behind an ID3 tag trusts its own comments', async () => {
  const tags = await read(id3(3, 0, join(frame23('TIT2', join(0, 'From ID3')), frame23('TALB', join(0, 'Only in ID3')))), flac(flacBlock(4, comments(['TITLE=From FLAC']))));
  assert.deepEqual([tags.title, tags.album], ['From FLAC', 'Only in ID3']);
});

test('Ogg Vorbis with a cover that spans pages, next to another stream', async () => {
  const image = jpeg(200000);
  const comment = join('\x03vorbis', comments(['TITLE=Spanning', 'ARTIST=Pages', `METADATA_BLOCK_PICTURE=${base64(flacPicture(image))}`, 'ALBUM=After the cover']), 1);
  const video = oggPages(5, [join('\x80theora', noise(40))], { first: true });
  const other = oggPages(5, [noise(600)]);
  const pages = oggPages(9, [comment, noise(900)]);
  assert.ok(pages.length > 3);
  const tags = await read(...video, ...oggPages(9, [join('\x01vorbis', new Uint8Array(23))], { first: true }), pages[0], ...other, ...pages.slice(1), AUDIO);
  assert.deepEqual(tags, { title: 'Spanning', artist: 'Pages', album: 'After the cover', year: '', track: '', picture: { mime: 'image/jpeg', bytes: image } });
});

test('Opus on small pages, with a packet that ends on a full segment', async () => {
  const image = png(3000);
  const list = [`METADATA_BLOCK_PICTURE=${base64(flacPicture(image))}`, 'TITLE=Opus', 'YEAR=2020', 'COMMENT='];
  const size = join('OpusTags', comments(list)).length;
  list[3] += 'x'.repeat((255 - size % 255) % 255);
  const packet = join('OpusTags', comments(list));
  assert.equal(packet.length % 255, 0);
  const tags = await read(...oggPages(1, [join('OpusHead', new Uint8Array(11))], { first: true }), ...oggPages(1, [packet], { segments: 3 }), ...oggPages(1, [noise(100)]));
  assert.deepEqual([tags.title, tags.year], ['Opus', '2020']);
  assert.deepEqual(tags.picture.bytes, image);
});

test('FLAC inside Ogg, and a bare cover in COVERART', async () => {
  const image = jpeg(300);
  const head = join('\x7fFLAC', 1, 0, 0, 2, 'fLaC', flacBlock(0, new Uint8Array(34)));
  const tags = await read(...oggPages(3, [head], { first: true }), ...oggPages(3, [flacBlock(4, comments(['TITLE=Boxed'])), flacBlock(6, flacPicture(image), true)]), ...oggPages(3, [noise(50)]));
  assert.equal(tags.title, 'Boxed');
  assert.deepEqual(tags.picture.bytes, image);
  const old = await read(...oggPages(3, [join('\x01vorbis', new Uint8Array(23))], { first: true }), ...oggPages(3, [join('\x03vorbis', comments([`COVERART=${base64(image)}`]), 1)]));
  assert.deepEqual(old.picture.bytes, image);
});

// ---------- MP4 ----------

test('M4A with its tags at either end', async () => {
  const image = png(2000);
  const items = mp4Items(
    mp4Text('\xa9nam', 'Título'), atom('\xa9ART', atom('data', big(1), big(0), utf8('One')), atom('data', big(1), big(0), utf8('Two'))),
    atom('\xa9alb', atom('data', big(2), big(0), utf16('Wide', true))), mp4Text('\xa9day', '2011-01-02T00:00:00Z'), mp4Text('aART', 'Band'),
    atom('trkn', atom('data', big(0), big(0), [0, 0, 0, 4, 0, 11, 0, 0])), atom('covr', atom('data', big(13), big(0), image), atom('data', big(13), big(0), jpeg())),
  );
  const expected = { title: 'Título', artist: 'One, Two', album: 'Wide', year: '2011', track: '4', picture: { mime: 'image/png', bytes: image } };
  const type = atom('ftyp', 'M4A ', big(0));
  assert.deepEqual(await read(type, items, atom('mdat', noise(5000))), expected);
  assert.deepEqual(await read(type, atom('mdat', noise(50000)), items), expected);
  assert.deepEqual(await read(type, join(big(1), 'mdat', big(5016, 8), noise(5000)), items), expected);
});

test('MP4 metadata in the QuickTime layout, and no track number when it is zero', async () => {
  const list = atom('ilst', mp4Text('\xa9nam', 'Plain meta'), atom('trkn', atom('data', big(0), big(0), new Uint8Array(8))));
  const tags = await read(atom('ftyp', 'qt  ', big(0)), atom('moov', atom('meta', atom('hdlr', new Uint8Array(25)), list)));
  assert.deepEqual([tags.title, tags.track], ['Plain meta', '']);
});

// ---------- WAV and AIFF ----------

const info = join('INFO', chunk('INAM', latin('Odd\0\0')), chunk('IART', latin('Artist\0')), chunk('IPRD', utf8('Älbum\0')), chunk('ICRD', latin('2001')), chunk('IPRT', latin('5\0')));

test('WAV texts behind the audio, and an ID3 chunk that knows better', async () => {
  const expected = { title: 'Odd', artist: 'Artist', album: 'Älbum', year: '2001', track: '5', picture: null };
  assert.deepEqual(await read(wav(chunk('data', new Uint8Array(4001)), chunk('LIST', info))), expected);
  const image = jpeg();
  const embedded = chunk('id3 ', id3(3, 0, join(frame23('TIT2', join(0, 'From ID3')), frame23('APIC', apic(image)))));
  for (const order of [[embedded, chunk('LIST', info)], [chunk('LIST', info), embedded]]) {
    assert.deepEqual(await read(wav(chunk('data', new Uint8Array(400)), ...order)), { ...expected, title: 'From ID3', picture: { mime: 'image/jpeg', bytes: image } });
  }
});

test('RF64 with its audio length in ds64', async () => {
  const sizes = join(little(0, 8), little(4000, 8), little(0, 8), little(0));
  const tags = await read('RF64', little(0xffffffff), 'WAVE', chunk('ds64', sizes), chunk('fmt ', new Uint8Array(16)), 'data', little(0xffffffff), new Uint8Array(4000), chunk('LIST', info));
  assert.equal(tags.title, 'Odd');
});

test('AIFF with an ID3 chunk and with its own texts', async () => {
  const name = bigChunk('NAME', latin('Own name'));
  const embedded = bigChunk('ID3 ', id3(4, 0, frame24('TIT2', join(3, 'From ID3'))));
  assert.equal((await read(aiff(bigChunk('SSND', noise(301)), name))).title, 'Own name');
  assert.equal((await read(aiff(name, bigChunk('AUTH', latin('Author')), bigChunk('SSND', noise(301)), embedded))).title, 'From ID3');
});

// ---------- Large, broken and hostile files ----------

test('a 500 MB file is not read through', async () => {
  const size = 500e6;
  const items = mp4Items(mp4Text('\xa9nam', 'At the end'));
  const type = atom('ftyp', 'M4A ', big(0));
  const m4a = new Sparse(size, [[0, join(type, big(size - type.length - items.length), 'mdat')], [size - items.length, items]]);
  assert.equal((await readTags(m4a)).title, 'At the end');
  const list = chunk('LIST', info);
  const wave = new Sparse(size, [[0, join('RIFF', little(size - 8), 'WAVE', chunk('fmt ', new Uint8Array(16)), 'data', little(size - 44 - list.length))], [size - list.length, list]]);
  assert.equal((await readTags(wave)).title, 'Odd');
  const mp3 = new Sparse(size, [[0, id3(3, 0, frame23('TIT2', join(0, 'In front')))]]);
  assert.equal((await readTags(mp3)).title, 'In front');
  for (const { read, reads } of [m4a, wave, mp3]) {
    assert.ok(read < 300e3, `${read} bytes`);
    assert.ok(reads < 12, `${reads} reads`);
  }
});

test('huge declared sizes neither hang nor fill the memory', { timeout: 20000 }, async () => {
  const size = 500e6;
  const most = 0x0fffffff;
  const flags = [0, 0x80, 0x40, 0xc0];
  const hostile = {
    ...Object.fromEntries([2, 3, 4].flatMap(version => flags.map(flag => [`ID3v2.${version} flags ${flag}`, join('ID3', version, 0, flag, syncsafe(most), 'APIC', big(0x7fffffff), 0, 0, apic(jpeg()))]))),
    'empty ID3 frames': join('ID3', 3, 0, 0, syncsafe(most), ...Array(9000).fill(frame23('TXXX', []))),
    'FLAC picture': join('fLaC', 6, big(0xffffff, 3), big(3), big(0xffffffff), 'image/jpeg', big(0xffffffff)),
    'FLAC comments': join('fLaC', 4, big(0xffffff, 3), little(0xffffffff), 'x', little(0xffffffff)),
    'FLAC comment count': join('fLaC', 4, big(0xffffff, 3), little(0), little(0xffffffff)),
    'Ogg without an end': join(...oggPages(1, [join('OpusHead', new Uint8Array(11))], { first: true }), ...oggPages(1, [join('OpusTags', little(0xffffffff), noise(70000))])),
    'MP4 atom': join(atom('ftyp', 'M4A '), big(0x7fffffff), 'moov', big(0x7ffffff0), 'udta', big(0x7fffff00), 'meta', big(0), big(0x7ffffe00), 'ilst', big(0x7ffffd00), 'covr', big(0x7ffffc00), 'data'),
    'MP4 64-bit atom': join(atom('ftyp', 'M4A '), big(1), 'mdat', new Uint8Array(8).fill(255)),
    'WAV chunk': join('RIFF', little(0xffffffff), 'WAVE', 'LIST', little(0xffffffff), 'INFO', 'INAM', little(0xffffffff), 'x'),
    'AIFF chunk': join('FORM', big(0xffffffff), 'AIFF', 'ID3 ', big(0xffffffff), 'ID3', 3, 0, 0, syncsafe(most), 'TIT2', big(0xffffffff)),
  };
  for (const [name, start] of Object.entries(hostile)) {
    const blob = new Sparse(size, [[0, start]]);
    const tags = await readTags(blob);
    assert.deepEqual(Object.keys(tags), Object.keys(NOTHING), name);
    assert.ok(blob.read < 80e6, `${name} read ${blob.read} bytes`);
    assert.ok(blob.reads < 9000, `${name} took ${blob.reads} reads`);
  }
});

test('what is no audio file gives empty tags', async () => {
  for (const input of [undefined, null, {}, 'text', new Blob([]), new Blob(['ID3']), new Blob(['plain text that is long enough to look at'])]) {
    assert.deepEqual(await readTags(input), NOTHING);
  }
  const unreadable = { size: 1000, slice: () => ({ arrayBuffer: async () => { throw new Error('gone'); } }) };
  assert.deepEqual(await readTags(unreadable), NOTHING);
});

test('texts found before a read fails are kept', async () => {
  const start = join('ID3', 3, 0, 0, syncsafe(200000), frame23('TIT2', join(0, 'Early')), frame23('PRIV', new Uint8Array(100000)));
  const blob = new Sparse(400000, [[0, start]]);
  const slice = blob.slice.bind(blob);
  blob.slice = (from, to) => from > 50000 ? { arrayBuffer: async () => { throw new Error('gone'); } } : slice(from, to);
  assert.equal((await readTags(blob)).title, 'Early');
});

test('cut off and damaged files never throw', { timeout: 60000 }, async () => {
  const image = jpeg(60);
  const files = [
    join(id3(2, 0, join(frame22('TT2', latin('\0Song')), frame22('PIC', join(0, 'JPG', 3, 0, image)))), AUDIO.subarray(0, 40)),
    join(id3(3, 0x40, join(big(6), 0, 0, big(0), frame23('TIT2', join(1, 0xff, 0xfe, utf16('Song'))), frame23('APIC', apic(image)))), AUDIO.subarray(0, 40)),
    join(id3(4, 0x80, join(frame24('TIT2', join(3, 'Song')), frame24('APIC', apic(image), 2))), id3v1({ title: 'Old' })),
    flac(flacBlock(4, comments(['TITLE=Song'])), flacBlock(6, flacPicture(image))),
    join(...oggPages(1, [join('\x01vorbis', new Uint8Array(23))], { first: true }), ...oggPages(1, [join('\x03vorbis', comments(['TITLE=Song', `METADATA_BLOCK_PICTURE=${base64(flacPicture(image))}`]), 1)], { segments: 1 })),
    join(atom('ftyp', 'M4A '), mp4Items(mp4Text('\xa9nam', 'Song'), atom('covr', atom('data', big(13), big(0), image)))),
    wav(chunk('LIST', info), chunk('id3 ', id3(3, 0, frame23('TIT2', join(0, 'Song'))))),
    aiff(bigChunk('ID3 ', id3(3, 0, frame23('TIT2', join(0, 'Song')))), bigChunk('NAME', latin('Own'))),
  ];
  let seed = 7;
  const random = limit => {
    seed = Math.imul(seed ^ seed >>> 15, 2246822519) + 1 | 0;
    return (seed >>> 0) % limit;
  };
  for (const file of files) {
    assert.match((await read(file)).title, /^(?:Song|Odd)$/u);
    const check = async bytes => {
      const tags = await readTags(new Blob([bytes]));
      for (const field of ['title', 'artist', 'album', 'year', 'track']) assert.equal(typeof tags[field], 'string');
      assert.ok(tags.picture === null || tags.picture.bytes instanceof Uint8Array && tags.picture.mime.startsWith('image/'));
    };
    for (let size = 0; size < file.length; size++) await check(file.subarray(0, size));
    for (let round = 0; round < 600; round++) {
      const damaged = file.slice();
      for (let i = 0; i <= random(6); i++) damaged[random(damaged.length)] = random(4) ? random(256) : 255;
      await check(damaged);
    }
  }
});

test('a picture that is cut off is left out', async () => {
  const file = id3(3, 0, join(frame23('TIT2', join(0, 'Song')), frame23('APIC', apic(jpeg(3000)))));
  const tags = await readTags(new Blob([file.subarray(0, 2000)]));
  assert.deepEqual(tags, { ...NOTHING, title: 'Song' });
});

// ---------- File names ----------

test('titles and artists from file names', () => {
  const names = {
    '01 - Artist - Song (Official Video).mp3': ['Song', 'Artist'],
    'Artist – Song.flac': ['Song', 'Artist'],
    'Artist — Song.flac': ['Song', 'Artist'],
    'my_song_final.wav': ['My song final', ''],
    'my-song.wav': ['My song', ''],
    'Artist_-_Song_Name.mp3': ['Song Name', 'Artist'],
    '01-daft_punk-one_more_time.mp3': ['One more time', 'Daft punk'],
    '12. Song.mp3': ['Song', ''],
    '12.Song.mp3': ['Song', ''],
    '(03) Song.mp3': ['Song', ''],
    '03 Song.mp3': ['Song', ''],
    '1-07 Song.m4a': ['Song', ''],
    '99 Problems.mp3': ['99 Problems', ''],
    '50 Cent - In Da Club.mp3': ['In Da Club', '50 Cent'],
    '1979 - Song.mp3': ['Song', '1979'],
    '3.5 Seconds.mp3': ['3.5 Seconds', ''],
    '007 Theme.mp3': ['007 Theme', ''],
    'Jay-Z - Song.mp3': ['Song', 'Jay-Z'],
    'Jay-Z.mp3': ['Jay-Z', ''],
    'Artist - Album - 05 - Song.mp3': ['Song', 'Artist'],
    'Artist - Album - 05 Song.mp3': ['Song', 'Artist'],
    'Artist - Song - Live.mp3': ['Song - Live', 'Artist'],
    'Artist - 99.mp3': ['99', 'Artist'],
    'Artist - Song [Official Music Video] [4K].mp4': ['Song', 'Artist'],
    'Artist - Song (Lyric Video) (320 kbps).mp3': ['Song', 'Artist'],
    'Artist - Song (Someone Remix) [HQ].mp3': ['Song (Someone Remix)', 'Artist'],
    'Artist - Song (Live) (feat. Other).mp3': ['Song (Live) (feat. Other)', 'Artist'],
    'Artist - Song [dQw4w9WgXcQ].opus': ['Song', 'Artist'],
    'Song [Anniversary].mp3': ['Song [Anniversary]', ''],
    'Song (1).mp3': ['Song', ''],
    'Song - Copy.mp3': ['Song', ''],
    'Folder/Sub/02 Song.mp3': ['Song', ''],
    'My%20Song%21.mp3': ['My Song!', ''],
    '100% Pure.mp3': ['100% Pure', ''],
    'Mr. Blue Sky': ['Mr. Blue Sky', ''],
    'Cafe\u0301.mp3': ['Café', ''],
    'ਪੰਜਾਬੀ - ਗੀਤ.mp3': ['ਗੀਤ', 'ਪੰਜਾਬੀ'],
    '01.mp3': ['01', ''],
    '(Official Video).mp3': ['(Official Video)', ''],
    '.mp3': ['Untitled', ''],
    '': ['Untitled', ''],
  };
  for (const [name, [title, artist]] of Object.entries(names)) assert.deepEqual(titleFromName(name), { title, artist }, name);
  assert.deepEqual(titleFromName(undefined), { title: 'Untitled', artist: '' });
});
