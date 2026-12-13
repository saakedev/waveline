const assert = require('node:assert/strict');
const { createHash } = require('node:crypto');
const { readFile } = require('node:fs/promises');
const path = require('node:path');
const { before, after, test } = require('node:test');
const { chromium } = require('playwright-core');

const origin = 'https://saake.dev';
const callback = origin + '/lab/waveline/';
const subdomain = 'https://waveline.saake.dev/';
const track = '4cOdK2wGLETKBW3PvgPWqT';
const clientId = 'a'.repeat(32);
const app = path.resolve(__dirname, '..');
const policy = "default-src 'none'; script-src 'self' https://open.spotify.com https://embed-cdn.spotifycdn.com; style-src 'self'; connect-src https://accounts.spotify.com https://api.spotify.com; frame-src https://open.spotify.com; img-src 'self' data: https://i.scdn.co https://image-cdn-ak.spotifycdn.com https://image-cdn-fa.spotifycdn.com; form-action 'self'; base-uri 'none'";
const directPolicy = policy.replace("script-src 'self' https://open.spotify.com https://embed-cdn.spotifycdn.com", "script-src 'self'");
const html = (config = '') => '<!doctype html><html lang="en"><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><link rel="stylesheet" href="/style.css"><link rel="stylesheet" href="/spotify.css"><script defer src="/spotify.js"></script><main id="spotify-player" ' + config + '></main>';
const fakeEmbed = `
  window.onSpotifyIframeApiReady({ createController(element, options, callback) {
    const frame = document.createElement('iframe');
    frame.src = options.url.replace('open.spotify.com/', 'open.spotify.com/embed/');
    element.replaceWith(frame);
    const handlers = {};
    const controller = {
      addListener(event, listener) { handlers[event] = listener; },
      pause() {
        window.embedPauses = (window.embedPauses || 0) + 1;
        handlers.playback_update?.({ data: { isPaused: true, isBuffering: false } });
      },
      destroy() { frame.remove(); }
    };
    window.playEmbed = () => handlers.playback_update?.({ data: { isPaused: false, isBuffering: false } });
    callback(controller);
    queueMicrotask(() => handlers.ready?.());
  } });
`;
const chrome = process.env.CHROME_PATH
  ? { executablePath: process.env.CHROME_PATH }
  : { channel: 'chrome' };

let browser;
before(async () => {
  browser = await chromium.launch(chrome);
});
after(async () => browser?.close());

async function fixture(t, { real = false, config = '', blockedScript = false, fullApp = false } = {}) {
  const context = await browser.newContext();
  t.after(() => context.close());
  const page = await context.newPage();
  page.setDefaultTimeout(5000);
  await page.addInitScript(() => {
    window.spotifyPlays = 0;
    window.addEventListener('waveline:spotify-play', () => window.spotifyPlays++);
  });
  await page.route(/^https:\/\/(?:waveline\.)?saake\.dev\//, async route => {
    const url = new URL(route.request().url());
    if (url.pathname === '/lab/waveline/' && url.searchParams.has('code')) {
      // A document redirect lets Playwright intercept the second navigation too.
      const target = '/lab/waveline/r-0123456789ab/' + url.search.replaceAll('&', '&amp;').replaceAll('"', '&quot;');
      return route.fulfill({ contentType: 'text/html', body: '<meta http-equiv="refresh" content="0; url=' + target + '">' });
    }
    const asset = url.pathname.slice(1);
    if (['spotify.js', 'spotify.css', 'style.css', 'app.js', 'visualizer.js', 'beat.js'].includes(asset)) {
      return route.fulfill({
        contentType: asset.endsWith('.js') ? 'text/javascript' : 'text/css',
        body: await readFile(path.join(app, asset)),
      });
    }
    const body = fullApp ? await readFile(path.join(app, 'index.html')) : html(config);
    return route.fulfill({ contentType: 'text/html', headers: { 'content-security-policy': blockedScript ? directPolicy : policy }, body });
  });
  if (!real) {
    await page.route('https://open.spotify.com/embed/iframe-api/v1', route => blockedScript
      ? route.abort()
      : route.fulfill({ contentType: 'text/javascript', body: fakeEmbed }));
    await page.route(/^https:\/\/open\.spotify\.com\/embed\/(track|album|playlist)\//, route => route.fulfill({
      contentType: 'text/html', body: '<!doctype html><title>Synthetic Spotify embed</title>',
    }));
  }
  return page;
}

