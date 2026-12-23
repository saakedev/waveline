// Titles, artists and cover art read straight from audio files: ID3 (MP3, AAC, WAV, AIFF),
// Vorbis comments (FLAC, Ogg), MP4 atoms and RIFF INFO.
// Files can be hundreds of megabytes and a stranger can have made them, so everything is read
// in small slices, every declared length is clamped to what the file holds, and every loop ends.
const KB = 1024;
const MB = 1024 * KB;
const READ_AHEAD = 32 * KB;
const MAX_READ_AHEAD = MB;
const MAX_TEXT = 64 * KB;
const MAX_PICTURE = 24 * MB;
// A scrambled ID3 tag and an Ogg comment packet have to be held whole. Base64 art adds a third.
const MAX_WHOLE = 36 * MB;
const MAX_FRAMES = 2000;
const MAX_PAGES = 20000;
const MAX_VALUES = 32;
const MAX_LETTERS = 500;

export const AUDIO_NAME = /\.(?:mp3|mp2|mpga|wav|wave|flac|ogg|oga|opus|m4a|m4b|mp4|m4v|mov|aac|aif|aiff|aifc|webm|weba|mka|caf)$/iu;

// ---------- Bytes ----------

const EMPTY = new Uint8Array(0);
const u16be = (bytes, at) => bytes[at] << 8 | bytes[at + 1];
const u24be = (bytes, at) => bytes[at] << 16 | bytes[at + 1] << 8 | bytes[at + 2];
const u32be = (bytes, at) => (bytes[at] << 24 | bytes[at + 1] << 16 | bytes[at + 2] << 8 | bytes[at + 3]) >>> 0;
const u32le = (bytes, at) => (bytes[at + 3] << 24 | bytes[at + 2] << 16 | bytes[at + 1] << 8 | bytes[at]) >>> 0;
const u64 = (high, low) => high * 2 ** 32 + low;
// ID3 sizes keep the top bit of each byte clear.
const isSyncsafe = (bytes, at) => !((bytes[at] | bytes[at + 1] | bytes[at + 2] | bytes[at + 3]) & 0x80);
const syncsafe = (bytes, at) => bytes[at] << 21 | bytes[at + 1] << 14 | bytes[at + 2] << 7 | bytes[at + 3];

function letters(bytes, from = 0, to = bytes.length) {
  return String.fromCharCode(...bytes.subarray(from, to));
}

function joinBytes(parts) {
  const whole = new Uint8Array(parts.reduce((size, part) => size + part.length, 0));
  let at = 0;
  for (const part of parts) {
    whole.set(part, at);
    at += part.length;
  }
  return whole;
}

// Reads byte ranges of a blob and keeps the last one, so walking small headers costs few reads.
class Source {
  #blob;
  #held = EMPTY;
  #heldAt = 0;
  #ahead = READ_AHEAD / 2;

  constructor(blob) {
    this.#blob = blob;
    this.size = blob.size;
  }

  // Up to `count` bytes at `at`: fewer at the end of the file, none outside it.
  async read(at, count) {
    const end = Math.min(this.size, at + count);
    if (!(at >= 0 && at < end)) return EMPTY;
    const heldEnd = this.#heldAt + this.#held.length;
    if (at < this.#heldAt || end > heldEnd) {
      const readingOn = at >= this.#heldAt && at <= heldEnd;
      this.#ahead = readingOn ? Math.min(this.#ahead * 2, MAX_READ_AHEAD) : READ_AHEAD;
      const slice = this.#blob.slice(at, Math.min(this.size, Math.max(end, at + this.#ahead)));
      this.#held = new Uint8Array(await slice.arrayBuffer());
      this.#heldAt = at;
    }
    return this.#held.subarray(at - this.#heldAt, end - this.#heldAt);
  }
}

// A part of a source that reads like a source of its own and cannot be read past its end.
function section(source, start, length) {
  const size = Math.max(0, Math.min(length, source.size - start));
  return { size, read: async (at, count) => at < 0 ? EMPTY : source.read(start + at, Math.min(count, size - at)) };
}

function inMemory(bytes) {
  return { size: bytes.length, read: async (at, count) => bytes.subarray(at, at + Math.max(0, count)) };
}

// ---------- Text ----------

const decode = (encoding, bytes) => new TextDecoder(encoding).decode(bytes);

