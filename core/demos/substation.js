// Substation: driving techno in F minor. One acid line runs from the first bar to the last
// while its filter does the storytelling; chords move in parallel, the way old samplers did.
import { impulse } from './studio.js';
import { chord, createScore } from './theory.js';
import * as kit from './kit.js';

const BEAT = 60 / 128;
const BARS = 44;
const bar = count => count * BEAT * 4;

const ACID = [
  '0 F2 .7 8, 1 F2 .5 4, 3 F3 .7 9, 4 F2 .7 5, 6 Ab2 1.05 7, 7 F2 .6 5, 9 C3 .7 8, 10 F2 .6 5, 11 Eb3 1.05 9, 12 F3 .7 7, 14 F2 .6 6, 15 Gb2 .7 7',
  '0 F2 .7 8, 1 F2 .5 4, 3 F3 .7 9, 4 F2 .7 5, 6 Ab2 1.05 7, 7 Bb2 .6 6, 9 C3 .7 8, 10 F2 .6 5, 11 Eb3 .7 9, 13 C3 1.05 7, 14 Ab2 .7 7, 15 F2 .5 5',
];

// Where the bass sits in every eight bars, and the chord it turns the stab into.
const ROOTS = ['F1', 'F1', 'F1', 'F1', 'Db2', 'Db2', 'Eb2', 'Eb2'];

// Chord hits as [step, semitones from F minor 9, sixteenths, velocity].
const HITS = [
  [[0, 0, 1.4, 8], [3, 0, 1.2, 6], [6, 5, 2.4, 9], [11, 0, 1.2, 6]],
  [[0, 0, 1.4, 8], [3, 0, 1.2, 6], [6, -2, 2.4, 9], [10, -2, 1.2, 5], [14, 0, 1.4, 7]],
];

const RIFF = [
  '0 C5 1.3 8, 3 C5 1.3 7, 6 F5 2.4 9, 9 Eb5 1.3 7, 12 C5 1.3 8, 14 Bb4 1.3 7',
  '0 C5 1.3 8, 3 C5 1.3 7, 6 Db5 2.4 9, 9 C5 1.3 7, 12 Ab4 1.3 8, 14 Bb4 1.3 7',
];

const SWELLS = [
  [24, 2, 'Db3 F3 Ab3 C4 Eb4'], [26, 2, 'Eb3 G3 Bb3 C4 F4'], [28, 2, 'C3 F3 Ab3 Eb4 G4'],
  [30, 1, 'Db3 F3 Ab3 Eb4 Ab4'], [31, 1, 'E3 G3 Bb3 Db4 Bb4'],
];