test('loads the default embed and validates pasted Spotify URLs', async t => {
  const page = await fixture(t);
  await page.goto(callback);
  const frame = page.locator('#spotify-player iframe');
  await frame.waitFor({ timeout: 4000 });
  assert.match(await frame.getAttribute('src'), new RegExp('/embed/track/' + track));
  assert.equal(await page.getByRole('button', { name: 'Connect Spotify' }).count(), 0);
  // Listening needs no developer setup: the client ID field stays behind the Advanced disclosure.
  assert.equal(await page.getByLabel('Spotify client ID').isVisible(), false);
  assert.equal(await page.locator('#spotify-advanced').evaluate(details => details.open), false);
  const link = page.getByRole('textbox', { name: 'Spotify link' });
  await link.fill('https://open.spotify.com.evil.invalid/track/' + track);
  await page.getByRole('button', { name: 'Load Spotify link' }).click();
  await page.getByText('Paste a Spotify track, album, or playlist link.').waitFor();
  assert.match(await frame.getAttribute('src'), /\/embed\/track\//);
  for (const type of ['album', 'playlist', 'track']) {
    await link.fill('https://open.spotify.com/intl-de/' + type + '/' + track + '?si=ignored');
    await page.getByRole('button', { name: 'Load Spotify link' }).click();
    await page.locator('iframe[src*="/embed/' + type + '/"]').waitFor();
  }
  await page.evaluate(() => window.playEmbed());
  await page.evaluate(() => window.playEmbed());
  assert.equal(await page.evaluate(() => window.spotifyPlays), 1);
  await page.evaluate(() => document.querySelector('main').dispatchEvent(new CustomEvent('waveline:local-play', { bubbles: true })));
  assert.equal(await page.evaluate(() => window.embedPauses), 1);
});

test('switches between real local audio and the direct iframe when CSP blocks the SDK', async t => {
  const page = await fixture(t, { blockedScript: true, fullApp: true });
  await page.goto(subdomain);
  const frame = page.locator('#spotify-embed iframe');
  await frame.waitFor();
  const first = await frame.elementHandle();
  const originalFrame = await first.contentFrame();
  const originalDetached = page.waitForEvent('framedetached', { predicate: candidate => candidate === originalFrame });
  await page.getByRole('button', { name: 'Play demo' }).click();
  await frame.waitFor({ state: 'detached' });
  await originalDetached;
  assert.equal(originalFrame.isDetached(), true);
  assert.equal(await page.getByRole('button', { name: 'Pause track' }).count(), 1);

  const url = 'https://open.spotify.com/album/' + track;
  await page.getByRole('textbox', { name: 'Spotify link' }).fill(url);
  await page.getByRole('button', { name: 'Load Spotify link' }).click();
  assert.equal(await frame.count(), 0);
  assert.equal(await page.getByRole('link', { name: 'Open in Spotify' }).getAttribute('href'), url);

  await page.evaluate(() => {
    window.addEventListener('waveline:spotify-play', () => {
      window.stateBeforeRestore = {
        playLabel: document.getElementById('live-play').textContent,
        hasFrame: Boolean(document.querySelector('#spotify-embed iframe')),
      };
    }, { once: true });
  });
  const switchButton = page.getByRole('button', { name: 'Switch to Spotify' });
  await switchButton.focus();
  await page.keyboard.press('Enter');
  await page.getByRole('button', { name: 'Play demo' }).waitFor();
  await frame.waitFor();
  assert.match(await frame.getAttribute('src'), /\/embed\/album\//);
  assert.deepEqual(await page.evaluate(() => window.stateBeforeRestore), { playLabel: 'Play demo', hasFrame: false });
  assert.equal(await page.evaluate(() => window.spotifyPlays), 1);
  assert.equal(await switchButton.isVisible(), false);
  assert.equal(await page.getByRole('button', { name: 'Pause track' }).count(), 0);
  await page.getByRole('button', { name: 'Play demo' }).click();
  await frame.waitFor({ state: 'detached' });
  assert.equal(await switchButton.isEnabled(), true);
});

test('does not mount a direct player after local playback starts during the SDK load', async t => {
  const page = await fixture(t, { fullApp: true });
  let release;
  const hold = new Promise(resolve => { release = resolve; });
  await page.route('https://open.spotify.com/embed/iframe-api/v1', async route => {
    await hold;
    return route.abort();
  });
  await page.goto(subdomain, { waitUntil: 'domcontentloaded' });
  await page.getByRole('button', { name: 'Play demo' }).click();
  release();
  await page.getByRole('button', { name: 'Switch to Spotify' }).waitFor();
  assert.equal(await page.locator('#spotify-embed iframe').count(), 0);
  assert.equal(await page.getByRole('button', { name: 'Pause track' }).count(), 1);
});

test('shows the selected track and fallback link while Spotify is unreachable', async t => {
  const page = await fixture(t, { blockedScript: true });
  await page.route(/^https:\/\/open\.spotify\.com\/embed\/track\//, () => {});
  await page.goto(callback, { waitUntil: 'domcontentloaded' });
  await page.getByText('Never Gonna Give You Up', { exact: true }).waitFor({ timeout: 1000 });
  assert.equal(await page.getByRole('link', { name: 'Open in Spotify' }).getAttribute('href'), 'https://open.spotify.com/track/' + track);
  assert.equal(await page.getByRole('button', { name: 'Connect Spotify' }).count(), 0);
  await page.getByText('Loading Spotify player…').waitFor({ timeout: 1000 });
  assert.equal(await page.locator('#spotify-player iframe').isVisible(), false);
  await page.getByText('Advanced: remote control', { exact: true }).click();
  await page.getByLabel('Spotify client ID').waitFor();
});

async function authorize(page, entry, redirect, manual = false) {
  await page.route('https://accounts.spotify.com/authorize?**', route => route.fulfill({ body: 'Synthetic authorization' }));
  await page.goto(entry);
  if (manual) {
    await page.getByText('Advanced: remote control', { exact: true }).click();
    await page.getByLabel('Spotify client ID').fill(clientId);
  }
  await page.getByRole('button', { name: 'Connect Spotify' }).click();
  await page.waitForURL('https://accounts.spotify.com/authorize?**', { timeout: 4000 });
  const query = new URL(page.url()).searchParams;
  assert.equal(query.get('client_id'), clientId);
  assert.equal(query.get('redirect_uri'), redirect);
  assert.equal(query.get('code_challenge_method'), 'S256');
  assert.equal(query.get('scope'), 'user-read-playback-state user-modify-playback-state');
  assert.match(query.get('state'), /^[\w-]{43}$/);
  return query;
}

test('uses a stable legacy callback and controls a synthetic active device', async t => {
  const page = await fixture(t);
  const query = await authorize(page, origin + '/lab/waveline-v42/', callback, true);
  let exchange = false;
  let refreshes = 0;
  let playing = false;
  let volume = 54;
  let active = false;
  let rateLimited = false;
  let authExpired = false;
  const commands = [];
  const cors = { 'access-control-allow-origin': origin, 'access-control-allow-headers': 'authorization, content-type', 'access-control-allow-methods': 'GET, POST, PUT' };
  await page.route('https://accounts.spotify.com/api/token', async route => {
    const body = new URLSearchParams(route.request().postData());
    assert.equal(body.has('client_secret'), false);
    if (body.get('grant_type') === 'authorization_code') {
      assert.equal(body.get('redirect_uri'), callback);
      assert.equal(body.get('code'), 'synthetic-code');
      assert.equal(createHash('sha256').update(body.get('code_verifier')).digest('base64url'), query.get('code_challenge'));
      exchange = true;
    } else {
      assert.equal(body.get('grant_type'), 'refresh_token');
      assert.ok(body.get('refresh_token') === 'synthetic-refresh');
      refreshes++;
    }
    await route.fulfill({ headers: cors, json: { access_token: 'synthetic-access', refresh_token: 'synthetic-refresh', expires_in: 3600 } });
  });
  await page.route('https://i.scdn.co/image/synthetic', route => route.fulfill({ status: 204 }));
  await page.route(/^https:\/\/api\.spotify\.com\/v1\/me\/player(?:[/?]|$)/, async route => {
    const req = route.request();
    if (req.method() === 'OPTIONS') return route.fulfill({ headers: cors, status: 204 });
    assert.ok(req.headers().authorization === 'Bearer synthetic-access');
    const url = new URL(req.url());
    const endpoint = url.pathname.slice('/v1/me/player'.length);
    if (req.method() === 'GET') {
      if (authExpired) {
        authExpired = false;
        return route.fulfill({ headers: cors, status: 401 });
      }
      if (!active) return route.fulfill({ headers: cors, status: 204 });
      return route.fulfill({ headers: cors, json: {
        is_playing: playing,
        device: { id: 'synthetic-device', is_active: true, name: 'Test speaker', supports_volume: true, volume_percent: volume },
        item: { name: 'Test track', artists: [{ name: 'Test artist' }], album: { name: 'Test album', images: [{ url: 'https://i.scdn.co/image/synthetic' }] } },
      } });
    }
    assert.equal(url.searchParams.get('device_id'), 'synthetic-device');
    commands.push([req.method(), endpoint]);
    if (endpoint === '/play') playing = true;
    if (endpoint === '/pause') playing = false;
    if (endpoint === '/volume') volume = Number(url.searchParams.get('volume_percent'));
    if (rateLimited) return route.fulfill({ headers: { ...cors, 'retry-after': '30' }, status: 429 });
    await route.fulfill({ headers: cors, status: 204 });
  });
  await page.goto(callback + '?code=synthetic-code&state=' + query.get('state'));
  await page.getByText(/open Spotify on a device/i).waitFor();
  assert.equal(page.url(), callback + 'r-0123456789ab/');
  assert.ok(exchange);
  active = true;
  authExpired = true;
  await page.getByRole('button', { name: 'Refresh Spotify' }).click();
  await page.getByText('Test track', { exact: true }).waitFor();
  assert.equal(refreshes, 1);
  await page.getByText(/Test speaker/).waitFor();
  assert.equal(await page.getByRole('img', { name: 'Test album cover' }).getAttribute('src'), 'https://i.scdn.co/image/synthetic');
  const play = page.getByRole('button', { name: 'Play Spotify' });
  await play.click();
  const pause = page.getByRole('button', { name: 'Pause Spotify' });
  await pause.waitFor();
  assert.equal(await page.evaluate(() => window.spotifyPlays), 1);
  await page.evaluate(() => window.dispatchEvent(new CustomEvent('waveline:local-play')));
  await play.waitFor();
  for (const label of ['Previous track', 'Next track']) {
    await page.getByRole('button', { name: label }).click();
  }
  const slider = page.getByRole('slider', { name: 'Spotify device volume' });
  await page.locator('#spotify-volume:enabled').waitFor();
  await slider.focus();
  const volumeResponse = page.waitForResponse(response => response.url().includes('/volume'));
  await slider.press('ArrowRight');
  await volumeResponse;
  assert.equal(volume, 55);
  assert.deepEqual(commands, [['PUT', '/play'], ['PUT', '/pause'], ['POST', '/previous'], ['POST', '/next'], ['PUT', '/volume']]);
  rateLimited = true;
  await page.getByRole('button', { name: 'Next track' }).click();
  await page.getByText(/Spotify is limiting requests/i).waitFor();
  assert.equal(await page.locator('#spotify-advanced').evaluate(details => details.open), true, 'A session keeps its controls open');
  await page.getByRole('button', { name: 'Disconnect Spotify' }).click();
  await page.getByRole('button', { name: 'Connect Spotify' }).waitFor();
});

test('rejects mismatched OAuth state at the subdomain root', async t => {
  const page = await fixture(t, { config: 'data-spotify-client-id="' + clientId + '"' });
  await authorize(page, subdomain, subdomain);
  let exchanged = false;
  await page.route('https://accounts.spotify.com/api/token', route => {
    exchanged = true;
    return route.abort();
  });
  await page.goto(subdomain + '?code=synthetic-code&state=wrong&keep=1');
  await page.getByText(/could not verify the Spotify sign-in/i).waitFor();
  assert.equal(page.url(), subdomain + '?keep=1');
  assert.equal(exchanged, false);
});

test('handles a correctly signed-in tab declining access on the subdomain', async t => {
  const page = await fixture(t, { config: 'data-spotify-client-id="' + clientId + '"' });
  const query = await authorize(page, subdomain, subdomain);
  let exchanged = false;
  await page.route('https://accounts.spotify.com/api/token', route => {
    exchanged = true;
    return route.abort();
  });
  await page.goto(subdomain + '?error=access_denied&state=' + query.get('state'));
  await page.getByText('Spotify sign-in was cancelled or denied.').waitFor();
  assert.equal(page.url(), subdomain);
  assert.equal(exchanged, false);
  assert.equal(await page.getByRole('button', { name: 'Connect Spotify' }).isEnabled(), true);
});

async function livePlayer(page) {
  const loaded = page.waitForResponse(response => /^https:\/\/open\.spotify\.com\/embed\/track\//.test(response.url()), { timeout: 20000 });
  await page.goto(subdomain, { waitUntil: 'domcontentloaded' });
  assert.equal((await loaded).status(), 200);
  const player = page.frameLocator('#spotify-player iframe');
  const play = player.getByRole('button', { name: /^(play|play preview)$/i }).first();
  await play.waitFor({ timeout: 20000 });
  assert.match(await page.locator('#spotify-player iframe').getAttribute('allow'), /encrypted-media/);
  return play;
}

test('renders the real official default track under strict CSP', { skip: !process.argv.includes('--live') }, async t => {
  const page = await fixture(t, { real: true, fullApp: true });
  await livePlayer(page);
  if (process.argv.includes('--visual')) {
    for (const width of [1280, 390]) {
      await page.setViewportSize({ width, height: 900 });
      assert.equal(await page.evaluate(() => document.documentElement.scrollWidth), width);
      await page.frameLocator('#spotify-player iframe').getByText('Never Gonna Give You Up', { exact: true }).first().waitFor();
      const player = await page.locator('#spotify-player').boundingBox();
      const listener = await page.locator('#listener').boundingBox();
      assert.ok(width === 1280 ? player.x > listener.x + listener.width : player.y > listener.y + listener.height);
      await page.waitForTimeout(350);
      await page.screenshot({ path: path.join(require('node:os').tmpdir(), 'waveline-spotify-' + width + '.png') });
    }
  }
});

test('checks whether the real anonymous embed enters its playing state', { skip: !process.argv.includes('--live-playback') }, async t => {
  const page = await fixture(t, { real: true, fullApp: true });
  const play = await livePlayer(page);
  await play.click();
  const frame = page.frameLocator('#spotify-player iframe');
  await frame.getByRole('button', { name: /^(pause|pause preview)$/i }).waitFor({ timeout: 8000 });
});

test('switches actual playback with the official direct iframe under strict CSP', { skip: !process.argv.includes('--live-playback') }, async t => {
  const page = await fixture(t, { real: true, fullApp: true, blockedScript: true });
  const play = await livePlayer(page);
  await play.click();
  const frame = page.frameLocator('#spotify-embed iframe');
  await frame.getByRole('button', { name: /^(pause|pause preview)$/i }).waitFor({ timeout: 8000 });
  const oldFrame = await (await page.locator('#spotify-embed iframe').elementHandle()).contentFrame();
  const oldDetached = page.waitForEvent('framedetached', { predicate: candidate => candidate === oldFrame });
  await page.getByRole('button', { name: 'Play demo' }).click();
  await page.locator('#spotify-embed iframe').waitFor({ state: 'detached' });
  await oldDetached;
  assert.equal(oldFrame.isDetached(), true);
  assert.equal(await page.getByRole('button', { name: 'Pause track' }).count(), 1);
  if (process.argv.includes('--visual')) {
    await page.locator('#spotify-player').screenshot({ path: path.join(require('node:os').tmpdir(), 'waveline-spotify-switch.png') });
  }
  await page.getByRole('button', { name: 'Switch to Spotify' }).click();
  await page.getByRole('button', { name: 'Play demo' }).waitFor();
  await frame.getByRole('button', { name: /^(play|play preview)$/i }).first().waitFor({ timeout: 20000 });
});
