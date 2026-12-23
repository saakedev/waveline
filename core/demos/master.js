// The last stage: gentle glue compression, rounded peaks and a limiter that looks ahead.
// It runs over the finished mix in order and never looks further than `LOOK` seconds, so
// the opening of a track can be handed over while the rest is still rendering.
const LOOK = .003;

export function createMaster(left, right, rate, { gain = 1, threshold = .16, ratio = 1.6, ceiling = .82 } = {}) {
  const look = Math.round(LOOK * rate);
  const block = 32;
  // Second-order high-pass at 24 Hz: removes any offset and rumble no speaker plays.
  const w = 2 * Math.PI * 24 / rate;
  const alpha = Math.sin(w) / Math.SQRT2;
  const a0 = 1 + alpha;
  const b = (1 + Math.cos(w)) / 2 / a0;
  const a1 = -2 * Math.cos(w) / a0;
  const a2 = (1 - alpha) / a0;
  const memory = [new Float64Array(4), new Float64Array(4)];
  const listen = 1 - Math.exp(-block / (.03 * rate));
  const squeeze = 1 - Math.exp(-block / (.025 * rate));
  const relax = 1 - Math.exp(-block / (.18 * rate));
  const recover = 1 - Math.exp(-1 / (.09 * rate));
  const settle = 1 - Math.exp(-6 / look);
  let power = 0;
  let glue = 1;
  let prepared = 0;
  let written = 0;
  let held = 1;
  let hold = 0;
  let limit = 1;
  let reduction = 1;

  function highpass(data, state, from, to) {
    let [x1, x2, y1, y2] = state;
    for (let i = from; i < to; i++) {
      const x = data[i];
      const y = b * (x - 2 * x1 + x2) - a1 * y1 - a2 * y2;
      x2 = x1;
      x1 = x;
      y2 = y1;
      y1 = y;
      data[i] = y;
    }
    state.set([x1, x2, y1, y2]);
  }

  // Straight up to .6, then bends toward 1.
  function round(x) {
    const size = Math.abs(x);
    if (size <= .6) return x;
    return Math.sign(x) * (.6 + .4 * Math.tanh((size - .6) / .4));
  }

  function prepare(to) {
    highpass(left, memory[0], prepared, to);
    highpass(right, memory[1], prepared, to);
    for (let from = prepared; from < to; from += block) {
      const end = Math.min(to, from + block);
      let sum = 0;
      for (let i = from; i < end; i++) sum += left[i] * left[i] + right[i] * right[i];
      power += (sum * gain * gain / (2 * (end - from)) - power) * listen;
      const loud = Math.sqrt(power);
      const target = loud > threshold ? (loud / threshold) ** (1 / ratio - 1) : 1;
      const next = glue + (target - glue) * (target < glue ? squeeze : relax);
      const step = (next - glue) / (end - from);
      for (let i = from; i < end; i++) {
        glue += step;
        left[i] = round(left[i] * gain * glue);
        right[i] = round(right[i] * gain * glue);
      }
      glue = next;
    }
    prepared = to;
  }

  // Loudest point near a sample, counting the curve between it and the next one, which is
  // what a speaker plays and what true peak meters read.
  function peak(data, i) {
    if (Math.abs(data[i]) < ceiling / 2 && Math.abs(data[i + 1]) < ceiling / 2) return 0;
    const between = .63 * (data[i] + data[i + 1]) - .187 * (data[i - 1] + data[i + 2])
      + .078 * (data[i - 2] + data[i + 3]) - .026 * (data[i - 3] + data[i + 4]);
    return Math.max(Math.abs(data[i]), Math.abs(between) * 1.04);
  }

  // Masters everything before `until`. Blocks stay aligned, so the result is the same
  // however the track is split. Returns how many samples are ready to play.
  function run(until, last = false) {
    const ready = last ? until : Math.floor(until / block) * block;
    if (ready > prepared) prepare(ready);
    const end = last ? until : Math.max(written, ready - look - 4);
    for (let i = written; i < end; i++) {
      const ahead = i + look;
      const need = ahead + 4 < left.length ? ceiling / Math.max(ceiling, peak(left, ahead), peak(right, ahead)) : 1;
      if (need <= held) {
        held = need;
        hold = look;
      } else if (hold > 0) hold--;
      else held = Math.min(need, held + (1 - held) * recover);
      limit += (held - limit) * settle;
      reduction = Math.min(reduction, limit);
      left[i] = Math.max(-ceiling, Math.min(ceiling, left[i] * limit));
      right[i] = Math.max(-ceiling, Math.min(ceiling, right[i] * limit));
    }
    written = end;
    return written;
  }

  return { run, get reduction() { return reduction; } };
}
