'use strict';

const $ = id => document.getElementById(id);
const ui = {
  sleeve: $('sleeve'), wave: $('wave'), seek: $('seek'), elapsed: $('elapsed'), duration: $('duration'),
  proofTime: $('proof-time'), proofMode: $('proof-mode'), windowMode: $('window-mode'),
  sourceName: $('source-name'), sourceKind: $('source-kind'), error: $('error'), unavailable: $('unavailable'),
  play: $('play'), volume: $('volume'), mark: $('mark'), follow: $('follow'), save: $('save'),
  demo: $('demo'), browse: $('browse'), file: $('file'), dropZone: $('drop-zone'), announcement: $('announcement'),
};
const ink = ui.sleeve.getContext('2d', { alpha: false });
const timeline = ui.wave.getContext('2d');
const reducedMotion = matchMedia('(prefers-reduced-motion: reduce)');
const TAU = Math.PI * 2;
const WINDOW_SECONDS = 1.6;
const COLUMNS = 148;
const SIZE = 1200;
const MONO = 'Consolas, "Liberation Mono", monospace';
const clamp = (value, low, high) => Math.min(high, Math.max(low, value));

let context;
let gain;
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
let frame = 0;
let lastPaint = 0;
let dragDepth = 0;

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
  const roots = [110, 130.813, 98, 146.832];
  const melody = [2, 3, 1, 4, 2.5, 1.5, 3, 2];
  for (let i = 0; i < buffer.length; i++) {
    const t = i / rate;
    if (t >= 18.25 && t < 20.25) continue;
    const chord = Math.min(3, Math.floor(t / 6));
    const root = roots[chord];
    const bar = t % 6;
    const envelope = Math.min(1, bar * 7, (6 - bar) * 7, t * 14, (24 - t) * 4);
    const rest = t < 18.25 ? Math.min(1, (18.25 - t) * 13) : Math.min(1, (t - 20.25) * 4);
    const beatPhase = t % 0.6;
    const kick = Math.sin(TAU * (46 * beatPhase + 2.7 * (1 - Math.exp(-beatPhase * 24)))) * Math.exp(-beatPhase * 18);
    const notePhase = t % 0.3;
    const note = root * melody[Math.floor(t / 0.3) % melody.length];
    const pluck = (1 - Math.exp(-notePhase * 180)) * Math.exp(-notePhase * 8);
    const lead = (Math.sin(TAU * note * notePhase) + .24 * Math.sin(TAU * note * 2 * notePhase)) * pluck;
    const low = Math.sin(TAU * t * root * .5) * (.65 + .35 * Math.cos(TAU * beatPhase / .6));
    const pad = Math.sin(TAU * t * root * 1.5 + .6 * Math.sin(t * 1.7));
    const side = .057 * Math.sin(TAU * t * root * 2 + Math.sin(t * 2.8));
    const mid = .19 * kick + .17 * lead + .13 * low + .075 * pad;
    left[i] = (mid + side) * envelope * rest;
    right[i] = (mid - side) * envelope * rest;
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
  return {
    columns, silent, peak, rms: Math.sqrt(total / (count * record.channels.length)),
    bands: silent ? null : spectrum(record.channels, start, count, rate),
  };
}

// Average spectral power across channels and overlapping Hann-windowed frames.
function spectrum(channels, start, windowLength, rate) {
  const size = 1024;
  const edges = [0, 120, 350, 900, 2400, 5800, Infinity];
  const bands = new Float64Array(edges.length - 1);
  const real = new Float64Array(size);
  const imag = new Float64Array(size);
  for (let frameIndex = 0; frameIndex < 12; frameIndex++) {
    const center = start + Math.floor((frameIndex + .5) * windowLength / 12);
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
        bands[band] += real[bin] ** 2 + imag[bin] ** 2;
      }
    }
  }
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

// One fixed paper stock. Only the impression and its time label are redrawn.
const stock = document.createElement('canvas');
stock.width = stock.height = SIZE;
const paper = stock.getContext('2d');
paper.fillStyle = '#d9d7f2';
paper.fillRect(0, 0, SIZE, SIZE);
for (let i = 0; i < 16000; i++) {
  const x = Math.floor(dotNoise(i, 299) * SIZE);
  const y = Math.floor(dotNoise(i, 97) * SIZE);
  paper.fillStyle = i % 3 ? '#44417c0c' : '#ffffff40';
  paper.fillRect(x, y, i % 11 === 0 ? 2 : 1, 1);
}
paper.strokeStyle = '#918bbd';
paper.lineWidth = 1;
paper.strokeRect(37.5, 37.5, 1125, 1125);
line(paper, 67, 139.5, 1133, 139.5);
line(paper, 67, 1057.5, 1133, 1057.5);
paper.fillStyle = '#2c284d';
paper.font = '68px Georgia, serif';
paper.fillText('Waveline', 66, 116);
paper.textAlign = 'right';
paper.font = `20px ${MONO}`;
paper.fillText('PCM ETCHING', 1133, 108);
paper.fillText('1.6 S WINDOW', 1133, 1115);
paper.textAlign = 'left';

