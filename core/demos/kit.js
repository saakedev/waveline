// One-shot sounds, drawn sample by sample: drums, struck keys, plucks and transitions.
// Each returns { left, right } at the given rate. Sustained parts (bass, pads, leads) are
// native audio nodes instead, in studio.js.
import { hertz, seeded } from './theory.js';

const TAU = Math.PI * 2;
const TABLE_SIZE = 4096;
const SINE = Float32Array.from({ length: TABLE_SIZE + 1 }, (_, i) => Math.sin(TAU * i / TABLE_SIZE));

// `turns` is phase in whole turns, not radians, and never negative.
function sine(turns) {
  const position = (turns - (turns | 0)) * TABLE_SIZE;
  const index = position | 0;
  return SINE[index] + (SINE[index + 1] - SINE[index]) * (position - index);
}

// What to multiply by each sample to fall to a third in `seconds`. Envelopes below keep a
// running product, because calling Math.exp for every sample is most of the cost otherwise.
const falling = (seconds, rate) => Math.exp(-1 / (seconds * rate));

// White noise is cut from one shared reel, starting somewhere different for every seed.
let reel = null;
function noise(length, seed) {
  if (!reel) {
    const random = seeded(1);
    reel = Float32Array.from({ length: 262144 }, () => random() * 2 - 1);
  }
  const out = new Float32Array(length);
  let at = Math.floor(seeded(seed)() * (reel.length / 2));
  for (let filled = 0; filled < length; at = 0) {
    const piece = reel.subarray(at, at + length - filled);
    out.set(piece, filled);
    filled += piece.length;
  }
  return out;
}

function filter(data, rate, type, frequency, q = .707) {
  const w = TAU * Math.min(frequency, rate * .45) / rate;
  const cos = Math.cos(w);
  const alpha = Math.sin(w) / (2 * q);
  const a0 = 1 + alpha;
  const middle = { low: 1 - cos, high: -1 - cos, band: 0 }[type] / a0;
  const first = type === 'band' ? alpha / a0 : Math.abs(middle) / 2;
  const last = type === 'band' ? -first : first;
  const a1 = -2 * cos / a0;
  const a2 = (1 - alpha) / a0;
  let x1 = 0;
  let x2 = 0;
  let y1 = 0;
  let y2 = 0;
  for (let i = 0; i < data.length; i++) {
    const x = data[i];
    const y = first * x + middle * x1 + last * x2 - a1 * y1 - a2 * y2;
    x2 = x1;
    x1 = x;
    y2 = y1;
    y1 = y;
    data[i] = y;
  }
  return data;
}

// State variable filter whose cutoff moves: `cutoff(t)` is read every 32 samples.
function sweep(data, rate, type, cutoff, q = .707) {
  const k = 1 / q;
  const keepLow = type === 'low' ? 1 : 0;
  const keepBand = type === 'band' ? k : 0;
  let low = 0;
  let band = 0;
  for (let from = 0; from < data.length; from += 32) {
    const g = Math.tan(Math.PI * Math.min(cutoff(from / rate), rate * .45) / rate);
    const a = 1 / (1 + g * (g + k));
    const end = Math.min(data.length, from + 32);
    for (let i = from; i < end; i++) {
      const high = (data[i] - (g + k) * band - low) * a;
      const mid = g * high + band;
      const bottom = g * mid + low;
      band = g * high + mid;
      low = g * mid + bottom;
      data[i] = keepLow * bottom + keepBand * mid;
    }
  }
  return data;
}

// Closes the last few milliseconds, so nothing ends on a click.
function close(data, rate) {
  const closing = Math.min(data.length, Math.round(rate * .008));
  for (let i = 0; i < closing; i++) data[data.length - 1 - i] *= i / closing;
  return data;
}

