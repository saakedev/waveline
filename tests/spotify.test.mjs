import assert from 'node:assert/strict';
import { test } from 'node:test';
import { createSpotify } from '../src/spotify/client.ts';
import {
  createClock,
  createDevice,
  createFakeSpotify,
  createLockManager,
  createMemoryStorage,
  createTrack,
} from './fake-spotify.mjs';

const CLIENT_ID = '0123456789abcdef0123456789abcdef';
const REDIRECT = 'https://waveline.example/callback/';

function setup(options = {}) {
  const clock = options.clock ?? createClock();
  const storage = options.storage ?? createMemoryStorage();
  const session = options.session ?? createMemoryStorage();
  const locks = options.locks === undefined ? createLockManager() : options.locks;
  const fake = options.fake ?? createFakeSpotify({ now: clock.now, clientId: CLIENT_ID, ...options.fakeOptions });
  const replaced = [];
  const navigated = [];
  let isVisible = options.visible ?? true;

  const client = createSpotify({
    clientId: () => options.clientId ?? CLIENT_ID,
    redirectUri: options.redirectUri ?? REDIRECT,
    storage,
    session,
    fetch: fake.fetch,
    now: clock.now,
    wait: clock.wait,
    visible: () => isVisible,
    locks,
    navigate: url => navigated.push(url),
    replaceUrl: url => replaced.push(url),
  });

  async function signIn(extraQuery = 'scene=planet&keep=1') {
    const authUrl = await client.signIn();
    const callbackUrl = fake.authorize(authUrl, { extraQuery });
    const ok = await client.finishSignIn(callbackUrl);
    return { authUrl, callbackUrl, ok };
  }

  return {
    client,
    fake,
    clock,
    storage,
    session,
    locks,
    replaced,
    navigated,
    signIn,
    setVisible: v => { isVisible = v; },
  };
}

test('PKCE sign-in stores only refresh token, cleans callback URL, and validates redirectUri', async () => {
  const { client, storage, session, replaced, navigated, signIn } = setup();
  assert.equal(client.status, 'off');

  const { authUrl, ok } = await signIn('scene=planet&keep=1');
  assert.equal(ok, true);
  assert.equal(client.status, 'on');
  assert.equal(client.problem, '');
  assert.equal(navigated[0], authUrl);

  const authParsed = new URL(authUrl);
  assert.equal(authParsed.searchParams.get('code_challenge_method'), 'S256');
  assert.equal(
    authParsed.searchParams.get('scope'),
    'user-read-playback-state user-modify-playback-state user-read-currently-playing streaming user-read-email user-read-private playlist-read-private user-library-read',
  );
  assert.equal(replaced[0], '/callback/?scene=planet&keep=1');

  // Refresh token persists in storage; access token stays in memory only.
  const storedText = JSON.stringify(storage.dump());
  assert.match(storedText, /ref_/);
  assert.doesNotMatch(storedText, /acc_/);
  assert.deepEqual(session.dump(), {});

  // Redirect URI must be https or http://127.0.0.1 (never localhost).
  const bad = setup({ redirectUri: 'http://localhost:5173/callback/' });
  await assert.rejects(() => bad.client.signIn());
  assert.equal(bad.client.status, 'off');

  const loopback = setup({ redirectUri: 'http://127.0.0.1:5173/' });
  const loopRes = await loopback.signIn();
  assert.equal(loopRes.ok, true);
});

test('finishSignIn rejects state mismatch, wrong trailing slash, and cancellation', async () => {
  const env = setup();
  const authUrl = await env.client.signIn();
  const badState = env.fake.authorize(authUrl, { stateOverride: 'wrong-state', extraQuery: 'tab=music' });
  assert.equal(await env.client.finishSignIn(badState), false);
  assert.equal(env.client.status, 'off');
  assert.equal(env.client.problem, 'mismatch');
  assert.equal(env.replaced[0], '/callback/?tab=music');

  // Original pending entry was preserved so a stray bad link cannot cancel the real login.
  const goodUrl = env.fake.authorize(authUrl);
  assert.equal(await env.client.finishSignIn(goodUrl), true);
  assert.equal(env.client.status, 'on');

  // Slash mismatch fails.
  const envSlash = setup({ redirectUri: 'https://waveline.example/callback/' });
  const slashAuth = await envSlash.client.signIn();
  const slashBad = new URL(envSlash.fake.authorize(slashAuth));
  slashBad.pathname = '/callback';
  assert.equal(await envSlash.client.finishSignIn(slashBad.toString()), false);
  assert.equal(envSlash.client.problem, 'mismatch');

  // Cancelled sign-in.
  const envCancel = setup();
  const cancelAuth = await envCancel.client.signIn();
  const denied = envCancel.fake.authorize(cancelAuth, { deny: true });
  assert.equal(await envCancel.client.finishSignIn(denied), false);
  assert.equal(envCancel.client.status, 'off');
  assert.equal(envCancel.client.problem, 'cancelled');
});

