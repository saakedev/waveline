// Waveline as an app on the computer (desktop/): what the app offers the page, and nothing on the web.
import pipe from './pipe.worklet.js?url';

export interface Playing {
  id: string; app: string; title: string; artist: string; album: string; art: string;
  playing: boolean; position: number; duration: number; at: number;
  toggles: boolean; next: boolean; previous: boolean; seeks: boolean;
}
interface App {
  playing(listener: (now: Omit<Playing, 'id'> | null) => void): void;
  press(what: 'toggle' | 'next' | 'previous' | 'seek', seconds?: number): void;
  listen(rate: number, take: (piece: Float32Array) => void, lost: (why: string) => void): Promise<() => void>;
  minimize(): void; maximize(): void; close(): void;
}
export const app = (window as unknown as { wavelineApp?: App }).wavelineApp;
export const inApp = Boolean(app);
if (inApp) document.documentElement.dataset.app = 'true';

// Everything the computer plays, as a node that can be looked at. It is never connected to the speakers: they are
// where it comes from.
export const hearComputer = app && (async (context: AudioContext) => {
  await context.audioWorklet.addModule(pipe);
  const node = new AudioWorkletNode(context, 'pipe', { numberOfInputs: 0, outputChannelCount: [2] });
  const stop = await app.listen(context.sampleRate, piece => node.port.postMessage(piece, [piece.buffer]), () => {});
  return { node, stop };
});

// What Windows says is playing, whichever app plays it.
export function createDesk(change: (another: boolean) => void) {
  let now: Playing | null = null;
  app?.playing(next => {
    const before = now;
    now = next && { ...next, id: [next.app, next.title, next.artist, next.album].join('\n') };
    change(now?.id !== before?.id || now?.art !== before?.art);
  });
  return {
    get now() { return now; },
    // Apps only say where they are now and then, so the time since then is added.
    position() {
      if (!now) return 0;
      const at = now.position + (now.playing ? Math.max(0, Date.now() - now.at) / 1000 : 0);
      return now.duration ? Math.min(now.duration, at) : at;
    },
    press: (what: Parameters<App['press']>[0], seconds?: number) => app?.press(what, seconds),
  };
}
