'use strict';

const $ = id => document.getElementById(id);
const ui = {
  sleeve: $('sleeve'), wave: $('wave'), seek: $('seek'), elapsed: $('elapsed'), duration: $('duration'),
  proofTime: $('proof-time'), proofMode: $('proof-mode'), windowMode: $('window-mode'),
  sourceName: $('source-name'), sourceKind: $('source-kind'), error: $('error'), unavailable: $('unavailable'),
  play: $('play'), volume: $('volume'), mark: $('mark'), follow: $('follow'), save: $('save'),
  demo: $('demo'), browse: $('browse'), file: $('file'), dropZone: $('drop-zone'), announcement: $('announcement'),
  title: $('cover-title'), treatments: $('treatments'), palettes: $('palettes'), formats: $('formats'),
  exportSize: $('export-size'),
  listener: $('listener'), liveStatus: $('live-status'), liveLevels: $('live-levels'), liveError: $('live-error'),
  liveTrack: $('live-track'), liveTime: $('live-time'), liveSeek: $('live-seek'), livePlay: $('live-play'),
  liveUpload: $('live-upload'), liveDemo: $('live-demo'), mic: $('mic'), playAlong: $('play-along'),
  fullscreen: $('fullscreen'), modes: [...document.querySelectorAll('[data-visual-mode]')],
  tempo: $('live-tempo'), beatDot: $('beat-dot'), sourceSpotify: $('source-spotify'), sourceNote: $('source-note'),
  spotify: $('spotify'), visualPause: $('visual-pause'), recordClip: $('record-clip'), clipNote: $('clip-note'),
};
// Use one raster backend for repeated edits and PNG readbacks in the same session.
const sleeveInk = ui.sleeve.getContext('2d', { alpha: false, willReadFrequently: true });
// Drawing helpers paint on `ink`; large exports point it at an offscreen canvas for one render.
let ink = sleeveInk;
const timeline = ui.wave.getContext('2d');
const reducedMotion = matchMedia('(prefers-reduced-motion: reduce)');
const TAU = Math.PI * 2;
const WINDOW_SECONDS = 1.6;
const COLUMNS = 148;
const SIZE = 1200;
const MONO = 'Consolas, "Liberation Mono", monospace';
const DISPLAY = '"Arial Black", Arial, sans-serif';
const DEMO_TITLE = 'After Hours';
const clamp = (value, low, high) => Math.min(high, Math.max(low, value));

let context;
let gain;
let analyser;
let demoBuffer;
let recording;
let voice;
let playIntent = 0;
let loadIntent = 0;
let loading = false;
let position = 0;
let endMs = 0;
let marked = null;
let displayed = null;
let lastPrint = '';
let lastAnalysis;
let treatment = 'contour';
let palette = 'cobalt';
let format = 'square';
// Every format starts from the same 1200 px artwork. The master re-renders it at 2.5×;
// the story places it on a 9:16 page.
const FORMATS = {
  square: { width: 1200, height: 1200, suffix: '', label: '1200 × 1200 px' },
  master: { width: 3000, height: 3000, suffix: '-3000', label: '3000 × 3000 px' },
  story: { width: 1080, height: 1920, suffix: '-story', label: '1080 × 1920 px' },
};
let frame = 0;
let lastPaint = 0;
let dragDepth = 0;
let micInput;
let micIntent = 0;
let micPending = null;
// Spotify plays in its own embedded player, which the page cannot analyse.
let spotifySelected = false;
// Beat and tempo: the analyser below feeds onset detection, and decoded tracks get a
// whole-track tempo measurement when they load.
const Beat = window.WavelineBeat;
let beatAnalyser;
let beatBins;
let beatMemory;
let beatFrame = 0;
let lastBeatAt = -Infinity;
let liveTempo = null;
let nextTempoText = 0;
const beatTracker = Beat?.createBeatTracker();
const visualizer = createWavelineVisualizer($('visualizer'), ui.liveLevels, () => (voice || micInput) ? analyser : null,
  () => (voice || micInput) ? Math.exp(-(performance.now() - lastBeatAt) / 170) : 0);

function clock(ms, precise = false) {
  const minutes = Math.floor(ms / 60000);
  const seconds = Math.floor(ms / 1000) % 60;
  const stamp = `${String(minutes).padStart(2, '0')}:${String(seconds).padStart(2, '0')}`;
  return precise ? `${stamp}.${String(ms % 1000).padStart(3, '0')}` : stamp;
}

function makeDemo() {
  const rate = 24000;
  const buffer = new AudioBuffer({ length: rate * 24, sampleRate: rate, numberOfChannels: 2 });
  const left = buffer.getChannelData(0);
  const right = buffer.getChannelData(1);
  const chapters = [
    [0, 6, 55], [6, 12, 65.4065], [12, 18.25, 49], [20.25, 24, 73.416],
  ];
  const notes = [1, 1.5, 2, 1.25, 1, 2.5, 1.5, 2];
  for (let i = 0; i < buffer.length; i++) {
    const t = i / rate;
    if (t >= 18.25 && t < 20.25) continue;
    const part = t < 6 ? 0 : t < 12 ? 1 : t < 18.25 ? 2 : 3;
    const [start, end, root] = chapters[part];
    const p = t - start;
    const beat = p % .56;
    const step = p % .28;
    const melody = notes[Math.floor(p / .28) % notes.length];
    const kick = Math.sin(TAU * (48 * beat + 2.8 * (1 - Math.exp(-beat * 27)))) * Math.exp(-beat * 21);
    const sub = Math.sin(TAU * root * p) * Math.exp(-beat * 6.5);
    const pluck = (1 - Math.exp(-step * 190)) * Math.exp(-step * 13);
    const bell = Math.sin(TAU * root * melody * 12 * step + 1.1 * Math.sin(TAU * root * melody * 7 * step)) * pluck;
    const tick = (Math.sin(TAU * 2930 * step) + .5 * Math.sin(TAU * 4381 * step)) * Math.exp(-step * 41);
    const pad = Math.sin(TAU * root * 2 * p + .5 * Math.sin(p * 1.7));
    const side = .042 * Math.sin(TAU * root * 3 * p + Math.sin(p * 2.8));
    const voices = [.36 * kick + .43 * sub + .065 * bell, .10 * sub + .33 * bell + .10 * pad,
      .055 * kick + .29 * bell + .24 * tick, .12 * pad + .035 * bell];
    const fade = Math.min(1, p * 36, (end - t) * 8);
    left[i] = (voices[part] + side) * fade;
    right[i] = (voices[part] - side) * fade;
  }
  return buffer;
}

