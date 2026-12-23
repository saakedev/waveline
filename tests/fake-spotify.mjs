// In-memory Spotify Accounts + Web API fake for deterministic tests.
import { createHash, randomBytes } from 'node:crypto';

const b64url = buf => buf.toString('base64').replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, '');
const makeToken = prefix => `${prefix}_${b64url(randomBytes(12))}`;
const sha256b64 = text => b64url(createHash('sha256').update(text).digest());

function jsonResponse(status, body, headers = {}) {
  return new Response(body === undefined ? null : JSON.stringify(body), {
    status,
    headers: { 'Content-Type': 'application/json', ...headers },
  });
}

export function createTrack(overrides = {}) {
  const id = overrides.id ?? '4cOdK2wGLETKBW3PvgPWqT';
  return {
    type: 'track',
    id,
    uri: `spotify:track:${id}`,
    name: overrides.name ?? `Track ${id}`,
    artists: overrides.artists ?? [{ name: 'Artist One' }],
    album: overrides.album ?? {
      name: 'Album One',
      images: [
        { url: `https://i.scdn.co/image/${id}-640`, width: 640 },
        { url: `https://i.scdn.co/image/${id}-64`, width: 64 },
      ],
    },
    external_urls: overrides.external_urls ?? { spotify: `https://open.spotify.com/track/${id}` },
    duration_ms: overrides.duration_ms ?? 180_000,
    explicit: overrides.explicit ?? false,
    ...overrides,
  };
}

export function createDevice(overrides = {}) {
  return {
    id: overrides.id ?? 'dev-1',
    name: overrides.name ?? 'Living Room',
    type: overrides.type ?? 'Speaker',
    is_active: overrides.is_active ?? true,
    is_restricted: overrides.is_restricted ?? false,
    supports_volume: overrides.supports_volume ?? true,
    volume_percent: overrides.volume_percent ?? 50,
    ...overrides,
  };
}

export function createLockManager() {
  const chains = new Map();
  return {
    request(name, callback) {
      const prev = chains.get(name) ?? Promise.resolve();
      const next = prev.catch(() => {}).then(() => callback());
      chains.set(name, next);
      return next.finally(() => {
        if (chains.get(name) === next) chains.delete(name);
      });
    },
  };
}

export function createMemoryStorage(initial = {}) {
  const map = new Map(Object.entries(initial));
  return {
    getItem: key => (map.has(key) ? map.get(key) : null),
    setItem: (key, value) => { map.set(key, String(value)); },
    removeItem: key => { map.delete(key); },
    dump: () => Object.fromEntries(map.entries()),
  };
}

export function createClock(start = 1_700_000_000_000) {
  let time = start;
  let nextId = 1;
  const timers = [];

  const now = () => time;
  const wait = (ms, run) => {
    const id = nextId++;
    const entry = { id, at: time + Math.max(0, ms), run, cancelled: false };
    timers.push(entry);
    return () => { entry.cancelled = true; };
  };

  async function flushMicrotasks() {
    for (let i = 0; i < 4; i++) await new Promise(resolve => setImmediate(resolve));
  }

  async function advance(ms) {
    const target = time + ms;
    while (true) {
      const due = timers
        .filter(t => !t.cancelled && t.at <= target)
        .sort((a, b) => a.at - b.at || a.id - b.id);
      if (!due.length) break;
      const entry = due[0];
      entry.cancelled = true;
      time = entry.at;
      entry.run();
      await flushMicrotasks();
    }
    time = target;
    await flushMicrotasks();
  }

  return { now, wait, advance, flush: flushMicrotasks, pendingCount: () => timers.filter(t => !t.cancelled).length };
}

