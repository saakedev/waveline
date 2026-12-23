// Note maths and the small notation the built-in tracks are written in.
const SEMITONES = { C: 0, D: 2, E: 4, F: 5, G: 7, A: 9, B: 11 };

// 'A4' is 69, 'Bb3' is 58, 'F#5' is 78.
export function midi(name) {
  const match = /^([A-G])([#b]?)(-?\d)$/.exec(name);
  if (!match) throw new Error(`Not a note name: ${name}`);
  const [, letter, sign, octave] = match;
  return SEMITONES[letter] + (sign === '#') - (sign === 'b') + 12 * (Number(octave) + 1);
}

export function hertz(note) {
  return 440 * 2 ** ((note - 69) / 12);
}

// Every random choice in a track comes from here, so a render is the same every time.
export function seeded(seed) {
  let state = seed >>> 0;
  return () => {
    state = (state + 0x6d2b79f5) >>> 0;
    let mixed = state;
    mixed = Math.imul(mixed ^ (mixed >>> 15), mixed | 1);
    mixed ^= mixed + Math.imul(mixed ^ (mixed >>> 7), mixed | 61);
    return ((mixed ^ (mixed >>> 14)) >>> 0) / 4294967296;
  };
}

// A drum pattern is one character per sixteenth: a digit is how hard, anything else is a rest.
export function pattern(text) {
  const steps = [];
  const marks = text.replace(/\s/g, '');
  for (let step = 0; step < marks.length; step++) {
    if (marks[step] >= '1' && marks[step] <= '9') steps.push({ step, velocity: Number(marks[step]) / 9 });
  }
  return { steps, length: marks.length };
}

// A phrase is 'step note length velocity' items split by commas, counted in sixteenths.
// Several notes joined with + sound together. Velocity runs 1 to 9 and defaults to 7.
export function phrase(text) {
  return text.split(',').flatMap(item => {
    const [step, names, length, velocity = '7'] = item.trim().split(/\s+/);
    return names.split('+').map(name => ({
      step: Number(step), midi: midi(name), length: Number(length), velocity: Number(velocity) / 9,
    }));
  });
}

export function chord(names) {
  return names.split(' ').map(midi);
}

// Turns bars and sixteenths into seconds. Swing .5 is straight; above that, every second
// sixteenth arrives late.
export function createGrid({ beat, swing = .5 }) {
  const sixteenth = beat / 4;
  return {
    beat,
    bar: beat * 4,
    sixteenth,
    at(bar, step = 0) {
      const late = Math.floor(step) % 2 ? (swing - .5) * 2 : 0;
      return bar * beat * 4 + (step + late) * sixteenth;
    },
  };
}

// Collects a track as plain data: `hits` for one-shot sounds, `lines` for sustained parts.
export function createScore({ beat, swing, seed = 1 }) {
  const grid = createGrid({ beat, swing });
  const random = seeded(seed);
  const hits = {};
  const lines = {};

  function hit(channel, sound, time, gain = 1, pan = 0) {
    (hits[channel] ||= []).push({ time: Math.max(0, time), sound, gain, pan });
  }

  // `bars` is [from, to), the pattern repeats until it is full. `loose` is timing slack in seconds.
  function drums(channel, sound, [from, to], text, { gain = 1, pan = 0, loose = 0, shift = 0 } = {}) {
    const { steps, length } = pattern(text);
    for (let start = from * 16; start < to * 16; start += length) {
      for (const { step, velocity } of steps) {
        const position = start + step;
        if (position >= to * 16) continue;
        const time = grid.at(Math.floor(position / 16), position % 16) + shift + (random() - .5) * loose;
        const touch = 1 + (random() - .5) * .16 * Math.sign(loose);
        hit(channel, sound, time, gain * velocity ** 1.3 * touch, pan);
      }
    }
  }

  function notes(bar, text, transpose = 0) {
    return phrase(text).map(note => ({
      time: grid.at(bar, note.step),
      length: note.length * grid.sixteenth,
      midi: note.midi + transpose,
      velocity: note.velocity,
    }));
  }

  function line(name, items) {
    (lines[name] ||= []).push(...items);
  }

  function finish() {
    for (const list of [...Object.values(hits), ...Object.values(lines)]) list.sort((a, b) => a.time - b.time);
    return { hits, lines };
  }

  return { grid, random, hit, drums, notes, line, finish };
}