// Many taggers write UTF-8 or the Windows alphabet whatever the format asks for.
// Accented Windows text is practically never valid UTF-8, so UTF-8 gets the first try.
function decodeBytes(bytes) {
  try {
    return new TextDecoder('utf-8', { fatal: true }).decode(bytes);
  } catch {
    return decode('windows-1252', bytes);
  }
}

function decodeUtf16(bytes, bigEndian) {
  const even = bytes.subarray(0, bytes.length & ~1);
  const mark = u16be(even, 0);
  if (mark === 0xfeff) return decode('utf-16be', even);
  if (mark === 0xfffe) return decode('utf-16le', even);
  return decode(bigEndian ? 'utf-16be' : 'utf-16le', even);
}

// An ID3 text: one byte names the encoding, and a zero character separates several values.
function decodeId3Text(bytes) {
  const encoding = bytes[0];
  const text = bytes.subarray(1);
  if (encoding === 1 || encoding === 2) return decodeUtf16(text, encoding === 2).split('\0');
  return decodeBytes(encoding > 3 ? bytes : text).split('\0');
}

function clean(text) {
  const line = text.replace(/[\s\u0000-\u001f\u007f-\u009f]+/gu, ' ').trim();
  return line.length > MAX_LETTERS ? [...line].slice(0, MAX_LETTERS).join('') : line;
}

const TIDY = {
  year: text => text.match(/\d{4}/u)?.[0] ?? '',
  // `03/12` is track 3 of 12. Vinyl sides such as `A1` stay as they are.
  track: text => text.replace(/^0*(\d{1,4})(?!\d).*$/u, '$1').replace(/^0+$/u, ''),
};

const BASE64 = new Uint8Array(256).fill(255);
[...'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/'].forEach((letter, value) => {
  BASE64[letter.charCodeAt(0)] = value;
});

function decodeBase64(text) {
  const out = new Uint8Array(Math.ceil(text.length * 3 / 4));
  let size = 0;
  let bits = 0;
  let held = 0;
  for (let i = 0; i < text.length; i++) {
    const value = BASE64[text[i]];
    if (value === 255) continue;
    bits = bits << 6 | value;
    held += 6;
    if (held < 8) continue;
    held -= 8;
    out[size++] = bits >> held & 255;
  }
  return out.subarray(0, size);
}

// ---------- Pictures ----------

// The bytes say what an image is; the type written in the tag is often wrong.
function imageType(bytes, at = 0) {
  const start = letters(bytes, at, at + 12);
  if (start.startsWith('\xff\xd8\xff')) return 'image/jpeg';
  if (start.startsWith('\x89PNG')) return 'image/png';
  if (/^GIF8[79]a/u.test(start)) return 'image/gif';
  if (/^RIFF.{4}WEBP/su.test(start)) return 'image/webp';
  if (/^.{4}ftypavi[fs]/su.test(start)) return 'image/avif';
  return '';
}

function findImage(bytes) {
  if (!bytes?.length || bytes.length > MAX_PICTURE) return null;
  // Only trusted at the very start: two letters are too weak a sign to search for.
  if (letters(bytes, 0, 2) === 'BM') return { mime: 'image/bmp', bytes: bytes.slice() };
  // Descriptions with a wrong terminator leave a few stray bytes in front of the image.
  for (let at = 0; at < Math.min(bytes.length, 512); at++) {
    const mime = imageType(bytes, at);
    if (mime) return { mime, bytes: bytes.slice(at) };
  }
  return null;
}

// The FLAC picture layout, which Ogg comments carry as base64.
function flacPicture(bytes) {
  let at = 8 + u32be(bytes, 4);
  at += 4 + u32be(bytes, at) + 16;
  const size = u32be(bytes, at);
  at += 4;
  if (at >= bytes.length) return null;
  return findImage(bytes.subarray(at, size ? at + size : bytes.length));
}

// ---------- What was found ----------

const FRONT_COVER = 3;

// Collects candidates for each field. A lower rank wins, equal ranks add up to several values.
class Sheet {
  // Added to every rank, so a second-choice format only fills the gaps of the first.
  layer = 0;
  #texts = new Map();
  #pictures = [];

  text([field, rank], values) {
    const kept = values.slice(0, MAX_VALUES).map(clean).map(TIDY[field] ?? (value => value)).filter(Boolean);
    if (!kept.length) return;
    const place = this.layer + rank;
    const known = this.#texts.get(field);
    if (!known || place < known.place) this.#texts.set(field, { place, values: kept });
    else if (place === known.place && known.values.length < MAX_VALUES) known.values.push(...kept);
  }

