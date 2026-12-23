// What stands out in the music right now. A finished mix fills every band most of the time, so its
// spectrum is nearly flat and nearly still; visuals that follow it alone look asleep. This listens
// for what rises above the rest of the sound and above the last second or two.
const BANDS = 64;
const NEAR = 6;
const PARTS = { low: [0, 15], mid: [20, 42], high: [46, 64] };
const clamp = value => Math.min(1, Math.max(0, value));
const ease = (dt, seconds) => 1 - Math.exp(-dt / seconds);

export function createEar() {
  const usual = new Float32Array(BANDS);
  const parts = Object.fromEntries(Object.keys(PARTS).map(name => [name, { usual: 0, best: 0 }]));
  let slow = 0;
  let awake = false;

  return {
    // Fills frame.lift (64 bands), frame.hits { low, mid, high } and frame.calm, all 0 to 1.
    // `dt` is real time, so the speed setting does not change what is heard.
    update(frame, dt) {
      const { spectrum, lift, hits } = frame;
      if (!awake) {
        usual.set(spectrum);
        slow = frame.level;
      }
      let sum = 0;
      for (let i = 0; i < Math.min(NEAR, BANDS); i++) sum += spectrum[i];
      let count = NEAR;
      for (let i = 0; i < BANDS; i++) {
        if (i + NEAR < BANDS) {
          sum += spectrum[i + NEAR];
          count++;
        }
        if (i - NEAR - 1 >= 0) {
          sum -= spectrum[i - NEAR - 1];
          count--;
        }
        const value = spectrum[i];
        const overOthers = Math.max(0, value - sum / count);
        const overUsual = Math.max(0, value - usual[i]);
        lift[i] = clamp(value * .22 + overOthers * 1.9 + overUsual * 1.7);
        usual[i] += (value - usual[i]) * ease(dt, 1.2);
      }
      for (const [name, [from, to]] of Object.entries(PARTS)) {
        const part = parts[name];
        let value = 0;
        for (let i = from; i < to; i++) value += spectrum[i] / (to - from);
        // A drum lifts the loudness of the whole mix more than any one band of it.
        if (name === 'low') value = value * .4 + frame.level * .6;
        if (!awake) part.usual = value;
        const rise = Math.max(0, value - part.usual);
        part.usual += (value - part.usual) * ease(dt, value > part.usual ? .16 : .09);
        // The strongest hits of the last few seconds set the scale, so soft drums count too.
        part.best = Math.max(rise, part.best * Math.exp(-dt / 3.5), .035);
        hits[name] = clamp(rise / part.best);
      }
      hits.low = Math.max(hits.low * clamp(frame.level * 2), frame.kick);
      awake = true;
      slow += (frame.level - slow) * ease(dt, frame.level > slow ? .5 : 1.4);
      frame.calm = clamp(1 - slow * 1.7);
    },
    reset() { awake = false; },
  };
}
