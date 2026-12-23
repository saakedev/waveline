// After Hours: slow nu-disco in A dorian. Four chords, a clave-shaped hook on electric
// piano, and a bass that walks back to the top of every loop.
import { impulse } from './studio.js';
import { chord, createScore } from './theory.js';
import * as kit from './kit.js';

const BEAT = .56;
const BARS = 36;

const CHORDS = {
  am: { stab: 'G3 B3 C4 E4', pad: 'A2 G3 B3 C4 E4', arp: 'E5 G5 B5 C6' },
  d: { stab: 'F#3 B3 C4 E4', pad: 'A2 F#3 B3 C4 E4', arp: 'E5 F#5 A5 C6' },
  f: { stab: 'E3 A3 C4 G4', pad: 'C3 E3 A3 C4 G4', arp: 'E5 G5 A5 C6' },
  em: { stab: 'D3 G3 B3 F#4', pad: 'B2 D3 G3 B3 F#4', arp: 'D5 F#5 G5 B5' },
  e7: { stab: 'D3 G#3 B3 G4', pad: 'B2 D3 G#3 B3 G4', arp: 'D5 E5 G#5 B5' },
};
const NAMES = Object.keys(CHORDS);
const LOOP = ['am', 'd', 'f', 'em', 'am', 'd', 'f', 'e7'];

const BASS = [
  '0 A1 2.4 9, 3 A1 .9 5, 6 A2 1.4 7, 8 A1 1.5 7, 10 G1 1.5 6, 12 A1 1.8 8, 14 E2 .8 5, 15 G2 .7 6',
  '0 D2 2.4 9, 3 D2 .9 5, 6 D3 1.4 7, 8 D2 1.5 7, 10 C2 1.5 6, 12 D2 1.8 8, 14 A1 .8 6, 15 G1 .7 6',
  '0 F1 2.4 9, 3 F1 .9 5, 6 F2 1.4 7, 8 F1 1.5 7, 10 E2 1.5 6, 12 F1 1.8 8, 14 C2 .8 5, 15 B1 .7 6',
  '0 E1 2.4 9, 3 E1 .9 5, 6 E2 1.4 7, 8 E1 1.5 7, 10 D2 1.5 6, 12 E1 1.8 8, 14 G1 .8 6, 15 G#1 .7 7',
];

const HOOK = [
  '0 E5 2.6 8, 3 G5 2.6 7, 6 A5 3.6 9, 10 G5 1.7 6, 12 E5 3 7',
  '2 D5 1.6 6, 4 E5 1.6 7, 6 D5 1.6 6, 8 B4 6 8',
  '0 C5 2.6 8, 3 E5 2.6 7, 6 G5 3.6 9, 10 E5 1.7 6, 12 D5 3 7',
  '2 B4 1.6 6, 4 D5 1.6 7, 6 B4 1.6 6, 8 G4 6 8',
  '0 E5 2.6 8, 3 G5 2.6 7, 6 A5 3.6 9, 10 G5 1.7 6, 12 E5 3 7',
  '2 D5 1.6 6, 4 E5 1.6 7, 6 G5 1.6 7, 8 F#5 6 8',
  '0 A5 2.6 9, 3 G5 2.6 7, 6 E5 3.6 8, 10 C5 1.7 6, 12 D5 3 7',
  '2 E5 1.6 7, 4 D5 1.6 6, 6 C5 1.6 6, 8 B4 4 8, 14 D5 1.5 6',
];

const STRINGS = [
  '0 E5 15.8 7', '0 F#5 15.8 7', '0 G5 15.8 8', '0 B5 15.8 8',
  '0 E5 15.8 7', '0 F#5 15.8 8', '0 A5 15.8 9', '0 G#5 11.8 9, 12 B5 3.8 8',
];