  // `load` runs only for the picture that gets used.
  picture(kind, load) {
    if (this.#pictures.length >= MAX_VALUES) return;
    const isIcon = kind === 1 || kind === 2;
    this.#pictures.push({ place: this.layer + (kind === FRONT_COVER ? 0 : isIcon ? 2 : 1), load });
  }

  async finish() {
    const first = field => this.#texts.get(field)?.values[0] ?? '';
    const artists = new Set(this.#texts.get('artist')?.values);
    let picture = null;
    for (const { load } of this.#pictures.sort((a, b) => a.place - b.place)) {
      picture = await load().catch(() => null);
      if (picture) break;
    }
    return {
      title: first('title'), artist: [...artists].join(', '), album: first('album'),
      year: first('year'), track: first('track'), picture,
    };
  }
}

// ---------- ID3 ----------

const ID3_TEXTS = new Map(Object.entries({
  TIT2: ['title', 0], TT2: ['title', 0],
  TPE1: ['artist', 0], TP1: ['artist', 0], TPE2: ['artist', 1], TP2: ['artist', 1],
  TALB: ['album', 0], TAL: ['album', 0],
  TRCK: ['track', 0], TRK: ['track', 0],
  TDRC: ['year', 0], TYER: ['year', 1], TYE: ['year', 1], TDRL: ['year', 2],
  TDOR: ['year', 3], TORY: ['year', 3], TOR: ['year', 3],
}));

// Undo unsynchronisation: a zero was put after each 0xff so players would not take it for audio.
// A pair that unsynchronisation would have broken up means the flag is set but was never applied.
function resynchronise(bytes) {
  let zeros = 0;
  for (let i = 0; i + 1 < bytes.length; i++) {
    if (bytes[i] !== 0xff) continue;
    if (bytes[i + 1] >= 0xe0) return bytes;
    if (bytes[i + 1] === 0) zeros++;
  }
  if (!zeros) return bytes;
  const out = new Uint8Array(bytes.length - zeros);
  let size = 0;
  for (let i = 0; i < bytes.length; i++) {
    out[size++] = bytes[i];
    if (bytes[i] === 0xff && bytes[i + 1] === 0) i++;
  }
  return out;
}

function endOfText(bytes, at, encoding) {
  if (encoding !== 1 && encoding !== 2) return bytes.indexOf(0, at) + 1;
  for (; at + 1 < bytes.length; at += 2) if (!bytes[at] && !bytes[at + 1]) return at + 2;
  return 0;
}

// Encoding, image type (three letters in ID3v2.2), kind of picture, description, image.
function id3PictureKindAt(bytes, version) {
  return version === 2 ? 4 : bytes.indexOf(0, 1) + 1;
}

function id3Picture(bytes, version) {
  const at = id3PictureKindAt(bytes, version) + 1;
  // A description that ends the wrong way sends the first look too far.
  return findImage(bytes.subarray(Math.max(at, endOfText(bytes, at, bytes[0])))) ?? findImage(bytes.subarray(at));
}

// iTunes wrote ID3v2.2 names into later versions, padded with a zero or a space.
const isFrameName = name => /^[A-Z][A-Z0-9]{2}[A-Z0-9 \0]?$/u.test(name);

async function endsAFrame(body, at) {
  if (at >= body.size) return at === body.size;
  const next = await body.read(at, 4);
  return next.every(byte => !byte) || isFrameName(letters(next));
}

// ID3v2.4 sizes are syncsafe and v2.3 sizes are not, but some taggers mix them up.
// The right reading is the one that lands on another frame, on padding or on the end.
async function id3FrameLength(body, at, head, version) {
  if (version === 2) return u24be(head, 3);
  const plain = u32be(head, 4);
  if (!isSyncsafe(head, 4) || plain < 128) return plain;
  const safe = syncsafe(head, 4);
  const [expected, other] = version === 4 ? [safe, plain] : [plain, safe];
  if (await endsAFrame(body, at + 10 + expected)) return expected;
  return await endsAFrame(body, at + 10 + other) ? other : expected;
}

// What the format flags of a frame put in front of its content. Compressed and encrypted
// frames are practically never seen in the wild and are left out.
function id3FrameFlags(flags, version) {
  if (version === 4) {
    return { sealed: flags & 0x0c, skip: (flags & 0x40 ? 1 : 0) + (flags & 0x01 ? 4 : 0), unsynchronised: flags & 0x02 };
  }
  return { sealed: flags & 0xc0, skip: flags & 0x20 ? 1 : 0, unsynchronised: 0 };
}

// Returns how many bytes the tag takes up, 0 when there is none.
async function readId3v2(source, sheet) {
  const start = await source.read(0, 10);
  if (start.length < 10 || letters(start, 0, 3) !== 'ID3' || !isSyncsafe(start, 6)) return 0;
  const version = start[3];
  const flags = start[5];
  const size = syncsafe(start, 6);
  const whole = 10 + size + (version === 4 && flags & 0x10 ? 10 : 0);
  // Bit 6 of a v2.2 tag marks a compression scheme that was never defined.
  if (version < 2 || version > 4 || version === 2 && flags & 0x40) return whole;

  let body = section(source, 10, size);
  if (flags & 0x80 && version < 4) body = inMemory(resynchronise(await body.read(0, MAX_WHOLE)));

  let at = 0;
  if (flags & 0x40) {
    const extended = await body.read(0, 4);
    at = version === 4 ? syncsafe(extended, 0) : 4 + u32be(extended, 0);
    if (!await endsAFrame(body, at)) at = 0;
  }

  const headSize = version === 2 ? 6 : 10;
  for (let count = 0; count < MAX_FRAMES && at + headSize < body.size; count++) {
    const head = await body.read(at, headSize);
    const name = letters(head, 0, version === 2 ? 3 : 4);
    if (!isFrameName(name)) break;
    const length = await id3FrameLength(body, at, head, version);
    const { sealed, skip, unsynchronised } = version === 2 ? id3FrameFlags(0, 2) : id3FrameFlags(head[9], version);
    const frame = section(body, at + headSize + skip, length - skip);
    const isWhole = at + headSize + length <= body.size;
    const load = async limit => {
      const bytes = await frame.read(0, limit);
      return unsynchronised || version === 4 && flags & 0x80 ? resynchronise(bytes) : bytes;
    };
    at += headSize + length;
    if (sealed || !frame.size) continue;

    const key = name.replace(/[ \0]$/u, '');
    if (ID3_TEXTS.has(key)) {
      sheet.text(ID3_TEXTS.get(key), decodeId3Text(await load(MAX_TEXT)));
    } else if ((key === 'APIC' || key === 'PIC') && isWhole && frame.size <= MAX_PICTURE) {
      const layout = key === 'PIC' ? 2 : version;
      const opening = await load(256);
      sheet.picture(opening[id3PictureKindAt(opening, layout)], async () => id3Picture(await load(frame.size), layout));
    }
  }
  return whole;
}

async function readId3v1(source, sheet) {
  const bytes = await source.read(source.size - 128, 128);
  if (letters(bytes, 0, 3) !== 'TAG') return;
  const field = (from, to) => [decodeBytes(bytes.subarray(from, to)).split('\0')[0]];
  sheet.text(['title', 0], field(3, 33));
  sheet.text(['artist', 0], field(33, 63));
  sheet.text(['album', 0], field(63, 93));
  sheet.text(['year', 0], field(93, 97));
  // ID3v1.1 took the last two bytes of the comment for a track number.
  if (!bytes[125] && bytes[126]) sheet.text(['track', 0], [String(bytes[126])]);
}

// ---------- FLAC and Ogg ----------

const COMMENTS = new Map(Object.entries({
  TITLE: ['title', 0],
  ARTIST: ['artist', 0], PERFORMER: ['artist', 1], ALBUMARTIST: ['artist', 2], 'ALBUM ARTIST': ['artist', 2],
  ALBUM: ['album', 0],
  TRACKNUMBER: ['track', 0], TRACK: ['track', 1],
  DATE: ['year', 0], YEAR: ['year', 1], ORIGINALDATE: ['year', 2],
}));

function readComments(bytes, sheet) {
  let at = 4 + u32le(bytes, 0);
  const count = u32le(bytes, at);
  at += 4;
  for (let i = 0; i < count && at + 4 <= bytes.length; i++) {
    const length = u32le(bytes, at);
    at += 4;
    if (at + length > bytes.length) break;
    const comment = bytes.subarray(at, at + length);
    at += length;
    const equals = comment.subarray(0, 64).indexOf(0x3d);
    if (equals < 1) continue;
    const name = letters(comment, 0, equals).toUpperCase();
    const value = comment.subarray(equals + 1);
    if (COMMENTS.has(name)) sheet.text(COMMENTS.get(name), [decodeBytes(value.subarray(0, MAX_TEXT))]);
    else if (name === 'METADATA_BLOCK_PICTURE') {
      sheet.picture(u32be(decodeBase64(value.subarray(0, 8)), 0), async () => flacPicture(decodeBase64(value)));
    } else if (name === 'COVERART') sheet.picture(0, async () => findImage(decodeBase64(value)));
  }
}

const COMMENT_BLOCK = 4;
const PICTURE_BLOCK = 6;

async function readFlac(source, sheet) {
  let at = 4;
  for (let count = 0; count < MAX_FRAMES; count++) {
    const head = await source.read(at, 4);
    if (head.length < 4) return;
    const kind = head[0] & 0x7f;
    const block = section(source, at + 4, u24be(head, 1));
    if (kind === COMMENT_BLOCK) readComments(await block.read(0, block.size), sheet);
    if (kind === PICTURE_BLOCK && at + 4 + u24be(head, 1) <= source.size) {
      sheet.picture(u32be(await block.read(0, 4), 0), async () => flacPicture(await block.read(0, block.size)));
    }
    if (head[0] & 0x80 || kind === 0x7f) return;
    at += 4 + u24be(head, 1);
  }
}

const OGG_CODECS = [['vorbis', '\x01vorbis'], ['opus', 'OpusHead'], ['flac', '\x7fFLAC'], ['speex', 'Speex   ']];
const oggCodec = bytes => OGG_CODECS.find(([, sign]) => letters(bytes, 0, sign.length) === sign)?.[0];

// The packets of the first audio stream, put back together from pages. Other streams are skipped.
async function* oggPackets(source) {
  let at = 0;
  let stream = null;
  let parts = [];
  let held = 0;
  for (let count = 0; count < MAX_PAGES && held < MAX_WHOLE; count++) {
    const head = await source.read(at, 27);
    if (head.length < 27 || letters(head, 0, 4) !== 'OggS') break;
    const lacing = await source.read(at + 27, head[26]);
    const size = lacing.reduce((sum, length) => sum + length, 0);
    const content = await source.read(at + 27 + head[26], size);
    at += 27 + head[26] + size;

    const serial = u32le(head, 14);
    if (stream === null) {
      const isFirstPage = head[5] & 2;
      if (!isFirstPage) return;
      if (!oggCodec(content)) continue;
      stream = serial;
    }
    if (serial !== stream) continue;

    let from = 0;
    let to = 0;
    for (const length of lacing) {
      to += length;
      // A full segment means that the packet goes on.
      if (length === 255) continue;
      parts.push(content.slice(from, to));
      yield joinBytes(parts);
      parts = [];
      held = 0;
      from = to;
    }
    if (to > from) {
      parts.push(content.slice(from, to));
      held += to - from;
    }
  }
  if (parts.length) yield joinBytes(parts);
}

async function readOgg(source, sheet) {
  let codec = '';
  let count = 0;
  for await (const packet of oggPackets(source)) {
    if (!codec) {
      codec = oggCodec(packet);
      continue;
    }
    if (codec === 'vorbis') return readComments(packet.subarray(7), sheet);
    if (codec === 'opus') return readComments(packet.subarray(8), sheet);
    if (codec === 'speex') return readComments(packet, sheet);
    // Ogg FLAC: one metadata block in each packet, up to the one marked last.
    const kind = packet[0] & 0x7f;
    const block = packet.subarray(4);
    if (kind === COMMENT_BLOCK) readComments(block, sheet);
    if (kind === PICTURE_BLOCK) sheet.picture(u32be(block, 0), async () => flacPicture(block));
    if (packet[0] & 0x80 || ++count > MAX_VALUES) return;
  }
}

// ---------- MP4 ----------

const MP4_TEXTS = new Map(Object.entries({
  '\xa9nam': ['title', 0], '\xa9ART': ['artist', 0], aART: ['artist', 1], '\xa9alb': ['album', 0], '\xa9day': ['year', 0],
}));
const MP4_UTF16 = 2;

async function* atoms(source) {
  let at = 0;
  for (let count = 0; count < MAX_FRAMES && at + 8 <= source.size; count++) {
    const head = await source.read(at, 16);
    let size = u32be(head, 0);
    let headSize = 8;
    if (size === 1) {
      size = u64(u32be(head, 8), u32be(head, 12));
      headSize = 16;
    } else if (size === 0) size = source.size - at;
    if (size < headSize) return;
    yield { name: letters(head, 4, 8), body: section(source, at + headSize, size - headSize), isWhole: at + size <= source.size };
    at += size;
  }
}

async function findAtom(source, wanted) {
  if (!source) return null;
  for await (const { name, body } of atoms(source)) if (name === wanted) return body;
  return null;
}

async function readMp4(source, sheet) {
  const movie = await findAtom(source, 'moov');
  const meta = await findAtom(await findAtom(movie, 'udta'), 'meta') ?? await findAtom(movie, 'meta');
  if (!meta) return;
  // MP4 puts four version bytes first, QuickTime does not.
  const isQuickTime = letters(await meta.read(4, 4)) === 'hdlr';
  const list = await findAtom(section(meta, isQuickTime ? 0 : 4, meta.size), 'ilst');
  if (!list) return;
  for await (const { name, body } of atoms(list)) {
    if (!MP4_TEXTS.has(name) && name !== 'trkn' && name !== 'covr') continue;
    let count = 0;
    for await (const { name: part, body: data, isWhole } of atoms(body)) {
      if (++count > MAX_VALUES) break;
      if (part !== 'data') continue;
      // Type and locale take the first eight bytes.
      const value = section(data, 8, data.size);
      if (name === 'covr') {
        if (isWhole && value.size <= MAX_PICTURE) sheet.picture(FRONT_COVER, async () => findImage(await value.read(0, value.size)));
      } else if (name === 'trkn') {
        sheet.text(['track', 0], [String(u16be(await value.read(0, 4), 2))]);
      } else {
        const type = u24be(await data.read(0, 4), 1);
        const bytes = await value.read(0, MAX_TEXT);
        sheet.text(MP4_TEXTS.get(name), [type === MP4_UTF16 ? decodeUtf16(bytes, true) : decodeBytes(bytes)]);
      }
    }
  }
}

// ---------- WAV and AIFF ----------

const INFO_TEXTS = new Map(Object.entries({
  INAM: ['title', 0], IART: ['artist', 0], IPRD: ['album', 0], ICRD: ['year', 0], ITRK: ['track', 0], IPRT: ['track', 1],
}));
const AIFF_TEXTS = new Map(Object.entries({ NAME: ['title', 0], AUTH: ['artist', 0] }));
// An ID3 chunk knows more than the texts of the container, wherever it sits in the file.
const CONTAINER_LAYER = 10;

async function* chunks(source, at, u32) {
  let wideData = 0;
  for (let count = 0; count < MAX_FRAMES && at + 8 <= source.size; count++) {
    const head = await source.read(at, 8);
    const name = letters(head, 0, 4);
    let size = u32(head, 4);
    if (name === 'ds64') {
      // RF64 and BW64 keep the length of a data chunk over 4 GB here.
      const sizes = await source.read(at + 8, 16);
      wideData = u64(u32le(sizes, 12), u32le(sizes, 8));
    } else if (name === 'data' && size === 0xffffffff && wideData) size = wideData;
    yield { name, body: section(source, at + 8, size) };
    at += 8 + size + size % 2;
  }
}

async function readChunkTexts(parts, texts, sheet) {
  sheet.layer += CONTAINER_LAYER;
  for await (const { name, body } of parts) {
    if (texts.has(name)) sheet.text(texts.get(name), [decodeBytes(await body.read(0, MAX_TEXT)).split('\0')[0]]);
  }
  sheet.layer -= CONTAINER_LAYER;
}

async function readWav(source, sheet) {
  for await (const { name, body } of chunks(source, 12, u32le)) {
    if (name.toLowerCase() === 'id3 ') await readId3v2(body, sheet);
    if (name === 'LIST' && letters(await body.read(0, 4)) === 'INFO') await readChunkTexts(chunks(body, 4, u32le), INFO_TEXTS, sheet);
  }
}

async function readAiff(source, sheet) {
  for await (const { name, body } of chunks(source, 12, u32be)) {
    if (name.toLowerCase() === 'id3 ') await readId3v2(body, sheet);
  }
  await readChunkTexts(chunks(source, 12, u32be), AIFF_TEXTS, sheet);
}

// ---------- Any file ----------

const ID3V1_LAYER = 100;

async function readInto(source, sheet) {
  const skipped = await readId3v2(source, sheet);
  const rest = section(source, skipped, source.size);
  const start = letters(await rest.read(0, 12));
  if (start.startsWith('fLaC')) {
    // Some taggers put an ID3 tag in front of a FLAC file. Its own comments are the ones to trust.
    sheet.layer = -CONTAINER_LAYER;
    await readFlac(rest, sheet);
  } else if (start.startsWith('OggS')) await readOgg(rest, sheet);
  else if (/^(?:RIFF|RF64|BW64).{4}WAVE/su.test(start)) await readWav(rest, sheet);
  else if (/^FORM.{4}AIF[FC]/su.test(start)) await readAiff(rest, sheet);
  else if (/^.{4}(?:ftyp|moov|mdat|wide|free|skip)/su.test(start)) await readMp4(rest, sheet);
  sheet.layer = ID3V1_LAYER;
  await readId3v1(source, sheet);
}

// Never throws: a broken or unreadable file gives back whatever was found before the trouble.
export async function readTags(blob) {
  const sheet = new Sheet();
  try {
    await readInto(new Source(blob), sheet);
  } catch {}
  return sheet.finish();
}

// ---------- File names ----------

const NOISE = String.raw`(?:official|lyrics?|visuali[sz]er|audio|video|music video|mv|hd|hq|4k|uhd|\d{3,4}p|\d{2,3} ?kbps|free (?:download|dl)|ncs release|with lyrics|out now)`;
const NOISE_IN_BRACKETS = new RegExp(String.raw`\s*[([](?:${NOISE}[\s,/|-]*)+[)\]]`, 'giu');
// The 11 letters yt-dlp puts after a title. Real words lack its digits and stray capitals.
const VIDEO_ID = /\s*\[(?=[^\]]*(?:[\d_-]|[a-z][A-Z]))[\w-]{11}\]$/u;
const COPY_MARK = /\s+(?:\(\d{1,2}\)|-\s+copy(?:\s\(\d+\))?)$/iu;
const LEADING_NUMBER = /^(?:[([]\d{1,3}[)\]]\s*(?:[-–—.]\s*)?|\d{1,3}(?:\s+[-–—.]\s*|[)]\s*|\.\s*(?!\d))|\d{2,3}-|\d-\d{2}\s+|0\d\s+)(?=\S)/u;
const DASH = /\s+[-–—−~]+\s+|\s+[–—]|[–—]\s+/u;

