import assert from 'node:assert/strict';
import { test } from 'node:test';
import { createPace } from '../../core/visual/pace.js';

// Runs frames for a while. `cost` gives the length of a frame at a step.
function run(pace, seconds, cost, clock = { now: 0 }) {
  const seen = [];
  for (const end = clock.now + seconds * 1000; clock.now < end;) {
    const elapsed = cost(pace.step);
    clock.now += elapsed;
    if (pace.push(clock.now, elapsed)) seen.push(pace.step);
  }
  return seen;
}

test('a fast device stays sharp', () => {
  assert.deepEqual(run(createPace(5), 30, () => 1000 / 60), []);
});

test('a slow device goes down until frames are quick enough', () => {
  const pace = createPace(5);
  run(pace, 20, step => [60, 44, 32, 20, 16][step]);
  assert.equal(pace.step, 3);
});

test('a phone that saves power keeps its sharp picture at 30 frames a second', () => {
  const pace = createPace(5);
  run(pace, 60, () => 1000 / 30);
  assert.equal(pace.step, 0);
});

test('a limited phone still goes down when a visual is too much for it', () => {
  const pace = createPace(5);
  const clock = { now: 0 };
  run(pace, 20, () => 1000 / 30, clock);
  run(pace, 30, step => [66, 50, 33.4, 33.4, 33.4][step], clock);
  assert.equal(pace.step, 2);
});

test('it goes back up once the going is easy', () => {
  const pace = createPace(5);
  const clock = { now: 0 };
  run(pace, 8, step => (step ? 16 : 50), clock);
  assert.equal(pace.step, 1);
  run(pace, 15, () => 16, clock);
  assert.equal(pace.step, 0);
});

test('one busy minute does not leave it soft for the rest of the evening', () => {
  const pace = createPace(5);
  const clock = { now: 0 };
  // The computer is busy with something else, so being softer hardly helps and every try to be sharper fails.
  run(pace, 60, step => [70, 60, 50, 40, 20][step], clock);
  assert.ok(pace.step >= 3);
  run(pace, 600, () => 1000 / 60, clock);
  assert.equal(pace.step, 0);
});

test('a device that is really too slow is not made to stutter again and again', () => {
  const pace = createPace(5);
  const clock = { now: 0 };
  run(pace, 60, step => (step < 2 ? 40 : 16), clock);
  const seen = run(pace, 1200, step => (step < 2 ? 40 : 16), clock);
  assert.ok(seen.length <= 8, `${seen.length} changes in twenty minutes`);
});