function audioContext() {
  if (!context) {
    const Audio = window.AudioContext || window.webkitAudioContext;
    context = new Audio();
    gain = context.createGain();
    gain.gain.value = Number(ui.volume.value) / 100;
    gain.connect(context.destination);
    // Create the unsmoothed beat analyser first; the display analyser below stays the newest.
    beatAnalyser = context.createAnalyser();
    beatAnalyser.fftSize = 1024 * 2 ** Math.max(0, Math.round(Math.log2(context.sampleRate / 48000)));
    beatAnalyser.smoothingTimeConstant = 0;
    beatBins = new Float32Array(beatAnalyser.frequencyBinCount);
    gain.connect(beatAnalyser);
    analyser = context.createAnalyser();
    // Hold the original frequency resolution on high sample-rate audio devices.
    analyser.fftSize = 1024 * 2 ** Math.max(0, Math.round(Math.log2(context.sampleRate / 48000)));
    analyser.smoothingTimeConstant = .85;
    gain.connect(analyser);
    // Keep analysis running without routing microphone input to the speakers.
    const sink = context.createGain();
    sink.gain.value = 0;
    analyser.connect(sink);
    beatAnalyser.connect(sink);
    sink.connect(context.destination);
  }
  return context;
}

function channelsOf(buffer) {
  return Array.from({ length: buffer.numberOfChannels }, (_, channel) => buffer.getChannelData(channel));
}

function overview(channels, length) {
  const bars = 120;
  const peaks = new Float32Array(bars);
  for (let bar = 0; bar < bars; bar++) {
    const start = Math.floor(bar * length / bars);
    const end = Math.min(length, Math.max(start + 1, Math.floor((bar + 1) * length / bars)));
    const step = Math.max(1, Math.floor((end - start) / 640));
    let peak = 0;
    for (let i = start; i < end; i += step) {
      for (const pcm of channels) peak = Math.max(peak, Math.abs(pcm[i]));
    }
    peaks[bar] = peak;
  }
  return peaks;
}

function captureWindow(record, ms) {
  const rate = record.buffer.sampleRate;
  const length = record.buffer.length;
  const count = Math.round(rate * WINDOW_SECONDS);
  const start = Math.round(ms * rate / 1000) - Math.floor(count / 2);
  const columns = [];
  let total = 0;
  let peak = 0;
  for (let col = 0; col < COLUMNS; col++) {
    const from = start + Math.floor(count * col / COLUMNS);
    const to = start + Math.floor(count * (col + 1) / COLUMNS);
    let power = 0;
    let low = 0;
    let high = 0;
    for (let i = Math.max(0, from); i < Math.min(length, to); i++) {
      for (const pcm of record.channels) {
        const sample = pcm[i];
        power += sample * sample;
        low = Math.min(low, sample);
        high = Math.max(high, sample);
      }
    }
    peak = Math.max(peak, -low, high);
    total += power;
    columns.push({ level: Math.sqrt(power / ((to - from) * record.channels.length)), low, high });
  }
  const silent = peak <= 0.00001;
  const rms = Math.sqrt(total / (count * record.channels.length));
  if (silent) return { silent };
  return { columns, silent, peak, rms, ...spectrum(record.channels, start, count, rate) };
}

// Average spectral power across channels and overlapping Hann-windowed frames.
function spectrum(channels, start, windowLength, rate) {
  const size = 1024;
  const edges = [0, 120, 350, 900, 2400, 5800, Infinity];
  const bands = new Float64Array(edges.length - 1);
  const frames = [];
  const real = new Float64Array(size);
  const imag = new Float64Array(size);
  for (let frameIndex = 0; frameIndex < 20; frameIndex++) {
    const center = start + Math.floor((frameIndex + .5) * windowLength / 20);
    const local = new Float64Array(bands.length);
    for (const pcm of channels) {
      for (let i = 0, reversed = 0; i < size; i++) {
        real[reversed] = (pcm[center + i - size / 2] || 0) * (.5 - .5 * Math.cos(TAU * i / (size - 1)));
        imag[reversed] = 0;
        let bit = size >> 1;
        while (bit && (reversed & bit)) {
          reversed ^= bit;
          bit >>= 1;
        }
        reversed ^= bit;
      }
      for (let span = 2; span <= size; span *= 2) {
        for (let j = 0; j < span / 2; j++) {
          const angle = -TAU * j / span;
          const cos = Math.cos(angle);
          const sin = Math.sin(angle);
          for (let i = j; i < size; i += span) {
            const other = i + span / 2;
            const x = real[other] * cos - imag[other] * sin;
            const y = real[other] * sin + imag[other] * cos;
            real[other] = real[i] - x;
            imag[other] = imag[i] - y;
            real[i] += x;
            imag[i] += y;
          }
        }
      }
      for (let bin = 1, band = 0; bin < size / 2; bin++) {
        while (bin * rate / size >= edges[band + 1]) band++;
        local[band] += real[bin] ** 2 + imag[bin] ** 2;
      }
    }
    local.forEach((power, band) => { bands[band] += power; });
    frames.push(bandShares(local));
  }
  return { bands: bandShares(bands), frames };
}

function bandShares(bands) {
  const sum = bands.reduce((a, b) => a + b, 0);
  return bands.map(value => sum ? Math.sqrt(value / sum) : 0);
}

function line(ctx, x1, y1, x2, y2) {
  ctx.beginPath();
  ctx.moveTo(x1, y1);
  ctx.lineTo(x2, y2);
  ctx.stroke();
}

function dotNoise(x, y) {
  let hash = Math.imul(x + 1, 0x45d9f3b) ^ Math.imul(y + 1, 0x119de1f3);
  hash = Math.imul(hash ^ (hash >>> 16), 0x45d9f3b);
  return ((hash ^ (hash >>> 16)) >>> 0) / 4294967296;
}

const PRINTS = {
  cobalt: { ground: '#2537d1', dark: '#151541', mid: '#4e66ff', bright: '#e5fa52', paper: '#fff5c6', accent: '#98adff' },
  vermilion: { ground: '#dc3824', dark: '#361520', mid: '#8e2533', bright: '#ffc13e', paper: '#fff0d4', accent: '#ff7350' },
  acid: { ground: '#cce943', dark: '#252346', mid: '#647e15', bright: '#eaff66', paper: '#fff8d7', accent: '#5847b8' },
};

const styles = {
  contour: { name: 'Contour', draw: contour, title: { y: 49, height: 319, max: 204 }, text: 'paper', background: 'ground' },
  halftone: { name: 'Halftone', draw: halftone, title: { y: 817, height: 305, max: 188 }, text: 'bright', background: 'dark' },
  mosaic: { name: 'Type Mosaic', draw: mosaic, title: { y: 392, height: 358, max: 213 }, text: 'dark', background: 'bright' },
};

const grain = document.createElement('canvas');
grain.width = grain.height = SIZE;
const grainInk = grain.getContext('2d');
for (let i = 0; i < 38000; i++) {
  const x = Math.floor(dotNoise(i, 299) * SIZE);
  const y = Math.floor(dotNoise(i, 97) * SIZE);
  grainInk.fillStyle = i & 1 ? '#07051c29' : '#fff6d52b';
  grainInk.fillRect(x, y, i % 5 === 0 ? 3 : 1, i % 7 === 0 ? 2 : 1);
}