test('two tabs survive concurrent refresh token rotation using locks and re-reading storage', async () => {
  const clock = createClock();
  const storage = createMemoryStorage();
  const locks = createLockManager();
  const fake = createFakeSpotify({ now: clock.now, clientId: CLIENT_ID, rotate: true });

  const tabA = setup({ clock, storage, locks, fake });
  await tabA.signIn();
  assert.equal(tabA.client.status, 'on');

  // Tab B opens later sharing the same localStorage and lock manager.
  const tabB = setup({ clock, storage, locks, fake });
  assert.equal(tabB.client.status, 'on');

  // Expire Tab A's in-memory access token so both tabs must refresh simultaneously.
  fake.expireAccessTokens();
  const releaseToken = fake.holdNext('POST', '/api/token');

  const pA = tabA.client.devices();
  const pB = tabB.client.devices();
  await clock.flush();
  releaseToken();
  const [devA, devB] = await Promise.all([pA, pB]);

  assert.equal(devA.length, 1);
  assert.equal(devB.length, 1);
  assert.equal(tabA.client.status, 'on');
  assert.equal(tabB.client.status, 'on');
  assert.equal(tabA.client.problem, '');
  assert.equal(tabB.client.problem, '');

  const tokenCalls = fake.forPath('POST', '/api/token').filter(r => r.body.toString().includes('refresh_token'));
  assert.equal(tokenCalls.length, 2);
  const firstRef = new URLSearchParams(tokenCalls[0].body).get('refresh_token');
  const secondRef = new URLSearchParams(tokenCalls[1].body).get('refresh_token');
  assert.notEqual(firstRef, secondRef);
});

test('invalid_grant clears storage and signs out; signOut removes everything', async () => {
  const env = setup();
  await env.signIn();
  env.fake.expireAccessTokens();
  env.fake.failNextToken({ status: 400, body: { error: 'invalid_grant' } });

  env.client.start();
  await env.clock.flush();
  assert.equal(env.client.status, 'off');
  assert.equal(env.client.problem, 'signed-out');
  assert.deepEqual(env.storage.dump(), {});
  assert.equal(env.clock.pendingCount(), 0);

  const env2 = setup();
  await env2.signIn();
  env2.client.start();
  await env2.clock.flush();
  assert.ok(env2.client.track);
  env2.client.signOut();
  assert.equal(env2.client.status, 'off');
  assert.equal(env2.client.problem, '');
  assert.equal(env2.client.track, null);
  assert.deepEqual(env2.storage.dump(), {});
  assert.deepEqual(env2.session.dump(), {});
  assert.equal(env2.clock.pendingCount(), 0);
});

test('not invited (first 403) and no Premium (command 403 after success)', async () => {
  const invited = setup({ fakeOptions: { notInvited: true } });
  await invited.signIn();
  invited.client.start();
  await invited.clock.flush();
  assert.equal(invited.client.problem, 'not-invited');
  invited.client.stop();

  const free = setup({ fakeOptions: { premium: false, is_playing: false } });
  await free.signIn();
  free.client.start();
  await free.clock.flush();
  assert.equal(free.client.problem, '');
  assert.equal(free.client.playing, false);

  const playPromise = free.client.play();
  assert.equal(free.client.playing, true); // optimistic
  await playPromise;
  assert.equal(free.client.playing, false); // rolled back
  assert.equal(free.client.problem, 'premium');
  free.client.stop();
});