function compose() {
  const score = createScore({ beat: BEAT, swing: .56, seed: 107 });
  const { drums, grid, hit, line, notes } = score;
  const loop = bar => LOOP[bar % 8];
  const stab = (bar, step, length, velocity) => hit('stabs', `stab ${NAMES.indexOf(loop(bar))} ${length} ${velocity}`, grid.at(bar, step));
  const play = (bar, text, gain = 1, bright = 5) => {
    for (const note of notes(bar, text)) {
      // Three touches and a few lengths are enough, and keep the number of sounds to draw low.
      const touch = note.velocity > .8 ? 9 : note.velocity > .6 ? 7 : 5;
      const held = [2, 3, 4, 7, 14].find(size => size * grid.sixteenth >= note.length * .95) || 14;
      hit('keys', `key ${note.midi} ${held} ${touch} ${bright}`, note.time, gain * note.velocity * 9 / touch, (note.midi - 74) * .015);
    }
  };

  // Drums
  drums('kick', 'kick', [0, 16], '9...8...9...8...');
  drums('kick', 'kick', [20, 35], '9...8...9...8...');
  drums('kick', 'kick', [35, 36], '9...8...9.......');
  hit('kick', 'kick', grid.at(16), 1);
  hit('kick', 'kick', grid.at(36), .9);
  drums('drums', 'clap', [4, 16], '....8.......8...', { gain: .56 });
  drums('drums', 'clap', [20, 34], '....8.......8...', { gain: .6 });
  drums('drums', 'hat', [0, 8], '3.5.3.5.3.5.3.52', { gain: .24, loose: .004, pan: .15 });
  drums('drums', 'hat', [8, 16], '5274527453745275', { gain: .24, loose: .004, pan: .15 });
  drums('drums', 'hat', [16, 19], '..3...3...3...3.', { gain: .24, loose: .004, pan: .15 });
  drums('drums', 'hat', [20, 32], '5274527453745275', { gain: .25, loose: .004, pan: .15 });
  drums('drums', 'hat', [32, 36], '3.5.3.5.3.5.3.52', { gain: .22, loose: .004, pan: .15 });
  for (const bars of [[4, 16], [20, 34]]) drums('drums', 'open', bars, '..7...7...7...8.', { gain: .22, pan: -.1 });
  for (const bars of [[8, 16], [20, 32]]) {
    drums('perc', 'shaker', bars, '3265326532653264', { gain: .22, loose: .006, pan: -.45, shift: -.012 });
    drums('perc', 'low', bars, '.......5..7.....', { gain: .3, loose: .006, pan: .35 });
    drums('perc', 'high', bars, '..4..........5.6 ..4...5......5.4', { gain: .26, loose: .006, pan: .5 });
    drums('perc', 'rim', bars, '...5......4..... ...5......4....5', { gain: .2, loose: .003, pan: -.3 });
  }
  for (const bar of [7, 15, 27, 31]) {
    drums('perc', 'high', [bar, bar + 1], '........5.6.7.88', { gain: .3, pan: .4, loose: .006 });
    drums('drums', 'clap', [bar, bar + 1], '..............56', { gain: .4 });
  }
  drums('drums', 'clap', [18, 19], '........3...4...', { gain: .4 });
  drums('drums', 'clap', [19, 20], '4.4.5.5.6677....', { gain: .42 });
  for (const bar of [8, 20]) hit('perc', 'crash', grid.at(bar), .3);
  hit('perc', 'crash', grid.at(28), .2);
  hit('perc', 'crash', grid.at(36), .16);
  for (const bar of [8, 20, 28]) hit('perc', 'swell', grid.at(bar) - 2.2, .2);
  hit('perc', 'rise', grid.at(18), .26);
  hit('kick', 'boom', grid.at(16), .5);

  // Chords
  for (let bar = 0; bar < BARS; bar++) {
    if (bar >= 16 && bar < 20) continue;
    stab(bar, 3, 12, 6);
    stab(bar, 6, 26, 8);
    if (bar % 2) {
      stab(bar, 10, 12, 6);
      stab(bar, 14, 12, 7);
    } else stab(bar, 11, 12, 5);
  }
  for (let bar = 0; bar < BARS; bar++) {
    const quiet = bar < 8 || bar >= 32;
    line('pad', [{ time: grid.at(bar), length: grid.bar * .97, notes: chord(CHORDS[loop(bar)].pad), velocity: quiet ? .7 : 1 }]);
  }
  line('pad', [{ time: grid.at(36), length: 1.4, notes: chord('A2 G3 B3 C4 E4'), velocity: .8 }]);
  for (const bar of [0, 1, 2, 3]) play(bar, `0 ${CHORDS[loop(bar)].stab.split(' ').join('+')} 11 5`, .5, 3);

  // Bass
  for (let bar = 4; bar < 35; bar++) {
    if (bar >= 16 && bar < 20) continue;
    line('bass', notes(bar, BASS[bar % 4]));
  }
  line('bass', notes(16, '0 A1 16 6, 16 D2 16 6, 32 F1 16 6, 48 E1 11.5 7'));
  line('bass', notes(35, '0 E1 2.4 8, 6 E2 1.4 7, 8 E1 2 7, 16 A1 8 8'));

  // Hook
  play(4, HOOK[0], .62, 4);
  play(5, HOOK[1], .62, 4);
  for (const from of [8, 20]) {
    HOOK.forEach((text, bar) => {
      play(from + bar, text, .92, from === 8 ? 5 : 6);
      line('lead', notes(from + bar, text, from === 8 ? 0 : 12));
    });
  }
  play(16, '0 E5 6 5, 6 G5 6 5, 12 A5 8 6', .8, 4);
  play(17, '8 B4 7 5', .8, 4);
  play(18, '0 C5 6 5, 6 E5 6 6, 12 G5 8 7', .8, 4);
  play(19, '4 F#5 6 6, 8 B5 4 7', .8, 5);
  for (const bar of [28, 30]) play(bar, HOOK[bar - 28], .85, 5);
  play(29, '8 E5 1.6 6, 10 D5 1.6 6, 12 B4 3 7', .8, 5);
  play(31, '8 D5 1.6 6, 10 B4 1.6 6, 12 G4 3 7', .8, 5);
  play(32, '6 A5 3.6 6, 10 G5 1.7 5, 12 E5 3 5', .7, 4);
  play(34, '6 G5 3.6 6, 10 E5 1.7 5, 12 D5 3 5', .6, 4);
  play(36, '0 G3+B3+C4+E4 14 5, .5 A4 14 4, 1 E5 14 5', .75, 3);

  // Second time round: strings on top, a rhythm guitar and a running arpeggio.
  STRINGS.forEach((text, bar) => line('strings', notes(20 + bar, text)));
  for (let bar = 20; bar < 32; bar++) {
    for (const [step, velocity] of [[0, 4], [2, 6], [3, 8], [6, 7], [7, 4], [10, 8], [12, 5], [13, 7], [15, 5]]) {
      hit('guitar', `chop ${NAMES.indexOf(loop(bar))} ${velocity}`, grid.at(bar, step), 1);
    }
  }
  for (let bar = 22; bar < 28; bar++) {
    const tones = chord(CHORDS[loop(bar)].arp);
    [0, 2, 1, 3, 2, 0, 3, 1, 2, 3, 0, 2, 1, 3, 2, 1].forEach((tone, step) => {
      hit('arp', `pluck ${tones[tone]} ${step % 4 === 2 ? 8 : 5}`, grid.at(bar, step), .8, step % 2 ? .6 : -.6);
    });
  }
  return score.finish();
}