function rect(x, y, width, height, color) {
  ink.fillStyle = color;
  ink.fillRect(x, y, width, height);
}

function circle(x, y, radius, color) {
  ink.fillStyle = color;
  ink.beginPath();
  ink.arc(x, y, radius, 0, TAU);
  ink.fill();
}

function signalShape(analysis) {
  const { bands, peak, rms } = analysis;
  const sum = bands.reduce((total, value) => total + value, 0);
  const centroid = sum ? bands.reduce((total, value, index) => total + index * value, 0) / (sum * (bands.length - 1)) : 0;
  const presence = clamp(Math.pow(rms * 2.5, .46), .02, 1);
  const envelope = analysis.columns.map(({ level, low, high }) => ({
    level: clamp(level / Math.max(.003, peak) * 1.7, 0, 1),
    swing: (high + low) / Math.max(.003, peak),
  }));
  return { centroid, presence, envelope };
}

function contour(analysis, colors) {
  const { centroid, presence, envelope } = signalShape(analysis);
  const { bands, frames } = analysis;
  const bass = bands[0] + bands[1] * .65;
  const tilt = (centroid - .26) * 530;
  const bearing = .33 + centroid * .67;
  const laterInk = centroid < .31 ? colors.bright : colors.accent;

  ink.save();
  ink.beginPath();
  ink.rect(0, 365, SIZE, SIZE - 365);
  ink.clip();
  const sunX = 996 - centroid * 400;
  const sunY = 509 - 75 * centroid;
  const sunSize = 58 + 83 * presence;
  circle(sunX, sunY, sunSize, colors.bright);
  ink.strokeStyle = colors.ground;
  ink.lineWidth = 2;
  for (let y = -sunSize + 11; y < sunSize; y += 11) {
    const x = Math.sqrt(sunSize ** 2 - y ** 2);
    line(ink, sunX - x, sunY + y, sunX + x, sunY + y);
  }

  const heights = [];
  const columnCount = 112;
  for (let i = 0; i <= columnCount; i++) {
    const u = i / columnCount;
    const point = envelope[Math.round(u * (envelope.length - 1))];
    const frame = frames[Math.min(frames.length - 1, Math.floor(u * frames.length))];
    const ridge = Math.cos(TAU * (u - bearing)) * (99 + 106 * bass);
    const folds = Math.sin(TAU * (u * (2 + centroid * 3.5) + bass * .42)) * (28 + 99 * presence);
    const signal = point.level * (79 + 136 * presence) + point.swing * 48 + frame[3] * 67;
    heights.push({ ridge, folds, signal, u, spectral: frame[0] - frame[4] });
  }

  for (let row = 0; row < 29; row++) {
    const depth = row / 28;
    ink.beginPath();
    for (let i = 0; i <= columnCount; i++) {
      const { ridge, folds, signal, u, spectral } = heights[i];
      const wave = ridge * (1 - .67 * depth) + folds * Math.cos(depth * 2.6)
        + signal * Math.sin(1.1 + depth * 3.3) + spectral * 71 * depth;
      const y = 465 + depth * (680 + 110 * centroid) + tilt * (u - .5) - wave;
      const x = u * SIZE;
      if (i === 0) ink.moveTo(x, y);
      else ink.lineTo(x, y);
    }
    const flood = row === 0 ? colors.mid : row === 6 ? colors.accent : row === 12 ? colors.dark
      : row === 16 ? laterInk : row === 23 ? colors.paper : null;
    if (flood) {
      ink.save();
      ink.lineTo(SIZE, SIZE + 50);
      ink.lineTo(0, SIZE + 50);
      ink.closePath();
      ink.fillStyle = flood;
      ink.fill();
      ink.restore();
    } else {
      ink.strokeStyle = row < 6 || row >= 16 ? colors.dark : row < 12 ? colors.ground : colors.bright;
      ink.lineWidth = row % 5 === 0 ? 5 : 2.5;
      ink.stroke();
    }
  }
  ink.restore();
}

function halftone(analysis, colors) {
  const { centroid, presence, envelope } = signalShape(analysis);
  const { frames, bands } = analysis;
  const pitch = 39;
  const rows = 22;
  for (let col = -1; col <= 31; col++) {
    const u = clamp((col + .5) / 31, 0, 1);
    const point = envelope[Math.round(u * (envelope.length - 1))];
    const frame = frames[Math.round(u * (frames.length - 1))];
    const center = (13 - centroid * 8) + (point.level - .45) * 7 + point.swing * 2.4;
    for (let row = -1; row < rows; row++) {
      const band = clamp(Math.floor((1 - row / rows) * bands.length), 0, bands.length - 1);
      const width = 2.5 + point.level * 5 + presence * 3.1;
      const falloff = Math.max(0, 1 - Math.abs(row - center) / width);
      const local = frame[band] * .68 + bands[band] * .32;
      const energy = falloff * (.20 + point.level * .48 + local * .63) + local * (point.level * .54);
      if (energy < .07 || (point.level < .005 && frame.every(value => value === 0))) continue;
      const radius = clamp(energy * (16 + 12 * presence), 1, 28);
      const x = col * pitch + (row % 2 ? pitch / 2 : 0);
      const y = row * 36 + 17 + (u - .5) * (centroid - .32) * 190;
      const shade = energy > .63 ? colors.bright : energy > .38 ? colors.mid : colors.accent;
      if (radius >= 11) circle(x + 3, y + 3, radius * .97, colors.ground);
      circle(x, y, radius, shade);
    }
  }
  ink.strokeStyle = colors.accent;
  ink.lineWidth = 2;
  line(ink, 53, 800, 1147, 800);
}

function mosaic(analysis, colors, title) {
  const { centroid, presence, envelope } = signalShape(analysis);
  const { frames } = analysis;
  const glyphs = Array.from(title.toUpperCase().replace(/\s+/gu, ''));
  const cellCount = Math.round(7 + centroid * 8 + presence * 3);
  const cellWidth = SIZE / cellCount;
  const inks = [colors.dark, colors.ground, colors.accent, colors.paper, colors.mid, colors.bright];
  ink.textAlign = 'center';
  ink.textBaseline = 'middle';

  for (const [top, height, rows] of [[0, 367, 3], [771, 429, 4]]) {
    const cellHeight = height / rows;
    for (let row = 0; row < rows; row++) {
      for (let col = 0; col < cellCount; col++) {
        const x = col * cellWidth;
        const y = top + row * cellHeight;
        const u = (col + .5) / cellCount;
        const point = envelope[Math.floor(u * envelope.length)];
        const frame = frames[Math.floor(u * frames.length)];
        const band = (row + (top ? 2 : 0) + Math.floor(centroid * 3)) % frame.length;
        const power = frame[band] * .63 + point.level * .55;
        const colorIndex = clamp(Math.floor(power * 6.5 + (row % 3) * .6), 0, inks.length - 1);
        const shade = inks[(colorIndex + (top ? 1 : 0)) % inks.length];
        rect(x, y, Math.ceil(cellWidth), Math.ceil(cellHeight), shade);
        if (power < .09) continue;
        const character = glyphs[(col + row * 3 + Math.floor(power * 17)) % glyphs.length];
        const size = clamp(power * 145 + 39, 32, cellHeight - 10);
        ink.font = '900 ' + size + 'px ' + DISPLAY;
        ink.fillStyle = shade === colors.dark || shade === colors.ground ? colors.bright : colors.dark;
        ink.fillText(character, x + cellWidth / 2, y + cellHeight / 2, cellWidth - 9);
      }
    }
  }
  ink.textAlign = 'left';
  ink.textBaseline = 'alphabetic';
}

