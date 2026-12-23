// Node-only tests for the beat and tempo detector. No browser needed.
const test = require('node:test');
const assert = require('node:assert/strict');
require('../../core/beat.js');
const beat = globalThis.WavelineBeat;

const TAU = Math.PI * 2;

function random(seed) {
  let state = seed;
  return () => {
    state = Math.imul(state, 1664525) + 1013904223 | 0;
    return (state >>> 0) / 4294967296;
  };
}

function kicks(bpm, seconds, rate, extra = () => 0) {
  const length = Math.floor(seconds * rate);
  const period = 60 / bpm;
  const out = new Float32Array(length);
  for (let i = 0; i < length; i++) {
    const t = i / rate;
    const p = t % period;
    out[i] = .7 * Math.sin(TAU * (50 * p + 3 * (1 - Math.exp(-p * 25)))) * Math.exp(-p * 18) + extra(t);
  }
  return out;
}

// What AnalyserNode.getFloatFrequencyData reports for the low bins: Blackman
// window, magnitude scaled by 1/N, in decibels.
function analyserDecibels(pcm, end, size, bins) {
  const out = new Float32Array(bins);
  for (let k = 0; k < bins; k++) {
    let re = 0;
    let im = 0;
    for (let i = 0; i < size; i++) {
      const x = pcm[end - size + i] || 0;
      const w = .42 - .5 * Math.cos(TAU * i / size) + .08 * Math.cos(2 * TAU * i / size);
      re += x * w * Math.cos(TAU * k * i / size);
      im -= x * w * Math.sin(TAU * k * i / size);
    }
    out[k] = 20 * Math.log10(Math.hypot(re, im) / size + 1e-12);
  }
  return out;
}

function live(pcm, rate, seconds) {
  const tracker = beat.createBeatTracker();
  const jitter = random(11);
  let memory;
  let onsets = 0;
  let tempo = null;
  // Animation frames arrive roughly 60 times a second, never exactly.
  for (let t = .05; t < seconds; t += (1 / 60) * (.8 + .4 * jitter())) {
    const decibels = analyserDecibels(pcm, Math.floor(t * rate), 1024, 8);
    const result = beat.lowBandFlux(decibels, rate / 1024, memory);
    memory = result.memory;
    if (tracker.push(result.flux, t)) onsets++;
    tempo = tracker.tempo(t);
  }
  return { onsets, tempo };
}

test('measures the tempo of decoded kick patterns', () => {
  for (const bpm of [70, 90, 107.14, 120, 128, 140]) {
    const result = beat.analyzeBuffer([kicks(bpm, 20, 44100)], 44100);
    assert.ok(result, `${bpm} BPM found`);
    assert.ok(Math.abs(result.bpm - bpm) <= 1, `${bpm} BPM measured as ${result.bpm}`);
    assert.ok(result.confidence >= beat.MIN_CONFIDENCE);
  }
});

test('reads fast music at full tempo, not half', () => {
  for (const bpm of [160, 174, 180, 186]) {
    const result = beat.analyzeBuffer([kicks(bpm, 20, 44100)], 44100);
    assert.ok(result && Math.abs(result.bpm - bpm) <= 1, `${bpm} BPM measured as ${result?.bpm}`);
  }
});

test('keeps the beat under noise and at low level', () => {
  const noise = random(3);
  const noisy = beat.analyzeBuffer([kicks(124, 20, 44100, () => .3 * (noise() - .5))], 44100);
  assert.ok(Math.abs(noisy.bpm - 124) <= 1, `noisy kicks measured as ${noisy?.bpm}`);
  const quiet = beat.analyzeBuffer([kicks(96, 20, 44100).map(value => value * .05)], 44100);
  assert.ok(Math.abs(quiet.bpm - 96) <= 1, `quiet kicks measured as ${quiet?.bpm}`);
});

test('mixes channels before measuring', () => {
  const left = kicks(118, 16, 48000);
  const right = left.map(value => value * .5);
  const result = beat.analyzeBuffer([left, right], 48000);
  assert.ok(Math.abs(result.bpm - 118) <= 1);
});