function etch(analysis) {
  const { columns, rms, peak, bands } = analysis;
  const glyphs = '.:;+=x%#';
  const palette = ['#7463a4', '#64518e', '#54407e', '#48346e', '#3c2a60', '#30214f'];
  const high = bands[3] + bands[4] + bands[5];
  const low = bands[0] + bands[1];
  const weight = clamp(Math.sqrt(rms * 5), .14, 1);
  const grid = 7.65;
  ink.font = `600 13px ${MONO}`;
  ink.textAlign = 'center';
  ink.textBaseline = 'middle';

  for (let row = -55; row <= 55; row++) {
    for (let col = -65; col <= 65; col++) {
      const x = col * grid;
      const y = row * grid;
      const theta = Math.atan2(y * 1.12, x);
      const phase = (theta + Math.PI) / TAU;
      const index = Math.min(COLUMNS - 1, Math.floor(phase * COLUMNS));
      const local = columns[index];
      const lift = local.level / Math.max(.001, peak);
      const r = Math.hypot(x, y * 1.12);
      const twist = Math.sin(theta * (3 + high * 6) - r * .009) * (28 + 17 * low);
      const ridge = r + twist + Math.cos(theta * 7 + r * .018) * (5 + 25 * lift);
      const outer = 415 + 40 * Math.sin(theta * 3 + bands[2] * 4) + 49 * lift;
      const inner = 77 + 19 * Math.sin(theta * 4 + bands[0] * 3) + 16 * lift;
      if (ridge < inner || ridge > outer) continue;
      const gate = clamp((outer - ridge) / 70, 0, 1) * clamp((ridge - inner) / 40, 0, 1);
      const grooves = .5 + .5 * Math.cos(ridge * (.155 + high * .11));
      const weave = .5 + .5 * Math.cos(theta * (9 + 9 * bands[1]) + r * .026 + lift * 5);
      const random = dotNoise(col, row);
      const density = gate * (.10 + .57 * grooves ** 2 + .16 * weave + .22 * lift) * (.64 + .36 * weight);
      if (random > density) continue;
      const tone = clamp(Math.floor((density * .74 + random * .26) * palette.length), 0, palette.length - 1);
      const glyph = clamp(Math.floor((density + (1 - random) * .14) * glyphs.length), 0, glyphs.length - 1);
      ink.fillStyle = palette[tone];
      ink.fillText(glyphs[glyph], 576 + x, 538 + y);
    }
  }
  ink.textAlign = 'left';
  ink.textBaseline = 'alphabetic';
}

function printSleeve(ms) {
  if (!recording || displayed === ms) return;
  displayed = ms;
  const analysis = captureWindow(recording, ms);
  ink.drawImage(stock, 0, 0);
  if (!analysis.silent) etch(analysis);

  ink.lineWidth = 1;
  ink.strokeStyle = '#9f97c5';
  line(ink, 160, 959.5, 1040, 959.5);
  ink.strokeStyle = '#6352a1';
  for (let i = 0; i < analysis.columns.length; i++) {
    const { low, high } = analysis.columns[i];
    if (high - low <= .00001) continue;
    const x = 160 + i * (880 / (COLUMNS - 1));
    line(ink, x, 959 - high * 65, x, 959 - low * 65);
  }

  // Registration point and stylus, aligned with the center of the sample trace.
  ink.strokeStyle = '#89505e';
  ink.lineWidth = 1.5;
  line(ink, 1015, 349, 976, 349);
  line(ink, 976, 349, 917, 408);
  ink.beginPath();
  ink.arc(917, 408, 7, 0, TAU);
  ink.stroke();
  line(ink, 600, 974, 600, 989);
  ink.fillStyle = '#89505e';
  ink.beginPath();
  ink.arc(1015, 349, 2.7, 0, TAU);
  ink.fill();

  const label = clock(ms, true);
  ink.fillStyle = '#30294e';
  ink.font = `21px ${MONO}`;
  ink.fillText(`MOMENT  ${label}`, 67, 1115);
  if (analysis.silent) {
    ink.fillStyle = '#695c93';
    ink.textAlign = 'center';
    ink.font = `20px ${MONO}`;
    ink.fillText('SILENCE', 600, 551);
    ink.textAlign = 'left';
  }
  ui.proofTime.textContent = label;
  ui.windowMode.textContent = analysis.silent ? 'Silence in PCM window' : '1.6 s PCM window';
  ui.sleeve.setAttribute('aria-label', `Record sleeve at ${label}. ${analysis.silent ? 'Silent window.' : 'Etched from the audio waveform and spectrum.'}`);
}