const voices = {
  kick: rate => kit.kick(rate, { low: 50, drop: 140, snap: .015, sag: 34, hold: .05, decay: .115, drive: 1.7, click: .3 }),
  boom: rate => kit.boom(rate, { low: 42 }),
  clap: rate => kit.clap(rate),
  hat: rate => kit.hat(rate, { decay: .019, floor: 5400 }),
  open: rate => kit.hat(rate, { decay: .06, hold: .07, floor: 5000, air: .5, seed: 44 }),
  shaker: rate => kit.shaker(rate, { tone: 5600 }),
  low: rate => kit.conga(rate, { note: 53, decay: .17 }),
  high: rate => kit.conga(rate, { note: 60, decay: .12, seed: 63 }),
  rim: rate => kit.rim(rate),
  crash: rate => kit.cymbal(rate, { decay: .75 }),
  swell: rate => kit.reversed(kit.cymbal(rate, { decay: .5, strike: 0, seconds: 2.2, seed: 85 })),
  rise: rate => kit.riser(rate, { seconds: BEAT * 7.5 }),
  stab: (rate, index, length, velocity) => kit.stab(rate, {
    notes: chord(CHORDS[NAMES[index]].stab), length: length / 100, velocity: velocity / 9, open: 5200, rest: 520,
  }),
  key: (rate, note, length, velocity, bright) => kit.keys(rate, {
    note, length: length * BEAT / 4 * .92, velocity: velocity / 9, bright: bright / 5,
  }),
  chop: (rate, index, velocity) => kit.chop(rate, { notes: chord(CHORDS[NAMES[index]].stab).slice(1).map(note => note + 12), velocity: velocity / 9 }),
  pluck: (rate, note, velocity) => kit.pluck(rate, { note, velocity: velocity / 9 }),
};