function wrapTitle(title, width) {
  const lines = [];
  let line = '';
  for (const word of title.split(' ')) {
    const joined = line ? line + ' ' + word : word;
    if (ink.measureText(joined).width <= width) {
      line = joined;
      continue;
    }
    if (line) lines.push(line);
    line = '';
    for (const letter of Array.from(word)) {
      if (line && ink.measureText(line + letter).width > width) {
        lines.push(line);
        line = '';
      }
      line += letter;
    }
  }
  if (line) lines.push(line);
  return lines;
}

function drawTitle(title, settings, color) {
  const width = 1094;
  const caps = title.toUpperCase();
  let rows;
  let size = settings.max;
  ink.textBaseline = 'top';
  for (; size > 28; size -= 4) {
    ink.font = '900 ' + size + 'px ' + DISPLAY;
    ink.letterSpacing = -size * .047 + 'px';
    rows = wrapTitle(caps, width);
    if (rows.length * size * .85 <= settings.height) break;
  }
  ink.fillStyle = color;
  const start = settings.y + (settings.height - rows.length * size * .85) * .44;
  rows.forEach((row, index) => ink.fillText(row, 52, start + index * size * .85, width));
  ink.letterSpacing = '0px';
  ink.textBaseline = 'alphabetic';
}

function coverTitle() {
  return ui.title.value.replace(/\s+/gu, ' ').trim() || recording?.title || DEMO_TITLE;
}

function printSleeve(ms) {
  if (!recording) return;
  const title = coverTitle();
  const key = JSON.stringify([ms, treatment, palette, title]);
  if (key === lastPrint) return;
  lastPrint = key;
  displayed = ms;
  if (lastAnalysis?.ms !== ms) lastAnalysis = { ms, window: captureWindow(recording, ms) };
  const analysis = lastAnalysis.window;
  const { label, style } = paintSleeve(ms, title, analysis);

  ui.proofTime.textContent = label;
  ui.windowMode.textContent = analysis.silent ? 'Silence in this slice' : '1.6 s of audio';
  ui.sleeve.setAttribute('aria-label', title + ' · ' + style.name + ' cover at ' + label
    + (analysis.silent ? '. Silent window.' : '. Artwork drawn from the waveform and spectrum.'));
}

// Paint the sleeve in 1200 px units on the current `ink` context.
function paintSleeve(ms, title, analysis) {
  const colors = PRINTS[palette];
  const style = styles[treatment];
  rect(0, 0, SIZE, SIZE, colors[style.background]);
  if (!analysis.silent) style.draw(analysis, colors, title);
  ink.drawImage(grain, 0, 0);
  drawTitle(title, style.title, colors[palette === 'acid' && treatment === 'contour' ? 'dark' : style.text]);

  const label = clock(ms, true);
  const info = analysis.silent ? 'SILENCE' : '1.6 S SLICE';
  rect(0, 1136, SIZE, 64, colors.dark);
  ink.fillStyle = colors.paper;
  ink.font = '600 24px ' + MONO;
  ink.fillText(label, 52, 1177);
  ink.textAlign = 'right';
  ink.fillText(info, 1148, 1177);
  ink.textAlign = 'left';
  return { label, style };
}

function exportCanvas(width, height) {
  const canvas = document.createElement('canvas');
  canvas.width = width;
  canvas.height = height;
  return canvas;
}

// Re-render the displayed moment at 3000 px so the artwork stays sharp.
function renderMaster(ms) {
  const canvas = exportCanvas(3000, 3000);
  const context = canvas.getContext('2d', { alpha: false });
  context.setTransform(3000 / SIZE, 0, 0, 3000 / SIZE, 0, 0);
  context.imageSmoothingEnabled = false;
  ink = context;
  try {
    paintSleeve(ms, coverTitle(), lastAnalysis?.ms === ms ? lastAnalysis.window : captureWindow(recording, ms));
  } finally {
    ink = sleeveInk;
  }
  return canvas;
}

// A 9:16 story page: the sleeve on the palette's dark ink with the moment and tempo below it.
function renderStory(ms) {
  const canvas = exportCanvas(1080, 1920);
  const context = canvas.getContext('2d', { alpha: false });
  const colors = PRINTS[palette];
  context.fillStyle = colors.dark;
  context.fillRect(0, 0, 1080, 1920);
  context.drawImage(grain, 0, 0, SIZE, SIZE, 0, 0, 1920, 1920);
  context.drawImage(ui.sleeve, 0, 330, 1080, 1080);
  context.fillStyle = colors.paper;
  context.font = '600 30px ' + MONO;
  const tempo = micInput?.mode === 'solo' ? null : recording?.tempo;
  context.fillText(clock(ms, true) + (tempo ? ' · ' + Math.round(tempo.bpm) + ' BPM' : ''), 60, 1500);
  context.textAlign = 'right';
  context.fillText('WAVELINE', 1020, 1500);
  context.fillStyle = colors.bright;
  context.fillRect(60, 1530, 960, 4);
  return canvas;
}


function drawTimeline(ms) {
  const { width, height } = ui.wave;
  const fraction = endMs ? ms / endMs : 0;
  timeline.clearRect(0, 0, width, height);
  timeline.strokeStyle = '#494a38';
  timeline.lineWidth = 1;
  line(timeline, 0, height / 2, width, height / 2);
  if (!recording) return;
  const { peaks } = recording;
  const spacing = width / peaks.length;
  const max = Math.max(.001, ...peaks);
  for (let i = 0; i < peaks.length; i++) {
    const bar = Math.max(3, (height - 9) * Math.sqrt(peaks[i] / max));
    const x = i * spacing + 1;
    timeline.fillStyle = x / width <= fraction ? '#e5fa52' : '#8e8e70';
    timeline.fillRect(x, (height - bar) / 2, spacing - 2.5, bar);
  }
  if (marked !== null) {
    const x = clamp(marked / endMs * width, 2, width - 2);
    timeline.strokeStyle = '#ff9774';
    timeline.lineWidth = 2;
    line(timeline, x, 0, x, height);
  }
  const x = clamp(fraction * width, 1, width - 1);
  timeline.strokeStyle = '#f5f4db';
  timeline.lineWidth = 2;
  line(timeline, x, 0, x, height);
}