function drawTimeline(ms) {
  const { width, height } = ui.wave;
  const fraction = endMs ? ms / endMs : 0;
  timeline.clearRect(0, 0, width, height);
  timeline.strokeStyle = '#4c445f';
  timeline.lineWidth = 1;
  line(timeline, 0, height / 2, width, height / 2);
  if (!recording) return;
  const { peaks } = recording;
  const spacing = width / peaks.length;
  const max = Math.max(.001, ...peaks);
  for (let i = 0; i < peaks.length; i++) {
    const bar = Math.max(3, (height - 9) * Math.sqrt(peaks[i] / max));
    const x = i * spacing + 1;
    timeline.fillStyle = x / width <= fraction ? '#c7c0fb' : '#655a82';
    timeline.fillRect(x, (height - bar) / 2, spacing - 2.5, bar);
  }
  if (marked !== null) {
    const x = clamp(marked / endMs * width, 2, width - 2);
    timeline.strokeStyle = '#dc9b90';
    timeline.lineWidth = 2;
    line(timeline, x, 0, x, height);
  }
  const x = clamp(fraction * width, 1, width - 1);
  timeline.strokeStyle = '#e8e2ff';
  timeline.lineWidth = 2;
  line(timeline, x, 0, x, height);
}

function setTransport() {
  const paused = !voice;
  ui.play.setAttribute('aria-label', paused ? 'Play' : 'Pause');
  ui.play.classList.toggle('is-playing', !paused);
  const disabled = !recording || loading;
  for (const element of [ui.play, ui.seek, ui.mark]) element.disabled = disabled;
  ui.save.disabled = disabled || !ink;
  ui.follow.hidden = marked === null;
  ui.follow.disabled = disabled;
  ui.demo.hidden = !demoBuffer || (!loading && recording?.demo);
  ui.proofMode.textContent = marked === null ? 'Playhead' : 'Marked';
}

function playhead() {
  return voice ? clamp(voice.offset + context.currentTime - voice.started, 0, recording.buffer.duration) : position;
}

function display(ms, refresh = true) {
  const shown = clamp(Math.round(ms), 0, endMs);
  ui.seek.value = shown;
  ui.seek.setAttribute('aria-valuetext', `${clock(shown, true)} of ${clock(endMs, true)}`);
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

function report(message = '') {
  ui.error.textContent = message;
  ui.error.hidden = !message;
}

async function togglePlayback() {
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
    if (Math.round(position * 1000) >= endMs) {
      position = 0;
      display(0);
    }
    launchVoice(position);
  } catch {
    if (intent === playIntent) report('Playback could not start. Press Play to try again.');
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
  recording = { buffer, channels, demo, peaks: overview(channels, buffer.length) };
  loading = false;
  endMs = Math.max(1, Math.round(buffer.duration * 1000));
  position = 0;
  marked = displayed = null;
  ui.seek.max = endMs;
  ui.duration.textContent = clock(endMs);
  ui.sourceName.textContent = name;
  ui.sourceName.title = name;
  ui.sourceKind.textContent = demo ? 'Synthesized demo' : 'Local audio';
  ui.unavailable.hidden = Boolean(ink);
  setTransport();
  display(0);
}

async function openFile(file) {
  const intent = ++loadIntent;
  stop();
  loading = true;
  ui.sourceKind.textContent = 'Opening audio…';
  report();
  setTransport();
  display(position * 1000);
  try {
    if (!file.size) throw new Error('Empty file');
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
    report(`Could not open “${file.name}”. Choose a non-empty audio file your browser can play.`);
    setTransport();
  }
}

function useDemo() {
  ++loadIntent;
  report();
  install(demoBuffer, 'Waveline demo', true);
}

ui.play.addEventListener('click', togglePlayback);
ui.seek.addEventListener('input', () => seek(Number(ui.seek.value)));
ui.seek.addEventListener('keydown', event => {
  const directions = { ArrowRight: 1, ArrowUp: 1, ArrowLeft: -1, ArrowDown: -1, PageUp: 5, PageDown: -5 };
  if (!(event.key in directions)) return;
  event.preventDefault();
  seek(Number(ui.seek.value) + directions[event.key] * (event.shiftKey ? 5000 : 1000));
});
ui.volume.addEventListener('input', () => {
  if (gain) gain.gain.setTargetAtTime(Number(ui.volume.value) / 100, context.currentTime, .015);
});
ui.mark.addEventListener('click', () => {
  marked = clamp(Math.round(playhead() * 1000), 0, endMs);
  setTransport();
  display(playhead() * 1000);
  ui.announcement.textContent = `Marked ${clock(marked, true)}.`;
});
ui.follow.addEventListener('click', () => {
  marked = null;
  setTransport();
  display(playhead() * 1000);
  ui.mark.focus();
  ui.announcement.textContent = 'Sleeve follows the playhead.';
});
ui.save.addEventListener('click', () => {
  if (displayed === null) return;
  const label = clock(displayed, true);
  const name = `waveline-${label.replace(':', 'm').replace('.', 's')}.png`;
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

ui.demo.addEventListener('click', () => {
  useDemo();
  ui.play.focus();
});
ui.browse.addEventListener('click', () => ui.file.click());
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
    report('Drop one audio file at a time.');
    return;
  }
  openFile(event.dataTransfer.files[0]);
});

try {
  demoBuffer = makeDemo();
  useDemo();
} catch {
  ui.sourceKind.textContent = 'No audio loaded';
  ui.sourceName.textContent = 'Load a local file';
  ui.unavailable.hidden = false;
  report('The demo could not open. Try a local audio file.');
}