test('nothing active (204) and disallows / supports_volume capabilities', async () => {
  const env = setup({ fakeOptions: { active: false } });
  await env.signIn();
  env.client.start();
  await env.clock.flush();
  assert.equal(env.client.track, null);
  assert.equal(env.client.device, null);
  assert.equal(env.client.playing, false);
  assert.deepEqual(env.client.can, {
    play: false, pause: false, next: false, previous: false,
    seek: false, volume: false, shuffle: false, repeat: false,
  });
  env.client.stop();

  const restricted = setup({
    fakeOptions: {
      device: createDevice({ supports_volume: false, volume_percent: 40 }),
      disallows: { skipping_prev: true, seeking: true, toggling_shuffle: true },
    },
  });
  await restricted.signIn();
  restricted.client.start();
  await restricted.clock.flush();
  assert.equal(restricted.client.device.canSetVolume, false);
  assert.equal(restricted.client.device.volume, 0.4);
  assert.equal(restricted.client.can.volume, false);
  assert.equal(restricted.client.can.previous, false);
  assert.equal(restricted.client.can.seek, false);
  assert.equal(restricted.client.can.shuffle, false);
  assert.equal(restricted.client.can.next, true);
  assert.equal(restricted.client.can.play, true);
  restricted.client.stop();
});

test('queue removes current song and Spotify padding sensibly, and polls at right times', async () => {
  const a = createTrack({ id: 'aaaaaaaaaaaaaaaaaaaaaa', name: 'A' });
  const b = createTrack({ id: 'bbbbbbbbbbbbbbbbbbbbbb', name: 'B' });
  const c = createTrack({ id: 'cccccccccccccccccccccc', name: 'C' });
  const x = createTrack({ id: 'xxxxxxxxxxxxxxxxxxxxxx', name: 'X' });

  const env = setup({
    fakeOptions: {
      track: a,
      queue: [b, c, a, b, c, a, b, c],
    },
  });
  await env.signIn();
  env.client.start();
  await env.clock.flush();
  assert.deepEqual(env.client.queue.map(t => t.title), ['B', 'C']);

  // Offset cycle with manually queued X before repeating playlist.
  // Playing polls run every 3 s (0, 3, 6, ..., 18, 21), so the queue refreshes on the 21 s poll.
  env.fake.state.queue = [x, b, c, a, b, c, a];
  await env.clock.advance(20_000);
  assert.deepEqual(env.client.queue.map(t => t.title), ['B', 'C']);
  await env.clock.advance(1_000);
  assert.deepEqual(env.client.queue.map(t => t.title), ['X', 'B', 'C']);

  // Queue is NOT fetched again before 20 s without song change or next/previous/add.
  const qCountBefore = env.fake.count('GET', '/v1/me/player/queue');
  await env.clock.advance(12_000);
  assert.equal(env.fake.count('GET', '/v1/me/player/queue'), qCountBefore);

  // add() refreshes queue immediately.
  await env.client.add('spotify:track:dddddddddddddddddddddd');
  await env.clock.flush();
  assert.equal(env.fake.count('GET', '/v1/me/player/queue'), qCountBefore + 1);

  // Repeat-track padding collapses to empty queue on the next poll >= 20 s after add().
  env.fake.state.queue = [a, a, a, a, a];
  await env.clock.advance(21_000);
  assert.deepEqual(env.client.queue, []);

  // Two intentional copies of another track are preserved.
  env.fake.state.queue = [b, b, c];
  await env.clock.advance(21_000);
  assert.deepEqual(env.client.queue.map(t => t.title), ['B', 'B', 'C']);

  env.client.stop();
});

test('smooth position moves by clock and ignores backward corrections under 1 second', async () => {
  const env = setup({ fakeOptions: { is_playing: true, progress_ms: 10_000 } });
  await env.signIn();
  env.client.start();
  await env.clock.flush();
  assert.equal(env.client.position(), 10);

  await env.clock.advance(1_500);
  assert.equal(env.client.position(), 11.5);

  // Server answers 0.6s behind predicted 13s -> do not jump backwards.
  env.fake.state.progress_ms = 12_400;
  await env.clock.advance(1_500); // triggers 3s poll at 13s
  assert.equal(env.client.position(), 13);

  // Server answers 2.5s behind predicted 16s -> snap backwards.
  env.fake.state.progress_ms = 13_500;
  await env.clock.advance(3_000);
  assert.equal(env.client.position(), 13.5);
  env.client.stop();
});