const bar = count => count * BEAT * 4;

function wire(desk, { hits, lines }, kitOf, response) {
  desk.reverb(response, .9);
  desk.echo({ time: BEAT * .75, feedback: .42, level: .8 });
  const strip = desk.channel;
  desk.sampler(hits.kick, kitOf, strip('kick', { level: .5 }));
  desk.sampler(hits.drums, kitOf, strip('drums', { level: 1, room: .16 }));
  desk.sampler(hits.perc, kitOf, strip('perc', { level: 1, room: .25, duck: .2 }));
  desk.sampler(hits.keys, kitOf, desk.chorus(strip('keys', { level: .46, room: .22, echo: .24, duck: .25, highpass: 180 }), { speed: .7, depth: .0011, mix: .5 }));
  desk.sampler(hits.guitar, kitOf, strip('guitar', { level: .37, room: .12, duck: .2 }));
  desk.sampler(hits.arp, kitOf, strip('arp', { level: .12, room: .3, echo: .35, duck: .3, highpass: 500 }));
  desk.sampler(hits.stabs, kitOf, strip('stabs', {
    level: .42, room: .22, echo: .1, duck: .45, highpass: 170,
    lowpass: [[0, 1300], [bar(4), 3200], [bar(8), 11000], [bar(30), 11000], [bar(36), 900]],
  }));
  desk.pads(lines.pad, { spread: 7, amp: { attack: .12, decay: .5, sustain: .85, release: .12 } }, desk.chorus(strip('pad', {
    level: .12, room: .3, duck: .6, highpass: 150,
    lowpass: [[0, 500], [bar(8), 1300], [bar(16), 1500], [bar(17), 900], [bar(20), 6500], [bar(20.5), 1900], [bar(30), 1900], [bar(37), 400]],
  })));
  desk.mono(lines.bass, {
    waves: [{ type: 'triangle', level: .7 }, { type: 'sawtooth', level: .42 }, { type: 'square', level: .1, cents: 5 }],
    glide: .012,
    amp: { attack: .004, decay: .25, sustain: .72, release: .035, touch: .5 },
    cutoff: { base: 220, amount: 1500, attack: .003, decay: .1, sustain: .2, release: .05 },
    q: 4.5, drive: 1.6,
  }, strip('bass', { level: .32, duck: .55, release: .2 }));
  desk.mono(lines.lead, {
    waves: [{ type: 'square', level: .4 }, { type: 'sawtooth', level: .3, cents: 6 }],
    glide: .018, vibrato: .14, vibratoDelay: .2,
    amp: { attack: .012, decay: .3, sustain: .6, release: .07 },
    cutoff: { base: 500, amount: 2600, attack: .01, decay: .25, sustain: .4, release: .1 }, q: 3,
  }, strip('lead', { level: .14, room: .3, echo: .35, duck: .25, highpass: 250 }));
  desk.mono(lines.strings, {
    waves: [{ type: 'sawtooth', level: .4, cents: -8 }, { type: 'sawtooth', level: .4, cents: 7 }, { type: 'sawtooth', level: .3, octave: -1 }],
    glide: .05, vibrato: .18, vibratoDelay: .1, vibratoRate: 5.6,
    amp: { attack: .16, decay: .4, sustain: .85, release: .16 },
  }, desk.chorus(strip('strings', { level: .12, room: .45, duck: .35, highpass: 400, lowpass: 5200 })));
}

export default {
  id: 'after-hours',
  title: 'After Hours',
  bpm: 107.14,
  beat: BEAT,
  bars: BARS,
  ring: 3.8,
  tail: 2.9,
  sections: [0, 4, 12, 20, 28],
  blurb: 'Slow disco with a round bass and an electric piano hook.',
  master: { gain: .94 },
  response: rate => impulse(rate, { seconds: 1.9 }),
  compose,
  voices,
  wire,
};