function setTransport() {
  const paused = !voice;
  ui.play.setAttribute('aria-label', paused ? 'Play' : 'Pause');
  ui.play.classList.toggle('is-playing', !paused);
  const disabled = !recording || loading;
  for (const element of [ui.play, ui.seek, ui.mark, ui.livePlay, ui.liveSeek]) element.disabled = disabled;
  ui.save.disabled = disabled || !ink;
  ui.follow.hidden = marked === null;
  ui.follow.disabled = disabled;
  ui.demo.hidden = !demoBuffer || (!loading && recording?.demo);
  const source = currentSource();
  for (const [button, name] of [[ui.liveDemo, 'demo'], [ui.liveUpload, 'file'], [ui.mic, 'mic'], [ui.sourceSpotify, 'spotify']]) {
    button.setAttribute('aria-pressed', String(source === name));
  }
  ui.liveDemo.disabled = !demoBuffer;
  ui.liveUpload.textContent = loading ? 'Opening…' : 'File';
  ui.sourceNote.hidden = source !== 'spotify';
  ui.sourceNote.textContent = source === 'spotify'
    ? 'Spotify plays in its own player, which browsers keep private. Visuals, tempo and covers use Demo, File or Mic.'
    : '';
  ui.livePlay.textContent = voice ? 'Pause track' : recording?.demo ? 'Play demo' : 'Play track';
  ui.liveStatus.textContent = micPending ? 'Requesting mic…'
    : micInput?.mode === 'along' ? 'Play Along'
    : micInput ? 'Mic active'
    : voice ? 'Audio active'
    : spotifySelected ? 'Spotify player'
    : 'Standby';
  ui.liveStatus.dataset.active = String(Boolean(voice || micInput));
  ui.playAlong.setAttribute('aria-pressed', String(micInput?.mode === 'along'));
  ui.mic.textContent = micPending === 'solo' ? 'Cancel mic' : micInput?.mode === 'solo' ? 'Stop mic' : 'Mic';
  ui.playAlong.textContent = micPending === 'along' ? 'Cancel Play Along' : micInput?.mode === 'along' ? 'Stop Play Along' : 'Play Along';
  ui.proofMode.textContent = marked === null ? 'Live cut' : 'Pinned cut';
  ui.mark.setAttribute('aria-pressed', String(marked !== null));
  if ((voice || micInput) && beatAnalyser && Beat && !beatFrame) beatFrame = requestAnimationFrame(listenForBeats);
  showTempo();
}

// One source drives the listener at a time: the demo, a local file, the mic, or Spotify's own player.
function currentSource() {
  if (micPending === 'solo' || micInput?.mode === 'solo') return 'mic';
  if (spotifySelected) return 'spotify';
  if (loading) return 'file';
  if (!recording) return null;
  return recording.demo ? 'demo' : 'file';
}

function selectDemo() {
  spotifySelected = false;
  if (recording?.demo && !loading) {
    if (micPending === 'solo' || micInput?.mode === 'solo') stopMic();
    reportLive();
    setTransport();
    return;
  }
  useDemo();
}

function selectSpotify() {
  stop();
  if (micPending === 'solo' || micInput?.mode === 'solo') stopMic();
  spotifySelected = true;
  reportLive();
  display(position * 1000);
  setTransport();
  ui.spotify.tabIndex = -1;
  ui.spotify.focus();
}

function resetBeat() {
  beatTracker?.reset();
  beatMemory = undefined;
  liveTempo = null;
  lastBeatAt = -Infinity;
}

function showTempo() {
  if (!ui.tempo) return;
  const active = Boolean(voice || micInput);
  // Mic-only listening has no decoded track, so it uses the live estimate alone.
  const track = micInput?.mode === 'solo' ? null : recording?.tempo;
  const tempo = track || (active ? liveTempo : null);
  const text = tempo ? `${Math.round(tempo.bpm)} BPM` : active ? 'Tempo detecting…' : 'Tempo —';
  if (ui.tempo.textContent !== text) ui.tempo.textContent = text;
  ui.tempo.title = track ? 'Measured across the whole track' : tempo ? 'Measured live from the beat' : '';
  ui.tempo.dataset.state = tempo ? 'steady' : active ? 'detecting' : 'idle';
}

function listenForBeats(now) {
  if (!(voice || micInput) || !beatAnalyser) {
    beatFrame = 0;
    if (ui.beatDot) ui.beatDot.dataset.beat = 'false';
    return;
  }
  beatAnalyser.getFloatFrequencyData(beatBins);
  const { flux, memory } = Beat.lowBandFlux(beatBins, context.sampleRate / beatAnalyser.fftSize, beatMemory);
  beatMemory = memory;
  if (beatTracker.push(flux, context.currentTime)) lastBeatAt = now;
  if (ui.beatDot) ui.beatDot.dataset.beat = String(now - lastBeatAt < 110);
  if (now >= nextTempoText) {
    liveTempo = beatTracker.tempo(context.currentTime);
    showTempo();
    nextTempoText = now + 250;
  }
  beatFrame = requestAnimationFrame(listenForBeats);
}

function playhead() {
  return voice ? clamp(voice.offset + context.currentTime - voice.started, 0, recording.buffer.duration) : position;
}

function display(ms, refresh = true) {
  const shown = clamp(Math.round(ms), 0, endMs);
  ui.seek.value = shown;
  ui.liveSeek.value = shown;
  const valueText = `${clock(shown, true)} of ${clock(endMs, true)}`;
  ui.seek.setAttribute('aria-valuetext', valueText);
  ui.liveSeek.setAttribute('aria-valuetext', valueText);
  ui.liveTime.textContent = clock(shown);
  ui.elapsed.textContent = clock(shown);
  drawTimeline(shown);
  if (refresh && ink) printSleeve(marked ?? shown);
}

function tick(now) {
  if (!voice) return;
  const delay = reducedMotion.matches ? 340 : 170;
  const refresh = now - lastPaint >= delay;
  display(playhead() * 1000, refresh);
  if (refresh) lastPaint = now;
  frame = requestAnimationFrame(tick);
}

function stop() {
  playIntent++;
  cancelAnimationFrame(frame);
  if (!voice) return;
  const active = voice;
  position = playhead();
  voice = null;
  active.source.onended = null;
  active.source.stop();
  active.source.disconnect();
}

function launchVoice(offset) {
  const source = context.createBufferSource();
  source.buffer = recording.buffer;
  source.connect(gain);
  const active = { source, offset, started: context.currentTime };
  source.onended = () => {
    source.disconnect();
    if (voice !== active) return;
    voice = null;
    position = recording.buffer.duration;
    cancelAnimationFrame(frame);
    setTransport();
    display(endMs);
  };
  try {
    source.start(0, offset);
  } catch (error) {
    source.disconnect();
    throw error;
  }
  voice = active;
  lastPaint = performance.now();
  setTransport();
  frame = requestAnimationFrame(tick);
}

