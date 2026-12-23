import assert from 'node:assert/strict';
import { test } from 'node:test';
import { DEMOS, TRACKS, renderDemo } from '../../core/demos.js';
import { CONTROL_RATE, duckTrack, envelopeTrack, pitchTrack, rideAt } from '../../core/demos/control.js';
import { createKit } from '../../core/demos/kit.js';
import { createMaster } from '../../core/demos/master.js';
import { impulse, mix } from '../../core/demos/studio.js';
import { chord, createGrid, createScore, hertz, midi, pattern, phrase, seeded } from '../../core/demos/theory.js';

import '../../core/beat.js';
const Beat = globalThis.WavelineBeat;
const RATE = 22050;
const close = (actual, expected, slack, message) => assert.ok(Math.abs(actual - expected) <= slack, `${message}: ${actual} is not near ${expected}`);
const peakOf = data => data.reduce((peak, value) => Math.max(peak, Math.abs(value)), 0);

test('the list of demos has what the player shows', () => {
  assert.deepEqual(DEMOS.map(demo => demo.id), ['after-hours', 'low-tide', 'substation', 'glasshouse']);
  for (const demo of DEMOS) {
    assert.deepEqual(Object.keys(demo), ['id', 'title', 'artist', 'bpm', 'seconds', 'blurb']);
    assert.equal(demo.artist, 'Waveline');
    assert.ok(demo.seconds >= 60 && demo.seconds <= 100, `${demo.title} lasts ${demo.seconds} s`);
    assert.ok(demo.blurb.length <= 70 && demo.blurb.endsWith('.'));
  }
  assert.deepEqual(DEMOS.map(demo => Math.round(demo.bpm)), [107, 72, 128, 174]);
});

test('note names, chords and pitches', () => {
  assert.equal(midi('A4'), 69);
  assert.equal(midi('C4'), 60);
  assert.equal(midi('Bb3'), 58);
  assert.equal(midi('E#1'), midi('F1'));
  assert.throws(() => midi('H2'), /Not a note name/);
  assert.deepEqual(chord('A2 C#3 E3'), [45, 49, 52]);
  assert.equal(hertz(69), 440);
  close(hertz(60), 261.626, .001, 'middle C');
});

test('patterns and phrases read as written', () => {
  assert.deepEqual(pattern('9..3 ....'), { steps: [{ step: 0, velocity: 1 }, { step: 3, velocity: 1 / 3 }], length: 8 });
  assert.deepEqual(phrase('0 A4 2 9, 6 C4+E4 1.5'), [
    { step: 0, midi: 69, length: 2, velocity: 1 },
    { step: 6, midi: 60, length: 1.5, velocity: 7 / 9 },
    { step: 6, midi: 64, length: 1.5, velocity: 7 / 9 },
  ]);
});

test('swing delays every second sixteenth and nothing else', () => {
  const straight = createGrid({ beat: .5 });
  const swung = createGrid({ beat: .5, swing: .6 });
  assert.equal(swung.at(2, 4), straight.at(2, 4));
  close(swung.at(0, 1) - straight.at(0, 1), .025, 1e-9, 'late sixteenth');
});

test('a pattern repeats to the end of its bars and stops there', () => {
  const score = createScore({ beat: .5 });
  score.drums('drums', 'hat', [1, 3], '5.......5....... ....5...........');
  assert.deepEqual(score.finish().hits.drums.map(hit => hit.time), [2, 3, 4.5]);
});

test('seeded randomness repeats', () => {
  const [a, b, other] = [seeded(5), seeded(5), seeded(6)];
  const run = random => Array.from({ length: 50 }, random);
  const first = run(a);
  assert.deepEqual(first, run(b));
  assert.notDeepEqual(first, run(other));
  assert.ok(first.every(value => value >= 0 && value < 1));
});