function compose() {
  const score = createScore({ beat: BEAT, seed: 128 });
  const { drums, grid, hit, line, notes } = score;
  const groove = [[0, 24], [32, 44]];
  const root = at => ROOTS[at % 8];

  // Drums
  for (const bars of groove) drums('kick', 'kick', bars, '9...9...9...9...');
  hit('kick', 'kick', grid.at(24), 1);
  hit('kick', 'boom', grid.at(24), .6);
  hit('kick', 'kick', grid.at(44), 1);
  hit('kick', 'boom', grid.at(44), .45);
  drums('drums', 'hat', [0, 24], '6254625462546255', { gain: .3, loose: .002, pan: .1 });
  drums('drums', 'hat', [32, 44], '6254625462546255', { gain: .32, loose: .002, pan: .1 });
  for (const bars of [[4, 24], [32, 42]]) drums('drums', 'open', bars, '..8...8...8...8.', { gain: .36 });
  for (const bars of [[8, 24], [32, 40]]) drums('drums', 'clap', bars, '....8.......8...', { gain: .62 });
  for (const bars of [[16, 24], [32, 40]]) {
    drums('drums', 'ride', bars, '7...6...7...6...', { gain: .26, pan: -.2 });
    drums('perc', 'tom', bars, '...5..4....5..64 ...5..4..5....4.', { gain: .5, pan: -.35, loose: .003 });
  }
  // A rim shot every three sixteenths rubs against the four of the kick.
  for (const [from, to] of [[8, 24], [32, 42]]) {
    for (let step = from * 16; step < to * 16; step += 3) {
      hit('perc', 'rim', grid.at(Math.floor(step / 16), step % 16), step % 2 ? .16 : .26, .45);
    }
  }
  for (const at of [7, 15, 23, 39]) drums('drums', 'clap', [at, at + 1], '..........4..567', { gain: .5 });
  // Snare roll into the drop: quarters, eighths, sixteenths, then nothing.
  drums('drums', 'snare', [28, 30], '3...3...4...4...', { gain: .5 });
  drums('drums', 'snare', [30, 31], '4.4.5.5.5.5.6.6.', { gain: .5 });
  drums('drums', 'snare', [31, 32], '5566666777778...', { gain: .5 });
  for (const at of [8, 16, 32]) hit('perc', 'crash', grid.at(at), at === 32 ? .5 : .3);
  hit('perc', 'crash', grid.at(44), .3);
  for (const at of [8, 16, 32]) hit('perc', 'swell', grid.at(at) - 1.8, .3);
  hit('perc', 'rise', grid.at(28), .5);
  hit('perc', 'fall', grid.at(24), .3);
  hit('perc', 'fall', grid.at(32), .25);

  // Acid line
  for (let at = 0; at < 44; at++) line('acid', notes(at, ACID[at % 2]));
  line('acid', notes(44, '0 F2 .8 8'));

  // Bass fills the gaps the kick leaves.
  for (let at = 4; at < 42; at++) {
    if (at >= 24 && at < 32) continue;
    const low = root(at);
    line('bass', notes(at, [1, 2, 3].flatMap(offset => [0, 4, 8, 12].map(beat => `${beat + offset} ${low} .82 ${[5, 8, 7][offset - 1]}`)).join(', ')));
  }
  line('sub', notes(24, '0 Db2 31 7, 32 Eb2 31 7, 64 F1 31 7, 96 Db2 15 7, 112 C2 12 7'));

  // Chords
  for (let at = 8; at < 42; at++) {
    const quiet = at >= 24 && at < 32;
    if (quiet && at > 29) continue;
    for (const [step, shift, length, velocity] of HITS[at % 2]) {
      // Over the moving bass and under the swells the chord stays put, or their notes clash.
      const settled = quiet || at % 8 >= 4 ? 0 : shift;
      hit('stabs', `stab ${settled} ${Math.round(length * 10)} ${velocity}`, grid.at(at, step), quiet ? .7 : 1);
    }
  }
  for (const [at, bars, names] of SWELLS) {
    line('pad', [{ time: grid.at(at), length: grid.bar * bars - (at === 31 ? BEAT * .9 : .06), notes: chord(names), velocity: 1 }]);
  }
  for (let at = 32; at < 40; at++) line('riff', notes(at, RIFF[at % 2]));
  for (let at = 36; at < 40; at++) line('riff2', notes(at, RIFF[at % 2], 12));
  return score.finish();
}

const STAB = chord('F3 Ab3 C4 Eb4 G4');

const voices = {
  kick: rate => kit.kick(rate, { low: 49, drop: 210, snap: .011, sag: 44, hold: .055, decay: .1, drive: 2.3, click: .45, seconds: .42 }),
  boom: rate => kit.boom(rate, { low: 43, decay: .6 }),
  hat: rate => kit.hat(rate, { decay: .017, floor: 5800, base: 440, air: .45 }),
  open: rate => kit.hat(rate, { decay: .045, hold: .075, floor: 4800, base: 430, air: .42, seed: 48 }),
  clap: rate => kit.clap(rate, { tone: 1450, tail: .075, seed: 25 }),
  snare: rate => kit.snare(rate, { tone: 205, ring: .05, crack: .08 }),
  ride: rate => kit.cymbal(rate, { decay: .16, base: 620, floor: 5200, air: .35, strike: .7, seed: 87 }),
  tom: rate => kit.conga(rate, { note: 46, decay: .11, slap: .12, seed: 67 }),
  rim: rate => kit.rim(rate, { tone: 1950, seed: 73 }),
  crash: rate => kit.cymbal(rate, { decay: .7, base: 500 }),
  swell: rate => kit.reversed(kit.cymbal(rate, { decay: .42, strike: 0, seconds: 1.8, seed: 86 })),
  rise: rate => kit.riser(rate, { seconds: BEAT * 15, from: 300, to: 11000 }),
  fall: rate => kit.riser(rate, { seconds: BEAT * 8, from: 9000, to: 250, curve: 1.8, seed: 95 }),
  stab: (rate, shift, length, velocity) => kit.stab(rate, {
    notes: STAB.map(note => note + shift), length: length / 10 * BEAT / 4, velocity: velocity / 9,
    open: 5600, rest: 600, shut: .09, q: 1.3, decay: .28, release: .05, spread: 11,
  }),
};