test('polling intervals: 3s playing, 10s paused, 15s hidden, and once right after song end', async () => {
  const env = setup({
    fakeOptions: {
      is_playing: true,
      progress_ms: 178_000,
      track: createTrack({ id: '1111111111111111111111', duration_ms: 180_000 }),
    },
  });
  await env.signIn();
  env.client.start();
  await env.clock.flush();
  assert.equal(env.fake.count('GET', '/v1/me/player'), 1);

  // Predicted end is in 2s -> polls right after (~2.25s), before the 3s interval.
  await env.clock.advance(2_100);
  assert.equal(env.fake.count('GET', '/v1/me/player'), 1);
  await env.clock.advance(200);
  assert.equal(env.fake.count('GET', '/v1/me/player'), 2);

  // Normal playing interval is 3s.
  env.fake.state.track = createTrack({ id: '2222222222222222222222', duration_ms: 180_000 });
  env.fake.state.progress_ms = 0;
  await env.clock.advance(3_000);
  assert.equal(env.fake.count('GET', '/v1/me/player'), 3);

  // Paused interval is 10s.
  env.fake.state.is_playing = false;
  await env.clock.advance(3_000);
  assert.equal(env.fake.count('GET', '/v1/me/player'), 4);
  await env.clock.advance(9_000);
  assert.equal(env.fake.count('GET', '/v1/me/player'), 4);
  await env.clock.advance(1_000);
  assert.equal(env.fake.count('GET', '/v1/me/player'), 5);

  // Hidden interval is 15s.
  env.setVisible(false);
  env.fake.state.is_playing = true;
  await env.clock.advance(10_000);
  assert.equal(env.fake.count('GET', '/v1/me/player'), 6);
  await env.clock.advance(14_000);
  assert.equal(env.fake.count('GET', '/v1/me/player'), 6);
  await env.clock.advance(1_000);
  assert.equal(env.fake.count('GET', '/v1/me/player'), 7);
  env.client.stop();
});

test('optimistic volume ignores late old answer and confirms at 350ms and 1.5s', async () => {
  const env = setup({ fakeOptions: { device: createDevice({ volume_percent: 30 }) } });
  await env.signIn();
  env.client.start();
  await env.clock.flush();
  assert.equal(env.client.device.volume, 0.3);

  // Start a slow GET /me/player that will carry the old volume (30%).
  const releaseGet = env.fake.holdNext('GET', '/v1/me/player');
  await env.clock.advance(3_000);
  assert.equal(env.fake.count('GET', '/v1/me/player'), 2);

  // Change volume optimistically while that GET is still in flight.
  await env.client.setVolume(0.8);
  assert.equal(env.client.device.volume, 0.8);

  // Release the stale GET -> must NOT revert volume back to 0.3.
  releaseGet();
  await env.clock.flush();
  assert.equal(env.client.device.volume, 0.8);

  // Confirmation polls happen at ~350ms and ~1500ms.
  const before = env.fake.count('GET', '/v1/me/player');
  await env.clock.advance(350);
  assert.equal(env.fake.count('GET', '/v1/me/player'), before + 1);
  await env.clock.advance(1_150);
  assert.equal(env.fake.count('GET', '/v1/me/player'), before + 2);
  env.client.stop();
});

test('dragging volume and seek throttles to 250ms, delivers last value, and resists mid-drag polls', async () => {
  const env = setup({ fakeOptions: { device: createDevice({ volume_percent: 20 }), progress_ms: 10_000 } });
  await env.signIn();
  env.client.start();
  await env.clock.flush();

  // Drag volume rapidly over 180ms.
  const p1 = env.client.setVolume(0.4);
  await env.clock.advance(60);
  void env.client.setVolume(0.55);
  await env.clock.advance(60);
  void env.client.setVolume(0.7);
  await env.clock.advance(60);
  void env.client.setVolume(0.92);
  await p1;

  assert.equal(env.client.device.volume, 0.92);
  assert.equal(env.fake.count('PUT', '/v1/me/player/volume'), 1);

  // A poll arriving mid-drag must not make volume jump backwards.
  env.fake.state.device.volume_percent = 20;
  await env.clock.advance(40);
  assert.equal(env.client.device.volume, 0.92);

  // At t=250ms the final dragged value (92) is sent.
  await env.clock.advance(30);
  const volCalls = env.fake.forPath('PUT', '/v1/me/player/volume');
  assert.equal(volCalls.length, 2);
  assert.equal(volCalls[0].params.volume_percent, '40');
  assert.equal(volCalls[1].params.volume_percent, '92');

  // Same guarantee for seek dragging.
  const s1 = env.client.seek(30);
  await env.clock.advance(50);
  void env.client.seek(60);
  await env.clock.advance(50);
  void env.client.seek(95);
  await s1;
  assert.equal(env.fake.count('PUT', '/v1/me/player/seek'), 1);
  await env.clock.advance(150);
  const seekCalls = env.fake.forPath('PUT', '/v1/me/player/seek');
  assert.equal(seekCalls.length, 2);
  assert.equal(seekCalls[1].params.position_ms, '95000');
  env.client.stop();
});