export function createFakeSpotify(options = {}) {
  const clock = options.now ?? (() => Date.now());
  const rotate = options.rotate ?? true;
  const clientId = options.clientId ?? '0123456789abcdef0123456789abcdef';

  const codes = new Map();
  const accessTokens = new Map();
  const refreshTokens = new Map();
  const requests = [];
  const holds = [];

  const state = {
    active: options.active ?? true,
    device: options.device ?? createDevice(),
    devices: options.devices ?? null,
    track: options.track ?? createTrack({ id: '1111111111111111111111', name: 'First Song', duration_ms: 180_000 }),
    queue: options.queue ?? [
      createTrack({ id: '2222222222222222222222', name: 'Second Song' }),
      createTrack({ id: '3333333333333333333333', name: 'Third Song' }),
    ],
    is_playing: options.is_playing ?? true,
    progress_ms: options.progress_ms ?? 30_000,
    shuffle_state: options.shuffle_state ?? false,
    repeat_state: options.repeat_state ?? 'off',
    disallows: options.disallows ?? {},
    notInvited: options.notInvited ?? false,
    premium: options.premium ?? true,
    quotaExceeded: false,
    rateLimit: null,
    failures: [],
    tokenFailures: [],
    accessTtlSeconds: options.accessTtlSeconds ?? 3600,
  };

  function getDevices() {
    if (state.devices) return state.devices;
    return state.device ? [state.device] : [];
  }

  function issueTokens(existingRefresh = null) {
    const access = makeToken('acc');
    accessTokens.set(access, { expiresAt: clock() + state.accessTtlSeconds * 1000 });
    let refresh = existingRefresh;
    if (!refresh || rotate) {
      if (existingRefresh) refreshTokens.delete(existingRefresh);
      refresh = makeToken('ref');
      refreshTokens.set(refresh, { clientId });
    }
    return { access_token: access, refresh_token: refresh, expires_in: state.accessTtlSeconds, token_type: 'Bearer' };
  }

  function seedSession(refreshToken = makeToken('ref'), accessToken = makeToken('acc')) {
    refreshTokens.set(refreshToken, { clientId });
    accessTokens.set(accessToken, { expiresAt: clock() + state.accessTtlSeconds * 1000 });
    return { refreshToken, accessToken };
  }

  function expireAccessTokens() {
    for (const info of accessTokens.values()) info.expiresAt = clock() - 1000;
  }

  function authorize(authorizeUrl, { deny = false, extraQuery = '', stateOverride } = {}) {
    const parsed = new URL(authorizeUrl);
    if (parsed.origin !== 'https://accounts.spotify.com' || parsed.pathname !== '/authorize') {
      throw new Error(`Unexpected authorize URL: ${authorizeUrl}`);
    }
    const redirectUri = parsed.searchParams.get('redirect_uri');
    const authState = stateOverride ?? parsed.searchParams.get('state');
    const target = new URL(redirectUri);
    if (extraQuery) {
      for (const [k, v] of new URLSearchParams(extraQuery)) target.searchParams.set(k, v);
    }
    if (deny) {
      target.searchParams.set('error', 'access_denied');
      if (authState) target.searchParams.set('state', authState);
      return target.toString();
    }
    const code = makeToken('code');
    codes.set(code, {
      clientId: parsed.searchParams.get('client_id'),
      redirectUri,
      challenge: parsed.searchParams.get('code_challenge'),
      method: parsed.searchParams.get('code_challenge_method'),
    });
    target.searchParams.set('code', code);
    if (authState) target.searchParams.set('state', authState);
    return target.toString();
  }

  // Holds the next matching request until the returned release() function is called.
  function holdNext(method, path) {
    let release;
    const gate = new Promise(resolve => { release = resolve; });
    holds.push({ method, path, gate });
    return () => release();
  }

  function failNext(failure) {
    state.failures.push(failure);
  }

  function failNextToken(failure) {
    state.tokenFailures.push(failure);
  }

  async function maybeHold(method, path) {
    const index = holds.findIndex(h => h.method === method && h.path === path);
    if (index === -1) return;
    const [hold] = holds.splice(index, 1);
    await hold.gate;
  }

  function playerPayload() {
    return {
      is_playing: state.is_playing,
      progress_ms: Math.round(state.progress_ms),
      shuffle_state: state.shuffle_state,
      repeat_state: state.repeat_state,
      item: state.track,
      device: state.device,
      actions: { disallows: { ...state.disallows } },
    };
  }

  async function fetch(url, init = {}) {
    const parsed = new URL(url);
    const method = (init.method ?? 'GET').toUpperCase();
    const record = {
      method,
      url: String(url),
      path: parsed.pathname,
      params: Object.fromEntries(parsed.searchParams.entries()),
      headers: { ...(init.headers ?? {}) },
      body: init.body,
      at: clock(),
    };
    requests.push(record);

    if (parsed.origin === 'https://accounts.spotify.com' && parsed.pathname === '/api/token') {
      await maybeHold(method, parsed.pathname);
      if (state.tokenFailures.length) {
        const failure = state.tokenFailures.shift();
        if (failure === 'network') throw new TypeError('Failed to fetch');
        return jsonResponse(failure.status, failure.body);
      }
      const params = new URLSearchParams(String(init.body ?? ''));
      const grant = params.get('grant_type');
      if (grant === 'authorization_code') {
        const code = params.get('code');
        const entry = codes.get(code);
        codes.delete(code);
        if (
          !entry ||
          entry.method !== 'S256' ||
          entry.clientId !== params.get('client_id') ||
          entry.redirectUri !== params.get('redirect_uri') ||
          sha256b64(params.get('code_verifier') ?? '') !== entry.challenge
        ) {
          return jsonResponse(400, { error: 'invalid_grant' });
        }
        return jsonResponse(200, issueTokens());
      }
      if (grant === 'refresh_token') {
        const ref = params.get('refresh_token');
        if (!ref || !refreshTokens.has(ref)) {
          return jsonResponse(400, { error: 'invalid_grant' });
        }
        const issued = issueTokens(ref);
        return jsonResponse(200, issued);
      }
      return jsonResponse(400, { error: 'unsupported_grant_type' });
    }

    if (parsed.origin !== 'https://api.spotify.com') {
      throw new Error(`Unexpected URL: ${url}`);
    }

    const authHeader = init.headers?.Authorization ?? init.headers?.authorization ?? '';
    const token = authHeader.startsWith('Bearer ') ? authHeader.slice(7) : '';
    const info = accessTokens.get(token);
    if (!info || info.expiresAt <= clock()) {
      return jsonResponse(401, { error: { status: 401, message: 'The access token expired' } });
    }

    await maybeHold(method, parsed.pathname);

    if (state.quotaExceeded) {
      return jsonResponse(429, { error: { status: 429, message: 'Quota exceeded', reason: 'QUOTA_EXCEEDED' } });
    }
    if (state.rateLimit) {
      const { retryAfter, count = 1 } = state.rateLimit;
      if (count <= 1) state.rateLimit = null;
      else state.rateLimit = { retryAfter, count: count - 1 };
      return jsonResponse(429, { error: { status: 429, message: 'Too many requests' } }, { 'Retry-After': String(retryAfter) });
    }
    if (state.failures.length) {
      const failure = state.failures.shift();
      if (failure === 'network') throw new TypeError('Failed to fetch');
      return jsonResponse(failure.status, failure.body ?? { error: { status: failure.status, message: 'Server error' } });
    }
    if (state.notInvited) {
      return jsonResponse(403, { error: { status: 403, message: 'User is not registered in the Developer Dashboard' } });
    }

    const path = parsed.pathname.replace(/^\/v1/, '');

    if (method === 'GET' && path === '/me/player') {
      if (!state.active) return new Response(null, { status: 204 });
      return jsonResponse(200, playerPayload());
    }

    if (method === 'GET' && path === '/me/player/queue') {
      return jsonResponse(200, { currently_playing: state.track, queue: state.queue });
    }

    if (method === 'GET' && path === '/me/player/devices') {
      return jsonResponse(200, { devices: getDevices() });
    }

    if (!state.premium) {
      return jsonResponse(403, { error: { status: 403, message: 'Player command failed: Premium required', reason: 'PREMIUM_REQUIRED' } });
    }

    if (method === 'PUT' && path === '/me/player') {
      const body = JSON.parse(String(init.body ?? '{}'));
      const targetId = body.device_ids?.[0];
      const list = getDevices();
      const target = list.find(d => d.id === targetId);
      if (!target) return jsonResponse(404, { error: { status: 404, message: 'Device not found' } });
      for (const d of list) d.is_active = d.id === targetId;
      state.device = target;
      state.active = true;
      return new Response(null, { status: 204 });
    }

    if (method === 'PUT' && path === '/me/player/play') {
      state.is_playing = true;
      return new Response(null, { status: 204 });
    }

    if (method === 'PUT' && path === '/me/player/pause') {
      state.is_playing = false;
      return new Response(null, { status: 204 });
    }

    if (method === 'POST' && path === '/me/player/next') {
      if (state.queue.length) {
        state.track = state.queue[0];
        state.queue = state.queue.slice(1);
      }
      state.progress_ms = 0;
      return new Response(null, { status: 204 });
    }

    if (method === 'POST' && path === '/me/player/previous') {
      state.progress_ms = 0;
      return new Response(null, { status: 204 });
    }

    if (method === 'PUT' && path === '/me/player/seek') {
      const ms = Number(parsed.searchParams.get('position_ms'));
      state.progress_ms = Math.max(0, ms);
      return new Response(null, { status: 204 });
    }

    if (method === 'PUT' && path === '/me/player/volume') {
      const percent = Number(parsed.searchParams.get('volume_percent'));
      if (state.device) state.device.volume_percent = Math.max(0, Math.min(100, Math.round(percent)));
      return new Response(null, { status: 204 });
    }

    if (method === 'PUT' && path === '/me/player/shuffle') {
      state.shuffle_state = parsed.searchParams.get('state') === 'true';
      return new Response(null, { status: 204 });
    }

    if (method === 'PUT' && path === '/me/player/repeat') {
      state.repeat_state = parsed.searchParams.get('state') ?? 'off';
      return new Response(null, { status: 204 });
    }

    if (method === 'POST' && path === '/me/player/queue') {
      const uri = parsed.searchParams.get('uri') ?? '';
      const id = uri.split(':').pop() || 'queued';
      state.queue.push(createTrack({ id, name: `Queued ${id}`, uri }));
      return new Response(null, { status: 204 });
    }

    return jsonResponse(404, { error: { status: 404, message: 'Not found' } });
  }

  return {
    fetch,
    state,
    requests,
    authorize,
    seedSession,
    expireAccessTokens,
    holdNext,
    failNext,
    failNextToken,
    refreshTokens,
    accessTokens,
    count: (method, path) => requests.filter(r => r.method === method && r.path === path).length,
    forPath: (method, path) => requests.filter(r => r.method === method && r.path === path),
  };
}
