// Low Tide: slow ambient in D flat. Two-bar chords drift past while a felt piano and glass
// bells answer each other, with a heartbeat that only arrives once the water is up.
import { impulse } from './studio.js';
import { chord, createScore } from './theory.js';
import * as kit from './kit.js';

const BEAT = 60 / 72;
const BARS = 24;
const bar = count => count * BEAT * 4;

// Each chord lasts two bars: its low note, the pad above it and the notes the ripples use.
const CHORDS = [
  ['Db2', 'Ab2 F3 C4 Eb4 Ab4', 'F4 Ab4 C5 Eb5'],
  ['Bb1', 'F2 Ab3 C4 Eb4 F4', 'F4 Ab4 C5 Eb5'],
  ['Gb1', 'Db3 F3 Bb3 C4 Ab4', 'F4 Ab4 Bb4 C5'],
  ['Ab1', 'Eb3 Gb3 Bb3 Db4 F4', 'F4 Bb4 Db5 Eb5'],
  ['F1', 'Ab2 Db3 C4 Eb4 Ab4', 'Eb4 Ab4 C5 F5'],
  ['Bb1', 'F2 Db3 Ab3 C4 F4', 'F4 Ab4 C5 Db5'],
  ['Eb2', 'Bb2 Gb3 Db4 F4 Ab4', 'F4 Ab4 Bb4 Db5'],
  ['Ab1', 'Eb3 Gb3 Bb3 F4 Bb4', 'Eb4 F4 Bb4 Db5'],
  ['Gb1', 'Db3 F3 Bb3 C4 Ab4', 'F4 Ab4 C5 F5'],
  ['F1', 'Ab2 Db3 C4 Eb4 Ab4', 'Eb4 Ab4 C5 Eb5'],
  ['Eb1', 'Bb2 Gb3 Db4 F4 Bb4', 'F4 Bb4 Db5 F5'],
  ['Ab1', 'Eb3 Gb3 Bb3 Db4 F4', 'F4 Ab4 Bb4 Eb5'],
];

const PIANO = [
  [4, '0 Ab4 6 6, 6 C5 4 5, 10 Eb5 10 7'],
  [6, '0 F4 6 5, 6 C5 4 5, 10 Bb4 10 6'],
  [8, '0 Ab4 6 6, 6 C5 4 6, 10 F5 8 8, 18 Eb5 6 6, 26 C5 6 5'],
  [10, '0 Bb4 6 6, 6 C5 4 5, 10 Ab4 12 7'],
  [12, '0 Ab5 6 8, 6 F5 4 6, 10 Eb5 10 7, 22 Db5 4 5, 26 Eb5 6 6'],
  [14, '0 F5 8 8, 10 Db5 4 5, 14 Bb4 12 6'],
  [16, '0 C5 6 7, 6 F5 4 7, 10 Ab5 10 9, 22 Bb5 4 6, 26 Ab5 6 7'],
  [18, '0 Eb5 6 7, 6 C5 4 6, 10 Ab4 10 6'],
  [20, '0 Bb4 6 6, 6 Db5 4 5, 10 F5 12 7'],
  [22, '0 Eb5 8 6, 10 Bb4 4 4, 14 Db5 12 5'],
];

function compose() {
  const score = createScore({ beat: BEAT, seed: 72 });
  const { drums, grid, hit, line, notes, random } = score;

  CHORDS.forEach(([low, pad], index) => {
    const at = index * 2;
    line('pad', [{ time: grid.at(at), length: grid.bar * 2 - .1, notes: chord(pad), velocity: 1 }]);
    if (index) line('low', notes(at, `0 ${low} 31 7`));
    line('air', [{ time: grid.at(at), length: grid.bar * 2 - .1, notes: chord(pad).slice(2).map(note => note + 12), velocity: 1 }]);
    // A soft low piano note marks each change.
    if (index > 1) hit('piano', `felt ${chord(low)[0] + 12} 5`, grid.at(at), .8);
  });
  line('pad', [{ time: grid.at(24), length: 3.2, notes: chord('Ab2 F3 C4 Eb4 Ab4'), velocity: .9 }]);
  line('low', notes(24, '0 Db2 14 6'));
  hit('piano', 'felt 49 5', grid.at(24), .8);
  hit('piano', 'felt 68 5', grid.at(24, .4), .8, -.1);
  hit('piano', 'felt 77 5', grid.at(24, .9), .8, .1);
  hit('bells', 'glass 92 6', grid.at(24, 4), .5, .4);

  for (const [at, text] of PIANO) {
    for (const note of notes(at, text)) {
      const touch = note.velocity > .7 ? 8 : note.velocity > .6 ? 6 : 5;
      hit('piano', `felt ${note.midi} ${touch}`, note.time + (random() - .5) * .02, .7 + note.velocity * .4, (note.midi - 74) * .02);
    }
  }

  // Glass bells answer the piano an octave up, always between its notes.
  for (let at = 2; at < BARS; at += 2) {
    const tones = chord(CHORDS[at / 2][2]);
    [[at < 4 ? 8 : 15, 3], [20, 1], [23, 2], [29, 0]].forEach(([step, tone], index) => {
      if (at < 6 && index > 1) return;
      hit('bells', `glass ${tones[tone] + 12} ${index % 2 ? 5 : 7}`, grid.at(at, step), .75, index % 2 ? .55 : -.55);
    });
  }

  // Ripples: a quiet arpeggio that swells and falls with the tide.
  for (let at = 8; at < 22; at++) {
    const tones = chord(CHORDS[Math.floor(at / 2)][2]);
    const swell = Math.sin(Math.PI * (at - 7) / 15.5);
    [0, 2, 1, 3, 2, 1, 3, 2].forEach((tone, index) => {
      hit('ripples', `drop ${tones[tone] + (index === 3 ? 12 : 0)} ${index % 4 ? 5 : 7}`, grid.at(at, index * 2) + (random() - .5) * .012,
        swell * (.75 + random() * .25), Math.sin(at * 1.7 + index) * .7);
    });
  }

  for (const [at, step, note] of [[0, 5, 80], [0, 11, 84], [1, 4, 87], [1, 13, 84]]) hit('bells', `glass ${note} 5`, grid.at(at, step), .8, step % 2 ? .4 : -.4);

  // Heartbeat, and a brush of noise on the off-beat.
  drums('kick', 'heart', [6, 12], '7...5...6...5...');
  drums('kick', 'heart', [12, 20], '9...7...8...7...');
  drums('kick', 'heart', [20, 23], '7...5...6...5...');
  drums('brush', 'brush', [10, 21], '....4.....2.5..2', { loose: .01, pan: .2 });
  drums('brush', 'tick', [12, 20], '..3...4...3...45', { gain: .5, loose: .01, pan: -.35 });

  // Waves break at each change of chord.
  for (let at = 0; at < BARS; at += 4) hit('sea', 'wave', grid.at(at), at === 12 || at === 16 ? 1 : .7);
  // Spray: tiny high grains, more of them as the tide rises.
  for (let step = 0; step < BARS * 16; step++) {
    const place = step / (BARS * 16);
    if (random() < .06 + .3 * Math.sin(Math.PI * place) ** 2) {
      hit('spray', `glass ${[92, 94, 97, 99, 101, 104][Math.floor(random() * 6)]} 3`, grid.at(Math.floor(step / 16), step % 16) + random() * .1,
        .3 + random() * .7, random() * 1.6 - .8);
    }
  }
  return score.finish();
}

