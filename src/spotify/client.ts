// Spotify Web API state, smooth clock, polling and optimistic controls.
import { createAuth, makeError } from './auth.ts';
import type {
  Choice,
  Capabilities,
  Device,
  ListedDevice,
  LockManagerLike,
  RepeatMode,
  SpotifyClient,
  SpotifyError,
  SpotifyOptions,
  SpotifyProblem,
  SpotifyStatus,
  StorageLike,
  Page,
  Shelf,
  Track,
  WaitFn,
} from './types.ts';

export type {
  Artwork,
  Capabilities,
  Device,
  ListedDevice,
  LockManagerLike,
  RepeatMode,
  SpotifyClient,
  SpotifyError,
  SpotifyOptions,
  SpotifyProblem,
  SpotifyStatus,
  StorageLike,
  Page,
  Shelf,
  Track,
  WaitFn,
} from './types.ts';

const API = 'https://api.spotify.com/v1';
const ART_HOSTS = new Set(['i.scdn.co', 'image-cdn-ak.spotifycdn.com', 'image-cdn-fa.spotifycdn.com']);
const OPEN_ORIGIN = 'https://open.spotify.com';
const LINK_PATTERN = /^\/(?:intl-[a-z]{2}(?:-[a-z]{2})?\/)?(?:embed\/)?(track|episode|album|playlist)\/([a-z0-9]{22})\/?$/i;

const POLL_PLAYING_MS = 3_000;
const POLL_PAUSED_MS = 10_000;
const POLL_HIDDEN_MS = 15_000;
const QUEUE_MIN_MS = 20_000;
const CONFIRM_FIRST_MS = 350;
const CONFIRM_SECOND_MS = 1_500;
const THROTTLE_MS = 250;
const MAX_BACKOFF_MS = 60_000;
const END_PAD_MS = 250;
const BACKWARD_SNAP_S = 1;

const NO_CAPABILITIES: Capabilities = {
  play: false,
  pause: false,
  next: false,
  previous: false,
  seek: false,
  volume: false,
  shuffle: false,
  repeat: false,
};

function defaultStorage(kind: 'localStorage' | 'sessionStorage'): StorageLike {
  const empty: StorageLike = { getItem: () => null, setItem() {}, removeItem() {} };
  try {
    return globalThis[kind] ?? empty;
  } catch {
    return empty;
  }
}

const defaultWait: WaitFn = (ms, run) => {
  const id = setTimeout(run, ms);
  return () => clearTimeout(id);
};

const defaultVisible = () => (typeof document === 'undefined' ? true : !document.hidden);

const defaultLocks = (): LockManagerLike | null => {
  try {
    const nav = globalThis.navigator as { locks?: LockManagerLike } | undefined;
    return nav?.locks ?? null;
  } catch {
    return null;
  }
};

function clamp(value: number, min: number, max: number): number {
  return Math.max(min, Math.min(max, value));
}

function safeArtUrl(raw: unknown): string {
  if (typeof raw !== 'string') return '';
  try {
    const candidate = new URL(raw);
    if (candidate.protocol === 'https:' && !candidate.username && !candidate.password && ART_HOSTS.has(candidate.host)) {
      return candidate.href;
    }
  } catch {
    // Missing or untrusted artwork is omitted.
  }
  return '';
}

function safeSpotifyUrl(raw: unknown): string {
  if (typeof raw !== 'string') return '';
  try {
    const url = new URL(raw);
    if (url.origin !== OPEN_ORIGIN || url.username || url.password) return '';
    const match = url.pathname.match(LINK_PATTERN);
    if (match) return `${OPEN_ORIGIN}/${match[1].toLowerCase()}/${match[2]}`;
  } catch {
    // Only full Spotify URLs are accepted.
  }
  return '';
}

function parseTrack(raw: any): Track | null {
  if (!raw || typeof raw !== 'object') return null;
  const kind: 'track' | 'episode' = raw.type === 'episode' ? 'episode' : 'track';
  const id = typeof raw.id === 'string' ? raw.id : '';
  const uri = typeof raw.uri === 'string' ? raw.uri : '';
  const title = typeof raw.name === 'string' ? raw.name : '';
  if (!id && !uri && !title) return null;

  const artists = kind === 'episode'
    ? (typeof raw.show?.name === 'string' && raw.show.name ? [raw.show.name] : [])
    : (Array.isArray(raw.artists)
        ? raw.artists.map((a: any) => a?.name).filter((n: unknown): n is string => typeof n === 'string' && n.length > 0)
        : []);
  const album = kind === 'episode'
    ? (typeof raw.show?.name === 'string' ? raw.show.name : '')
    : (typeof raw.album?.name === 'string' ? raw.album.name : '');

  const rawImages = Array.isArray(raw.album?.images)
    ? raw.album.images
    : (Array.isArray(raw.images) ? raw.images : (Array.isArray(raw.show?.images) ? raw.show.images : []));
  const artwork = rawImages
    .map((img: any) => {
      const url = safeArtUrl(img?.url);
      if (!url) return null;
      return { url, width: Number.isFinite(img?.width) ? Number(img.width) : 0 };
    })
    .filter((entry: { url: string; width: number } | null): entry is { url: string; width: number } => entry !== null)
    .sort((a: { width: number }, b: { width: number }) => b.width - a.width);

  return {
    id,
    uri,
    title,
    artists,
    album,
    artwork,
    url: safeSpotifyUrl(raw.external_urls?.spotify),
    duration: Number.isFinite(raw.duration_ms) && raw.duration_ms >= 0 ? raw.duration_ms / 1000 : 0,
    explicit: Boolean(raw.explicit),
    kind,
  };
}

