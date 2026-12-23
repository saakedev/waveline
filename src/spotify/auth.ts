// PKCE sign-in, token storage and cross-tab refresh locking.
import type { LockManagerLike, SpotifyError, StorageLike } from './types.ts';

export const ACCOUNTS = 'https://accounts.spotify.com';
// What plays and controlling it; Spotify's own player on this page, which also insists on seeing the account; and the
// playlists and saved songs to choose from.
export const SCOPES = 'user-read-playback-state user-modify-playback-state user-read-currently-playing streaming user-read-email user-read-private playlist-read-private user-library-read';

const PENDING_KEY = 'waveline.spotify.pkce';
const REFRESH_KEY = 'waveline.spotify.refresh';
const LOCK_NAME = 'waveline.spotify.refresh';
const CLIENT_PATTERN = /^[a-f0-9]{32}$/i;
const VERIFIER_PATTERN = /^[\w-]{43}$/;
const PENDING_MAX_AGE = 600_000;
const EXPIRY_SKEW = 15_000;

interface StoredRefresh {
  refreshToken: string;
  clientId: string;
  signedInAt: number;
}

interface PendingPkce {
  verifier: string;
  state: string;
  clientId: string;
  redirectUri: string;
  createdAt: number;
}

interface AccessToken {
  access: string;
  expiresAt: number;
}

export interface AuthDeps {
  clientId: () => string;
  redirectUri: string;
  storage: StorageLike;
  session: StorageLike;
  fetch: typeof globalThis.fetch;
  now: () => number;
  locks: LockManagerLike | null;
  crypto: Crypto | undefined;
  navigate: (url: string) => void;
  replaceUrl: (url: string) => void;
}

// Never attach tokens, auth codes or raw server text to thrown errors.
export function makeError(status: number, reason = '', retryAfter: number | null = null, invalidGrant = false): SpotifyError {
  const error = new Error(status ? `Spotify request failed (${status})` : 'Spotify request failed') as SpotifyError;
  error.status = status;
  error.reason = reason;
  error.retryAfter = retryAfter;
  error.invalidGrant = invalidGrant;
  return error;
}

// Spotify requires HTTPS or explicit loopback 127.0.0.1 (never localhost).
export function checkRedirectUri(value: string): URL | null {
  try {
    const url = new URL(value);
    if (url.username || url.password || url.hash) return null;
    if (url.protocol === 'https:') return url;
    if (url.protocol === 'http:' && url.hostname === '127.0.0.1') return url;
    return null;
  } catch {
    return null;
  }
}

function base64url(bytes: Uint8Array): string {
  let binary = '';
  for (let i = 0; i < bytes.length; i++) binary += String.fromCharCode(bytes[i]);
  return btoa(binary).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, '');
}

function randomToken(cryptoApi: Crypto): string {
  return base64url(cryptoApi.getRandomValues(new Uint8Array(32)));
}

function sameText(a: string, b: string): boolean {
  if (a.length !== b.length) return false;
  let diff = 0;
  for (let i = 0; i < a.length; i++) diff |= a.charCodeAt(i) ^ b.charCodeAt(i);
  return diff === 0;
}

function safeGet(store: StorageLike, key: string): string | null {
  try {
    return store.getItem(key);
  } catch {
    return null;
  }
}

function safeSet(store: StorageLike, key: string, value: string): boolean {
  try {
    store.setItem(key, value);
    return true;
  } catch {
    return false;
  }
}

function safeRemove(store: StorageLike, key: string): void {
  try {
    store.removeItem(key);
  } catch {
    // Blocked storage has nothing to remove.
  }
}

function readStored(store: StorageLike): StoredRefresh | null {
  const raw = safeGet(store, REFRESH_KEY);
  if (!raw) return null;
  try {
    const data = JSON.parse(raw) as Partial<StoredRefresh>;
    if (
      typeof data?.refreshToken !== 'string' || !data.refreshToken ||
      typeof data?.clientId !== 'string' || !CLIENT_PATTERN.test(data.clientId) ||
      typeof data?.signedInAt !== 'number' || !Number.isFinite(data.signedInAt)
    ) return null;
    return { refreshToken: data.refreshToken, clientId: data.clientId, signedInAt: data.signedInAt };
  } catch {
    return null;
  }
}