test('reports no tempo without a steady pulse', () => {
  const rate = 44100;
  const noise = random(5);
  const cases = {
    silence: new Float32Array(rate * 15),
    tone: new Float32Array(rate * 15).map((_, i) => .5 * Math.sin(TAU * 110 * i / rate)),
    noise: new Float32Array(rate * 15).map(() => .6 * (noise() - .5)),
    swell: new Float32Array(rate * 20).map((_, i) => .4 * Math.sin(TAU * 65 * i / rate) * (.5 + .5 * Math.sin(TAU * i / rate / 4))),
    short: kicks(120, 2, rate),
  };
  for (const [name, pcm] of Object.entries(cases)) {
    assert.equal(beat.analyzeBuffer([pcm], rate), null, name);
  }
  assert.equal(beat.analyzeBuffer([new Float32Array(10)], rate), null);
});

test('estimateTempo prefers the likely octave and interpolates between lags', () => {
  const rate = 100;
  const envelope = new Float64Array(1200);
  // 123 BPM does not land on whole frames; interpolation should recover it.
  for (let t = 0; t < 12; t += 60 / 123) envelope[Math.round(t * rate)] = 1;
  const result = beat.estimateTempo(envelope, rate);
  assert.ok(Math.abs(result.bpm - 123) <= 1.5, `measured ${result.bpm}`);
});

test('lowBandFlux only counts rising low-band energy', () => {
  const quiet = new Float32Array(16).fill(-100);
  const loud = new Float32Array(16).fill(-100);
  loud[1] = loud[2] = loud[3] = -10;
  const binHz = 48000 / 1024;
  const first = beat.lowBandFlux(quiet, binHz);
  assert.equal(first.flux, 0, 'the first frame only primes the memory');
  const rise = beat.lowBandFlux(loud, binHz, first.memory);
  assert.ok(rise.flux > 5);
  assert.equal(beat.lowBandFlux(quiet, binHz, rise.memory).flux, 0, 'falling energy is not an onset');
  const treble = new Float32Array(16).fill(-100);
  treble[12] = -5;
  assert.equal(beat.lowBandFlux(treble, binHz, beat.lowBandFlux(quiet, binHz).memory).flux, 0,
    'treble is outside the kick band');
});

test('live tracker finds onsets and tempo from analyser frames', () => {
  const rate = 48000;
  const steady = live(kicks(120, 14, rate), rate, 14);
  assert.ok(steady.onsets >= 24 && steady.onsets <= 30, `onsets: ${steady.onsets}`);
  assert.equal(steady.tempo?.bpm, 120);
  const demo = live(kicks(107.14, 14, rate), rate, 14);
  assert.equal(demo.tempo?.bpm, 107);
  const fast = live(kicks(174, 14, rate), rate, 14);
  assert.ok(Math.abs(fast.tempo?.bpm - 174) <= 1, `live 174 BPM measured as ${fast.tempo?.bpm}`);
});

test('live tracker stays on "detecting" without a pulse', () => {
  const rate = 48000;
  const noise = random(9);
  assert.equal(live(new Float32Array(rate * 10), rate, 10).tempo, null);
  assert.equal(live(new Float32Array(rate * 10).map((_, i) => .5 * Math.sin(TAU * 110 * i / rate)), rate, 10).tempo, null);
  assert.equal(live(new Float32Array(rate * 10).map(() => .4 * (noise() - .5)), rate, 10).tempo, null);
});

test('live tracker needs a few seconds and restarts when the clock jumps', () => {
  const tracker = beat.createBeatTracker();
  let t = 0;
  for (; t < 2; t += 1 / 60) {
    tracker.push(t % .5 < .02 ? 10 : 0, t);
    assert.equal(tracker.tempo(t), null, 'no tempo before four seconds of history');
  }
  for (; t < 10; t += 1 / 60) {
    tracker.push(t % .5 < .02 ? 10 : 0, t);
    tracker.tempo(t);
  }
  assert.equal(tracker.tempo(t + 1)?.bpm, 120);
  tracker.push(0, 1);
  assert.equal(tracker.tempo(1.6), null, 'a clock jump clears the history');
});