// `announce` is false when the listener already announces the same message, so
// screen readers hear it once while both panels still show it.
function report(message = '', announce = true) {
  if (announce) ui.error.setAttribute('role', 'alert');
  else ui.error.removeAttribute('role');
  ui.error.textContent = message;
  ui.error.hidden = !message;
}

function reportLive(message = '') {
  ui.liveError.textContent = message;
  ui.liveError.hidden = !message;
}

function stopMic() {
  ++micIntent;
  micPending = null;
  if (!micInput) return;
  const { node, stream } = micInput;
  micInput = null;
  node.disconnect();
  stream.getTracks().forEach(track => track.stop());
}

async function toggleMic(mode) {
  const cancel = micPending === mode || micInput?.mode === mode;
  stopMic();
  reportLive();
  if (cancel) {
    setTransport();
    return;
  }
  if (!navigator.mediaDevices?.getUserMedia) {
    reportLive('Microphone input requires a secure page and a browser with microphone access.');
    setTransport();
    return;
  }
  const intent = micIntent;
  if (mode === 'solo') spotifySelected = false;
  micPending = mode;
  setTransport();
  let stream;
  try {
    const audio = audioContext();
    await audio.resume();
    if (intent !== micIntent) return;
    stream = await navigator.mediaDevices.getUserMedia({ audio: true });
    if (intent !== micIntent) {
      stream.getTracks().forEach(track => track.stop());
      return;
    }
    const node = audio.createMediaStreamSource(stream);
    node.connect(analyser);
    node.connect(beatAnalyser);
    resetBeat();
    micInput = { mode, stream, node };
    if (mode === 'solo') {
      stop();
      display(position * 1000);
    }
    for (const track of stream.getAudioTracks()) {
      track.addEventListener('ended', () => {
        if (micInput?.stream !== stream) return;
        stopMic();
        setTransport();
        reportLive('The microphone disconnected. Select it again to reconnect.');
      }, { once: true });
    }
  } catch (error) {
    stream?.getTracks().forEach(track => track.stop());
    if (intent === micIntent) {
      reportLive(error.name === 'NotAllowedError' || error.name === 'SecurityError'
        ? 'Microphone access was denied. Allow it in your browser to try again.'
        : error.name === 'NotFoundError' || error.name === 'OverconstrainedError'
          ? 'No microphone was found. Connect one and try again.'
          : error.name === 'NotReadableError'
            ? 'The microphone is in use by another app. Close it and try again.'
            : 'Could not start the microphone. Check your input and try again.');
    }
  } finally {
    if (intent === micIntent) {
      micPending = null;
      setTransport();
    }
  }
}

async function togglePlayback() {
  reportLive();
  if (voice) {
    stop();
    setTransport();
    display(position * 1000);
    return;
  }
  const intent = ++playIntent;
  try {
    const audio = audioContext();
    await audio.resume();
    if (intent !== playIntent || loading || !recording) return;
    if (micPending === 'solo' || micInput?.mode === 'solo') stopMic();
    spotifySelected = false;
    if (Math.round(position * 1000) >= endMs) {
      position = 0;
      display(0);
    }
    launchVoice(position);
    document.dispatchEvent(new Event('waveline:local-play', { bubbles: true }));
  } catch {
    if (intent === playIntent) {
      const message = 'Playback could not start. Press Play to try again.';
      reportLive(message);
      report(message, false);
      setTransport();
    }
  }
}

function seek(ms) {
  if (!recording || loading) return;
  const keepPlaying = Boolean(voice);
  stop();
  const target = clamp(ms, 0, endMs);
  position = target === endMs ? recording.buffer.duration : target / 1000;
  display(target);
  if (keepPlaying && target < endMs) {
    try {
      launchVoice(position);
    } catch {
      report('Playback could not resume. Press Play to try again.');
    }
  }
  setTransport();
}

function install(buffer, name, demo = false) {
  stop();
  const channels = channelsOf(buffer);
  const title = demo ? DEMO_TITLE : (name.replace(/\.[^.]+$/u, '').trim() || name).slice(0, ui.title.maxLength);
  let tempo = null;
  try {
    tempo = Beat?.analyzeBuffer(channels, buffer.sampleRate) || null;
  } catch {
    // Tempo is an extra; the track still plays without it.
  }
  recording = { buffer, channels, demo, title, peaks: overview(channels, buffer.length), tempo };
  spotifySelected = false;
  resetBeat();
  loading = false;
  endMs = Math.max(1, Math.round(buffer.duration * 1000));
  position = 0;
  marked = displayed = null;
  lastPrint = '';
  lastAnalysis = null;
  ui.seek.max = endMs;
  ui.liveSeek.max = endMs;
  ui.duration.textContent = clock(endMs);
  ui.sourceName.textContent = name;
  ui.sourceName.title = name;
  ui.liveTrack.textContent = name;
  ui.liveTrack.title = name;
  ui.sourceKind.textContent = demo ? 'Synthesized demo' : 'Local audio';
  ui.title.value = title;
  ui.title.placeholder = title;
  ui.unavailable.hidden = Boolean(ink);
  setTransport();
  display(0);
}

async function openFile(file) {
  const intent = ++loadIntent;
  stop();
  stopMic();
  loading = true;
  ui.sourceKind.textContent = 'Opening audio…';
  report();
  reportLive();
  setTransport();
  display(position * 1000);
  let problem = 'decode';
  try {
    if (file.type && !/^(?:audio|video)\/|^application\/(?:ogg|octet-stream)$/u.test(file.type)) {
      problem = 'type';
      throw new Error('Not audio');
    }
    if (!file.size) {
      problem = 'empty';
      throw new Error('Empty file');
    }
    const bytes = await file.arrayBuffer();
    if (intent !== loadIntent) return;
    const buffer = await audioContext().decodeAudioData(bytes);
    if (intent !== loadIntent) return;
    if (!buffer.length || !Number.isFinite(buffer.duration)) throw new Error('Empty audio');
    install(buffer, file.name);
  } catch {
    if (intent !== loadIntent) return;
    loading = false;
    ui.sourceKind.textContent = recording ? (recording.demo ? 'Synthesized demo' : 'Local audio') : 'No audio loaded';
    const message = problem === 'type'
      ? `“${file.name}” is not an audio file. Choose an MP3, WAV, FLAC, OGG or M4A file.`
      : problem === 'empty'
        ? `“${file.name}” is empty. Choose an audio file with sound in it.`
        : `Could not open “${file.name}”. Your browser cannot decode it; try MP3, WAV or M4A.`;
    reportLive(message);
    report(message, false);
    setTransport();
  }
}

function useDemo() {
  ++loadIntent;
  stopMic();
  report();
  reportLive();
  install(demoBuffer, 'After Hours demo', true);
}

function redrawCover() {
  if (ink && recording) printSleeve(marked ?? clamp(Math.round(playhead() * 1000), 0, endMs));
}

