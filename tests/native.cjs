// Logging in with Spotify and playing a song on this page: node tests/native.cjs   (needs `npm run dev`)
// Spotify is a stand-in: its login page sends people straight back, and its player hums in a frame on another address.
// The rest is real: the browser shares this very tab, and Waveline has to hear the frame through it.
const { chromium } = require('playwright-core');
const http = require('node:http');
const path = require('node:path');
const origin = process.env.ORIGIN ?? 'http://127.0.0.1:5188/';
// A muted browser shares silence, so the two checks that listen are left out unless a person at the speakers asks: SOUND=1.
const sound = process.env.SOUND === '1';
const ID = '0123456789abcdef0123456789abcdef';
const results = [];
const check = (name, ok, more = '') => { results.push(Boolean(ok)); console.log(ok ? 'ok  ' : 'FAIL', name, ok ? '' : more); };
const until = async (test, ms = 8000) => { for (const end = Date.now() + ms; Date.now() < end;) { if (await test()) return true; await new Promise(done => setTimeout(done, 80)); } return false; };
const cors = { 'access-control-allow-origin': '*', 'access-control-allow-headers': '*', 'access-control-allow-methods': '*' };
const id = n => String(n).repeat(22).slice(0, 22);
const NAMES = ['Night Drive', 'The Long Way Down', 'Teeth', 'Slow Orbit', 'Paper Lungs', 'Hollow Sun', 'Undertow', 'Glass Animals at Dawn and Other Very Long Titles'];
const song = n => ({ id: id(n), uri: `spotify:track:${id(n)}`, name: NAMES[n - 1], type: 'track', duration_ms: 180000 + n * 7000, is_playable: true, artists: [{ name: ['Mira Holt', 'Low Tide', 'Saint Ovid'][n % 3] }], album: { name: 'Album', images: [{ url: `https://i.scdn.co/image/${n}`, width: 300 }] }, external_urls: { spotify: `https://open.spotify.com/track/${id(n)}` } });
const list = (n, name, total) => ({ id: id(n), uri: `spotify:playlist:${id(n)}`, name, owner: { display_name: 'you' }, images: [{ url: `https://i.scdn.co/image/${n}`, width: 300 }], items: { total }, external_urls: { spotify: `https://open.spotify.com/playlist/${id(n)}` } });
const songs = NAMES.map((_, i) => song(i + 1));

// What the frame plays: a beat with some bass, loud enough to see.
const FRAME = `<script>const c=new AudioContext(),g=c.createGain(),v=c.createGain();g.gain.value=0;g.connect(v).connect(c.destination);
for(const [t,h] of [['sawtooth',55],['square',220],['sawtooth',660],['triangle',1760]]){const o=c.createOscillator();o.type=t;o.frequency.value=h;o.connect(g);o.start()}
let on=false;setInterval(()=>{if(!on)return;g.gain.setValueAtTime(.35,c.currentTime);g.gain.exponentialRampToValueAtTime(.02,c.currentTime+.4)},480);
onmessage=e=>{if(e.data.play!=null){on=e.data.play;c.resume();if(!on){g.gain.cancelScheduledValues(0);g.gain.setValueAtTime(0,c.currentTime)}}if(e.data.volume!=null)v.gain.value=e.data.volume}</script>`;
const SDK = port => `window.Spotify={Player:class{constructor(o){this.o=o;this.l={}}addListener(n,f){this.l[n]=f}async connect(){const f=document.createElement('iframe');f.allow='autoplay; encrypted-media';f.style.cssText='position:absolute;width:0;height:0;border:0';f.src='http://localhost:${port}/';document.body.append(f);await new Promise(r=>f.onload=r);this.f=f;this.setVolume(this.o.volume);
await new Promise(r=>this.o.getOAuthToken(r));if(window.fakeSdk?.fail){setTimeout(()=>this.l[window.fakeSdk.fail]?.({message:'x'}),50);return true}window.sdk=this;setTimeout(()=>this.l.ready({device_id:'here'}),120);return true}disconnect(){this.f?.remove()}async activateElement(){window.touched=(window.touched??0)+1}async setVolume(v){this.f?.contentWindow.postMessage({volume:v},'*')}play(on){this.f.contentWindow.postMessage({play:on},'*');this.l.player_state_changed?.({paused:!on})}}};window.onSpotifyWebPlaybackSDKReady()`;