// Scales a drum to a peak of 1, so levels are set on the desk and not here.
function finish(rate, left, right = left) {
  const sides = left === right ? [left] : [left, right];
  let peak = 1e-9;
  for (const data of sides) for (let i = 0; i < data.length; i++) peak = Math.max(peak, Math.abs(data[i]));
  for (const data of sides) {
    for (let i = 0; i < data.length; i++) data[i] /= peak;
    close(data, rate);
  }
  return { left, right };
}

const single = data => ({ left: data, right: data });
const samples = (rate, seconds) => Math.ceil(rate * seconds);

export function kick(rate, { low = 48, drop = 130, snap = .016, sag = 26, hold = .05, decay = .13, drive = 1.7, click = .22, seconds = .48 } = {}) {
  const data = new Float32Array(samples(rate, seconds));
  const tick = filter(noise(samples(rate, .03), 11), rate, 'low', 5200);
  const [snapFall, sagFall, bodyFall, tickFall] = [snap, .06, decay, .0035].map(time => falling(time, rate));
  let [snapping, sagging, body, ticking] = [drop, sag, 1, click];
  let turns = 0;
  for (let i = 0; i < data.length; i++) {
    turns += (low + (snapping *= snapFall) + (sagging *= sagFall)) / rate;
    if (i > hold * rate) body *= bodyFall;
    data[i] = Math.tanh(drive * sine(turns) * body) * Math.min(1, i / rate * 2500);
    if (i < tick.length) data[i] += tick[i] * (ticking *= tickFall);
  }
  return finish(rate, data);
}

// Three quick bursts and a tail: several hands, not quite together.
export function clap(rate, { tone = 1250, tail = .085, seconds = .42, seed = 21 } = {}) {
  const bursts = [0, .0105, .0215, .031].map(time => Math.round(time * rate));
  const burstFall = falling(.0042, rate);
  const tailFall = falling(tail, rate);
  const side = offset => {
    const data = noise(samples(rate, seconds), seed + offset);
    let burst = 0;
    let ring = 0;
    for (let i = 0; i < data.length; i++) {
      if (bursts.includes(i)) burst = 1;
      if (i === bursts[3]) ring = .62;
      data[i] *= Math.max(burst, ring);
      burst *= burstFall;
      ring *= tailFall;
    }
    const bright = filter(filter(data.slice(), rate, 'high', 2800), rate, 'low', 9500);
    filter(filter(data, rate, 'band', tone, .8), rate, 'high', 420);
    for (let i = 0; i < data.length; i++) data[i] += .4 * bright[i];
    return data;
  };
  return finish(rate, side(0), side(1));
}

export function snare(rate, { tone = 186, ring = .075, crack = .11, body = .8, hiss = .55, seconds = .4, seed = 31 } = {}) {
  const falls = [.011, .008, ring, ring * .55, .02, crack].map(time => falling(time, rate));
  const side = offset => {
    const data = noise(samples(rate, seconds), seed + offset);
    filter(filter(data, rate, 'high', 1100), rate, 'low', 11000);
    let [bend, bendHigh, skin, skinHigh, snap, wires] = [.55, .3, 1, .5, .75, .5];
    let low = 0;
    let high = 0;
    for (let i = 0; i < data.length; i++) {
      low += tone * (1 + (bend *= falls[0])) / rate;
      high += tone * 1.78 * (1 + (bendHigh *= falls[1])) / rate;
      const drum = sine(low) * (skin *= falls[2]) + sine(high) * (skinHigh *= falls[3]);
      const rattle = data[i] * ((snap *= falls[4]) + (wires *= falls[5]));
      data[i] = Math.tanh(1.5 * (body * drum + hiss * rattle)) * Math.min(1, i / rate * 4000);
    }
    return data;
  };
  return finish(rate, side(0), side(1));
}

// Six square waves that share no common pitch, the way drum machines make cymbals.
function metal(length, rate, base, seed) {
  const random = seeded(seed);
  const out = new Float32Array(length);
  for (const ratio of [1, 1.483, 1.8, 2.546, 2.63, 3.897]) {
    const step = base * ratio / rate;
    let turns = random();
    for (let i = 0; i < length; i++) {
      turns += step;
      if (turns >= 1) turns -= 1;
      out[i] += turns < .5 ? 1 / 6 : -1 / 6;
    }
  }
  return out;
}

