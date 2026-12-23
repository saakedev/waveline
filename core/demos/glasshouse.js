// Glasshouse: liquid drum and bass in B minor. A two-step break, a long melody over warm
// ninths, and a sub that leaves room for both.
import { impulse } from './studio.js';
import { chord, createScore } from './theory.js';
import * as kit from './kit.js';

const BEAT = 60 / 174;
const BARS = 56;
const bar = count => count * BEAT * 4;

// Eight bars: [bar, bars, keys, pad, arpeggio].
const CHANGES = [
  [0, 2, 'A3 C#4 D4 F#4', 'B2 F#3 A3 C#4 D4', 'F#4 B4 C#5 F#5'],
  [2, 2, 'A3 B3 D4 F#4', 'G2 D3 A3 B3 F#4', 'F#4 A4 B4 D5'],
  [4, 2, 'G3 B3 D4 F#4', 'B2 E3 G3 D4 F#4', 'G4 B4 D5 F#5'],
  [6, 1, 'A3 C#4 E4', 'C#3 F#3 A3 E4', 'A4 C#5 E5 F#5'],
  [7, 1, 'G3 B3 D4 F#4', 'D3 G3 B3 F#4', 'G4 B4 E5 F#5'],
];

// The sub breathes out before every beat, which keeps the kick and snare clear of it.
const BASS = [
  [0, '0 B1 3.3 9, 4 B1 3.2 7, 8 B1 3.2 8, 12 B1 1.4 7, 14 A1 1.2 6, 16 B1 3.3 9, 20 B1 3.2 7, 24 F#1 3.2 8, 28 A1 1.4 7, 30 A#1 1.2 7'],
  [2, '0 G1 3.3 9, 4 G1 3.2 7, 8 G1 3.2 8, 12 G1 1.4 7, 14 A1 1.2 6, 16 G1 3.3 9, 20 G1 3.2 7, 24 D2 3.2 8, 28 B1 1.4 7, 30 F#1 1.2 7'],
  [4, '0 E1 3.3 9, 4 E1 3.2 7, 8 E1 3.2 8, 12 E2 1.4 7, 14 D2 1.2 6, 16 E1 3.3 9, 20 E1 3.2 7, 24 B1 3.2 8, 28 G1 1.4 7, 30 E#1 1.2 7'],
  [6, '0 F#1 3.3 9, 4 F#1 3.2 7, 8 F#1 3.2 8, 12 C#2 1.4 7, 14 G#1 1.2 6, 16 A1 3.3 9, 20 A1 3.2 7, 24 A1 3.2 8, 28 A1 1.4 7, 30 A#1 1.2 7'],
];

const MELODY = '0 F#5 7.6 8, 8 A5 3.8 6, 12 B5 3.8 7, 16 C#6 9.6 9, 26 B5 5.6 7, '
  + '32 A5 7.6 8, 40 F#5 3.8 6, 44 E5 3.8 6, 48 F#5 13 7, '
  + '64 G5 7.6 8, 72 F#5 3.8 6, 76 E5 3.8 7, 80 B5 9.6 9, 90 A5 5.6 7, '
  + '96 A5 5.6 8, 102 F#5 3.6 6, 106 E5 5.6 7, 112 E5 7.6 7, 120 F#5 7 8';

