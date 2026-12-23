// Saves fifteen seconds of the stage as a video. A song from the queue keeps its sound. A shared tab does
// not: what plays there belongs to someone else, so the clip is silent.
import { useSyncExternalStore } from 'react';
import { register } from '@core/actions.js';
import { audio, engine, library, player, playingHere, say } from './studio';

const SECONDS = 15;
const TYPES = ['video/mp4;codecs=avc1.640033,mp4a.40.2', 'video/mp4;codecs=avc1.640028,mp4a.40.2', 'video/webm;codecs=vp9,opus', 'video/webm;codecs=vp8,opus', 'video/webm', 'video/mp4'];
// A browser can name a format here and still refuse it on start, so the rest are kept to fall back on.
const types = window.MediaRecorder && 'captureStream' in HTMLCanvasElement.prototype ? TYPES.filter(name => MediaRecorder.isTypeSupported(name)) : [];
export const canClip = types.length > 0;
// The sound format in an MP4 stops at this rate. Some sound cards run at 96 or 192 kHz.
const RATE = 48000;
const LISTENING = .06;

let left = 0;
let stop: (() => void) | null = null;
const listeners = new Set<() => void>();
const tell = () => listeners.forEach(listener => listener());
// Seconds still to record, or 0.
export const useClip = () => useSyncExternalStore(listener => {
  listeners.add(listener);
  return () => { listeners.delete(listener); };
}, () => left);

export function save(blob: Blob, name: string) {
  const href = URL.createObjectURL(blob);
  Object.assign(document.createElement('a'), { href, download: name }).click();
  setTimeout(() => URL.revokeObjectURL(href), 60000);
}

// The sound going to the speakers as a track a recorder will take, and a way to let go of it.
function sound(): { tracks: MediaStreamTrack[]; fade(seconds: number): void; done(): void } {
  const context = audio.open();
  const node = context.createMediaStreamDestination();
  // The stage needs a slice of sound before it can tell a pitch, and the speakers are a little late as well.
  // Both hide each other while listening; in a clip the sound has to wait for the picture.
  const wait = new DelayNode(context, { maxDelayTime: .5, delayTime: LISTENING + Math.min(.06, context.outputLatency || context.baseLatency || 0) });
  const gain = new GainNode(context);
  wait.connect(gain).connect(node);
  const leave = audio.listenIn(wait);
  const deaf = () => { leave(); wait.disconnect(); gain.disconnect(); };
  const fade = (seconds: number) => {
    const from = context.currentTime + SECONDS - seconds;
    gain.gain.setValueAtTime(1, from);
    gain.gain.linearRampToValueAtTime(0, from + seconds - .1);
  };
  if (context.sampleRate <= RATE) return { tracks: node.stream.getAudioTracks(), fade, done: deaf };
  const slower = new AudioContext({ sampleRate: RATE });
  const out = slower.createMediaStreamDestination();
  slower.createMediaStreamSource(node.stream).connect(out);
  return { tracks: out.stream.getAudioTracks(), fade, done() { deaf(); void slower.close(); } };
}

// The first pictures a video encoder is given get lost while it wakes up. They come from a recording nobody keeps.
// On a busy computer waking takes seconds, so this waits for pictures to come out, not for a clock.
const wake = (video: MediaStream, options: MediaRecorderOptions) => new Promise<void>(done => {
  const spare = new MediaRecorder(video, options);
  spare.addEventListener('stop', () => done());
  spare.addEventListener('error', () => done());
  const from = performance.now();
  let size = 0;
  const enough = () => { if (spare.state !== 'inactive') spare.stop(); };
  // An MP4 opens with a few bytes at once, but what describes its pictures (some 700) only follows the first of them.
  spare.addEventListener('dataavailable', event => { size += event.data.size; if (size > 400) setTimeout(enough, 1200 - (performance.now() - from)); });
  spare.start(200);
  setTimeout(enough, 8000);
});

export async function toggleClip() {
  if (stop) { stop(); return; }
  const type = types[0];
  if (!engine || !type) return;
  if (!audio.active) await player.play();
  const mine = audio.input?.kind !== 'tab' && audio.input?.kind !== 'computer';
  const video = engine.canvas.captureStream(60);
  let given = false;
  stop = () => { given = true; };
  left = SECONDS;
  tell();
  await wake(video, { mimeType: type.replace(/,.*/, ''), videoBitsPerSecond: 16e6 }).catch(() => {});
  if (given) { video.getTracks().forEach(track => track.stop()); stop = null; left = 0; tell(); return; }
  const tracks = [...video.getVideoTracks()];
  let deaf = () => {};
  if (mine) {
    const heard = sound();
    deaf = heard.done;
    heard.fade(.7);
    tracks.push(...heard.tracks);
  }
  const recorder = new MediaRecorder(new MediaStream(tracks), { mimeType: type, videoBitsPerSecond: 16e6 });
  const parts: Blob[] = [];
  const started = performance.now();
  const timer = window.setInterval(() => {
    left = Math.max(1, Math.ceil(SECONDS - (performance.now() - started) / 1000));
    if (performance.now() - started >= SECONDS * 1000) stop?.();
    tell();
  }, 200);
  recorder.addEventListener('dataavailable', event => { if (event.data.size) parts.push(event.data); });
  let refused = false;
  recorder.addEventListener('error', () => { refused = true; });
  recorder.addEventListener('stop', () => {
    clearInterval(timer);
    video.getTracks().forEach(track => track.stop());
    deaf();
    stop = null;
    left = 0;
    tell();
    if (refused && !parts.length && types.length > 1) { types.shift(); void toggleClip(); return; }
    if (!parts.length) { say('The clip came out empty. Try again.', { kind: 'problem' }); return; }
    const name = (audio.input ? 'live' : library.current?.title ?? 'live').toLowerCase().replace(/[^\p{L}\p{M}\p{N}]+/gu, '-').replace(/^-|-$/g, '');
    save(new Blob(parts, { type: type.split(';')[0] }), `waveline-${name || 'clip'}.${type.startsWith('video/mp4') ? 'mp4' : 'webm'}`);
    say(mine ? 'Clip saved.' : 'Clip saved without sound, because music from elsewhere is not yours to copy.');
  });
  stop = () => { if (recorder.state !== 'inactive') recorder.stop(); };
  recorder.start(1000);
  tell();
}
register({ id: 'clip', label: 'Save a clip', group: 'Stage', keys: ['R'], enabled: () => canClip && !playingHere(), run: () => void toggleClip() });