export function hat(rate, { decay = .022, hold = 0, base = 410, floor = 6400, top = 10000, air = .55, seconds = decay * 7 + hold, seed = 41 } = {}) {
  const length = samples(rate, seconds);
  const ring = metal(length, rate, base, seed);
  const fall = falling(decay, rate);
  // An open hat eases down while it is held, then shuts.
  const ease = hold ? falling(hold * 2.3, rate) : 1;
  const side = offset => {
    const data = noise(length, seed + 1 + offset);
    for (let i = 0; i < length; i++) data[i] = air * data[i] + (1 - air) * ring[i];
    filter(filter(data, rate, 'high', floor), rate, 'high', floor * .8);
    filter(data, rate, 'low', top, .6);
    let level = 1;
    for (let i = 0; i < length; i++) {
      level *= i < hold * rate ? ease : fall;
      data[i] *= level * Math.min(1, i / rate * 3000);
    }
    return data;
  };
  return finish(rate, side(0), side(1));
}

export function shaker(rate, { attack = .02, decay = .03, tone = 6800, seed = 51 } = {}) {
  const data = noise(samples(rate, attack + decay * 6), seed);
  filter(filter(data, rate, 'band', tone, .7), rate, 'high', 3200);
  const fall = falling(decay, rate);
  let level = 1;
  for (let i = 0; i < data.length; i++) {
    const t = i / rate;
    if (t >= attack) level *= fall;
    data[i] *= t < attack ? (t / attack) ** 2 : level;
  }
  return finish(rate, data);
}

export function conga(rate, { note = 57, decay = .15, slap = .25, seed = 61 } = {}) {
  const data = filter(noise(samples(rate, decay * 6), seed), rate, 'band', 2100, .9);
  const falls = [.014, decay, decay * .4, .006].map(time => falling(time, rate));
  let [bend, skin, edge, hand] = [.16, 1, .3, slap * 3];
  let turns = 0;
  for (let i = 0; i < data.length; i++) {
    turns += hertz(note) * (1 + (bend *= falls[0])) / rate;
    data[i] = Math.min(1, i / rate * 1500)
      * (sine(turns) * (skin *= falls[1]) + sine(turns * 1.51) * (edge *= falls[2]) + data[i] * (hand *= falls[3]));
  }
  return finish(rate, data);
}

export function rim(rate, { tone = 1720, seed = 71 } = {}) {
  const data = filter(noise(samples(rate, .09), seed), rate, 'band', 3400, .8);
  const woodFall = falling(.011, rate);
  const tickFall = falling(.004, rate);
  let wood = 1;
  let tick = 1.2;
  for (let i = 0; i < data.length; i++) {
    const t = i / rate;
    const knock = (sine(tone * t) + .8 * sine(tone * .292 * t)) * (wood *= woodFall);
    data[i] = Math.tanh(1.6 * (knock + data[i] * (tick *= tickFall))) * Math.min(1, t * 5000);
  }
  return finish(rate, data);
}

// Crash and ride: metal and noise that darkens as it rings.
export function cymbal(rate, { decay = .7, base = 460, floor = 3600, air = .6, strike = .4, seconds = decay * 4, seed = 81 } = {}) {
  const length = samples(rate, seconds);
  const ring = metal(length, rate, base, seed + 5);
  const ringFall = falling(decay, rate);
  const strikeFall = falling(.02, rate);
  const side = offset => {
    const data = noise(length, seed + offset);
    for (let i = 0; i < length; i++) data[i] = air * data[i] + (1 - air) * ring[i];
    filter(data, rate, 'high', floor);
    sweep(data, rate, 'low', t => 4000 + 9000 * Math.exp(-t / (decay * .9)), .6);
    let ringing = 1;
    let hit = strike;
    for (let i = 0; i < length; i++) data[i] *= ((ringing *= ringFall) + (hit *= strikeFall)) * Math.min(1, i / rate * 1200);
    return data;
  };
  return finish(rate, side(0), side(1));
}