test('429 Retry-After waits and recovers; QUOTA_EXCEEDED stops permanently without retrying', async () => {
  const env = setup();
  await env.signIn();
  env.fake.state.rateLimit = { retryAfter: 12, count: 1 };
  env.client.start();
  await env.clock.flush();
  assert.equal(env.client.problem, 'busy');
  assert.equal(env.fake.count('GET', '/v1/me/player'), 1);

  await env.clock.advance(11_000);
  assert.equal(env.fake.count('GET', '/v1/me/player'), 1);
  await env.clock.advance(1_000);
  assert.equal(env.fake.count('GET', '/v1/me/player'), 2);
  assert.equal(env.client.problem, '');

  // Now hit QUOTA_EXCEEDED.
  env.fake.state.quotaExceeded = true;
  await env.clock.advance(3_000);
  const afterQuota = env.fake.count('GET', '/v1/me/player');
  assert.equal(env.client.problem, 'quota');
  await env.clock.advance(120_000);
  assert.equal(env.fake.count('GET', '/v1/me/player'), afterQuota);
  assert.equal(env.clock.pendingCount(), 0);
});

test('errors back off exponentially up to 60s and never issue duplicate concurrent requests', async () => {
  const env = setup();
  await env.signIn();
  env.fake.failNext('network');
  env.fake.failNext({ status: 503 });
  env.fake.failNext('network');
  env.fake.failNext('network');
  env.fake.failNext('network');
  env.fake.failNext('network');

  env.client.start();
  await env.clock.flush();
  assert.equal(env.client.problem, 'offline');
  assert.equal(env.fake.count('GET', '/v1/me/player'), 1);

  // Backoff from base 10s (paused default before first answer): 20s -> 40s -> 60s.
  await env.clock.advance(19_999);
  assert.equal(env.fake.count('GET', '/v1/me/player'), 1);
  await env.clock.advance(1);
  assert.equal(env.fake.count('GET', '/v1/me/player'), 2);

  await env.clock.advance(39_999);
  assert.equal(env.fake.count('GET', '/v1/me/player'), 2);
  await env.clock.advance(1);
  assert.equal(env.fake.count('GET', '/v1/me/player'), 3);

  await env.clock.advance(59_999);
  assert.equal(env.fake.count('GET', '/v1/me/player'), 3);
  await env.clock.advance(1);
  assert.equal(env.fake.count('GET', '/v1/me/player'), 4);
  env.client.stop();

  // Deduplication: concurrent devices() calls send only one request.
  const dedupe = setup();
  await dedupe.signIn();
  const release = dedupe.fake.holdNext('GET', '/v1/me/player/devices');
  const d1 = dedupe.client.devices();
  const d2 = dedupe.client.devices();
  await dedupe.clock.flush();
  assert.equal(dedupe.fake.count('GET', '/v1/me/player/devices'), 1);
  release();
  const [r1, r2] = await Promise.all([d1, d2]);
  assert.equal(r1.length, 1);
  assert.equal(r2.length, 1);
});

