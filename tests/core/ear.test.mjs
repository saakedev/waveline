import assert from 'node:assert/strict';
import { test } from 'node:test';
import { createEar } from '../../core/visual/ear.js';
import { createFrame, idle } from '../../src/stage/frame.ts';

const STEP = 1 / 60;
// A dense mix: every band loud all the time, as in a finished song.
const mix = (frame, level = .4) => {
  frame.spectrum.fill(.6);
  frame.level = level;
  frame.kick = 0;
};
const run = (ear, frame, seconds, change = () => {}) => {
  for (let t = 0; t < seconds; t += STEP) {
    change(frame, t);
    ear.update(frame, STEP);
  }
};

test('a steady wall of sound has nothing that stands out', () => {
  const ear = createEar();
  const frame = createFrame();
  mix(frame);
  run(ear, frame, 3);
  assert.ok(Math.max(...frame.lift) < .2, 'No band is lifted');
  assert.deepEqual(Object.values(frame.hits).map(value => Math.round(value * 100)), [0, 0, 0]);
});

test('a note inside a dense mix is lifted above it', () => {
  const ear = createEar();
  const frame = createFrame();
  mix(frame);
  run(ear, frame, 2);
  frame.spectrum[30] = .95;
  ear.update(frame, STEP);
  assert.ok(frame.lift[30] > .8);
  assert.ok(frame.lift[20] < .2, 'Bands far from it stay low');
  assert.ok(frame.lift[31] < .2, 'So does the one next to it');
});

test('drums and hats hit in their own part of the sound and fade between hits', () => {
  const ear = createEar();
  const frame = createFrame();
  mix(frame);
  run(ear, frame, 2);
  mix(frame, .8);
  for (let band = 0; band < 15; band++) frame.spectrum[band] = .85;
  ear.update(frame, STEP);
  assert.ok(frame.hits.low > .8);
  assert.ok(frame.hits.high < .1);
  mix(frame);
  run(ear, frame, .5);
  assert.ok(frame.hits.low < .1);
  for (let band = 46; band < 64; band++) frame.spectrum[band] = .8;
  ear.update(frame, STEP);
  assert.ok(frame.hits.high > .8);
  assert.ok(frame.hits.low < .1);
});

test('a beat from the tempo tracker always counts as a low hit', () => {
  const ear = createEar();
  const frame = createFrame();
  mix(frame);
  run(ear, frame, 1);
  frame.kick = 1;
  ear.update(frame, STEP);
  assert.equal(frame.hits.low, 1);
});

test('calm rises in a quiet part and falls when the song comes back', () => {
  const ear = createEar();
  const frame = createFrame();
  mix(frame, .6);
  run(ear, frame, 3);
  const loud = frame.calm;
  mix(frame, .05);
  run(ear, frame, 4);
  const quiet = frame.calm;
  mix(frame, .6);
  run(ear, frame, 1.5);
  assert.ok(loud < .1 && quiet > .7 && frame.calm < .2, `${loud} ${quiet} ${frame.calm}`);
});

test('everything stays between 0 and 1, on silence, noise and a stopped clock', () => {
  const ear = createEar();
  const frame = createFrame();
  let seed = 3;
  const random = () => (seed = seed * 16807 % 2147483647) / 2147483647;
  run(ear, frame, 2, (now, t) => {
    if (t > .5) for (let band = 0; band < 64; band++) now.spectrum[band] = random();
    now.level = random();
    now.kick = random();
  });
  ear.update(frame, 0);
  for (const value of [...frame.lift, ...Object.values(frame.hits), frame.calm]) assert.ok(value >= 0 && value <= 1);
  idle(frame, 1);
  ear.update(frame, STEP);
  assert.ok([...frame.lift].every(Number.isFinite));
});