for (const track of TRACKS) {
  const end = track.bars * track.beat * 4;
  const { hits, lines } = track.compose();
  const every = [...Object.values(hits).flat(), ...Object.values(lines).flat()];

  test(`${track.title} is written inside its own length, in order`, () => {
    close(60 / track.beat, track.bpm, .01, 'tempo');
    for (const list of [...Object.values(hits), ...Object.values(lines)]) {
      for (let i = 1; i < list.length; i++) assert.ok(list[i].time >= list[i - 1].time);
    }
    for (const item of every) assert.ok(item.time >= 0 && item.time < end + 4 * track.beat, `note at ${item.time}`);
    for (const note of Object.values(lines).flat()) assert.ok(note.length > 0 && note.velocity > 0 && note.velocity <= 1);
    assert.deepEqual(track.compose(), { hits, lines }, 'writes the same piece twice');
  });

  test(`${track.title} is cut into stretches at bar lines`, () => {
    assert.equal(track.sections[0], 0);
    for (let i = 1; i < track.sections.length; i++) assert.ok(track.sections[i] > track.sections[i - 1]);
    assert.ok(track.sections.at(-1) < track.bars);
    assert.ok(track.tail <= track.ring);
    // A stretch ends its sustained notes within the time it is given to ring out.
    const cuts = [...track.sections.slice(1).map(bar => bar * track.beat * 4), Infinity];
    for (const note of Object.values(lines).flat()) {
      const cut = cuts.find(time => time > note.time + track.beat / 32);
      assert.ok(note.time + note.length <= cut + .05, `a note at ${note.time.toFixed(2)} s runs over the cut at ${cut} s`);
    }
  });

  test(`${track.title} changes along the way`, () => {
    // Busiest and quietest four bars differ enough for visuals and sleeves to follow.
    const counts = [];
    for (let bar = 0; bar + 4 <= track.bars; bar += 4) {
      counts.push(every.filter(({ time }) => time >= bar * track.beat * 4 && time < (bar + 4) * track.beat * 4).length);
    }
    assert.ok(Math.max(...counts) > 2 * Math.min(...counts), counts.join(' '));
  });

  test(`${track.title} asks only for sounds that exist, and they start and end cleanly`, () => {
    const kit = createKit(RATE, track.voices);
    for (const name of new Set(Object.values(hits).flat().map(hit => hit.sound))) {
      const sound = kit(name);
      for (const data of new Set([sound.left, sound.right])) {
        const peak = peakOf(data);
        assert.ok(peak > .01 && peak <= 1.0001, `${name} peaks at ${peak}`);
        close(data[data.length - 1], 0, 1e-3, `${name} ends`);
      }
      assert.equal(kit(name), sound, 'a sound is made once');
    }
  });
}

test('the drums alone give the listed tempo to the beat detector', () => {
  for (const id of ['after-hours', 'substation', 'glasshouse']) {
    const track = TRACKS.find(item => item.id === id);
    const kit = createKit(RATE, track.voices);
    const { hits } = track.compose();
    const out = new Float32Array(Math.ceil((track.bars * track.beat * 4 + track.ring) * RATE));
    for (const hit of [...hits.kick, ...hits.drums]) mix(out, kit(hit.sound).left, Math.round(hit.time * RATE), hit.gain * .5);
    close(Beat.analyzeBuffer([out], RATE).bpm, track.bpm, 1, id);
  }
});

test('control signals reach their marks', () => {
  const at = (data, time) => data[Math.round(time * CONTROL_RATE)];
  const notes = [{ time: .1, length: .4, midi: 57, velocity: 1 }, { time: .5, length: .3, midi: 69, velocity: 1 }];
  const pitch = pitchTrack(notes, 1, { glide: .02 });
  close(at(pitch, .3), 220, .01, 'first note');
  assert.ok(at(pitch, .51) > 220 && at(pitch, .51) < 440, 'slides');
  close(at(pitch, .75), 440, .5, 'second note');

  const level = envelopeTrack(notes, 1.5, { attack: .01, decay: .05, sustain: .5, release: .03 });
  assert.equal(at(level, .05), 0);
  close(at(level, .11), 1, .02, 'attack');
  close(at(level, .45), .5, .01, 'sustain');
  close(at(level, 1.4), 0, 1e-6, 'release');

  const duck = duckTrack([.5], 1, { release: .2 });
  assert.equal(at(duck, .4), 0);
  close(at(duck, .5), 1, .01, 'on the kick');
  close(at(duck, .6), .5, .01, 'halfway back');
  assert.equal(at(duck, .8), 0);

  const points = [[1, 100], [3, 400]];
  assert.deepEqual([0, 1, 2, 3, 9].map(time => Math.round(rideAt(points, time))), [100, 100, 200, 400, 400]);
});

