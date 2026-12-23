// What the music is doing right now, as every scene reads it.
export interface Frame {
  time: number; dt: number; width: number; height: number; unit: number; signal: boolean;
  bass: number; mid: number; treble: number; level: number; energy: number; kick: number; beat: boolean; beats: number; bpm: number;
  spectrum: Float32Array; bins: Uint8Array; wave: Float32Array; left: Float32Array; right: Float32Array;
  lift: Float32Array; hits: { low: number; mid: number; high: number }; calm: number;
  // Where the weight of the sound is, 0 low to 1 high, and a cue that glides to the next whole number every bar.
  centre: number; cue: number;
  // 1 while nothing plays, gliding to 0 when the music starts.
  rest: number;
  // The song's story. tension rises through a build-up, drop jumps to 1 when it breaks and takes about five seconds
  // to fade, chapter glides to the next whole number when a new part begins (chapters is that number at once).
  // travel only ever grows, faster in loud parts: move along it instead of time, and the music drives.
  tension: number; drop: number; chapter: number; chapters: number; travel: number;
  // Seconds until the next drop, when the song is known well enough to tell. Otherwise never.
  ahead: number;
}

export const createFrame = (): Frame => ({
  time: 0, dt: 0, width: 1, height: 1, unit: 1, signal: false,
  bass: 0, mid: 0, treble: 0, level: 0, energy: 0, kick: 0, beat: false, beats: 0, bpm: 0,
  spectrum: new Float32Array(64), bins: new Uint8Array(512),
  wave: new Float32Array(1024), left: new Float32Array(1024), right: new Float32Array(1024),
  lift: new Float32Array(64), hits: { low: 0, mid: 0, high: 0 }, calm: 1, centre: .35, cue: 0, rest: 1, tension: 0, drop: 0, chapter: 0, chapters: 0, travel: 0, ahead: Infinity,
});

// Nothing plays: a slow breath moves through the light, so the stage waits instead of dying.
export function idle(frame: Frame, seconds: number) {
  const hump = (x: number, centre: number, width: number) => Math.exp(-(((x - centre) / width) ** 2));
  for (let i = 0; i < 64; i++) {
    const x = i / 63;
    const value = .42 * hump(x, .12 + .05 * Math.sin(seconds * .4), .1) * (.6 + .4 * Math.sin(seconds * .9))
      + .4 * hump(x, .45 + .22 * Math.sin(seconds * .27), .12) * (.6 + .4 * Math.sin(seconds * 1.1 + 2))
      + .36 * hump(x, .8 + .12 * Math.sin(seconds * .33 + 1), .1) * (.6 + .4 * Math.sin(seconds * 1.4 + 4));
    frame.spectrum[i] = Math.max(0, value);
    frame.lift[i] = Math.max(0, value * .5);
  }
  frame.wave.fill(0);
  frame.left.fill(0);
  frame.right.fill(0);
  Object.assign(frame, { bass: .16, mid: .14, treble: .1, level: .16, energy: .16, kick: 0, beat: false, calm: 1 });
  Object.assign(frame.hits, { low: 0, mid: 0, high: 0 });
}