function wire(desk, { hits, lines }, kitOf, response) {
  desk.reverb(response, 1);
  desk.echo({ time: BEAT * .75, feedback: .48, low: 400, high: 5000, level: .8, wet: .3 });
  const strip = desk.channel;
  desk.sampler(hits.kick, kitOf, strip('kick', { level: .56 }));
  desk.sampler(hits.drums, kitOf, strip('drums', { level: .8, room: .1 }));
  desk.sampler(hits.perc, kitOf, strip('perc', { level: .6, room: .3, echo: .08, duck: .25 }));
  desk.sampler(hits.stabs, kitOf, strip('stabs', {
    level: .55, room: .24, echo: .3, duck: .35, release: .2, highpass: 180,
    lowpass: [[0, 900], [bar(8), 1100], [bar(16), 9000], [bar(24), 5000], [bar(30), 1200], [bar(31.9), 1200], [bar(32), 12000], [bar(40), 9000], [bar(42), 900]],
  }));
  desk.pads(lines.pad, { spread: 11, amp: { attack: .5, decay: 1, sustain: .9, release: .12 } }, desk.chorus(strip('pad', {
    level: .26, room: .4, highpass: 160, lowpass: [[bar(24), 500], [bar(28), 1800], [bar(32), 9000]],
  })));
  desk.mono(lines.acid, {
    waves: [{ type: 'sawtooth', level: .8 }],
    glide: .022, steep: true, q: 14, drive: 1.8,
    amp: { attack: .003, decay: .16, sustain: .5, release: .02, touch: .6 },
    cutoff: {
      base: 300, amount: 2400, attack: .002, decay: .085, sustain: .12, release: .04, touch: .8,
      ride: [[0, .55], [bar(8), .8], [bar(16), 1.35], [bar(23), 1.7], [bar(24), .6], [bar(31.5), 2.6], [bar(32), 1.4], [bar(39), 2.2], [bar(42), .7], [bar(44), .45]],
    },
  }, strip('acid', { level: .26, room: .1, echo: .14, duck: .3, release: .18, highpass: 200 }));
  desk.mono(lines.bass, {
    waves: [{ type: 'triangle', level: .7 }, { type: 'sawtooth', level: .4 }, { type: 'sawtooth', level: .2, octave: 1, cents: 6 }],
    drive: 1.8, q: 4,
    amp: { attack: .004, decay: .09, sustain: .6, release: .018, touch: .6 },
    cutoff: { base: 190, amount: 1000, attack: .002, decay: .06, sustain: .25, release: .03 },
  }, strip('bass', { level: .34, duck: .5, release: .12 }));
  desk.mono(lines.sub, {
    waves: [{ type: 'sine', level: .8 }, { type: 'triangle', level: .3, octave: 1 }],
    amp: { attack: .05, decay: .5, sustain: .9, release: .06 },
  }, strip('sub', { level: .26 }));
  const riff = {
    waves: [{ type: 'square', level: .4 }, { type: 'sawtooth', level: .4, cents: 9 }, { type: 'sawtooth', level: .4, cents: -9 }],
    glide: .01,
    amp: { attack: .003, decay: .14, sustain: .35, release: .06 },
    cutoff: { base: 700, amount: 5200, attack: .002, decay: .12, sustain: .25, release: .08 }, q: 1.2,
  };
  const lead = strip('riff', { level: .15, room: .28, echo: .3, duck: .25, release: .18, highpass: 300 });
  desk.mono(lines.riff, riff, lead);
  desk.mono(lines.riff2, riff, desk.gain(.45, lead));
}

export default {
  id: 'substation',
  title: 'Substation',
  bpm: 128,
  beat: BEAT,
  bars: BARS,
  ring: 3.6,
  tail: 2.6,
  sections: [0, 8, 16, 24, 32, 40],
  blurb: 'Driving techno built around one acid line.',
  master: { gain: .86 },
  response: rate => impulse(rate, { seconds: 1.5, predelay: .012, bright: 8000, dark: 1800, low: 260, seed: 13 }),
  compose,
  voices,
  wire,
};