function parseDevice(raw: any): ListedDevice | null {
  if (!raw || typeof raw !== 'object') return null;
  const id = typeof raw.id === 'string' && raw.id ? raw.id : null;
  const hasVolume = Number.isFinite(raw.volume_percent);
  const restricted = Boolean(raw.is_restricted);
  return {
    id,
    name: typeof raw.name === 'string' ? raw.name : '',
    type: typeof raw.type === 'string' ? raw.type : '',
    volume: hasVolume ? clamp(raw.volume_percent / 100, 0, 1) : null,
    canSetVolume: Boolean(raw.supports_volume) && hasVolume && !restricted && Boolean(id),
    active: Boolean(raw.is_active),
    restricted,
  };
}

function toPublicDevice(listed: ListedDevice | null): Device | null {
  if (!listed) return null;
  return {
    id: listed.id,
    name: listed.name,
    type: listed.type,
    volume: listed.volume,
    canSetVolume: listed.canSetVolume,
  };
}

function parseCapabilities(raw: any, device: ListedDevice | null): Capabilities {
  if (!device || !device.id || device.restricted) return { ...NO_CAPABILITIES };
  const disallows = raw?.actions?.disallows ?? {};
  return {
    play: !disallows.resuming,
    pause: !disallows.pausing,
    next: !disallows.skipping_next,
    previous: !disallows.skipping_prev,
    seek: !disallows.seeking,
    volume: device.canSetVolume,
    shuffle: !disallows.toggling_shuffle,
    repeat: !(disallows.toggling_repeat_context && disallows.toggling_repeat_track),
  };
}

function trackKey(track: Track | null): string {
  if (!track) return '';
  return track.uri || track.id || track.title;
}

// Spotify pads short or repeating queues with repeated cycles and may echo the current song.
function cleanQueue(rawItems: unknown, current: Track | null): Track[] {
  if (!Array.isArray(rawItems)) return [];
  const items = rawItems.map(parseTrack).filter((t): t is Track => t !== null);
  const currentKey = trackKey(current);
  const keys = items.map(trackKey);

  // Drop repeated suffix cycles, preserving two intentional back-to-back copies of one song.
  let cut = items.length;
  outer: for (let start = 0; start < items.length; start++) {
    const rest = items.length - start;
    for (let period = 1; period <= Math.floor(rest / 2); period++) {
      if (period === 1 && rest < 3) continue;
      let ok = true;
      for (let i = period; i < rest; i++) {
        if (!keys[start + i] || keys[start + i] !== keys[start + (i % period)]) {
          ok = false;
          break;
        }
      }
      if (ok) {
        cut = start + period;
        break outer;
      }
    }
    // Also catch a cycle truncated mid-way (e.g. a 12-track playlist padded to 20 items).
    for (let period = 2; period < rest; period++) {
      const extra = rest - period;
      if (extra < 2) continue;
      const cycleHasCurrent = Boolean(currentKey) && keys.slice(start, start + period).includes(currentKey);
      if (!cycleHasCurrent && items.length < 10) continue;
      let ok = true;
      for (let i = period; i < rest; i++) {
        if (!keys[start + i] || keys[start + i] !== keys[start + (i % period)]) {
          ok = false;
          break;
        }
      }
      if (ok) {
        cut = start + period;
        break outer;
      }
    }
  }

  let result = items.slice(0, cut);
  if (currentKey) {
    while (result.length && trackKey(result[0]) === currentKey) result = result.slice(1);
    while (result.length && trackKey(result[result.length - 1]) === currentKey) result = result.slice(0, -1);
  }
  return result;
}

function parseRetryAfter(header: string | null, nowMs: number): number {
  if (!header) return 30;
  const asNumber = Number(header);
  if (Number.isFinite(asNumber)) return Math.max(1, asNumber);
  const asDate = Date.parse(header);
  if (Number.isFinite(asDate)) return Math.max(1, Math.ceil((asDate - nowMs) / 1000));
  return 30;
}

