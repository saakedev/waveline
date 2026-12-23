// The shape of a whole track for the player's waveform: how loud each bar is and how bright.
export function overview(channels, length, bars = 600) {
  const loud = new Float32Array(bars);
  const bright = new Float32Array(bars);
  const [first] = channels;
  let top = .001;
  for (let bar = 0; bar < bars; bar++) {
    const start = Math.floor(bar * length / bars);
    const end = Math.min(length, Math.max(start + 1, Math.floor((bar + 1) * length / bars)));
    const step = Math.max(1, Math.floor((end - start) / 700));
    let peak = 0;
    for (const pcm of channels) {
      for (let i = start; i < end; i += step) peak = Math.max(peak, Math.abs(pcm[i]));
    }
    // How often the wave crosses zero tells bass from hats without a transform.
    const from = Math.floor((start + end) / 2);
    const to = Math.min(length, from + 1024);
    let crossings = 0;
    for (let i = from + 1; i < to; i++) crossings += (first[i] >= 0) !== (first[i - 1] >= 0) ? 1 : 0;
    loud[bar] = peak;
    bright[bar] = Math.min(1, Math.sqrt(crossings / Math.max(1, to - from)) * 1.9);
    top = Math.max(top, peak);
  }
  for (let bar = 0; bar < bars; bar++) loud[bar] /= top;
  return { loud, bright };
}