ui.title.addEventListener('input', redrawCover);
ui.treatments.addEventListener('change', event => {
  treatment = event.target.value;
  redrawCover();
});
ui.palettes.addEventListener('change', event => {
  palette = event.target.value;
  redrawCover();
});
ui.formats.addEventListener('change', event => {
  if (!Object.hasOwn(FORMATS, event.target.value)) return;
  format = event.target.value;
  ui.exportSize.textContent = FORMATS[format].label;
});
ui.play.addEventListener('click', togglePlayback);
ui.livePlay.addEventListener('click', togglePlayback);
for (const slider of [ui.seek, ui.liveSeek]) {
  slider.addEventListener('input', () => seek(Number(slider.value)));
  slider.addEventListener('keydown', event => {
    const directions = { ArrowRight: 1, ArrowUp: 1, ArrowLeft: -1, ArrowDown: -1, PageUp: 5, PageDown: -5 };
    if (!(event.key in directions)) return;
    event.preventDefault();
    seek(Number(slider.value) + directions[event.key] * (event.shiftKey ? 5000 : 1000));
  });
}
ui.mic.addEventListener('click', () => toggleMic('solo'));
ui.playAlong.addEventListener('click', () => toggleMic('along'));
function pauseForSpotify() {
  stop();
  spotifySelected = true;
  display(position * 1000);
  setTransport();
}
window.addEventListener('waveline:spotify-play', pauseForSpotify);
document.addEventListener('waveline:spotify-play', event => {
  if (!event.bubbles) pauseForSpotify();
});
for (const button of ui.modes) {
  button.addEventListener('click', () => {
    visualizer.setMode(button.dataset.visualMode);
    for (const mode of ui.modes) mode.setAttribute('aria-pressed', String(mode === button));
  });
}

// Visuals follow the system reduced-motion setting until the listener picks Play or Pause.
const motionKey = 'waveline.visuals';
let visualsChoice = null;
try {
  const saved = localStorage.getItem(motionKey);
  if (saved === 'play' || saved === 'pause') visualsChoice = saved;
} catch {
  // Storage can be unavailable; the choice then lasts for this visit.
}

function syncVisuals() {
  const paused = visualsChoice ? visualsChoice === 'pause' : reducedMotion.matches;
  visualizer.setPaused(paused);
  const label = paused ? 'Play visuals' : 'Pause visuals';
  // The second word hides on narrow listeners; the accessible name stays whole.
  const wide = document.createElement('span');
  wide.className = 'wide-label';
  wide.textContent = ' visuals';
  ui.visualPause.replaceChildren(paused ? 'Play' : 'Pause', wide);
  ui.visualPause.setAttribute('aria-label', label);
  ui.visualPause.title = paused && !visualsChoice ? 'Paused because your device asks for reduced motion' : '';
  ui.listener.dataset.visuals = paused ? 'paused' : 'playing';
}

ui.visualPause.addEventListener('click', () => {
  visualsChoice = ui.visualPause.textContent === 'Play visuals' ? 'play' : 'pause';
  try {
    localStorage.setItem(motionKey, visualsChoice);
  } catch {
    // Keep the in-memory choice.
  }
  syncVisuals();
  ui.announcement.textContent = visualsChoice === 'play' ? 'Visuals playing.' : 'Visuals paused.';
});
reducedMotion.addEventListener('change', syncVisuals);

const theaterSiblings = [document.querySelector('.site-bar'), $('spotify'), $('cover-studio')];
function syncFullscreen() {
  const active = document.fullscreenElement === ui.listener || ui.listener.classList.contains('is-theater');
  ui.fullscreen.setAttribute('aria-pressed', String(active));
  ui.fullscreen.querySelector('span').textContent = active ? 'Exit full screen' : 'Full screen';
}

function setTheater(active) {
  ui.listener.classList.toggle('is-theater', active);
  for (const element of theaterSiblings) element.inert = active;
  syncFullscreen();
}

ui.fullscreen.addEventListener('click', async () => {
  if (document.fullscreenElement === ui.listener) {
    await document.exitFullscreen();
  } else if (ui.listener.classList.contains('is-theater')) {
    setTheater(false);
  } else {
    try {
      await ui.listener.requestFullscreen();
    } catch {
      setTheater(true);
    }
  }
});
document.addEventListener('fullscreenchange', syncFullscreen);
document.addEventListener('keydown', event => {
  if (event.key !== 'Escape' || !ui.listener.classList.contains('is-theater')) return;
  event.preventDefault();
  setTheater(false);
  ui.fullscreen.focus();
});
ui.volume.addEventListener('input', () => {
  if (gain) gain.gain.setTargetAtTime(Number(ui.volume.value) / 100, context.currentTime, .015);
});
ui.mark.addEventListener('click', () => {
  marked = clamp(Math.round(playhead() * 1000), 0, endMs);
  setTransport();
  display(playhead() * 1000);
  ui.announcement.textContent = `Pinned ${clock(marked, true)}.`;
});
ui.follow.addEventListener('click', () => {
  marked = null;
  setTransport();
  display(playhead() * 1000);
  ui.mark.focus();
  ui.announcement.textContent = 'Sleeve follows the playhead.';
});
function startDownload(blob, name) {
  const url = URL.createObjectURL(blob);
  const download = document.createElement('a');
  download.href = url;
  download.download = name;
  download.click();
  setTimeout(() => URL.revokeObjectURL(url), 1000);
}

ui.save.addEventListener('click', () => {
  if (displayed === null) return;
  const label = clock(displayed, true);
  const slug = coverTitle().normalize('NFKC').toLowerCase().replace(/[^\p{L}\p{N}]+/gu, '-').replace(/^-+|-+$/g, '');
  const size = FORMATS[format];
  const name = `${slug || 'waveline'}-${treatment}-${palette}-${label.replace(':', 'm').replace('.', 's')}${size.suffix}.png`;
  if (format !== 'square') {
    try {
      // Render now so the file matches the moment shown; encoding can finish afterwards.
      const canvas = format === 'master' ? renderMaster(displayed) : renderStory(displayed);
      ui.save.disabled = true;
      canvas.toBlob(blob => {
        setTransport();
        if (!blob) {
          report('The sleeve could not be saved. Try Save PNG again.');
          return;
        }
        startDownload(blob, name);
        ui.announcement.textContent = `${size.label} PNG download started for ${label}.`;
      }, 'image/png');
    } catch {
      setTransport();
      report('The sleeve could not be saved. Try Save PNG again.');
    }
    return;
  }
  try {
    // Encode the displayed pixels synchronously so the filename and image capture one frame.
    const png = ui.sleeve.toDataURL('image/png');
    const bytes = Uint8Array.from(atob(png.slice(png.indexOf(',') + 1)), char => char.charCodeAt(0));
    const blob = new Blob([bytes], { type: 'image/png' });
    const url = URL.createObjectURL(blob);
    const download = document.createElement('a');
    download.href = url;
    download.download = name;
    download.click();
    setTimeout(() => URL.revokeObjectURL(url), 1000);
    ui.announcement.textContent = `PNG download started for ${label}.`;
  } catch {
    report('The sleeve could not be saved. Try Save PNG again.');
  }
});