function compose() {
  const score = createScore({ beat: BEAT, swing: .53, seed: 174 });
  const { drums, grid, hit, line, notes, random } = score;
  const drops = [[16, 32], [40, 52]];

  const strike = (at, step, names, length, velocity, gain = 1) => names.split(' ').forEach((name, index) => {
    hit('keys', `key ${chord(name)[0]} ${length} ${velocity}`, grid.at(at, step) + index * .004, gain, index * .16 - .24);
  });

  // Drums
  for (const bars of drops) {
    drums('kick', 'kick', bars, '9...7...7...7... 9...7...6.8.7..4');
    drums('drums', 'snare', bars, '....9.......9...', { gain: .85 });
    drums('drums', 'ghost', bars, '.......3.4.....2 ..2....3.4....34', { gain: .5, loose: .003 });
    drums('drums', 'hat', bars, '7.4.7.45 7.4.7.54 7.4.7.45 7.4574.6', { gain: .34, loose: .003, pan: .12 });
    drums('drums', 'open', bars, '......5......... ..............6.', { gain: .3, pan: -.15 });
    drums('perc', 'shaker', bars, '3242324232423242', { gain: .3, loose: .004, pan: -.4, shift: -.008 });
  }
  drums('drums', 'ride', [40, 52], '8.5.7.5.8.5.7.5.', { gain: .24, pan: .3, loose: .002 });
  drums('drums', 'hat', [2, 16], '5.3.5.3.5.3.5.34', { gain: .24, loose: .003, pan: .12 });
  drums('kick', 'kick', [8, 15], '7...5...6...5...');
  drums('drums', 'rim', [8, 14], '....7.......7...', { gain: .4 });
  drums('drums', 'snare', [14, 15], '4...4...4.4.4.4.', { gain: .5 });
  drums('drums', 'snare', [15, 16], '4444555566678...', { gain: .55 });
  for (const at of [23, 31, 47]) drums('drums', 'snare', [at, at + 1], '..............56', { gain: .6 });
  drums('drums', 'snare', [38, 39], '3...3...4...4...', { gain: .5 });
  drums('drums', 'snare', [39, 40], '4.4.5.5.5566....', { gain: .55 });
  drums('kick', 'kick', [52, 56], '8...6...7...6...');
  drums('drums', 'rim', [52, 56], '....6.......6...', { gain: .4 });
  drums('drums', 'hat', [52, 56], '5.3.5.3.5.3.5.34', { gain: .22, loose: .003, pan: .12 });
  hit('kick', 'kick', grid.at(32), 1);
  hit('kick', 'boom', grid.at(32), .5);
  hit('kick', 'kick', grid.at(56), .9);
  for (const at of [16, 24, 40, 48]) hit('perc', 'crash', grid.at(at), at % 16 ? .3 : .42);
  hit('perc', 'crash', grid.at(56), .25);
  for (const at of [16, 40]) hit('perc', 'swell', grid.at(at) - 1.8, .35);
  hit('perc', 'rise', grid.at(36), .4);
  hit('perc', 'rise', grid.at(12), .3);

  for (let from = 0; from < BARS; from += 8) {
    const busy = drops.some(([start, end]) => from >= start && from < end);
    for (const [offset, bars, tones, pad, arp] of CHANGES) {
      const at = from + offset;
      line('pad', [{ time: grid.at(at), length: grid.bar * bars - .05, notes: chord(pad), velocity: 1 }]);
      const gain = busy ? 1 : from ? .9 : 1.2;
      strike(at, 0, tones, 6, 7, gain);
      if (bars === 2) {
        strike(at, 11, tones, 3, 5, gain);
        strike(at, 22, tones, 6, 6, gain);
      } else strike(at, 10, tones, 4, 5, gain);
      // Broken chords climb and fall between the hits.
      const tonesUp = chord(arp);
      for (let step = 0; step < bars * 16; step++) {
        if (from + offset < 2 || (at >= 32 && at < 36)) continue;
        const tone = [0, 1, 2, 3, 2, 1, 3, 2][step % 8];
        if (random() < (busy ? .82 : .62)) {
          hit('arp', `pluck ${tonesUp[tone] + (step % 8 === 6 ? 12 : 0)} ${step % 4 ? 5 : 7}`, grid.at(at, step), .7 + random() * .3, step % 2 ? .55 : -.55);
        }
      }
    }
  }

  // Bass
  for (const from of [16, 24, 40, 48]) {
    for (const [offset, text] of BASS) if (from + offset < 52) line('bass', notes(from + offset, text));
  }
  // Plain quarters on the way in, held notes while the drums are away.
  ['B1', 'B1', 'G1', 'G1', 'E1', 'E1', 'F#1', 'A1'].forEach((low, index) => {
    line('bass', notes(8 + index, [0, 4, 8, 12].slice(0, index === 7 ? 3 : 4).map(step => `${step} ${low} 2.8 ${step ? 4 : 6}`).join(', ')));
  });
  line('bass', notes(32, '0 B1 30 5, 32 G1 30 5, 64 E1 30 6, 96 F#1 14 6, 112 A1 11 7'));
  line('bass', notes(52, '0 E1 30 6, 32 F#1 14 6, 48 A1 14 6, 64 B1 9 7'));

  // Melody: a hint of it first, whole in the drops, alone on the keys in between.
  line('lead', notes(8, MELODY.split(', ').slice(0, 5).join(', ')));
  for (const from of [16, 24, 40]) line('lead', notes(from, MELODY));
  line('lead', notes(48, MELODY.split(', ').slice(0, 9).join(', ')));
  line('high', notes(40, MELODY, 12));
  for (const note of notes(32, MELODY)) {
    hit('keys', `key ${note.midi} ${note.length > .8 ? 12 : 6} 7`, note.time, .95, .1);
  }
  strike(56, 0, 'A3 C#4 D4 F#4', 16, 6, .9);
  strike(56, 1.4, 'B4 F#5', 16, 5, .8);
  line('pad', [{ time: grid.at(56), length: 1.2, notes: chord('B2 F#3 A3 C#4 D4'), velocity: .8 }]);
  return score.finish();
}