export function reversed(sample) {
  const left = sample.left.slice().reverse();
  return { left, right: sample.right === sample.left ? left : sample.right.slice().reverse() };
}

// Noise climbing (or falling) through a band-pass filter, for the bars before a change.
export function riser(rate, { seconds = 4, from = 350, to = 9000, curve = 2.2, q = 1.1, seed = 91 } = {}) {
  const side = offset => {
    const data = noise(samples(rate, seconds), seed + offset);
    sweep(data, rate, 'band', t => from * (to / from) ** (t / seconds), q);
    let level = 0;
    for (let i = 0; i < data.length; i++) {
      const t = i / rate;
      if (i % 32 === 0) level = (to > from ? t / seconds : 1 - t / seconds) ** curve;
      data[i] *= level * Math.min(1, t * 200, (seconds - t) * 40);
    }
    return data;
  };
  return finish(rate, side(0), side(1));
}

// A wave on a beach: noise that opens as it comes in and drags back out, panning as it goes.
export function wave(rate, { seconds = 12, seed = 131 } = {}) {
  const side = offset => {
    const data = noise(samples(rate, seconds), seed + offset);
    sweep(data, rate, 'low', t => {
      const along = t / seconds;
      return 300 + 9000 * (along < .3 ? (along / .3) ** 2 : ((1 - along) / .7) ** 1.6);
    }, .6);
    filter(data, rate, 'high', 160);
    let level = 0;
    for (let i = 0; i < data.length; i++) {
      if (i % 32 === 0) {
        const along = i / data.length;
        level = (along < .3 ? (along / .3) ** 1.5 : ((1 - along) / .7) ** 1.3) * (1 + (offset ? .35 : -.35) * Math.sin(along * 7));
      }
      data[i] *= level;
    }
    return data;
  };
  return finish(rate, side(0), side(1));
}

export function boom(rate, { from = 88, low = 40, decay = .55, wash = 1, seconds = 2.4, seed = 101 } = {}) {
  const falls = [.09, decay, decay * .9].map(time => falling(time, rate));
  const side = offset => {
    const data = noise(samples(rate, seconds), seed + offset);
    sweep(data, rate, 'low', t => 180 + 2600 * Math.exp(-t / .25));
    let [bend, body, air] = [from - low, 1, wash];
    let turns = 0;
    for (let i = 0; i < data.length; i++) {
      turns += (low + (bend *= falls[0])) / rate;
      data[i] = Math.min(1, i / rate * 300) * (Math.tanh(1.4 * sine(turns)) * (body *= falls[1]) + data[i] * (air *= falls[2]));
    }
    return data;
  };
  return finish(rate, side(0), side(1));
}

// Electric piano: a soft two-operator body plus a tine that rings for a moment. Harder
// notes are brighter as well as louder, which the player hears more than the level.
export function keys(rate, { note, length = .4, velocity = .7, bright = 1, decay = 1.1, release = .09 }) {
  const frequency = hertz(note);
  const sustain = decay * 2 ** ((60 - note) / 24);
  const data = new Float32Array(samples(rate, Math.min(length + release * 5, sustain * 5)));
  const step = frequency / rate;
  const tineRatio = frequency > 700 ? 7 : 14;
  const falls = [sustain, sustain * .35, .09, sustain * .25, release].map(time => falling(time, rate));
  let [level, depth, tine, octave] = [velocity * .5, bright * velocity * .3, bright * velocity ** 2 * .2, .12];
  const rest = bright * velocity * .1;
  let turns = 1;
  for (let i = 0; i < data.length; i++) {
    turns += step;
    depth *= falls[1];
    tine *= falls[2];
    octave *= falls[3];
    level *= falls[0];
    if (i > length * rate) level *= falls[4];
    const tone = sine(turns + (depth + rest) * sine(turns)) + .3 * sine(turns + tine * sine(turns * tineRatio)) + octave * sine(turns * 2);
    data[i] = level * tone * Math.min(1, i / rate * 700);
  }
  return single(close(data, rate));
}