async function spotify(page, port, { sdkFails = '', playlistsClosed = false, onPhone = false } = {}) {
  const asked = [];
  const now = { track: null, playing: false, since: 0, queue: [], device: 'here' };
  if (onPhone) Object.assign(now, { track: songs[2], playing: true, since: Date.now(), queue: songs.slice(3), device: 'phone' });
  await page.addInitScript(fail => { window.fakeSdk = { fail }; }, sdkFails);
  await page.route('https://sdk.scdn.co/spotify-player.js', route => route.fulfill({ contentType: 'text/javascript', body: SDK(port) }));
  await page.route('https://i.scdn.co/**', route => { const n = Number(route.request().url().slice(-1)) || 0; return route.fulfill({ contentType: 'image/svg+xml', headers: cors, body: `<svg xmlns="http://www.w3.org/2000/svg" width="300" height="300"><rect width="300" height="300" fill="hsl(${n * 47} 60% ${20 + n * 4}%)"/><circle cx="${90 + n * 16}" cy="150" r="${40 + n * 9}" fill="hsl(${n * 47 + 40} 80% 62%)"/></svg>` }); });
  await page.route('https://accounts.spotify.com/authorize**', route => {
    const url = new URL(route.request().url());
    asked.push(`LOGIN ${url.searchParams.get('scope')} ${url.searchParams.get('redirect_uri')}`);
    return route.fulfill({ status: 302, headers: { location: `${url.searchParams.get('redirect_uri')}?code=abc&state=${url.searchParams.get('state')}` } });
  });
  await page.route('https://accounts.spotify.com/api/token', route => route.fulfill({ headers: cors, json: { access_token: 'a', token_type: 'Bearer', expires_in: 3600, refresh_token: 'r' } }));
  await page.route('https://api.spotify.com/v1/**', async route => {
    const request = route.request(), url = new URL(request.url()), where = url.pathname.slice(3), body = request.postData() ? JSON.parse(request.postData()) : null;
    if (request.method() === 'OPTIONS') return route.fulfill({ status: 204, headers: cors });
    asked.push(`${request.method()} ${where}${url.search}${body ? ` ${JSON.stringify(body)}` : ''}`);
    const json = data => route.fulfill({ headers: cors, json: data });
    if (request.method() !== 'GET') {
      if (where === '/me/player/play') {
        if (body) { const first = body.offset?.uri ?? body.uris?.[0] ?? songs[0].uri; now.track = songs.find(({ uri }) => uri === first); now.queue = songs.slice(songs.indexOf(now.track) + 1); now.since = Date.now(); }
        now.playing = true;
        now.device = 'here';
      }
      if (where === '/me/player' && body?.device_ids) { now.device = body.device_ids[0]; now.playing = body.play !== false; }
      if (where === '/me/player/pause') now.playing = false;
      if (where === '/me/player/next') { now.track = now.queue.shift(); now.since = Date.now(); }
      await page.evaluate(on => window.sdk?.play(on), now.playing).catch(() => {});
      return route.fulfill({ status: 204, headers: cors });
    }
    if (where === '/me/player') return now.track ? json({ device: { id: now.device, name: now.device === 'here' ? 'Waveline' : 'My phone', type: now.device === 'here' ? 'Computer' : 'Smartphone', is_active: true, is_restricted: false, volume_percent: 70, supports_volume: true }, is_playing: now.playing, progress_ms: now.playing ? Date.now() - now.since : 0, item: now.track, shuffle_state: false, repeat_state: 'off', actions: { disallows: {} } }) : route.fulfill({ status: 204, headers: cors });
    if (where === '/me/player/queue') return json({ currently_playing: now.track, queue: now.queue });
    if (where === '/me/playlists') return playlistsClosed ? route.fulfill({ status: 403, headers: cors, json: { error: { status: 403 } } }) : json({ items: [list(2, 'Late, loud', 48), list(3, 'Kitchen at 2am', 112), list(5, 'Songs for driving nowhere in particular', 31), list(7, 'Sleep', 9)], total: 4, next: null });
    if (/^\/playlists\/\w+\/items$/.test(where)) return json({ items: songs.map(item => ({ item })), next: null });
    if (where === '/me/tracks') return json({ items: songs.slice(2).map(track => ({ track })), next: null });
    if (where === '/search') return Number(url.searchParams.get('limit')) > 10 ? route.fulfill({ status: 400, headers: cors, json: {} }) : json(url.searchParams.get('q') === 'zzzz' ? { tracks: { items: [] }, albums: { items: [] }, playlists: { items: [] } } : { tracks: { items: songs.slice(1, 5) }, albums: { items: [{ ...list(6, 'Hollow Sun', 11), uri: `spotify:album:${id(6)}`, artists: [{ name: 'Low Tide' }] }] }, playlists: { items: [null, list(4, 'Teeth and nails', 20)] } });
    return route.fulfill({ status: 404, headers: cors, json: {} });
  });
  return asked;
}
module.exports = { spotify, FRAME, ID };

