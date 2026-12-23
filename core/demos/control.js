// Control signals: plain arrays that move a native parameter (pitch, level, cutoff) when
// played into it. Working them out here keeps every browser's envelopes identical and lets
// one oscillator play a whole line. 8 kHz is the lowest rate an AudioBuffer accepts.
import { hertz } from './theory.js';

export const CONTROL_RATE = 8000;

const slope = seconds => 1 - Math.exp(-1 / (Math.max(seconds, 1e-4) * CONTROL_RATE));
const length = seconds => Math.max(1, Math.ceil(seconds * CONTROL_RATE));

// Pitch in hertz for a line of notes, sliding between them, with vibrato that fades in on
// held notes.
export function pitchTrack(notes, seconds, { glide = 0, vibrato = 0, vibratoRate = 5.2, vibratoDelay = .3 } = {}) {
  const out = new Float32Array(length(seconds));
  if (!notes.length) return out;
  const pull = glide ? slope(glide) : 1;
  let index = 0;
  let current = notes[0].midi;
  let pitch = hertz(current);
  for (let i = 0; i < out.length; i++) {
    const t = i / CONTROL_RATE;
    while (index + 1 < notes.length && notes[index + 1].time <= t) {
      index++;
      // Only tied notes slide; after a gap the line starts on pitch.
      if (notes[index].time > notes[index - 1].time + notes[index - 1].length + .01) {
        current = notes[index].midi;
        pitch = hertz(current);
      }
    }
    const away = notes[index].midi - current;
    if (away) {
      current = Math.abs(away) < .001 ? notes[index].midi : current + away * pull;
      pitch = hertz(current);
    }
    const held = vibrato ? t - notes[index].time - vibratoDelay : 0;
    out[i] = held > 0 ? pitch * (1 + vibrato * .0578 * Math.min(1, held * 2.5) * Math.sin(Math.PI * 2 * vibratoRate * held)) : pitch;
  }
  return out;
}

// Attack, decay, sustain and release for a line. A tied note carries on from the current
// level instead of starting again from nothing.
export function envelopeTrack(notes, seconds, { attack = .005, decay = .2, sustain = .6, release = .08, base = 0, amount = 1, touch = 1 } = {}) {
  const out = new Float32Array(length(seconds)).fill(base);
  const rise = 1 / (Math.max(attack, 1 / CONTROL_RATE) * CONTROL_RATE);
  const fall = slope(decay);
  const drop = slope(release);
  let index = -1;
  let level = 0;
  let rising = false;
  for (let i = 0; i < out.length; i++) {
    const t = i / CONTROL_RATE;
    while (index + 1 < notes.length && notes[index + 1].time <= t) {
      index++;
      rising = true;
    }
    if (index < 0) continue;
    const note = notes[index];
    const peak = 1 - touch + touch * note.velocity;
    if (t >= note.time + note.length) {
      rising = false;
      level -= level * drop;
    } else if (rising) {
      level += rise * peak;
      if (level >= peak) {
        level = peak;
        rising = false;
      }
    } else {
      level += (peak * sustain - level) * fall;
    }
    out[i] = base + amount * level;
  }
  return out;
}

// How far to dip for every kick, 0 to 1, so bass and chords make room for the drum and
// swell back after it.
export function duckTrack(kicks, seconds, { release = .26, lead = .004 } = {}) {
  const out = new Float32Array(length(seconds));
  const dip = Float32Array.from({ length: Math.ceil((lead + release) * CONTROL_RATE) }, (_, i) => {
    const t = i / CONTROL_RATE - lead;
    return t < 0 ? 1 + t / lead : .5 + .5 * Math.cos(Math.PI * t / release);
  });
  for (const time of kicks) {
    const first = Math.round((time - lead) * CONTROL_RATE);
    for (let i = Math.max(0, -first); i < dip.length && first + i < out.length; i++) {
      out[first + i] = Math.max(out[first + i], dip[i]);
    }
  }
  return out;
}

// Value of a slow move at one moment. `points` are [seconds, value]; the path between them
// is geometric, which is how pitch, cutoff and loudness are heard.
export function rideAt(points, time) {
  if (time <= points[0][0]) return points[0][1];
  for (let i = 1; i < points.length; i++) {
    const [to, value] = points[i];
    const [from, before] = points[i - 1];
    if (time < to) return before * (value / before) ** ((time - from) / (to - from));
  }
  return points[points.length - 1][1];
}
