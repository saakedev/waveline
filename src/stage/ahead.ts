// Knowing what is coming. A song that is here as a whole can be read to the end before the first note is over, so the
// stage can draw breath before a drop instead of finding out with everybody else.

const HOP = .02;
const mean = (sums: Float64Array, from: number, to: number) => {
  const a = Math.max(0, Math.min(sums.length - 1, from)), b = Math.max(a + 1, Math.min(sums.length - 1, to));
  return b < sums.length ? (sums[b] - sums[a]) / (b - a) : 0;
};

// The seconds at which the floor comes back harder than it left.
// Hands the page back every few milliseconds, or the music that is already playing would stutter on the stage.
export async function foresee(channels: Float32Array[], rate: number, stop = () => false): Promise<number[]> {
  const [left, right = left] = channels;
  // Bass needs no more than a sample in eight.
  const skip = Math.max(1, Math.round(rate / 5500));
  const slow = rate / skip;
  const per = Math.max(1, Math.round(slow * HOP));
  const each = per / slow;
  const count = Math.floor(left.length / skip / per);
  if (count * each < 20) return [];
  const low = new Float32Array(count), all = new Float32Array(count);
  const k = 1 - Math.exp(-2 * Math.PI * 130 / slow);
  let a = 0, b = 0, at = 0;
  let since = performance.now();
  for (let hop = 0; hop < count; hop++) {
    if (hop % 64 === 0 && performance.now() - since > 5) {
      await new Promise(done => setTimeout(done, 0));
      if (stop()) return [];
      since = performance.now();
    }
    let bass = 0, sum = 0;
    for (let i = 0; i < per; i++) {
      let value = 0;
      for (let j = 0; j < skip; j++, at++) value += left[at] + right[at];
      value /= skip * 2;
      a += (value - a) * k;
      b += (a - b) * k;
      bass += b * b;
      sum += value * value;
    }
    low[hop] = Math.sqrt(bass / per);
    all[hop] = Math.sqrt(sum / per);
  }
  const total = (list: Float32Array) => {
    const sums = new Float64Array(count + 1);
    for (let i = 0; i < count; i++) sums[i + 1] = sums[i] + list[i];
    return sums;
  };
  const lows = total(low), alls = total(all);
  const s = (seconds: number) => Math.round(seconds / each);
  // What a full part of this song sounds like.
  const usual = (sums: Float64Array) => {
    const list: number[] = [];
    for (let i = 0; i + s(4) < count; i += s(1)) list.push(mean(sums, i, i + s(4)));
    list.sort((x, y) => x - y);
    return list[Math.floor(list.length * .85)] || 1e-6;
  };
  const fullLow = usual(lows), fullAll = usual(alls);
  if (fullAll < 1e-3) return [];
  const found: { at: number; jump: number }[] = [];
  for (let i = s(6); i + s(4) < count; i += 2) {
    const after = mean(lows, i, i + s(4)) / fullLow, before = mean(lows, i - s(4), i - s(.1)) / fullLow;
    if (after < .72 || before > after * .6) continue;
    const jump = after - before + .5 * (mean(alls, i, i + s(4)) - mean(alls, i - s(4), i - s(.1))) / fullAll;
    found.push({ at: i, jump });
  }
  found.sort((x, y) => y.jump - x.jump);
  const kept: number[] = [];
  const looked: number[] = [];
  for (const { at: middle } of found) {
    if (looked.some(other => Math.abs(other - middle) < s(5)) || kept.some(other => Math.abs(other - middle) < s(14))) continue;
    looked.push(middle);
    // Where the two halves differ most, and then the very hit that half begins with.
    const apart = (i: number) => (mean(alls, i, i + s(1.4)) - mean(alls, i - s(1.4), i)) / fullAll + (mean(lows, i, i + s(1.4)) - mean(lows, i - s(1.4), i)) / fullLow;
    const most = (from: number, to: number, value: (i: number) => number) => {
      let best = from, top = -Infinity;
      for (let i = Math.max(3, from); i < Math.min(count - 4, to); i++) { const now = value(i); if (now > top) { top = now; best = i; } }
      return best;
    };
    const edge = most(middle - s(3.6), middle + s(3.6), apart);
    const hit = (i: number) => (all[i] + all[i + 1] - all[i - 1] - all[i - 2]) / fullAll + (low[i] + low[i + 1] - low[i - 1] - low[i - 2]) / fullLow;
    // Not the hardest hit around there but the first hard one.
    let best = most(edge - s(.45), edge + s(.3), hit);
    const enough = hit(best) * .5;
    for (let i = Math.max(3, edge - s(.45)); i < best; i++) if (hit(i) > enough) { best = i; while (hit(best + 1) > hit(best)) best++; break; }
    if (kept.some(other => Math.abs(other - best) < s(14))) continue;
    kept.push(best);
  }
  return kept.map(hop => +(hop * each).toFixed(2)).sort((x, y) => x - y);
}