test('the reverb is balanced and dies away', () => {
  const [left, right] = impulse(RATE, { seconds: 1 });
  const energy = (data, from = 0) => data.slice(from).reduce((sum, value) => sum + value * value, 0);
  close(energy(left), 1, .001, 'left');
  close(energy(right), 1, .001, 'right');
  assert.ok(energy(left, Math.round(RATE * .6)) < .01);
  const together = left.reduce((sum, value, i) => sum + value * right[i], 0);
  close(together, 0, .1, 'the sides are unrelated');
});

test('mastering holds the ceiling, removes offset and does not depend on how it is split', () => {
  const size = RATE * 2;
  const make = () => Float32Array.from({ length: size }, (_, i) => .1 + (i > RATE ? 2.4 : .4) * Math.sin(i * .05) * Math.sin(i * .0007));
  const run = cuts => {
    const [left, right] = [make(), make()];
    const master = createMaster(left, right, RATE);
    for (const cut of cuts) assert.ok(master.run(cut) <= cut);
    assert.equal(master.run(size, true), size);
    return left;
  };
  const whole = run([]);
  assert.ok(peakOf(whole) <= .8201);
  assert.ok(peakOf(whole) > .7);
  close(whole.reduce((sum, value) => sum + value, 0) / size, 0, .005, 'offset');
  assert.deepEqual(run([5000, 17777, 30001]), whole);
});

// Stands in for the browser's offline context: accepts any wiring and renders a hum.
class FakeContext {
  constructor(channels, length, sampleRate) {
    Object.assign(this, { channels, length, sampleRate, destination: {} });
    const node = new Proxy(() => node, {
      get: (_, name) => (name === Symbol.toPrimitive ? () => 0 : node),
      set: () => true,
    });
    return new Proxy(this, { get: (target, name) => target[name] ?? (String(name).startsWith('create') ? () => node : undefined) });
  }

  createBuffer(channels, length, sampleRate) {
    const data = Array.from({ length: channels }, () => new Float32Array(length));
    return {
      length, sampleRate, numberOfChannels: channels, duration: length / sampleRate,
      getChannelData: channel => data[channel],
      copyToChannel: (source, channel) => data[channel].set(source),
    };
  }

  async startRendering() {
    const buffer = this.createBuffer(this.channels, this.length, this.sampleRate);
    for (let channel = 0; channel < this.channels; channel++) buffer.getChannelData(channel).forEach((_, i, data) => { data[i] = .2 * Math.sin(i * .03); });
    return buffer;
  }
}

test('rendering hands over a head start that matches the finished track', async () => {
  const progress = [];
  let head = null;
  const buffer = await renderDemo('substation', {
    sampleRate: 8000, OfflineContext: FakeContext, onHead: part => { head = part; }, onProgress: value => progress.push(value),
  });
  const { seconds } = DEMOS.find(demo => demo.id === 'substation');
  close(buffer.duration, seconds, .01, 'length');
  assert.equal(buffer.numberOfChannels, 2);
  assert.equal(progress.length, 6);
  assert.equal(progress.at(-1), 1);
  close(head.duration, 15, .05, 'eight bars');
  assert.deepEqual(head.getChannelData(0), buffer.getChannelData(0).slice(0, head.length));
});

test('rendering stops when asked and explains what it cannot do', async () => {
  const picked = new AbortController();
  const stopped = renderDemo('after-hours', { sampleRate: 8000, OfflineContext: FakeContext, signal: picked.signal });
  picked.abort();
  await assert.rejects(stopped, { name: 'AbortError' });
  await assert.rejects(renderDemo('nope', { OfflineContext: FakeContext }), /no demo called nope/);
  await assert.rejects(renderDemo('after-hours', { OfflineContext: null }), /cannot make the demo/);
});