test('discrete commands, transfer, and error rollback', async () => {
  const dev1 = createDevice({ id: 'dev-1', name: 'Desk', is_active: true });
  const dev2 = createDevice({ id: 'dev-2', name: 'TV', is_active: false });
  const env = setup({ fakeOptions: { device: dev1, devices: [dev1, dev2], is_playing: true } });
  await env.signIn();
  env.client.start();
  await env.clock.flush();

  await env.client.toggle();
  assert.equal(env.client.playing, false);
  await env.client.setShuffle(true);
  assert.equal(env.client.shuffle, true);
  await env.client.setRepeat('track');
  assert.equal(env.client.repeat, 'track');

  const list = await env.client.devices();
  assert.equal(list.length, 2);
  await env.client.transfer('dev-2');
  assert.equal(env.client.device.id, 'dev-2');
  const transferReq = env.fake.forPath('PUT', '/v1/me/player')[0];
  assert.deepEqual(JSON.parse(transferReq.body), { device_ids: ['dev-2'] });

  // Next and previous work and trigger queue refresh.
  const beforeQ = env.fake.count('GET', '/v1/me/player/queue');
  await env.client.next();
  assert.equal(env.client.track.title, 'Second Song');
  await env.clock.advance(350);
  assert.equal(env.fake.count('GET', '/v1/me/player/queue'), beforeQ + 1);
  await env.client.previous();
  assert.equal(env.client.position(), 0);

  env.client.stop();
});

test('slow in-flight volume PUT never overlaps and still delivers the final dragged value', async () => {
  const env = setup({ fakeOptions: { device: createDevice({ volume_percent: 10 }) } });
  await env.signIn();
  env.client.start();
  await env.clock.flush();

  const releasePut = env.fake.holdNext('PUT', '/v1/me/player/volume');
  const first = env.client.setVolume(0.3);
  await env.clock.advance(100);
  void env.client.setVolume(0.6);
  await env.clock.advance(200);
  void env.client.setVolume(0.85);
  // Still only 1 PUT in flight even though 300ms elapsed.
  assert.equal(env.fake.count('PUT', '/v1/me/player/volume'), 1);
  assert.equal(env.client.device.volume, 0.85);

  releasePut();
  await first;
  await env.clock.advance(0);
  const puts = env.fake.forPath('PUT', '/v1/me/player/volume');
  assert.equal(puts.length, 2);
  assert.equal(puts[0].params.volume_percent, '30');
  assert.equal(puts[1].params.volume_percent, '85');
  env.client.stop();
});

test('episode parsing, artwork allowlist, and volume/seek rollback on 403', async () => {
  const episode = {
    type: 'episode',
    id: '5555555555555555555555',
    uri: 'spotify:episode:5555555555555555555555',
    name: 'Episode One',
    show: { name: 'Good Show' },
    images: [
      { url: 'https://evil.example/cover.jpg', width: 999 },
      { url: 'http://i.scdn.co/insecure.jpg', width: 800 },
      { url: 'https://i.scdn.co/image/ok-300', width: 300 },
      { url: 'https://image-cdn-fa.spotifycdn.com/image/ok-640', width: 640 },
    ],
    external_urls: { spotify: 'https://open.spotify.com/episode/5555555555555555555555' },
    duration_ms: 120_000,
    explicit: true,
  };

  const env = setup({
    fakeOptions: {
      track: episode,
      device: createDevice({ volume_percent: 45 }),
      progress_ms: 25_000,
      is_playing: false,
      premium: false,
    },
  });
  await env.signIn();
  env.client.start();
  await env.clock.flush();

  assert.equal(env.client.track.kind, 'episode');
  assert.deepEqual(env.client.track.artists, ['Good Show']);
  assert.equal(env.client.track.album, 'Good Show');
  assert.equal(env.client.track.explicit, true);
  assert.equal(env.client.track.duration, 120);
  assert.deepEqual(env.client.track.artwork, [
    { url: 'https://image-cdn-fa.spotifycdn.com/image/ok-640', width: 640 },
    { url: 'https://i.scdn.co/image/ok-300', width: 300 },
  ]);

  await env.client.setVolume(0.9);
  assert.equal(env.client.device.volume, 0.45);
  assert.equal(env.client.problem, 'premium');

  await env.client.seek(80);
  assert.equal(env.client.position(), 25);
  env.client.stop();
});

test('error path never includes tokens in thrown messages', async () => {
  const env = setup({ redirectUri: 'http://localhost:3000/' });
  let message = '';
  try {
    await env.client.signIn();
  } catch (error) {
    message = error.message;
  }
  assert.ok(message.length > 0);
  assert.doesNotMatch(message, /acc_|ref_|code_/);
});
