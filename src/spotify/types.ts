export type SpotifyStatus = 'off' | 'signing-in' | 'on';

export type SpotifyProblem =
  | ''
  | 'cancelled'
  | 'mismatch'
  | 'not-invited'
  | 'premium'
  | 'signed-out'
  | 'quota'
  | 'offline'
  | 'busy';

export type RepeatMode = 'off' | 'context' | 'track';

export interface Artwork {
  url: string;
  width: number;
}

export interface Track {
  id: string;
  uri: string;
  title: string;
  artists: string[];
  album: string;
  artwork: Artwork[];
  url: string;
  duration: number;
  explicit: boolean;
  kind: 'track' | 'episode';
}

export interface Device {
  id: string | null;
  name: string;
  type: string;
  volume: number | null;
  canSetVolume: boolean;
}

export interface ListedDevice extends Device {
  active: boolean;
  restricted: boolean;
}

export interface Capabilities {
  play: boolean;
  pause: boolean;
  next: boolean;
  previous: boolean;
  seek: boolean;
  volume: boolean;
  shuffle: boolean;
  repeat: boolean;
}

export interface StorageLike {
  getItem(key: string): string | null;
  setItem(key: string, value: string): void;
  removeItem(key: string): void;
}

// Returns a function that cancels the scheduled call.
export type WaitFn = (ms: number, run: () => void) => () => void;

export interface LockManagerLike {
  request<T>(name: string, callback: () => Promise<T>): Promise<T>;
}

// Something with songs in it. The saved songs have no address of their own, so they are played as a list.
// What to play: something out of a list, some songs, or whatever is already playing on another device.
export type Choice = { context: string; first?: string } | { songs: string[]; first?: string } | { move: true };
export interface Shelf { id: string; kind: 'playlist' | 'saved' | 'album'; title: string; by: string; art: string; uri: string; url: string; count: number }
export interface Page<T> { items: T[]; next: number | null }

export interface SpotifyOptions {
  clientId: () => string;
  redirectUri: string;
  storage?: StorageLike;
  session?: StorageLike;
  fetch?: typeof globalThis.fetch;
  now?: () => number;
  wait?: WaitFn;
  visible?: () => boolean;
  locks?: LockManagerLike | null;
  crypto?: Crypto;
  navigate?: (url: string) => void;
  replaceUrl?: (url: string) => void;
}

export interface SpotifyError extends Error {
  status: number;
  reason: string;
  retryAfter: number | null;
  invalidGrant: boolean;
}

export interface SpotifyClient {
  on(name: 'change', handler: () => void): () => void;
  readonly status: SpotifyStatus;
  readonly problem: SpotifyProblem;
  readonly track: Track | null;
  position(): number;
  readonly playing: boolean;
  readonly shuffle: boolean;
  readonly repeat: RepeatMode;
  readonly device: Device | null;
  readonly can: Capabilities;
  readonly queue: Track[];
  signIn(): Promise<string>;
  finishSignIn(url?: string): Promise<boolean>;
  signOut(): void;
  play(): Promise<void>;
  pause(): Promise<void>;
  toggle(): Promise<void>;
  next(): Promise<void>;
  previous(): Promise<void>;
  seek(seconds: number): Promise<void>;
  setVolume(volume: number): Promise<void>;
  setShuffle(on: boolean): Promise<void>;
  setRepeat(mode: RepeatMode): Promise<void>;
  add(uri: string): Promise<void>;
  // A list to choose from, or null when it could not be read.
  shelves(from?: number): Promise<Page<Shelf> | null>;
  songs(shelf: Shelf, from?: number): Promise<Page<Track> | null>;
  search(words: string): Promise<{ songs: Track[]; shelves: Shelf[] } | null>;
  playOn(device: string, what: Choice): Promise<boolean>;
  // For Spotify's own player on this page.
  accessToken(): Promise<string>;
  // Asks what plays right now instead of waiting for the next look.
  look(): void;
  devices(): Promise<ListedDevice[]>;
  transfer(id: string): Promise<void>;
  start(): void;
  stop(): void;
}