function spaced(name) {
  if (/\s/u.test(name)) return name.replaceAll('_', ' ');
  // Release names: 01-daft_punk-one_more_time
  if (/^\d{2,3}-[^-]+-[^-]+$/u.test(name)) return name.replaceAll('-', ' - ').replaceAll('_', ' ');
  if (name.includes('_')) return name.replaceAll('_', ' ');
  return name === name.toLowerCase() ? name.replaceAll('-', ' ') : name;
}

// A decent title for a file without tags: `01 - Artist - Song (Official Video).mp3`.
export function titleFromName(filename) {
  let name = String(filename ?? '').split(/[\\/]/u).pop().replace(AUDIO_NAME, '');
  if (/%[0-9a-f]{2}/iu.test(name)) {
    try {
      name = decodeURIComponent(name);
    } catch {}
  }
  const wasTyped = /[\s\p{Lu}]/u.test(name);
  const bare = clean(spaced(name).normalize('NFC'));
  name = bare.replace(COPY_MARK, '').replace(VIDEO_ID, '').replace(NOISE_IN_BRACKETS, '');
  name = clean(name.replace(LEADING_NUMBER, '')) || bare;

  const parts = name.split(DASH).map(part => part.trim()).filter(Boolean)
    .map(part => wasTyped ? part : part.replace(/^\p{Ll}/u, letter => letter.toUpperCase()));
  if (parts.length < 2) return { title: parts[0] ?? 'Untitled', artist: '' };
  const artist = parts.shift();
  // Artist - Album - 05 - Song, or Artist - Album - 05 Song
  const number = parts.findLastIndex((part, at) => /^\d{1,3}$/u.test(part) && at < parts.length - 1);
  if (number >= 0) return { title: parts.slice(number + 1).join(' - '), artist };
  if (parts.length > 1 && /^\d{2}\.?\s+\S/u.test(parts.at(-1))) return { title: parts.at(-1).replace(/^\d{2}\.?\s+/u, ''), artist };
  return { title: parts.join(' - '), artist };
}