const voices = {
  kick: rate => kit.kick(rate, { low: 54, drop: 230, snap: .009, sag: 48, hold: .035, decay: .075, drive: 2, click: .5, seconds: .32 }),
  boom: rate => kit.boom(rate, { low: 44 }),
  snare: rate => kit.snare(rate, { tone: 198, ring: .06, crack: .1, hiss: 1.05, body: .7 }),
  ghost: rate => kit.snare(rate, { tone: 215, ring: .03, crack: .04, hiss: .8, body: .5, seconds: .2, seed: 37 }),
  rim: rate => kit.rim(rate, { tone: 1650 }),
  hat: rate => kit.hat(rate, { decay: .016, floor: 5600, base: 450 }),
  open: rate => kit.hat(rate, { decay: .05, hold: .05, floor: 5000, seed: 46 }),
  ride: rate => kit.cymbal(rate, { decay: .13, base: 560, floor: 5600, air: .4, strike: .8, seed: 88 }),
  shaker: rate => kit.shaker(rate, { attack: .012, decay: .022, tone: 6000 }),
  crash: rate => kit.cymbal(rate, { decay: .7, base: 480 }),
  swell: rate => kit.reversed(kit.cymbal(rate, { decay: .42, strike: 0, seconds: 1.8, seed: 89 })),
  rise: rate => kit.riser(rate, { seconds: BEAT * 15, from: 400, to: 9500 }),
  key: (rate, note, length, velocity) => kit.keys(rate, { note, length: length * BEAT / 4, velocity: velocity / 9, bright: 1.5, decay: 1.3, release: .12 }),
  pluck: (rate, note, velocity) => kit.pluck(rate, { note, velocity: velocity / 9, open: 7500, rest: 700, shut: .06, decay: .2, width: .3 }),
};

function wire(desk, { hits, lines }, kitOf, response) {
  desk.reverb(response, 1);
  desk.echo({ time: BEAT * .75, feedback: .45, low: 400, high: 5000, level: .8, wet: .35 });
  const strip = desk.channel;
  desk.sampler(hits.kick, kitOf, strip('kick', { level: .56 }));
  desk.sampler(hits.drums, kitOf, strip('drums', { level: .6, room: .1 }));
  desk.sampler(hits.perc, kitOf, strip('perc', { level: .8, room: .2 }));
  desk.sampler(hits.keys, kitOf, desk.chorus(strip('keys', { level: .25, room: .3, echo: .14, duck: .2, release: .15, highpass: 240 }), { speed: .8, depth: .001, mix: .5 }));
  desk.sampler(hits.arp, kitOf, strip('arp', { level: .16, room: .3, echo: .35, duck: .2, release: .15, highpass: 350 }));
  desk.pads(lines.pad, { spread: 8, amp: { attack: .35, decay: 1, sustain: .9, release: .25 } }, desk.chorus(strip('pad', {
    level: .17, room: .4, duck: .3, release: .2, highpass: 140,
    lowpass: [[0, 1200], [bar(8), 1800], [bar(15), 3000], [bar(16), 3000], [bar(32), 1900], [bar(39), 7000], [bar(40), 3600], [bar(52), 1800], [bar(57), 500]],
  }), { speed: .4 }));
  desk.mono(lines.bass, {
    waves: [{ type: 'sine', level: .85 }, { type: 'sawtooth', level: .2, cents: 11 }, { type: 'sawtooth', level: .2, cents: -11 }, { type: 'triangle', level: .2, octave: 1 }],
    glide: .02, drive: 1.5, q: 1,
    amp: { attack: .006, decay: .4, sustain: .8, release: .04, touch: .5 },
    cutoff: { base: 260, amount: 700, attack: .01, decay: .25, sustain: .4, release: .06 },
  }, strip('bass', { level: .4, duck: .7, release: .12 }));
  desk.mono(lines.lead, {
    waves: [{ type: 'triangle', level: .6 }, { type: 'sawtooth', level: .3, cents: 7 }, { type: 'sawtooth', level: .3, cents: -7 }],
    glide: .035, vibrato: .16, vibratoDelay: .22, vibratoRate: 5.4,
    amp: { attack: .03, decay: .4, sustain: .75, release: .12 },
    cutoff: { base: 1100, amount: 4600, attack: .04, decay: .5, sustain: .55, release: .15 },
  }, strip('lead', { level: .22, room: .4, echo: .3, duck: .12, release: .12, highpass: 300 }));
  desk.mono(lines.high, {
    waves: [{ type: 'triangle', level: .6 }, { type: 'sawtooth', level: .12, cents: 9 }],
    glide: .035, vibrato: .14, vibratoDelay: .2,
    amp: { attack: .05, decay: .4, sustain: .7, release: .15 },
  }, strip('high', { level: .07, room: .6, echo: .3 }));
}

export default {
  id: 'glasshouse',
  title: 'Glasshouse',
  bpm: 174,
  beat: BEAT,
  bars: BARS,
  ring: 3.8,
  tail: 2.9,
  sections: [0, 8, 16, 24, 32, 40, 48],
  blurb: 'Fast, soft drum and bass with a long melody on top.',
  master: { gain: .9 },
  response: rate => impulse(rate, { seconds: 2.2, predelay: .02, bright: 9000, dark: 1800, low: 240, seed: 17 }),
  compose,
  voices,
  wire,
};