setTimeout(() => {
  if (!$('spotify-player').childElementCount) {
    $('spotify-initial-status').textContent = 'The Spotify player is unavailable here.';
  }
}, 8000);

ui.demo.addEventListener('click', () => {
  useDemo();
  ui.play.focus();
});
ui.liveDemo.addEventListener('click', () => {
  selectDemo();
  ui.livePlay.focus();
});
ui.sourceSpotify.addEventListener('click', selectSpotify);
ui.browse.addEventListener('click', () => ui.file.click());
ui.liveUpload.addEventListener('click', () => ui.file.click());
ui.file.addEventListener('change', () => {
  const [file] = ui.file.files;
  ui.file.value = '';
  if (file) openFile(file);
});
window.addEventListener('dragenter', event => {
  if (!event.dataTransfer.types.includes('Files')) return;
  event.preventDefault();
  dragDepth++;
  ui.dropZone.classList.add('dragging');
});
window.addEventListener('dragover', event => {
  if (!event.dataTransfer.types.includes('Files')) return;
  event.preventDefault();
  event.dataTransfer.dropEffect = 'copy';
});
window.addEventListener('dragleave', () => {
  dragDepth = Math.max(0, dragDepth - 1);
  if (!dragDepth) ui.dropZone.classList.remove('dragging');
});
window.addEventListener('drop', event => {
  if (!event.dataTransfer.files.length) return;
  event.preventDefault();
  dragDepth = 0;
  ui.dropZone.classList.remove('dragging');
  if (event.dataTransfer.files.length > 1) {
    reportLive('Drop one audio file at a time.');
    report('Drop one audio file at a time.', false);
    return;
  }
  openFile(event.dataTransfer.files[0]);
});

// Video clips: the visualizer canvas plus the audio that drives it, recorded in the browser.
const CLIP_SECONDS = 15;
const clipType = (() => {
  if (!window.MediaRecorder || !HTMLCanvasElement.prototype.captureStream) return '';
  const types = ['video/webm;codecs=vp9,opus', 'video/webm;codecs=vp8,opus', 'video/webm', 'video/mp4'];
  return types.find(type => MediaRecorder.isTypeSupported?.(type)) || '';
})();
let clip = null;

function clipName(type) {
  const slug = (recording && !(micInput?.mode === 'solo') ? coverTitle() : 'microphone')
    .normalize('NFKC').toLowerCase().replace(/[^\p{L}\p{N}]+/gu, '-').replace(/^-+|-+$/g, '');
  return `${slug || 'waveline'}-clip.${type.startsWith('video/mp4') ? 'mp4' : 'webm'}`;
}

function showClip() {
  if (!clipType) {
    ui.recordClip.disabled = true;
    ui.clipNote.textContent = 'This browser cannot record video clips. Try a current Chrome, Edge or Firefox.';
    ui.clipNote.hidden = false;
    return;
  }
  ui.recordClip.title = 'Record up to 15 s of the visuals with their sound';
  ui.recordClip.setAttribute('aria-pressed', String(Boolean(clip)));
  const wide = document.createElement('span');
  wide.className = 'wide-label';
  wide.textContent = ' clip';
  const rest = clip ? ` · ${Math.max(0, Math.ceil(clip.left))} s` : '';
  ui.recordClip.replaceChildren(clip ? 'Stop' : 'Record', wide, rest);
  ui.recordClip.setAttribute('aria-label', ui.recordClip.textContent);
}

async function startClip() {
  const canvas = $('visualizer');
  const audio = audioContext();
  const destination = audio.createMediaStreamDestination();
  gain.connect(destination);
  const mic = micInput?.node;
  mic?.connect(destination);
  // Start the loaded track when nothing is playing, so the clip has sound and motion.
  if (!voice && !micInput && recording && !loading) await togglePlayback();
  const video = canvas.captureStream(30);
  const stream = new MediaStream([...video.getVideoTracks(), ...destination.stream.getAudioTracks()]);
  const recorder = new MediaRecorder(stream, { mimeType: clipType, videoBitsPerSecond: 6e6 });
  const chunks = [];
  const started = performance.now();
  clip = { recorder, destination, video, mic, left: CLIP_SECONDS, timer: 0, keep: true };
  recorder.addEventListener('dataavailable', event => {
    if (event.data.size) chunks.push(event.data);
  });
  recorder.addEventListener('stop', () => {
    const finished = clip;
    clip = null;
    clearInterval(finished?.timer);
    video.getTracks().forEach(track => track.stop());
    try {
      gain?.disconnect(destination);
      finished?.mic?.disconnect(destination);
    } catch {
      // The context may already be closed.
    }
    showClip();
    if (!finished?.keep) return;
    if (!chunks.length) {
      reportLive('The clip came out empty. Try recording again.');
      return;
    }
    startDownload(new Blob(chunks, { type: chunks[0].type || clipType }), clipName(clipType));
    ui.announcement.textContent = 'Video clip download started.';
  });
  recorder.start(1000);
  clip.timer = setInterval(() => {
    if (!clip) return;
    clip.left = CLIP_SECONDS - (performance.now() - started) / 1000;
    if (clip.left <= 0) stopClip();
    else showClip();
  }, 250);
  ui.announcement.textContent = visualizer.paused
    ? 'Recording. Visuals are paused, so the clip holds a still frame.'
    : `Recording up to ${CLIP_SECONDS} seconds.`;
  showClip();
}

function stopClip(keep = true) {
  if (!clip || clip.recorder.state === 'inactive') return;
  clip.keep = keep;
  clip.recorder.stop();
}

ui.recordClip.addEventListener('click', async () => {
  if (clip) {
    stopClip();
    return;
  }
  reportLive();
  try {
    await startClip();
  } catch {
    clip?.video?.getTracks().forEach(track => track.stop());
    clip = null;
    showClip();
    reportLive('The clip could not start recording. Try again.');
  }
});
showClip();

window.addEventListener('pagehide', () => {
  stopClip(false);
  visualizer.stop();
  stop();
  stopMic();
  if (loading) {
    ++loadIntent;
    loading = false;
    ui.sourceKind.textContent = recording?.demo ? 'Synthesized demo' : 'Local audio';
  }
  if (context) {
    void context.close().catch(() => {});
    context = gain = analyser = beatAnalyser = null;
    cancelAnimationFrame(beatFrame);
    beatFrame = 0;
  }
});
window.addEventListener('pageshow', event => {
  if (!event.persisted) return;
  setTheater(false);
  setTransport();
  display(position * 1000);
  visualizer.start();
});
syncVisuals();
visualizer.start();

try {
  demoBuffer = makeDemo();
  useDemo();
} catch {
  ui.sourceKind.textContent = 'No audio loaded';
  ui.sourceName.textContent = 'Load a local file';
  ui.unavailable.hidden = false;
  reportLive('The demo could not open. Try a local audio file.');
  report('The demo could not open. Try a local audio file.', false);
}