const voices = {
  heart: rate => kit.kick(rate, { low: 49, drop: 45, snap: .02, sag: 14, hold: .03, decay: .16, drive: 1.1, click: .04, seconds: .8 }),
  brush: rate => kit.shaker(rate, { attack: .035, decay: .07, tone: 3800 }),
  tick: rate => kit.hat(rate, { decay: .03, floor: 6500, seed: 47 }),
  wave: rate => kit.wave(rate, { seconds: bar(4) }),
  felt: (rate, note, velocity) => kit.felt(rate, { note, velocity: velocity / 9, seconds: 4.5 }),
  glass: (rate, note, velocity) => kit.glass(rate, { note, velocity: velocity / 9, seconds: note > 90 ? 1.2 : 2.8 }),
  drop: (rate, note, velocity) => kit.pluck(rate, { note, velocity: velocity / 9, open: 4200, rest: 480, shut: .16, q: .8, decay: .4, length: .5, release: .12, width: .5 }),
};

function wire(desk, { hits, lines }, kitOf, response) {
  desk.reverb(response, 1);
  desk.echo({ time: BEAT * .75, feedback: .5, low: 350, high: 3600, level: .8, wet: .5 });
  const strip = desk.channel;
  desk.sampler(hits.kick, kitOf, strip('kick', { level: .46, room: .05 }));
  desk.sampler(hits.brush, kitOf, strip('brush', { level: .5, room: .3 }));
  desk.sampler(hits.sea, kitOf, strip('sea', { level: .15, room: .12 }));
  desk.sampler(hits.spray, kitOf, strip('spray', { level: .42, room: .4, echo: .3 }));
  desk.sampler(hits.piano, kitOf, strip('piano', { level: .38, room: .4, echo: .16, duck: .1 }));
  desk.sampler(hits.bells, kitOf, strip('bells', { level: .32, room: .6, echo: .4 }));
  desk.sampler(hits.ripples, kitOf, desk.chorus(strip('ripples', { level: .26, room: .45, echo: .3, duck: .2, highpass: 250 })));
  desk.pads(lines.pad, { spread: 8, amp: { attack: 1.5, decay: 2, sustain: .9, release: .7 } }, desk.chorus(strip('pad', {
    level: .19, room: .5, duck: .4, release: .5, highpass: 110,
    fade: [[0, .55], [bar(6), .7], [bar(12), 1], [bar(20), .9], [bar(24), .6]],
    lowpass: [[0, 420], [bar(4), 800], [bar(8), 1100], [bar(12), 3200], [bar(16), 5200], [bar(20), 1200], [bar(24), 600], [bar(26), 300]],
  }), { speed: .23, depth: .003 }));
  desk.pads(lines.air, { type: 'triangle', spread: 10, amp: { attack: 2.4, decay: 2, sustain: .9, release: .9 } }, desk.chorus(strip('air', {
    level: .06, room: .9, echo: .2,
    fade: [[0, .15], [bar(8), .5], [bar(14), 1], [bar(20), .6], [bar(24), .2]],
  }), { speed: .31, depth: .0035 }));
  desk.mono(lines.low, {
    waves: [{ type: 'sine', level: .8 }, { type: 'triangle', level: .25, octave: 1, cents: 3 }],
    amp: { attack: .5, decay: 1, sustain: .9, release: .5, touch: .5 },
  }, strip('low', { level: .25, duck: .6, release: .45, fade: [[bar(2), .35], [bar(8), 1]] }));
}

export default {
  id: 'low-tide',
  title: 'Low Tide',
  bpm: 72,
  beat: BEAT,
  bars: BARS,
  ring: 7,
  tail: 5.2,
  sections: [0, 4, 8, 12, 16, 20],
  blurb: 'Slow ambient with felt piano, glass bells and the sea.',
  master: { gain: 1.35 },
  response: rate => impulse(rate, { seconds: 3.8, predelay: .03, bright: 8000, dark: 1600, low: 180, seed: 9 }),
  compose,
  voices,
  wire,
};