function readPending(store: StorageLike): PendingPkce | null {
  const raw = safeGet(store, PENDING_KEY);
  if (!raw) return null;
  try {
    const data = JSON.parse(raw) as Partial<PendingPkce>;
    if (
      typeof data?.verifier !== 'string' ||
      typeof data?.state !== 'string' ||
      typeof data?.clientId !== 'string' ||
      typeof data?.redirectUri !== 'string' ||
      typeof data?.createdAt !== 'number'
    ) return null;
    return data as PendingPkce;
  } catch {
    return null;
  }
}

export function createAuth(deps: AuthDeps) {
  let token: AccessToken | null = null;
  let refreshTask: Promise<string> | null = null;
  let generation = 0;

  async function requestToken(parameters: Record<string, string>) {
    let response: Response;
    try {
      response = await deps.fetch(`${ACCOUNTS}/api/token`, {
        method: 'POST',
        body: new URLSearchParams(parameters),
        credentials: 'omit',
        redirect: 'error',
        cache: 'no-store',
      });
    } catch {
      throw makeError(0, 'offline');
    }
    if (!response.ok) {
      let invalidGrant = false;
      let reason = '';
      try {
        const body = await response.json() as { error?: unknown };
        if (body?.error === 'invalid_grant') invalidGrant = true;
        if (typeof body?.error === 'string') reason = body.error;
      } catch {
        // Non-JSON error bodies still map by status code.
      }
      throw makeError(response.status, reason, null, invalidGrant);
    }
    const data = await response.json() as {
      access_token?: unknown;
      refresh_token?: unknown;
      expires_in?: unknown;
    };
    if (
      typeof data.access_token !== 'string' || !data.access_token ||
      typeof data.expires_in !== 'number' || !Number.isFinite(data.expires_in) || data.expires_in <= 0
    ) {
      throw makeError(response.status || 500, 'invalid_response');
    }
    return {
      access: data.access_token,
      refresh: typeof data.refresh_token === 'string' && data.refresh_token ? data.refresh_token : null,
      expiresAt: deps.now() + data.expires_in * 1000,
    };
  }

  function hasSession(): boolean {
    return Boolean(token || readStored(deps.storage));
  }

  function clear(): void {
    generation++;
    token = null;
    refreshTask = null;
    safeRemove(deps.storage, REFRESH_KEY);
    safeRemove(deps.session, PENDING_KEY);
  }

  async function begin(): Promise<string> {
    const id = deps.clientId().trim();
    if (!CLIENT_PATTERN.test(id)) throw new Error('Spotify client ID must be 32 hex characters.');
    const redirect = checkRedirectUri(deps.redirectUri);
    if (!redirect) throw new Error('Redirect URI must use HTTPS or http://127.0.0.1.');
    const cryptoApi = deps.crypto;
    if (!cryptoApi?.subtle || !cryptoApi.getRandomValues) {
      throw new Error('Spotify sign-in requires Web Crypto.');
    }

    const verifier = randomToken(cryptoApi);
    const state = randomToken(cryptoApi);
    const digest = await cryptoApi.subtle.digest('SHA-256', new TextEncoder().encode(verifier));
    const pending: PendingPkce = {
      verifier,
      state,
      clientId: id,
      redirectUri: deps.redirectUri,
      createdAt: deps.now(),
    };
    if (!safeSet(deps.session, PENDING_KEY, JSON.stringify(pending))) {
      throw new Error('Spotify sign-in needs access to session storage.');
    }

    const params = new URLSearchParams({
      client_id: id,
      response_type: 'code',
      redirect_uri: deps.redirectUri,
      scope: SCOPES,
      state,
      code_challenge_method: 'S256',
      code_challenge: base64url(new Uint8Array(digest)),
    });
    const url = `${ACCOUNTS}/authorize?${params}`;
    deps.navigate(url);
    return url;
  }

  async function finish(rawUrl: string): Promise<'none' | 'ok' | 'cancelled' | 'mismatch' | 'offline'> {
    if (!rawUrl) return 'none';
    let url: URL;
    try {
      url = new URL(rawUrl);
    } catch {
      return 'none';
    }
    const hasCode = url.searchParams.has('code');
    const hasError = url.searchParams.has('error');
    if (!hasCode && !hasError) return 'none';

    const code = url.searchParams.get('code');
    const state = url.searchParams.get('state');
    for (const param of ['code', 'state', 'error', 'error_description']) url.searchParams.delete(param);
    deps.replaceUrl(url.pathname + url.search + url.hash);

    const expected = checkRedirectUri(deps.redirectUri);
    const saved = readPending(deps.session);
    const age = saved ? deps.now() - saved.createdAt : Infinity;
    const valid = Boolean(
      expected &&
      saved &&
      state &&
      sameText(state, saved.state) &&
      saved.redirectUri === deps.redirectUri &&
      url.origin === expected.origin &&
      url.pathname === expected.pathname &&
      Number.isFinite(age) && age >= -5_000 && age <= PENDING_MAX_AGE &&
      CLIENT_PATTERN.test(saved.clientId) &&
      VERIFIER_PATTERN.test(saved.verifier),
    );
    // Keep the pending entry when state mismatches so a stray link cannot cancel a real login.
    if (!valid || !saved) return 'mismatch';

    safeRemove(deps.session, PENDING_KEY);
    if (hasError || !code) return 'cancelled';

    const started = generation;
    try {
      const issued = await requestToken({
        grant_type: 'authorization_code',
        code,
        redirect_uri: saved.redirectUri,
        client_id: saved.clientId,
        code_verifier: saved.verifier,
      });
      if (started !== generation) return 'cancelled';
      if (issued.refresh) {
        safeSet(deps.storage, REFRESH_KEY, JSON.stringify({
          refreshToken: issued.refresh,
          clientId: saved.clientId,
          signedInAt: deps.now(),
        } satisfies StoredRefresh));
      }
      token = { access: issued.access, expiresAt: issued.expiresAt };
      return 'ok';
    } catch (error) {
      const status = (error as SpotifyError)?.status ?? 0;
      if (status === 0 || status >= 500) return 'offline';
      return 'cancelled';
    }
  }

  async function withLock<T>(task: () => Promise<T>): Promise<T> {
    if (deps.locks) return deps.locks.request(LOCK_NAME, task);
    return task();
  }

  async function refreshLocked(started: number, attempt = 0): Promise<string> {
    if (started !== generation) throw makeError(401, 'signed_out', null, true);
    // Always re-read storage under the lock so a rotation in another tab is seen first.
    const stored = readStored(deps.storage);
    if (!stored) throw makeError(401, 'invalid_grant', null, true);

    const clientId = CLIENT_PATTERN.test(deps.clientId().trim()) ? deps.clientId().trim() : stored.clientId;
    try {
      const issued = await requestToken({
        grant_type: 'refresh_token',
        refresh_token: stored.refreshToken,
        client_id: clientId,
      });
      if (started !== generation) throw makeError(401, 'signed_out', null, true);
      // Do not resurrect a session that another tab signed out while refreshing.
      const current = readStored(deps.storage);
      if (!current) throw makeError(401, 'signed_out', null, true);
      if (issued.refresh && current.refreshToken === stored.refreshToken) {
        safeSet(deps.storage, REFRESH_KEY, JSON.stringify({
          refreshToken: issued.refresh,
          clientId: stored.clientId,
          signedInAt: stored.signedInAt,
        } satisfies StoredRefresh));
      }
      token = { access: issued.access, expiresAt: issued.expiresAt };
      return issued.access;
    } catch (error) {
      const err = error as SpotifyError;
      if (err?.invalidGrant && attempt === 0) {
        const latest = readStored(deps.storage);
        if (latest && latest.refreshToken !== stored.refreshToken) {
          return refreshLocked(started, 1);
        }
      }
      throw error;
    }
  }

  async function renew(): Promise<string> {
    if (!refreshTask) {
      const started = generation;
      refreshTask = withLock(() => refreshLocked(started)).finally(() => {
        refreshTask = null;
      });
    }
    return refreshTask;
  }

  async function accessToken(forceRefresh = false): Promise<string> {
    if (!forceRefresh && token && token.expiresAt > deps.now() + EXPIRY_SKEW) {
      return token.access;
    }
    return renew();
  }

  function currentAccess(): string | null {
    return token?.access ?? null;
  }

  return {
    hasSession,
    begin,
    finish,
    accessToken,
    currentAccess,
    clear,
  };
}
