// Is a film of the stage safe to look at?   node tools/flash.mjs film.mp4 [...]
// Follows the general and red flash limits of WCAG 2.3.1, frame by frame. A flash is a pair of opposite changes in
// brightness of a tenth of full white or more, where the darker side is below .8. More than three in any second is too
// many once they cover a quarter, together, of any stretch of the picture a third as wide and as high as the screen.
// Together means in the same three frames, or, when most of the stretch goes the same way, within a sixth of a second.
// A bright pattern that slides past lights every spot at another moment while others go dark, and is movement. `churn`
// is how much of such a stretch flickers more than three times a second at any moments at all; it is no rule, but the
// lower it is the easier a scene is on the eyes. Passing lowers the risk of a seizure. It does not rule one out.
import { spawnSync } from 'node:child_process';
const [W, H, RATE] = [96, 54, 60];
const linear = Float32Array.from({ length: 256 }, (_, i) => (i / 255 <= .04045 ? i / 255 / 12.92 : ((i / 255 + .055) / 1.055) ** 2.4));

// `pure` says whether a spot is saturated red; a red change counts when either end of it is.
function worst(frames, at, step, dark, pure) {
  const spots = W * H;
  const low = new Float32Array(spots).fill(Infinity), high = new Float32Array(spots).fill(-Infinity), way = new Int8Array(spots);
  const lowPure = new Uint8Array(spots), highPure = new Uint8Array(spots);
  const second = new Int16Array(spots), turns = [];
  let share = 0, when = 0, most = 0, flashing = 0, flashAt = 0;
  const COLS = 7, ROWS = 7, fresh = [[], []];
  const windows = Array.from({ length: COLS * ROWS }, () => ({ way: 0, times: [], last: -1 }));
  for (let f = 0; f < frames; f++) {
    const mark = new Uint8Array(spots), both = [new Uint8Array(spots), new Uint8Array(spots)];
    for (let s = 0; s < spots; s++) {
      const now = at(f, s), red = pure ? pure(f, s) : 1;
      if (!f) { low[s] = high[s] = now; lowPure[s] = highPure[s] = red; continue; }
      if (way[s] !== 1 && now - low[s] >= step && (!dark || low[s] < .8) && (red || lowPure[s])) { mark[s] = both[0][s] = 1; way[s] = 1; high[s] = low[s] = now; lowPure[s] = highPure[s] = red; }
      else if (way[s] !== -1 && high[s] - now >= step && (!dark || now < .8) && (red || highPure[s])) { mark[s] = both[1][s] = 1; way[s] = -1; high[s] = low[s] = now; lowPure[s] = highPure[s] = red; }
      else { if (now > high[s]) { high[s] = now; highPure[s] = red; } if (now < low[s]) { low[s] = now; lowPure[s] = red; } }
      second[s] += mark[s] - (f >= RATE ? turns[f - RATE][s] : 0);
      most = Math.max(most, second[s] >> 1);
    }
    turns.push(mark);
    // Every stretch as a whole: did a quarter of it brighten together, then darken together?
    for (const k of [0, 1]) { fresh[k].push(both[k]); if (fresh[k].length > 8) fresh[k].shift(); }
    windows.forEach((view, i) => {
      const left = Math.round(i % COLS * (W * 2 / 3) / (COLS - 1)), top = Math.round(Math.floor(i / COLS) * (H * 2 / 3) / (ROWS - 1));
      const covered = (k, lists) => {
        let count = 0;
        for (let y = top; y < top + H / 3; y++) for (let x = left; x < left + W / 3; x++) { const s = y * W + x; if (lists.some(list => list[s])) count++; }
        return count / (W * H / 9);
      };
      // What was part of the last change is not part of the next one.
      const since = f - view.last;
      const share = [0, 1].map(k => covered(k, fresh[k].slice(-Math.min(8, since)))), soon = [0, 1].map(k => covered(k, fresh[k].slice(-Math.min(3, since))));
      const k = [0, 1].find(k => view.way !== k + 1 && (soon[k] >= .25 || (share[k] >= .25 && share[k] > share[1 - k] * 2)));
      if (k !== undefined) { view.way = k + 1; view.last = f; view.times.push(f); }
      while (view.times[0] <= f - RATE) view.times.shift();
      const pairs = Math.floor(view.times.length / 2);
      if (pairs > flashing) { flashing = pairs; flashAt = f / RATE; }
    });
    if (f % 3) continue;
    // How much of the worst third-by-third stretch has seen more than three flashes in the last second.
    const sum = new Int32Array((W + 1) * (H + 1));
    for (let y = 0; y < H; y++) for (let x = 0; x < W; x++) sum[(y + 1) * (W + 1) + x + 1] = (second[y * W + x] >= 7 ? 1 : 0) + sum[y * (W + 1) + x + 1] + sum[(y + 1) * (W + 1) + x] - sum[y * (W + 1) + x];
    const [w, h] = [W / 3, H / 3];
    for (let y = 0; y <= H - h; y++) for (let x = 0; x <= W - w; x++) {
      const part = (sum[(y + h) * (W + 1) + x + w] - sum[y * (W + 1) + x + w] - sum[(y + h) * (W + 1) + x] + sum[y * (W + 1) + x]) / (w * h);
      if (part > share) { share = part; when = f / RATE; }
    }
  }
  return { share, when, most, flashing, flashAt };
}

let bad = false;
for (const film of process.argv.slice(2)) {
  const { stdout: raw } = spawnSync('ffmpeg', ['-loglevel', 'error', '-i', film, '-vf', `scale=${W}:${H}:flags=area`, '-f', 'rawvideo', '-pix_fmt', 'rgb24', '-'], { maxBuffer: 2 ** 31 - 1 });
  const frames = Math.floor(raw.length / (W * H * 3));
  if (frames < 60) { console.log(`NO FILM ${film}`); bad = true; continue; }
  const rgb = (f, s) => { const i = (f * W * H + s) * 3; return [linear[raw[i]], linear[raw[i + 1]], linear[raw[i + 2]]]; };
  const light = worst(frames, (f, s) => { const [r, g, b] = rgb(f, s); return r * .2126 + g * .7152 + b * .0722; }, .1, true);
  const red = worst(frames, (f, s) => { const [r, g, b] = rgb(f, s); return Math.max(0, r - g - b) * 320; }, 20, false, (f, s) => { const [r, g, b] = rgb(f, s); return r / (r + g + b + 1e-6) >= .8 ? 1 : 0; });
  const ok = light.flashing <= 3 && red.flashing <= 3;
  bad ||= !ok;
  console.log(`${ok ? 'passes' : 'FAILS '} ${film}: ${(frames / RATE).toFixed(0)} s. Most flashes together in one second: ${light.flashing} at ${light.flashAt.toFixed(1)} s, red ${red.flashing} at ${red.flashAt.toFixed(1)} s (limit 3). Churn: ${(light.share * 100).toFixed(0)}% at ${light.when.toFixed(1)} s, red ${(red.share * 100).toFixed(0)}% at ${red.when.toFixed(1)} s.`);
}
process.exit(bad ? 1 : 0);
