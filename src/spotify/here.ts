// Spotify's own player, on this page. Spotify runs it in a frame of its own and keeps the sound to itself, so Waveline
// hears it the way it hears any tab: by asking the browser to share this one.
const SCRIPT = 'https://sdk.scdn.co/spotify-player.js';

interface SdkState { paused: boolean; position: number; track_window?: { current_track?: { id: string | null; uri: string } } }
interface SdkPlayer {
  addListener(name: string, run: (event: any) => void): void;
  connect(): Promise<boolean>; disconnect(): void; activateElement(): Promise<void>; setVolume(value: number): Promise<void>;
  resume(): Promise<void>;
}
declare global { interface Window { onSpotifyWebPlaybackSDKReady?: () => void; Spotify?: { Player: new (options: object) => SdkPlayer } } }

export type HereProblem = '' | 'premium' | 'unsupported' | 'login' | 'offline' | 'song';
export interface Here {
  readonly state: 'off' | 'opening' | 'ready'; readonly device: string; readonly problem: HereProblem;
  // Resolves with the name Spotify gave this player, or '' when it did not open.
  open(): Promise<string>;
  // Must run inside a tap, or the browser may keep the first song silent.
  touch(): void;
  setVolume(value: number): void;
  close(): void;
}

export function createHere({ token, volume, change, moved }: { token(): Promise<string>; volume(): number; change(): void; moved(state: SdkState | null): void }): Here {
  let player: SdkPlayer | null = null;
  let opening: Promise<string> | null = null;
  let script: Promise<void> | null = null;
  let device = '';
  let problem: HereProblem = '';

  const load = () => (script ??= new Promise<void>((done, failed) => {
    if (window.Spotify) { done(); return; }
    window.onSpotifyWebPlaybackSDKReady = () => done();
    const tag = Object.assign(document.createElement('script'), { src: SCRIPT, async: true });
    tag.onerror = () => { tag.remove(); script = null; failed(new Error('offline')); };
    document.head.append(tag);
  }));

  function close() {
    player?.disconnect();
    player = null;
    opening = null;
    device = '';
  }

  function open(): Promise<string> {
    if (device) return Promise.resolve(device);
    return (opening ??= (async () => {
      // One that lost its way does not come back twice.
      if (player) { player.disconnect(); player = null; }
      problem = '';
      change();
      try { await load(); } catch { problem = 'offline'; opening = null; change(); return ''; }
      return new Promise<string>(done => {
        const mine = player = new window.Spotify!.Player({
          name: 'Waveline', volume: volume(),
          getOAuthToken: (give: (access: string) => void) => void token().then(give, () => fail('login')),
        });
        const late = setTimeout(() => fail('offline'), 15_000);
        const fail = (what: HereProblem) => {
          if (player !== mine) return;
          clearTimeout(late);
          close();
          problem = what;
          change();
          done('');
        };
        mine.addListener('ready', ({ device_id }) => { if (player !== mine) return; clearTimeout(late); device = device_id; problem = ''; change(); done(device); });
        // Spotify finds its way back by itself; the next 'ready' says so.
        mine.addListener('not_ready', () => { if (player === mine) { device = ''; change(); } });
        mine.addListener('player_state_changed', state => { if (player === mine) moved(state); });
        mine.addListener('initialization_error', () => fail('unsupported'));
        mine.addListener('authentication_error', () => fail('login'));
        mine.addListener('account_error', () => fail('premium'));
        mine.addListener('playback_error', () => { if (player === mine) { problem = 'song'; change(); } });
        void mine.connect().then(ok => { if (!ok) fail('offline'); }, () => fail('offline'));
      }).finally(() => { opening = null; });
    })());
  }

  return {
    get state() { return device ? 'ready' : opening ? 'opening' : 'off'; },
    get device() { return device; },
    get problem() { return problem; },
    open, close,
    touch() { void player?.activateElement().catch(() => {}); },
    setVolume(value) { void player?.setVolume(value).catch(() => {}); },
  };
}