if (require.main === module) (async () => {
  const server = http.createServer((_, answer) => { answer.setHeader('content-type', 'text/html'); answer.end(FRAME); });
  await new Promise(done => server.listen(0, done));
  const { port } = server.address();
  const browser = await chromium.launch({ channel: 'chrome', headless: false, args: ['--headless=new', ...(sound ? [] : ['--mute-audio']), '--auto-accept-this-tab-capture', '--autoplay-policy=no-user-gesture-required', '--use-angle=d3d11', '--enable-gpu'] });
  const fresh = async (options, viewport = { width: 1440, height: 900 }, store = {}) => {
    const page = await (await browser.newContext({ viewport })).newPage();
    page.setDefaultTimeout(15000);
    page.on('pageerror', error => check(`no errors on the page (${error.message})`, false));
    const asked = await spotify(page, port, options);
    await page.addInitScript(([id, store]) => { if (!localStorage.getItem('waveline.stage')) localStorage.setItem('waveline.stage', JSON.stringify({ spotify: id, scene: 'planet', volume: .3, ...store })); }, [ID, store]);
    await page.goto(origin);
    await page.waitForSelector('html[data-ready]', { state: 'attached' });
    return { page, asked };
  };
  const shot = (page, name) => page.screenshot({ path: path.join(__dirname, '..', 'shots', `native-${name}.png`) });
  const loud = page => page.evaluate(() => Number(document.documentElement.style.getPropertyValue('--loud')));
  // `node tests/native.cjs first` or `second` runs one half, so that both can run side by side.
  const half = process.argv[2] ?? '';
  try { if (half !== 'second') {
    const { page, asked } = await fresh();
    const login = page.getByRole('button', { name: /^Log in with Spotify/ });
    check('the start screen offers the login', await until(async () => await login.count() === 1));
    await page.waitForTimeout(1200); await shot(page, 'start');
    await login.click();
    check('one tap goes to Spotify and back, with the music open', await until(async () => await page.locator('.panel[aria-label="Spotify"]').count() === 1));
    check('it asks for what the player needs, and comes back to this address', asked.some(line => line.startsWith('LOGIN') && line.includes('streaming') && line.endsWith(origin)), asked[0]);
    check('nothing of the login is left in the address', !/code=|state=/.test(page.url()), page.url());
    const panel = page.locator('.panel');
    check('playlists show', await until(async () => /Liked Songs.*Late, loud.*48 songs.*Kitchen at 2am/s.test(await panel.textContent())), await panel.textContent());
    await page.waitForTimeout(700); await shot(page, 'playlists');
    await panel.getByLabel('Search Spotify').fill('teeth');
    check('search finds songs, albums and playlists', await until(async () => /The Long Way Down.*Hollow Sun.*Teeth and nails/s.test(await panel.textContent())), await panel.textContent());
    check('a word is asked once, not letter by letter', asked.filter(line => line.startsWith('GET /search')).length === 1);
    await panel.getByLabel('Search Spotify').fill('');
    await panel.getByRole('button', { name: /^Late, loud/ }).click();
    check('a playlist opens', await until(async () => /Night Drive.*Undertow/s.test(await panel.textContent())));
    await page.waitForTimeout(500); await shot(page, 'songs');
    await panel.getByRole('button', { name: /^Teeth/ }).click();
    const share = page.getByRole('button', { name: 'Share this tab and play' });
    check('the first time, it says what the browser will ask', await until(async () => await share.count() === 1) && !asked.some(line => line.startsWith('PUT /me/player/play')));
    await page.waitForTimeout(500); await shot(page, 'hearing');
    await share.click();
    check('the song that was tapped plays, inside its playlist', await until(() => asked.some(line => line.startsWith('PUT /me/player/play?device_id=here') && line.includes(`spotify:playlist:${id(2)}`) && line.includes(id(3)))), asked.join('\n'));
    check('the deck names it', await until(async () => (await page.locator('.now-words strong').textContent()) === 'Teeth'));
    if (sound) check('Waveline hears Spotify’s frame through the shared tab', await until(async () => await loud(page) > .12), String(await loud(page)));
    let quiet = 0; for (let i = 0; i < 20; i++) { quiet = Math.max(quiet, await loud(page)); await page.waitForTimeout(60); }
    await page.getByRole('slider', { name: 'Volume' }).fill('1');
    await page.waitForTimeout(900);
    let full = 0; for (let i = 0; i < 20; i++) { full = Math.max(full, await loud(page)); await page.waitForTimeout(60); }
    if (sound) check('the picture is as bright at a low volume as at full', quiet > full * .6, JSON.stringify({ quiet, full }));
    await page.keyboard.press('Escape'); await page.waitForTimeout(3500); await page.mouse.move(700, 500); await page.waitForTimeout(300); await shot(page, 'playing');
    await page.getByRole('button', { name: 'Pause', exact: true }).click();
    check('pausing stops the sound', await until(async () => asked.some(line => line.startsWith('PUT /me/player/pause')) && await loud(page) < .02), `${await loud(page)} ${asked.slice(-6).join(' ; ')}`);
    await page.getByRole('button', { name: 'Play', exact: true }).click();
    await page.getByRole('button', { name: 'Next song' }).click();
    check('next plays the next one', await until(async () => (await page.locator('.now-words strong').textContent()) === 'Slow Orbit'));
    await page.getByRole('button', { name: 'Stop listening' }).click();
    check('stopping goes back to the start', await until(async () => await page.getByRole('button', { name: /^Play from Spotify/ }).count() === 1));
    await page.getByRole('button', { name: /^Play from Spotify/ }).click();
    await panel.getByRole('button', { name: /^Liked Songs/ }).click();
    await until(async () => /Teeth/.test(await panel.textContent()));
    await panel.getByRole('button', { name: 'Play Liked Songs' }).click();
    check('the liked songs play, and nothing is explained twice', await until(async () => asked.some(line => line.includes('"uris"')) && await page.locator('dialog[open]').count() === 0));

    }
    if (half === 'first') throw null;
    const free = await fresh({ sdkFails: 'account_error' }, undefined, { heard: true });
    await free.page.getByRole('button', { name: /^Log in with Spotify/ }).click();
    check('without Premium it says so', await until(async () => /only plays here for Premium/.test(await free.page.locator('.panel').textContent().catch(() => ''))));
    const closed = await fresh({ playlistsClosed: true }, undefined, { heard: true });
    await closed.page.getByRole('button', { name: /^Log in with Spotify/ }).click();
    await until(async () => await closed.page.locator('.panel').count() === 1);
    check('nobody is thrown out when a list is closed', await until(async () => /Liked Songs/.test(await closed.page.locator('.panel').textContent())));
    const away = await fresh({ onPhone: true }, undefined, { heard: true });
    await away.page.getByRole('button', { name: /^Log in with Spotify/ }).click();
    const move = away.page.locator('.panel').getByRole('button', { name: /Move “Teeth” here/ });
    check('what plays on the phone is offered', await until(async () => await move.count() === 1 && /Playing on My phone/.test(await move.textContent())));
    await away.page.waitForTimeout(500); await shot(away.page, 'away');
    await move.click();
    check('one tap brings it here, from where it was', await until(() => away.asked.some(line => line.startsWith('PUT /me/player {') && line.includes('"here"') && line.includes('"play":true'))) && !away.asked.some(line => line.startsWith('PUT /me/player/play')), away.asked.slice(-5).join(' ; '));
    check('and then it is not offered again', await until(async () => await move.count() === 0 && (await away.page.locator('.now-words strong').textContent()) === 'Teeth'));
    const phone = await fresh({}, { width: 390, height: 844 }, { heard: true });
    await phone.page.getByRole('button', { name: /^Log in with Spotify/ }).click();
    await until(async () => /Late, loud/.test(await phone.page.locator('.panel').textContent().catch(() => '')));
    await phone.page.waitForTimeout(700); await shot(phone.page, 'narrow');
  } catch (error) { if (error) check(error.message.split('\n').slice(0, 12).join(' | '), false); }
  await browser.close();
  server.close();
  console.log(`${results.filter(Boolean).length} of ${results.length} passed${sound ? '' : ', 2 that need sound left out'}`);
  process.exit(results.every(Boolean) ? 0 : 1);
})();
