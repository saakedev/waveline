// A forty-second song that was never recorded, for judging scenes: sparse opening, groove at 8 s, the floor drops out
// at 20 s while the top climbs, everything lands at 28 s. The same numbers every time, so two runs can be compared.
import type { Frame } from '../src/stage/frame';

const BPM = 124;
const noise = (n: number) => { const x = Math.sin(n * 127.1) * 43758.5453; return x - Math.floor(x); };

export function createSong() {
  let last = -1;
  let beats = 0;
  return (frame: Frame, now: number) => {
    const t = now / 1000;
    const beat = t * BPM / 60;
    const inBeat = beat % 1;
    const step = Math.floor(beat * 4);
    const inStep = beat * 4 % 1;
    const part = t < 8 ? 0 : t < 20 ? 1 : t < 28 ? 2 : 3;
    const climb = Math.max(0, Math.min(1, (t - 21) / 7));
    const kick = [0, 1, 0, 1][part] * Math.exp(-inBeat * 6) * (part === 3 ? 1 : .8);
    const snare = part === 2 ? climb * Math.exp(-(beat * (1 + Math.floor(climb * 3)) % 1) * 5) * .8 : part && Math.floor(beat) % 2 ? Math.exp(-inBeat * 9) * .8 : 0;
    const hat = (part === 0 ? .25 : .55) * Math.exp(-inStep * 7) * (.6 + .4 * noise(step));
    const note = Math.floor(noise(Math.floor(step / 2) + 5) * 18) + 14;
    const pluck = Math.exp(-(beat * 2 % 1) * 3.2) * [.5, .75, .5, .9][part];
    const pad = [.3, .22, .34, .3][part];
    for (let i = 0; i < 64; i++) {
      const at = (centre: number, wide: number) => Math.exp(-(((i - centre) / wide) ** 2));
      frame.spectrum[i] = Math.min(1, kick * at(3, 4) * .95 + (part === 1 || part === 3 ? .42 * at(8, 3) * (.5 + .5 * Math.exp(-(beat * 2 % 1) * 2)) : 0)
        + pluck * (at(note, 1.6) + .5 * at(note + 12, 1.4)) * .8 + pad * (.5 + .5 * Math.sin(i * .7 + t * .6)) * at(26, 16)
        + snare * at(38, 11) * .7 + hat * at(56, 6) * .8 + climb * (part === 2 ? 1 : 0) * at(30 + climb * 24, 9) * .7 + .03 * noise(i + Math.floor(t * 30) * 64));
    }
    for (let i = 0; i < 1024; i++) {
      const x = i / 1024;
      const base = kick * Math.sin(x * 9) * .7 + pluck * Math.sin(x * (note * 2.4)) * .35 + hat * (noise(i + step) - .5) * .4 + pad * Math.sin(x * 40 + t * 3) * .25;
      frame.wave[i] = base; frame.left[i] = base + pad * Math.sin(x * 57 + t) * .15; frame.right[i] = base + pad * Math.cos(x * 49 + t) * .15;
    }
    const mean = (from: number, to: number) => { let sum = 0; for (let i = from; i < to; i++) sum += frame.spectrum[i]; return sum / (to - from); };
    frame.bass = Math.min(1, mean(0, 12) * 1.5); frame.mid = Math.min(1, mean(12, 40) * 1.7); frame.treble = Math.min(1, mean(40, 64) * 1.7);
    frame.level = Math.min(1, .3 * frame.bass + .4 * frame.mid + .3 * frame.treble + .12);
    frame.kick = kick; frame.bpm = BPM;
    frame.beat = Math.floor(beat) !== last;
    if (frame.beat) { last = Math.floor(beat); beats++; }
    frame.beats = beats;
    return t > .5;
  };
}
