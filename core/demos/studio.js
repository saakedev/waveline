// The mixing desk for one stretch of a track, wired from native nodes in an offline
// context. Times given to it are seconds from the start of the track; it moves them to the
// start of its own stretch.
import { CONTROL_RATE, duckTrack, envelopeTrack, pitchTrack, rideAt } from './control.js';
import { hertz, seeded } from './theory.js';

// Reverb as an impulse: two unrelated channels of noise that lose their treble as they fade.
export function impulse(rate, { seconds = 2, predelay = .018, bright = 7000, dark = 1400, low = 220, seed = 7 } = {}) {
  const wait = Math.round(predelay * rate);
  const length = wait + Math.round(seconds * rate);
  return [0, 1].map(side => {
    const random = seeded(seed + side * 101);
    const out = new Float32Array(length);
    const cut = 1 - Math.exp(-2 * Math.PI * low / rate);
    let smooth = 0;
    let rumble = 0;
    let keep = 0;
    let energy = 0;
    for (let i = 0; i < length - wait; i++) {
      const t = i / rate;
      if (i % 32 === 0) keep = 1 - Math.exp(-2 * Math.PI * (dark + (bright - dark) * Math.exp(-4 * t / seconds)) / rate);
      smooth += (random() * 2 - 1 - smooth) * keep;
      rumble += (smooth - rumble) * cut;
      const value = (smooth - rumble) * Math.exp(-6.9 * t / seconds) * Math.min(1, t * 90) * Math.min(1, (seconds - t) * 20);
      out[wait + i] = value;
      energy += value * value;
    }
    const scale = 1 / Math.sqrt(energy);
    for (let i = 0; i < length; i++) out[i] *= scale;
    return out;
  });
}

// Kept apart from its callers so the engine can compile this one hot loop well.
export function mix(target, source, at = 0, level = 1) {
  const count = Math.min(source.length, target.length - at);
  for (let i = 0; i < count; i++) target[at + i] += source[i] * level;
}