// Adds a sawtooth with its corner rounded off, so high notes do not alias.
function addSaw(data, step, start, level) {
  let turns = start;
  for (let i = 0; i < data.length; i++) {
    turns += step;
    if (turns >= 1) turns -= 1;
    let value = 2 * turns - 1;
    if (turns < step) {
      const x = turns / step;
      value -= x + x - x * x - 1;
    } else if (turns > 1 - step) {
      const x = (turns - 1) / step;
      value -= x * x + x + x + 1;
    }
    data[i] += value * level;
  }
}

// Attack, a steady fall, and a quicker one once the note is let go.
function contour(data, rate, { level, attack, decay, length, release }) {
  const fall = falling(decay, rate);
  const drop = falling(release, rate);
  let value = level;
  for (let i = 0; i < data.length; i++) {
    value *= i > length * rate ? fall * drop : fall;
    data[i] *= value * Math.min(1, i / rate / attack);
  }
  return close(data, rate);
}

// Chord hit from detuned saws with the filter closing behind each note.
export function stab(rate, { notes, length = .16, velocity = .7, open = 3000, rest = 420, shut = .13, q = .9, decay = .5, release = .07, spread = 9 }) {
  const count = samples(rate, length + release * 5);
  const middle = new Float32Array(count);
  // Fixed, uneven starting phases keep the chord from beginning on one spike.
  notes.forEach((note, index) => addSaw(middle, hertz(note) / rate, (index * .37 + .1) % 1, .7));
  const top = open * (.35 + .65 * velocity);
  const side = sign => {
    const data = middle.slice();
    notes.forEach((note, index) => {
      addSaw(data, hertz(note) * 2 ** (sign * spread * (1 + index * .15) / 1200) / rate, (index * .53 + (sign > 0 ? .3 : 0)) % 1, .8);
    });
    sweep(data, rate, 'low', t => rest + (top - rest) * Math.exp(-t / shut), q);
    return contour(data, rate, { level: velocity * .42 / Math.sqrt(notes.length), attack: .0022, decay, length, release });
  };
  return { left: side(-1), right: side(1) };
}

// Damped plucked strings, strummed: the chop of a muted rhythm guitar.
export function chop(rate, { notes, ring = .055, strum = .005, velocity = .7, tone = 2400, seed = 111 }) {
  const count = samples(rate, ring * 5 + strum * notes.length + .02);
  const data = new Float32Array(count);
  const fall = falling(ring, rate);
  notes.forEach((note, index) => {
    const period = rate / hertz(note);
    const size = Math.floor(period - .5);
    const slip = period - .5 - size;
    const string = filter(noise(size + 1, seed + index), rate, 'low', 2600 + 6400 * velocity);
    const start = samples(rate, strum * index);
    let previous = 0;
    let level = 1;
    for (let i = start, at = 0; i < count; i++) {
      const next = at + 1 === string.length ? 0 : at + 1;
      const value = string[at] * slip + string[next] * (1 - slip);
      data[i] += value * (level *= fall);
      string[at] = .498 * (value + previous);
      previous = value;
      at = next;
    }
  });
  filter(data, rate, 'high', 480);
  const body = filter(data.slice(), rate, 'band', tone, 1.1);
  for (let i = 0; i < count; i++) data[i] = (.5 * data[i] + body[i]) * Math.min(1, i / rate * 1500);
  // How hard each random pluck lands varies a lot, so level them before setting the touch.
  const chopped = finish(rate, data);
  for (let i = 0; i < count; i++) data[i] *= velocity;
  return chopped;
}