export function createSpotify(options: SpotifyOptions): SpotifyClient {
  const fetchImpl = options.fetch ?? ((...args: Parameters<typeof fetch>) => globalThis.fetch(...args));
  const now = options.now ?? (() => Date.now());
  const wait = options.wait ?? defaultWait;
  const visible = options.visible ?? defaultVisible;
  const auth = createAuth({
    clientId: options.clientId,
    redirectUri: options.redirectUri,
    storage: options.storage ?? defaultStorage('localStorage'),
    session: options.session ?? defaultStorage('sessionStorage'),
    fetch: fetchImpl,
    now,
    locks: options.locks === undefined ? defaultLocks() : options.locks,
    crypto: options.crypto ?? globalThis.crypto,
    navigate: options.navigate ?? (url => { globalThis.location?.assign(url); }),
    replaceUrl: options.replaceUrl ?? (url => {
      if (globalThis.history?.replaceState) {
        globalThis.history.replaceState(globalThis.history.state, '', url);
      }
    }),
  });

  // Small local emitter so Node 22 runs this file without Vite's @core alias.
  const handlers = new Map<string, Set<() => void>>();
  const emit = (name: 'change') => {
    for (const handler of [...(handlers.get(name) ?? [])]) handler();
  };

  let status: SpotifyStatus = auth.hasSession() ? 'on' : 'off';
  let problem: SpotifyProblem = '';
  let track: Track | null = null;
  let playing = false;
  let shuffle = false;
  let repeat: RepeatMode = 'off';
  let device: ListedDevice | null = null;
  let can: Capabilities = { ...NO_CAPABILITIES };
  // Spotify refused a control for want of Premium; nothing changes that before the next sign-in.
  let unpaid = false;
  let queue: Track[] = [];
  let knownDevices: ListedDevice[] = [];

  let posSeconds = 0;
  let posAt = now();
  let hasSucceeded = false;
  let quotaBlocked = false;
  let retryAt = 0;
  let errorCount = 0;
  let running = false;
  let sessionEpoch = 0;

  let lastQueueAt = -Infinity;
  let queueDirty = false;
  let endPolledFor = '';
  let pollSeq = 0;
  let appliedSeq = 0;

  // Per-field stamps keep late GET answers from reverting newer optimistic state.
  let playStamp = 0;
  let shuffleStamp = 0;
  let repeatStamp = 0;
  let volumeStamp = 0;
  let seekStamp = 0;

  let cancelPoll: (() => void) | null = null;
  let cancelConfirm: (() => void)[] = [];
  const inFlight = new Map<string, Promise<unknown>>();

  function currentPosition(): number {
    if (!track) return 0;
    const elapsed = playing ? Math.max(0, now() - posAt) / 1000 : 0;
    const raw = posSeconds + elapsed;
    const limit = track.duration > 0 ? track.duration : raw;
    return clamp(raw, 0, limit);
  }

  function clearTimers() {
    cancelPoll?.();
    cancelPoll = null;
    for (const cancel of cancelConfirm) cancel();
    cancelConfirm = [];
  }

  function resetPlayback() {
    track = null;
    playing = false;
    shuffle = false;
    repeat = 'off';
    device = null;
    can = { ...NO_CAPABILITIES };
    queue = [];
    knownDevices = [];
    posSeconds = 0;
    posAt = now();
    lastQueueAt = -Infinity;
    queueDirty = false;
    endPolledFor = '';
  }

  function setSignedOut(nextProblem: SpotifyProblem) {
    sessionEpoch++;
    auth.clear();
    running = false;
    clearTimers();
    volumeControl.reset();
    seekControl.reset();
    inFlight.clear();
    resetPlayback();
    status = 'off';
    problem = nextProblem;
    hasSucceeded = false;
    quotaBlocked = false;
    retryAt = 0;
    errorCount = 0;
    emit('change');
  }

  function setQuotaExceeded() {
    quotaBlocked = true;
    problem = 'quota';
    clearTimers();
    emit('change');
  }

  function classifyError(error: SpotifyError): SpotifyProblem | null {
    if (error.reason === 'QUOTA_EXCEEDED') return 'quota';
    if (error.invalidGrant || error.status === 401) return 'signed-out';
    if (error.status === 403) {
      if (error.reason === 'PREMIUM_REQUIRED') return 'premium';
      return hasSucceeded ? 'premium' : 'not-invited';
    }
    if (error.status === 429) return 'busy';
    if (error.status === 0 || error.status >= 500) return 'offline';
    return null;
  }

  function handleError(error: SpotifyError) {
    const next = classifyError(error);
    if (next === 'quota') {
      setQuotaExceeded();
      return;
    }
    if (next === 'signed-out') {
      setSignedOut('signed-out');
      return;
    }
    if (next === 'offline') {
      errorCount++;
    }
    if (next === 'premium') unpaid = true;
    if (next && next !== problem) {
      problem = next;
      emit('change');
    }
  }

  async function apiRequest(
    path: string,
    { method = 'GET', params, body }: { method?: string; params?: Record<string, string | number | boolean>; body?: unknown } = {},
  ): Promise<{ status: number; data: any }> {
    if (status !== 'on') throw makeError(401, 'signed_out', null, true);
    if (quotaBlocked) throw makeError(429, 'QUOTA_EXCEEDED');
    if (now() < retryAt) throw makeError(429, 'rate_limited', Math.ceil((retryAt - now()) / 1000));

    const epoch = sessionEpoch;
    const query = params ? `?${new URLSearchParams(Object.entries(params).map(([k, v]) => [k, String(v)]))}` : '';
    const url = `${API}${path}${query}`;
    const send = (access: string) => {
      const headers: Record<string, string> = { Authorization: `Bearer ${access}` };
      const init: RequestInit = { method, headers, credentials: 'omit', redirect: 'error', cache: 'no-store' };
      if (body !== undefined) {
        headers['Content-Type'] = 'application/json';
        init.body = JSON.stringify(body);
      }
      return fetchImpl(url, init);
    };

    let access = await auth.accessToken(false);
    if (epoch !== sessionEpoch) throw makeError(401, 'signed_out', null, true);

    let response: Response;
    try {
      response = await send(access);
    } catch {
      throw makeError(0, 'offline');
    }

    if (response.status === 401 && epoch === sessionEpoch) {
      const stillSame = auth.currentAccess() === access;
      access = await auth.accessToken(stillSame);
      if (epoch !== sessionEpoch) throw makeError(401, 'signed_out', null, true);
      try {
        response = await send(access);
      } catch {
        throw makeError(0, 'offline');
      }
    }

    if (response.status === 429) {
      let reason = '';
      try {
        const payload = await response.json() as { reason?: unknown; error?: { reason?: unknown } };
        const raw = payload?.error?.reason ?? payload?.reason;
        if (typeof raw === 'string') reason = raw;
      } catch {
        // Retry-After still applies without a JSON body.
      }
      if (reason === 'QUOTA_EXCEEDED') throw makeError(429, 'QUOTA_EXCEEDED');
      const seconds = parseRetryAfter(response.headers?.get?.('Retry-After') ?? null, now());
      if (epoch === sessionEpoch) retryAt = now() + seconds * 1000;
      throw makeError(429, reason || 'rate_limited', seconds);
    }

    if (!response.ok) {
      let reason = '';
      try {
        const payload = await response.json() as { reason?: unknown; error?: { reason?: unknown } };
        const raw = payload?.error?.reason ?? payload?.reason;
        if (typeof raw === 'string') reason = raw;
      } catch {
        // Non-JSON error bodies still map by status code.
      }
      throw makeError(response.status, reason);
    }

    hasSucceeded = true;
    errorCount = 0;
    if (problem === 'offline' || problem === 'busy') problem = '';

    if (response.status === 204) return { status: 204, data: null };
    try {
      return { status: response.status, data: await response.json() };
    } catch {
      return { status: response.status, data: null };
    }
  }

  // Deduplicates concurrent requests sharing the same logical key.
  function runOnce<T>(key: string, task: () => Promise<T>): Promise<T> {
    const existing = inFlight.get(key) as Promise<T> | undefined;
    if (existing) return existing;
    const promise = task().finally(() => {
      if (inFlight.get(key) === promise) inFlight.delete(key);
    });
    inFlight.set(key, promise);
    return promise;
  }

  function nextPollDelay(): number {
    if (now() < retryAt) return Math.max(250, retryAt - now());
    const base = !visible() ? POLL_HIDDEN_MS : playing ? POLL_PLAYING_MS : POLL_PAUSED_MS;
    if (errorCount > 0) return Math.min(MAX_BACKOFF_MS, base * 2 ** Math.min(errorCount, 6));
    if (visible() && playing && track && track.duration > 0) {
      const remainingMs = (track.duration - currentPosition()) * 1000;
      const key = trackKey(track);
      if (remainingMs + END_PAD_MS < base && (endPolledFor !== key || remainingMs > 0)) {
        return Math.max(END_PAD_MS, remainingMs + END_PAD_MS);
      }
    }
    return base;
  }

  function schedulePoll() {
    cancelPoll?.();
    cancelPoll = null;
    if (!running || status !== 'on' || quotaBlocked) return;
    const delay = nextPollDelay();
    cancelPoll = wait(delay, () => {
      cancelPoll = null;
      if (!running || status !== 'on' || quotaBlocked) return;
      if (visible() && playing && track && track.duration > 0 && currentPosition() >= track.duration - 0.5) {
        endPolledFor = trackKey(track);
      }
      void pollPlayer().finally(() => schedulePoll());
    });
  }

  function scheduleConfirm() {
    for (const cancel of cancelConfirm) cancel();
    cancelConfirm = [];
    if (status !== 'on' || quotaBlocked) return;
    const epoch = sessionEpoch;
    for (const delay of [CONFIRM_FIRST_MS, CONFIRM_SECOND_MS]) {
      const cancel = wait(delay, () => {
        if (epoch !== sessionEpoch || status !== 'on' || quotaBlocked) return;
        void pollPlayer();
      });
      cancelConfirm.push(cancel);
    }
  }

  function pollQueue(force = false): Promise<void> {
    if (status !== 'on' || quotaBlocked) return Promise.resolve();
    if (!force && !queueDirty && now() - lastQueueAt < QUEUE_MIN_MS) return Promise.resolve();
    const epoch = sessionEpoch;
    return runOnce('queue', async () => {
      try {
        const result = await apiRequest('/me/player/queue');
        if (epoch !== sessionEpoch) return;
        lastQueueAt = now();
        queueDirty = false;
        const current = result.data?.currently_playing ? parseTrack(result.data.currently_playing) : track;
        queue = cleanQueue(result.data?.queue, current ?? track);
        emit('change');
      } catch (error) {
        if (epoch !== sessionEpoch) return;
        handleError(error as SpotifyError);
      }
    });
  }

  function pollPlayer(): Promise<void> {
    if (status !== 'on' || quotaBlocked) return Promise.resolve();
    const epoch = sessionEpoch;
    return runOnce('player', async () => {
      const seq = ++pollSeq;
      const startPlayStamp = playStamp;
      const startShuffleStamp = shuffleStamp;
      const startRepeatStamp = repeatStamp;
      const startVolumeStamp = volumeStamp;
      const startSeekStamp = seekStamp;
      const prevKey = trackKey(track);

      try {
        const result = await apiRequest('/me/player');
        if (epoch !== sessionEpoch || seq < appliedSeq) return;
        appliedSeq = seq;

        if (result.status === 204 || !result.data) {
          track = null;
          if (startPlayStamp === playStamp) playing = false;
          if (startShuffleStamp === shuffleStamp) shuffle = false;
          if (startRepeatStamp === repeatStamp) repeat = 'off';
          device = null;
          can = { ...NO_CAPABILITIES };
          queue = [];
          posSeconds = 0;
          posAt = now();
          endPolledFor = '';
          emit('change');
          return;
        }

        const data = result.data;
        const nextTrack = parseTrack(data.item);
        const nextKey = trackKey(nextTrack);
        const trackChanged = nextKey !== prevKey;

        const nextListed = data.device?.is_active ? parseDevice(data.device) : null;
        if (nextListed && device && volumeControl.active()) {
          // Keep the slider's optimistic volume while dragging or awaiting a volume PUT.
          nextListed.volume = device.volume;
        } else if (nextListed && device && startVolumeStamp !== volumeStamp) {
          nextListed.volume = device.volume;
        }
        device = nextListed;
        can = parseCapabilities(data, device);

        if (startPlayStamp === playStamp) playing = Boolean(data.is_playing);
        if (startShuffleStamp === shuffleStamp) shuffle = Boolean(data.shuffle_state);
        if (startRepeatStamp === repeatStamp) {
          const state = data.repeat_state;
          repeat = state === 'track' || state === 'context' ? state : 'off';
        }

        const predicted = currentPosition();
        track = nextTrack;
        if (trackChanged) endPolledFor = '';

        const ignorePos = seekControl.active() || startSeekStamp !== seekStamp;
        if (!ignorePos) {
          const serverPos = Number.isFinite(data.progress_ms) ? Math.max(0, data.progress_ms / 1000) : 0;
          if (!trackChanged && serverPos < predicted && predicted - serverPos < BACKWARD_SNAP_S) {
            posSeconds = predicted;
            posAt = now();
          } else {
            posSeconds = serverPos;
            posAt = now();
          }
        }

        emit('change');
        if (track && (trackChanged || queueDirty || now() - lastQueueAt >= QUEUE_MIN_MS)) {
          void pollQueue(trackChanged || queueDirty);
        }
      } catch (error) {
        if (epoch !== sessionEpoch) return;
        handleError(error as SpotifyError);
      }
    });
  }

  function withDevice(extra?: Record<string, string | number | boolean>) {
    const params: Record<string, string | number | boolean> = { ...extra };
    if (device?.id) params.device_id = device.id;
    return Object.keys(params).length ? params : undefined;
  }

  // Sends at most once per 250 ms while dragging and guarantees the last value lands.
  function createThrottledCommand<T>(
    send: (value: T, stamp: number) => Promise<void>,
    bumpStamp: () => number,
    captureRollback: () => void,
    rollback: () => void,
    clearRollback: () => void,
  ) {
    let lastSent = -Infinity;
    let pending: { value: T; stamp: number } | null = null;
    let sending = false;
    let cancelTimer: (() => void) | null = null;
    let latestStamp = 0;

    function reset() {
      cancelTimer?.();
      cancelTimer = null;
      pending = null;
      sending = false;
      clearRollback();
    }

    function active() {
      return sending || pending !== null;
    }

    function scheduleFlush() {
      if (cancelTimer || !pending || sending) return;
      const waitMs = Math.max(0, lastSent + THROTTLE_MS - now());
      cancelTimer = wait(waitMs, () => {
        cancelTimer = null;
        void flush();
      });
    }

    async function flush() {
      if (sending || !pending) return;
      const elapsed = now() - lastSent;
      if (elapsed < THROTTLE_MS) {
        scheduleFlush();
        return;
      }
      const next = pending;
      pending = null;
      sending = true;
      lastSent = now();
      const epoch = sessionEpoch;
      try {
        await send(next.value, next.stamp);
        if (epoch !== sessionEpoch) return;
        if (!pending) {
          clearRollback();
          scheduleConfirm();
        }
      } catch (error) {
        if (epoch !== sessionEpoch) return;
        if (!pending && next.stamp === latestStamp) {
          rollback();
          clearRollback();
          emit('change');
        }
        handleError(error as SpotifyError);
      } finally {
        if (epoch === sessionEpoch) {
          sending = false;
          if (pending) scheduleFlush();
        }
      }
    }

    function push(value: T, applyOptimistic: () => void): Promise<void> {
      if (!active()) captureRollback();
      const stamp = bumpStamp();
      latestStamp = stamp;
      applyOptimistic();
      emit('change');
      pending = { value, stamp };
      if (!sending && now() - lastSent >= THROTTLE_MS) return flush();
      scheduleFlush();
      return Promise.resolve();
    }

    return { push, active, reset };
  }

  let rollbackVolume: number | null | undefined;
  const volumeControl = createThrottledCommand<number>(
    async percent => {
      await apiRequest('/me/player/volume', { method: 'PUT', params: withDevice({ volume_percent: percent }) });
    },
    () => ++volumeStamp,
    () => { rollbackVolume = device?.volume ?? null; },
    () => {
      if (device && rollbackVolume !== undefined) {
        device = { ...device, volume: rollbackVolume };
      }
    },
    () => { rollbackVolume = undefined; },
  );

  let rollbackPos: { seconds: number; at: number } | null = null;
  const seekControl = createThrottledCommand<number>(
    async positionMs => {
      await apiRequest('/me/player/seek', { method: 'PUT', params: withDevice({ position_ms: positionMs }) });
    },
    () => ++seekStamp,
    () => { rollbackPos = { seconds: currentPosition(), at: now() }; },
    () => {
      if (rollbackPos) {
        posSeconds = rollbackPos.seconds;
        posAt = rollbackPos.at;
      }
    },
    () => { rollbackPos = null; },
  );

  async function command(
    key: string,
    path: string,
    method: string,
    params: Record<string, string | number | boolean> | undefined,
    body: unknown,
    apply: () => () => void,
    after?: () => void,
  ): Promise<void> {
    if (status !== 'on' || quotaBlocked) return;
    const epoch = sessionEpoch;
    const revert = apply();
    emit('change');
    try {
      await runOnce(key, () => apiRequest(path, { method, params, body }));
      if (epoch !== sessionEpoch) return;
      after?.();
      scheduleConfirm();
    } catch (error) {
      if (epoch !== sessionEpoch) return;
      revert();
      emit('change');
      handleError(error as SpotifyError);
    }
  }

  function play(): Promise<void> {
    const prev = { playing, posSeconds, posAt };
    const stamp = ++playStamp;
    return command('play', '/me/player/play', 'PUT', withDevice(), undefined, () => {
      posSeconds = currentPosition();
      posAt = now();
      playing = true;
      return () => {
        if (playStamp === stamp) {
          playing = prev.playing;
          posSeconds = prev.posSeconds;
          posAt = prev.posAt;
        }
      };
    });
  }

  function pause(): Promise<void> {
    const prev = { playing, posSeconds, posAt };
    const stamp = ++playStamp;
    return command('pause', '/me/player/pause', 'PUT', withDevice(), undefined, () => {
      posSeconds = currentPosition();
      posAt = now();
      playing = false;
      return () => {
        if (playStamp === stamp) {
          playing = prev.playing;
          posSeconds = prev.posSeconds;
          posAt = prev.posAt;
        }
      };
    });
  }

  function next(): Promise<void> {
    const prev = { track, queue, posSeconds, posAt, playing };
    const pStamp = ++playStamp;
    const sStamp = ++seekStamp;
    return command('next', '/me/player/next', 'POST', withDevice(), undefined, () => {
      if (queue.length) {
        track = queue[0];
        queue = queue.slice(1);
      }
      posSeconds = 0;
      posAt = now();
      return () => {
        if (pStamp === playStamp && sStamp === seekStamp) {
          track = prev.track;
          queue = prev.queue;
          posSeconds = prev.posSeconds;
          posAt = prev.posAt;
          playing = prev.playing;
        }
      };
    }, () => {
      queueDirty = true;
      endPolledFor = '';
    });
  }

  function previous(): Promise<void> {
    const prev = { posSeconds, posAt };
    const sStamp = ++seekStamp;
    return command('previous', '/me/player/previous', 'POST', withDevice(), undefined, () => {
      posSeconds = 0;
      posAt = now();
      return () => {
        if (sStamp === seekStamp) {
          posSeconds = prev.posSeconds;
          posAt = prev.posAt;
        }
      };
    }, () => {
      queueDirty = true;
      endPolledFor = '';
    });
  }

  function setShuffle(on: boolean): Promise<void> {
    const prev = shuffle;
    const stamp = ++shuffleStamp;
    return command('shuffle', '/me/player/shuffle', 'PUT', withDevice({ state: Boolean(on) }), undefined, () => {
      shuffle = Boolean(on);
      return () => { if (shuffleStamp === stamp) shuffle = prev; };
    });
  }

  function setRepeat(mode: RepeatMode): Promise<void> {
    const prev = repeat;
    const stamp = ++repeatStamp;
    return command('repeat', '/me/player/repeat', 'PUT', withDevice({ state: mode }), undefined, () => {
      repeat = mode;
      return () => { if (repeatStamp === stamp) repeat = prev; };
    });
  }

  async function add(uri: string): Promise<void> {
    if (status !== 'on' || quotaBlocked || !uri) return;
    const epoch = sessionEpoch;
    try {
      await runOnce('queue-add', () => apiRequest('/me/player/queue', { method: 'POST', params: withDevice({ uri }) }));
      if (epoch !== sessionEpoch) return;
      queueDirty = true;
      void pollQueue(true);
      scheduleConfirm();
    } catch (error) {
      if (epoch !== sessionEpoch) return;
      handleError(error as SpotifyError);
    }
  }

  async function devices(): Promise<ListedDevice[]> {
    if (status !== 'on' || quotaBlocked) return [];
    const epoch = sessionEpoch;
    return runOnce('devices', async () => {
      try {
        const result = await apiRequest('/me/player/devices');
        if (epoch !== sessionEpoch) return [];
        const raw = Array.isArray(result.data?.devices) ? result.data.devices : [];
        knownDevices = raw.map(parseDevice).filter((d: ListedDevice | null): d is ListedDevice => d !== null);
        return knownDevices.map(d => ({ ...d }));
      } catch (error) {
        if (epoch !== sessionEpoch) return [];
        handleError(error as SpotifyError);
        return [];
      }
    });
  }

  function transfer(id: string): Promise<void> {
    const prevDevice = device;
    const prevCan = can;
    const target = knownDevices.find(d => d.id === id) ?? null;
    return command('transfer', '/me/player', 'PUT', undefined, { device_ids: [id] }, () => {
      if (target) {
        device = { ...target, active: true };
        can = parseCapabilities(null, device);
      }
      return () => {
        device = prevDevice;
        can = prevCan;
      };
    });
  }

  // ---------- Choosing what to play ----------

  // Asking for a list never changes what is known about the account: one playlist may be closed while the rest work.
  async function ask(path: string, params?: Record<string, string | number | boolean>): Promise<any> {
    if (status !== 'on' || quotaBlocked) return null;
    const epoch = sessionEpoch;
    try {
      const { data } = await apiRequest(path, { params });
      return epoch === sessionEpoch ? data : null;
    } catch (error) {
      if (epoch !== sessionEpoch) return null;
      const next = classifyError(error as SpotifyError);
      if (next !== 'premium' && !(next === 'not-invited' && hasSucceeded)) handleError(error as SpotifyError);
      return null;
    }
  }
  const pageOf = <T,>(data: any, from: number, read: (raw: any) => T | null): Page<T> => {
    const raw: any[] = Array.isArray(data?.items) ? data.items : [];
    return { items: raw.map(read).filter((item): item is T => item !== null), next: data?.next && raw.length ? from + raw.length : null };
  };
  const parseShelf = (kind: 'playlist' | 'album') => (raw: any): Shelf | null => {
    if (!raw || typeof raw.uri !== 'string' || typeof raw.id !== 'string' || !/^[a-z0-9]{22}$/i.test(raw.id)) return null;
    const art = (Array.isArray(raw.images) ? raw.images : []).map((image: any) => ({ url: safeArtUrl(image?.url), width: Number(image?.width) || 300 })).filter((image: { url: string }) => image.url);
    return {
      id: raw.id, kind, uri: raw.uri, title: typeof raw.name === 'string' && raw.name ? raw.name : 'Untitled', url: safeSpotifyUrl(raw.external_urls?.spotify),
      by: kind === 'album' ? (raw.artists ?? []).map((one: any) => one?.name).filter(Boolean).join(', ') : raw.owner?.display_name ?? '',
      art: [...art].sort((a, b) => a.width - b.width).find(({ width }) => width >= 160)?.url ?? art[0]?.url ?? '',
      count: Number((raw.items ?? raw.tracks)?.total ?? raw.total_tracks) || 0,
    };
  };
  const song = (raw: any): Track | null => { const one = parseTrack(raw); return one?.uri.startsWith('spotify:') && raw.is_playable !== false && !raw.is_local ? one : null; };

  async function shelves(from = 0): Promise<Page<Shelf> | null> {
    const data = await ask('/me/playlists', { limit: 50, offset: from });
    return data && pageOf(data, from, parseShelf('playlist'));
  }
  async function songs(shelf: Shelf, from = 0): Promise<Page<Track> | null> {
    if (shelf.kind === 'saved') {
      const data = await ask('/me/tracks', { limit: 50, offset: from });
      return data && pageOf(data, from, raw => song(raw?.track));
    }
    const data = shelf.kind === 'album'
      ? await ask(`/albums/${shelf.id}/tracks`, { limit: 50, offset: from })
      : await ask(`/playlists/${shelf.id}/items`, { limit: 100, offset: from });
    return data && pageOf(data, from, raw => song(shelf.kind === 'album' ? { ...raw, album: { name: shelf.title, images: shelf.art ? [{ url: shelf.art, width: 300 }] : [] } } : raw?.item ?? raw?.track));
  }
  async function search(words: string): Promise<{ songs: Track[]; shelves: Shelf[] } | null> {
    // Ten is the most Spotify gives a small app at once.
    const data = await ask('/search', { q: words, type: 'track,album,playlist', limit: 10 });
    return data && {
      songs: pageOf(data.tracks, 0, song).items,
      shelves: [...pageOf(data.albums, 0, parseShelf('album')).items.slice(0, 4), ...pageOf(data.playlists, 0, parseShelf('playlist')).items.slice(0, 4)],
    };
  }

  // `move` takes along whatever is playing somewhere else, from where it is.
  async function playOn(id: string, what: Choice): Promise<boolean> {
    if (status !== 'on' || quotaBlocked) return false;
    const epoch = sessionEpoch;
    const body = 'move' in what ? { device_ids: [id], play: true } : 'context' in what
      ? { context_uri: what.context, ...(what.first && { offset: { uri: what.first } }) }
      : { uris: what.songs.slice(0, 100), ...(what.first && { offset: { uri: what.first } }) };
    try {
      if ('move' in what) await apiRequest('/me/player', { method: 'PUT', body });
      else await apiRequest('/me/player/play', { method: 'PUT', params: { device_id: id }, body });
      if (epoch !== sessionEpoch) return false;
      playStamp++;
      playing = true;
      queueDirty = true;
      emit('change');
      scheduleConfirm();
      return true;
    } catch (error) {
      if (epoch === sessionEpoch) handleError(error as SpotifyError);
      return false;
    }
  }

  return {
    on(name, handler) {
      if (!handlers.has(name)) handlers.set(name, new Set());
      handlers.get(name)!.add(handler);
      return () => { handlers.get(name)?.delete(handler); };
    },
    get status() { return status; },
    get problem() { return problem; },
    get track() { return track; },
    position: currentPosition,
    get playing() { return playing; },
    get shuffle() { return shuffle; },
    get repeat() { return repeat; },
    get device() { return toPublicDevice(device); },
    get can() { return unpaid ? { ...NO_CAPABILITIES } : { ...can }; },
    get queue() { return queue.slice(); },

    async signIn() {
      unpaid = false;
      problem = '';
      status = 'signing-in';
      emit('change');
      try {
        return await auth.begin();
      } catch (error) {
        status = auth.hasSession() ? 'on' : 'off';
        emit('change');
        throw error;
      }
    },

    async finishSignIn(url = globalThis.location?.href ?? '') {
      const outcome = await auth.finish(url);
      if (outcome === 'none') return false;
      if (outcome === 'ok') {
        status = 'on';
        problem = '';
        hasSucceeded = false;
        quotaBlocked = false;
        retryAt = 0;
        errorCount = 0;
        emit('change');
        return true;
      }
      status = auth.hasSession() ? 'on' : 'off';
      problem = outcome;
      emit('change');
      return false;
    },

    signOut() {
      setSignedOut('');
    },

    play,
    pause,
    toggle: () => (playing ? pause() : play()),
    next,
    previous,

    seek(seconds: number) {
      if (status !== 'on' || quotaBlocked || !Number.isFinite(seconds)) return Promise.resolve();
      const max = track && track.duration > 0 ? track.duration : Math.max(0, seconds);
      const clamped = clamp(seconds, 0, max);
      return seekControl.push(Math.round(clamped * 1000), () => {
        posSeconds = clamped;
        posAt = now();
      });
    },

    setVolume(volume: number) {
      if (status !== 'on' || quotaBlocked || !device?.canSetVolume || !Number.isFinite(volume)) return Promise.resolve();
      const clamped = clamp(volume, 0, 1);
      const percent = Math.round(clamped * 100);
      return volumeControl.push(percent, () => {
        if (device) device = { ...device, volume: clamped };
      });
    },

    setShuffle,
    setRepeat,
    add,
    devices,
    transfer,
    shelves,
    songs,
    search,
    playOn,
    accessToken: () => auth.accessToken(false),
    look() { if (running && status === 'on') void pollPlayer(); },

    start() {
      if (running || status !== 'on' || quotaBlocked) return;
      running = true;
      void pollPlayer().finally(() => schedulePoll());
    },

    stop() {
      running = false;
      clearTimers();
    },
  };
}