export function createDesk(context, { start, seconds, kicks, scratch, only }) {
  const rate = context.sampleRate;
  const pumps = new Map();
  const out = context.createGain();
  out.connect(context.destination);
  let room = null;
  let echoes = null;

  function gain(value, to) {
    const node = context.createGain();
    node.gain.value = value;
    if (to) node.connect(to);
    return node;
  }

  function filter(type, frequency, q, to) {
    const node = context.createBiquadFilter();
    node.type = type;
    node.frequency.value = frequency;
    node.Q.value = q;
    if (to) node.connect(to);
    return node;
  }

  function play(channels, sampleRate, to) {
    const buffer = context.createBuffer(channels.length, channels[0].length, sampleRate);
    channels.forEach((data, index) => buffer.copyToChannel(data, index));
    const source = context.createBufferSource();
    source.buffer = buffer;
    if (to) source.connect(to);
    source.start(0);
    return source;
  }

  // Hands a parameter over to a control signal.
  function control(track, param) {
    param.value = 0;
    play([track], CONTROL_RATE, param);
  }

  // Every channel that ducks for the same length of time shares one signal.
  function pump(depth, release, to) {
    if (!pumps.has(release)) {
      const near = kicks.map(time => time - start).filter(time => time > -1 && time < seconds);
      pumps.set(release, play([duckTrack(near, seconds, { release })], CONTROL_RATE));
    }
    const node = gain(1, to);
    pumps.get(release).connect(gain(-depth, node.gain));
    return node;
  }

  function ride(param, points) {
    param.setValueAtTime(rideAt(points, start), 0);
    for (const [time, value] of points) {
      if (time > start && time < start + seconds) param.exponentialRampToValueAtTime(value, time - start);
    }
    const after = points.find(([time]) => time >= start + seconds);
    if (after) param.exponentialRampToValueAtTime(rideAt(points, start + seconds), seconds);
  }

  // Every send has to be set up before the channels that use it.
  function reverb(response, level = 1) {
    const convolver = context.createConvolver();
    convolver.normalize = false;
    const buffer = context.createBuffer(2, response[0].length, rate);
    response.forEach((data, index) => buffer.copyToChannel(data, index));
    convolver.buffer = buffer;
    convolver.connect(gain(level, out));
    room = convolver;
  }

  // Repeats that bounce from side to side and lose top and bottom each time.
  function echo({ time, feedback = .4, low = 300, high = 4200, level = 1, wet = .25 }) {
    const input = gain(1);
    input.channelCount = 1;
    input.channelCountMode = 'explicit';
    const first = context.createDelay(2);
    const second = context.createDelay(2);
    first.delayTime.value = second.delayTime.value = time;
    const sides = context.createChannelMerger(2);
    const tone = filter('highpass', low, .5, filter('lowpass', high, .5, first));
    input.connect(tone);
    first.connect(second);
    first.connect(sides, 0, 0);
    second.connect(sides, 0, 1);
    second.connect(gain(feedback, tone));
    const repeats = gain(level, out);
    sides.connect(repeats);
    if (room && wet) repeats.connect(gain(wet, room));
    echoes = input;
  }

  // One strip of the desk. Returns the node to play into.
  function channel(name, { level = 1, duck = 0, release = .26, room: toRoom = 0, echo: toEcho = 0, highpass = 0, lowpass = 0, fade = null } = {}) {
    const strip = gain(only && !only.includes(name) ? 0 : level);
    if (toRoom) strip.connect(gain(toRoom, room));
    if (toEcho) strip.connect(gain(toEcho, echoes));
    strip.connect(out);
    let input = strip;
    if (duck) input = pump(duck, release, input);
    if (fade) {
      const fader = gain(1, input);
      ride(fader.gain, fade);
      input = fader;
    }
    for (const [type, value] of [['highpass', highpass], ['lowpass', lowpass]]) {
      if (!value) continue;
      const node = filter(type, typeof value === 'number' ? value : 1000, .6, input);
      if (typeof value !== 'number') ride(node.frequency, value);
      input = node;
    }
    return input;
  }

  // Lays one-shot sounds onto a single buffer, so a hundred hits cost one node.
  function sampler(hits, kit, to) {
    if (!hits.length) return;
    let size = 0;
    const placed = hits.map(hit => {
      const sound = kit(hit.sound);
      const at = Math.round((hit.time - start) * rate);
      size = Math.max(size, at + sound.left.length);
      return { ...hit, at, sound };
    });
    size = Math.min(size, Math.floor(seconds * rate));
    const [left, right] = scratch.map(data => data.subarray(0, size).fill(0));
    for (const { at, sound, gain: level, pan } of placed) {
      mix(left, sound.left, at, level * Math.min(1, 1 - pan));
      mix(right, sound.right, at, level * Math.min(1, 1 + pan));
    }
    play([left, right], rate, to);
  }

  const local = notes => notes.map(note => ({ ...note, time: note.time - start }));

  function oscillator(type, stop) {
    const node = context.createOscillator();
    node.type = type;
    node.start(0);
    node.stop(Math.min(seconds, stop));
    return node;
  }

  // One voice for a whole line: oscillators, a filter with its own envelope, a level.
  function mono(line, { waves, glide, vibrato, vibratoRate, vibratoDelay, amp, cutoff, q = .8, steep = false, drive = 0 }, to) {
    if (!line.length) return;
    const notes = local(line);
    const last = notes[notes.length - 1];
    const stop = last.time + last.length + (amp.release ?? .08) * 8;
    const span = Math.min(seconds, stop);
    const level = gain(0, to);
    control(envelopeTrack(notes, span, amp), level.gain);
    let input = level;
    if (drive) {
      const shaper = context.createWaveShaper();
      shaper.curve = Float32Array.from({ length: 1025 }, (_, i) => Math.tanh(drive * (i / 512 - 1)) / Math.tanh(drive));
      shaper.connect(input);
      input = shaper;
    }
    if (cutoff) {
      const track = envelopeTrack(notes, span, cutoff);
      if (cutoff.ride) for (let i = 0; i < track.length; i++) track[i] *= rideAt(cutoff.ride, start + i / CONTROL_RATE);
      for (const resonance of steep ? [q, .6] : [q]) {
        input = filter('lowpass', 0, resonance, input);
        control(track, input.frequency);
      }
    }
    const tuning = play([pitchTrack(notes, span, { glide, vibrato, vibratoRate, vibratoDelay })], CONTROL_RATE);
    for (const { type, level: amount, octave = 0, cents = 0 } of waves) {
      const node = oscillator(type, stop);
      node.frequency.value = 0;
      const ratio = 2 ** (octave + cents / 1200);
      if (ratio === 1) tuning.connect(node.frequency);
      else tuning.connect(gain(ratio, node.frequency));
      node.connect(gain(amount, input));
    }
  }

  // Sustained chords. Two sets of voices take turns, so one chord can fade under the next.
  function pads(chords, { type = 'sawtooth', spread = 7, amp, level = 1 }, to) {
    if (!chords.length) return;
    const sides = context.createChannelMerger(2);
    sides.connect(to);
    for (const turn of [0, 1]) {
      const mine = local(chords.filter((_, index) => index % 2 === turn));
      if (!mine.length) continue;
      const stop = mine[mine.length - 1].time + mine[mine.length - 1].length + amp.release * 6;
      const track = envelopeTrack(mine.map(item => ({ ...item, velocity: item.velocity ?? 1 })), Math.min(seconds, stop), amp);
      const voices = Math.max(...mine.map(item => item.notes.length));
      for (const side of [0, 1]) {
        const swell = gain(0);
        control(track, swell.gain);
        swell.connect(sides, 0, side);
        for (let voice = 0; voice < voices; voice++) {
          const node = oscillator(type, stop);
          node.detune.value = (side ? 1 : -1) * spread * (1 + .18 * voice);
          for (const item of mine) {
            node.frequency.setValueAtTime(hertz(item.notes[voice % item.notes.length]), Math.max(0, item.time));
          }
          node.connect(gain(level / Math.sqrt(voices), swell));
        }
      }
    }
  }

  // Two short delays that drift against each other: the wide shimmer of a string machine.
  function chorus(to, { speed = .5, depth = .0022, mix = .7 } = {}) {
    const input = gain(1);
    input.connect(gain(1 - mix * .4, to));
    const sides = context.createChannelMerger(2);
    sides.connect(gain(mix, to));
    const drift = oscillator('sine', seconds);
    drift.frequency.value = speed;
    [.0113, .0157].forEach((time, side) => {
      const line = context.createDelay(.1);
      line.delayTime.value = time;
      drift.connect(gain(side ? -depth : depth, line.delayTime));
      input.connect(line);
      line.connect(sides, 0, side);
    });
    return input;
  }

  // The parts that take real work wait in a list, so the page can breathe between them.
  const jobs = [];
  const later = job => (...settings) => jobs.push(() => job(...settings));
  return { gain, reverb, echo, channel, chorus, sampler: later(sampler), mono: later(mono), pads: later(pads), jobs };
}
