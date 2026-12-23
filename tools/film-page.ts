// Plays a real song through the app's own listening code, one picture at a time, and films the stage.
import { createAudio } from '@core/audio.js';
import { createEngine } from '../src/stage/engine';
import { LIGHTS } from '../src/stage/lights';
import { SKINS } from '../src/stage/skins';
import { ALL } from '../src/stage/scenes';
import { foresee } from '../src/stage/ahead';
import { TORTURE } from './torture';

const all = [...ALL, ...TORTURE];
interface Plan { song: string; from: number; seconds: number; width: number; height: number; mbps: number; intensity: number; limit: boolean; texture: string; guest: number; deep: number; ahead: boolean; cuts: { at: number; scene: string; light: string; skin: string }[] }
declare const keep: (part: string) => Promise<void>;

const toBase64 = (bytes: Uint8Array) => new Promise<string>(done => {
  const reader = new FileReader();
  reader.onload = () => done(String(reader.result).split(',')[1]);
  reader.readAsDataURL(new Blob([bytes as BlobPart]));
});

Object.assign(window, { async film({ song, from, seconds, width, height, mbps, intensity, limit, texture, guest, deep, ahead, cuts }: Plan) {
  if (!('WavelineBeat' in globalThis)) throw new Error('The beat finder is missing, so this film would be calmer than the real thing');
  const RATE = 48000;
  const bytes = await (await fetch(song)).arrayBuffer();
  const whole = await new OfflineAudioContext(2, 1, RATE).decodeAudioData(bytes);
  seconds = Math.min(seconds, whole.duration - from - .1);
  const offline = new OfflineAudioContext(2, Math.ceil(seconds * RATE), RATE);
  const goOn = offline.resume.bind(offline);
  // The app opens this instead of the sound card, and its beat finder is called by hand.
  offline.resume = async () => {};
  (window as any).AudioContext = function () { return offline; };
  let beat: FrameRequestCallback | null = null;
  window.requestAnimationFrame = run => { beat = run; return 1; };

  const canvas = document.querySelector('canvas')!;
  Object.assign(canvas.style, { width: `${width}px`, height: `${height}px` });
  const audio = createAudio();
  const engine = createEngine(canvas, (frame, now) => audio.read(frame, now), all);
  engine.setSize([width, height]);
  engine.setTexture(texture);
  engine.setIntensity(intensity);
  if (!limit) engine.setLimit(false);
  engine.setLight(LIGHTS.find(({ id }) => id === cuts[0].light) ?? LIGHTS[0]);
  for (const { scene } of cuts) {
    if (!all.some(({ id }) => id === scene)) throw new Error(`No scene ${scene}`);
    engine.prepare(scene);
  }
  audio.open();
  audio.load({ buffer: whole, duration: whole.duration, partial: false }, { at: from });
  engine.setDeep(deep);
  if (ahead) {
    const drops = await foresee([whole.getChannelData(0), whole.getChannelData(1)], RATE);
    engine.setAhead(() => { const at = audio.position, next = drops.find(drop => drop > at); return next === undefined ? Infinity : next - at; });
  }
  await new Promise(done => setTimeout(done, 300));
  await audio.play();

  const parts: Uint8Array[] = [];
  let failed: Error | null = null;
  const encoder = new VideoEncoder({
    output: chunk => { const part = new Uint8Array(chunk.byteLength); chunk.copyTo(part); parts.push(part); },
    error: error => { failed = error; },
  });
  encoder.configure({ codec: height * width > 2100000 ? 'avc1.640033' : 'avc1.64002a', width, height, bitrate: mbps * 1e6, framerate: 60, avc: { format: 'annexb' }, latencyMode: 'quality' });

  const story: { at: number; tension: number; drop: number; chapters: number; kick: number }[] = [];
  const total = Math.floor(seconds * 60) - 2;
  let cut = -1;
  const held: number[][] = [];
  const step = async (i: number) => {
    const now = i * 1000 / 60;
    const next = cuts.findLastIndex(({ at }) => at <= i / 60);
    if (next !== cut) {
      cut = next;
      engine.setInstant(i === 0);
      const skin = SKINS.find(({ id }) => id === cuts[cut].skin);
      engine.setLight(LIGHTS.find(({ id }) => id === (skin?.light ?? cuts[cut].light)) ?? LIGHTS[0]);
      if (skin) { engine.setTexture(skin.texture); engine.setTrail(skin.trail); }
      await engine.setScene(cuts[cut].scene);
      // Only the very first scene is there at once; from then on this is what anybody would see.
      engine.setInstant(false);
    }
    if (guest >= 0 && i === 60) engine.summon(guest);
    const run = beat; beat = null; run?.(now);
    engine.step(now, 1 / 60);
    if (limit && i % 6 === 0) held.push(engine.held());
    const picture = new VideoFrame(canvas, { timestamp: Math.round(now * 1000), duration: 16667 });
    encoder.encode(picture, { keyFrame: i % 120 === 0 });
    picture.close();
    if (i % 30 === 0) { const { tension, drop, chapters, kick } = engine.frame; story.push({ at: i / 60, tension: +tension.toFixed(2), drop: +drop.toFixed(2), chapters, kick: +kick.toFixed(2) }); }
    while (encoder.encodeQueueSize > 6) await new Promise(done => setTimeout(done, 4));
    if (failed) throw failed;
  };
  await new Promise<void>((done, no) => {
    for (let i = 0; i < total; i++) {
      // The sound can only stop at whole blocks of 128 samples.
      void offline.suspend(Math.ceil((i / 60 + .005) * RATE / 128) * 128 / RATE).then(() => step(i)).then(goOn).catch(no);
    }
    offline.startRendering().then(() => done(), no);
  });
  await encoder.flush();
  for (let i = 0; i < parts.length;) {
    const some: Uint8Array[] = [];
    for (let size = 0; i < parts.length && size < 4e6; i++) { some.push(parts[i]); size += parts[i].length; }
    await keep(await toBase64(new Uint8Array(await new Blob(some as BlobPart[]).arrayBuffer())));
  }
  return { seconds: total / 60, story, held, beats: engine.frame.beats };
} });
