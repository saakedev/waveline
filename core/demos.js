// The built-in tracks. Each is written as data and played by a small studio of native
// audio nodes, so there is no recording to download or license.
import afterHours from './demos/after-hours.js';
import glasshouse from './demos/glasshouse.js';
import lowTide from './demos/low-tide.js';
import substation from './demos/substation.js';
import { createKit } from './demos/kit.js';
import { createMaster } from './demos/master.js';
import { createDesk, mix } from './demos/studio.js';

export const TRACKS = [afterHours, lowTide, substation, glasshouse];

const length = track => track.bars * track.beat * 4 + track.ring;

export const DEMOS = TRACKS.map(track => ({
  id: track.id,
  title: track.title,
  artist: 'Waveline',
  bpm: track.bpm,
  seconds: Math.round(length(track) * 100) / 100,
  blurb: track.blurb,
}));

// Hands the thread back now and then, so the page keeps moving while a track is made.
function createBreather(slice = 12) {
  const pause = () => globalThis.scheduler?.yield?.() ?? new Promise(resolve => setTimeout(resolve, 0));
  let since = performance.now();
  return async () => {
    if (performance.now() - since < slice) return;
    await pause();
    since = performance.now();
  };
}

// What one stretch of the track plays, by the time each note starts.
function between(part, from, to) {
  return Object.fromEntries(Object.entries(part).map(([name, items]) => [name, items.filter(item => item.time >= from && item.time < to)]));
}

// Fills in the channels a stretch leaves silent, so a track can wire every channel every time.
const orEmpty = part => new Proxy(part, { get: (target, name) => target[name] || [] });

// The last of a stretch's echoes, far below the music that plays over them, close to nothing.
function fadeOut(data, count) {
  for (let i = 0; i < count; i++) data[data.length - 1 - i] *= i / count;
}

// Renders a track and resolves with a stereo AudioBuffer.
//
// The track is rendered in stretches side by side, each on its own offline context, then
// laid end to end with their echoes overlapping and mastered in order.
//   onProgress  gets 0 to 1 as stretches finish.
//   onHead      gets a buffer of the first stretch as soon as it is ready. It matches the
//               start of the finished buffer sample for sample, so playback can begin
//               there and move over at the same position.
//   signal      an AbortSignal, for when the listener picks something else meanwhile.
//   lanes       how many stretches to render at once.
//   only        channel names to keep, for checking one part of a mix.
export async function renderDemo(id, {
  sampleRate = 44100,
  onProgress,
  onHead,
  signal,
  OfflineContext = globalThis.OfflineAudioContext || globalThis.webkitOfflineAudioContext,
  lanes = Math.max(2, Math.min(6, globalThis.navigator?.hardwareConcurrency || 4)),
  only,
} = {}) {
  const track = TRACKS.find(item => item.id === id);
  if (!track) throw new Error(`There is no demo called ${id}.`);
  if (!OfflineContext) throw new Error('This browser cannot make the demo tracks.');
  // Anything above 48 kHz costs memory and adds nothing that can be heard.
  const rate = Math.min(48000, sampleRate);
  const total = Math.ceil(length(track) * rate);
  // Each stretch opens a hair before its bar, because loose timing can play a note early.
  const starts = track.sections.map(bar => (bar ? Math.round((bar * 4 - 1 / 32) * track.beat * rate) : 0));
  const { hits, lines } = track.compose();
  const kicks = (hits.kick || []).filter(hit => hit.sound !== 'boom').map(hit => hit.time);
  const breathe = createBreather();
  const kit = createKit(rate, track.voices);
  const response = track.response(rate);

  const sizes = starts.map((from, index) => Math.min(total, (starts[index + 1] ?? total) + Math.ceil(track.tail * rate)) - from);
  // The desk mixes every channel here before copying it out, instead of claiming fresh memory.
  const scratch = [0, 1].map(() => new Float32Array(Math.max(...sizes)));

  async function prepare(index) {
    const start = starts[index] / rate;
    const end = index + 1 < starts.length ? starts[index + 1] / rate : Infinity;
    const part = { hits: orEmpty(between(hits, start, end)), lines: orEmpty(between(lines, start, end)) };
    for (const { sound } of Object.values(part.hits).flat()) {
      kit(sound);
      await breathe();
    }
    const context = new OfflineContext(2, sizes[index], rate);
    const desk = createDesk(context, { start, seconds: sizes[index] / rate, kicks, scratch, only });
    track.wire(desk, part, kit, response);
    for (const job of desk.jobs) {
      job();
      await breathe();
    }
    signal?.throwIfAborted();
    return context;
  }

  // Stretches are prepared one after another and render side by side, `lanes` at a time.
  const pending = [];
  let prepared = null;
  starts.forEach((_, index) => {
    prepared = Promise.all([prepared, pending[index - lanes]]).then(() => prepare(index));
    pending[index] = prepared.then(context => context.startRendering());
    pending[index].catch(() => {});
  });

  const left = new Float32Array(total);
  const right = new Float32Array(total);
  const master = createMaster(left, right, rate, track.master);
  let result = null;
  for (let index = 0; index < starts.length; index++) {
    const part = await pending[index];
    signal?.throwIfAborted();
    pending[index] = null;
    await breathe();
    [left, right].forEach((target, side) => {
      const data = part.getChannelData(side);
      fadeOut(data, Math.round(rate * .3));
      mix(target, data, starts[index]);
    });
    await breathe();
    const last = index === starts.length - 1;
    const until = last ? total : starts[index + 1];
    let ready = 0;
    for (let at = starts[index]; at < until; await breathe()) {
      at = Math.min(until, at + rate * 2);
      ready = master.run(at, last && at === until);
    }
    const wrap = size => {
      const buffer = new OfflineContext(2, 1, rate).createBuffer(2, size, rate);
      buffer.copyToChannel(left.subarray(0, size), 0);
      buffer.copyToChannel(right.subarray(0, size), 1);
      return buffer;
    };
    if (last) result = wrap(total);
    else if (index === 0) onHead?.(wrap(ready));
    onProgress?.((index + 1) / starts.length);
  }
  return result;
}