// Short hollow synth note for arpeggios: a narrow pulse behind a closing filter.
export function pluck(rate, { note, length = .12, velocity = .7, open = 5200, rest = 500, shut = .07, q = 1.3, decay = .22, release = .05, width = .32 }) {
  const data = new Float32Array(samples(rate, length + Math.min(decay * 3, release * 6)));
  const step = hertz(note) / rate;
  addSaw(data, step, 0, 1);
  addSaw(data, step, width, -1);
  const top = rest + (open - rest) * velocity;
  sweep(data, rate, 'low', t => rest + (top - rest) * Math.exp(-t / shut), q);
  return single(contour(data, rate, { level: velocity * .5, attack: .0012, decay, length, release }));
}

// Adds a ringing partial. A turning vector is much cheaper than a sine for every sample.
function addPartial(data, step, decay, level, rate) {
  const fall = falling(decay, rate);
  const cos = Math.cos(TAU * step) * fall;
  const sin = Math.sin(TAU * step) * fall;
  const count = Math.min(data.length, samples(rate, decay * 7));
  let x = level;
  let y = 0;
  for (let i = 0; i < count; i++) {
    data[i] += y;
    const turned = x * cos - y * sin;
    y = x * sin + y * cos;
    x = turned;
  }
}

// Eases the start of a struck note, and lets go of its last third gently.
function soften(data, rate, attack, level) {
  const opening = samples(rate, attack);
  const closing = Math.round(data.length / 3);
  for (let i = 0; i < data.length; i++) data[i] *= level;
  for (let i = 0; i < opening; i++) data[i] *= .5 - .5 * Math.cos(Math.PI * i / opening);
  for (let i = 0; i < closing; i++) data[data.length - 1 - i] *= .5 - .5 * Math.cos(Math.PI * i / closing);
  return data;
}

// Felted piano: slightly stretched partials, each fading faster than the one below.
export function felt(rate, { note, velocity = .6, seconds = 5, soft = 1, seed = 121 }) {
  const count = samples(rate, seconds);
  const thump = filter(noise(samples(rate, .08), seed), rate, 'band', 420, .9);
  const thumpFall = falling(.012, rate);
  let thumping = .5 * velocity;
  for (let i = 0; i < thump.length; i++) thump[i] *= thumping *= thumpFall;
  const side = sign => {
    const data = new Float32Array(count);
    data.set(thump);
    for (let n = 1; n <= 9; n++) {
      const pitch = n * hertz(note) * Math.sqrt(1 + .0004 * n * n) * 2 ** (sign * .3 / 1200);
      if (pitch > 9000) break;
      addPartial(data, pitch / rate, 2.4 * 2 ** ((60 - note) / 20) / n ** .75, n ** (-1.25 - .7 * soft * (1.2 - velocity)), rate);
    }
    return soften(data, rate, .006 + .01 * soft, velocity * .4);
  };
  return { left: side(-1), right: side(1) };
}

// Struck glass: a pure note with three partials that belong to no harmonic series.
export function glass(rate, { note, velocity = .6, seconds = 3.2 }) {
  const side = sign => {
    const data = new Float32Array(samples(rate, seconds));
    for (const [ratio, gain, ring] of [[1, 1, 1], [2.756, .34, .42], [5.404, .16, .2], [8.933, .06, .1]]) {
      const pitch = hertz(note) * ratio * 2 ** (sign * .8 / 1200);
      if (pitch < 15000) addPartial(data, pitch / rate, seconds * .24 * ring, gain, rate);
    }
    return soften(data, rate, .003, velocity * .5);
  };
  return { left: side(-1), right: side(1) };
}

// Builds a sound the first time it is asked for. Names carry their settings, for example
// 'key 76 3 7', and a track's `voices` table turns them into samples.
export function createKit(rate, voices) {
  const made = new Map();
  return name => {
    if (!made.has(name)) {
      const [voice, ...settings] = name.split(' ');
      made.set(name, voices[voice](rate, ...settings.map(Number)));
    }
    return made.get(name);
  };
}
