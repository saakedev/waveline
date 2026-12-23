// Pictures of the running app: node tests/shots.cjs [name ...]   (needs `npm run dev`)
const { chromium } = require('playwright-core');
const { mkdirSync } = require('node:fs');
const path = require('node:path');

const origin = process.env.ORIGIN ?? 'http://localhost:5188/';
const out = path.join(__dirname, '..', 'shots');
const wide = { width: 1440, height: 900 };
const phone = { width: 390, height: 844 };
const demo = async page => { await page.getByRole('button', { name: 'Play a demo' }).click(); };
const scene = (id, at = 19) => ({ viewport: wide, store: { scene: id }, async run(page) {
  await demo(page);
  await page.waitForFunction(() => document.querySelector('.play')?.getAttribute('aria-label') === 'Pause');
  await page.waitForTimeout(at * 1000);
} });
const shots = {
  start: { viewport: wide, run: page => page.waitForTimeout(3500) },
  phone: { viewport: phone, run: page => page.waitForTimeout(3500) },
  strings: scene('strings'), planet: scene('planet'),
  title: scene('strings', 2.6),
  guide: { viewport: wide, async run(page) { await page.waitForTimeout(1500); await page.getByRole('button', { name: 'Listen to a tab' }).click(); await page.waitForTimeout(900); } },
  look: { ...scene('planet', 9), after: async page => { await page.mouse.move(700, 400); await page.keyboard.press('l'); await page.waitForTimeout(900); } },
  queue: { ...scene('planet', 9), after: async page => { await page.mouse.move(700, 400); await page.keyboard.press('q'); await page.waitForTimeout(900); } },
  controls: { ...scene('strings', 9), after: async page => { await page.mouse.move(1130, 860, { steps: 4 }); await page.waitForTimeout(900); } },
  'phone-playing': { ...scene('strings', 9), viewport: phone, after: async page => { await page.mouse.move(200, 300); await page.waitForTimeout(900); } },
};

// Spotify as it answers a signed-in Premium account, and a shared tab that hums, so both show without an account.
const song = (n, title, artist, seconds) => ({ id: `${n}`.repeat(22).slice(0, 22), uri: `spotify:track:${`${n}`.repeat(22).slice(0, 22)}`, name: title, type: 'track', duration_ms: seconds * 1000, explicit: false, artists: [{ name: artist }], external_urls: { spotify: `https://open.spotify.com/track/${`${n}`.repeat(22).slice(0, 22)}` }, album: { name: 'Test album', images: [{ url: `https://i.scdn.co/image/${n}`, width: 300, height: 300 }] } });
async function signedIn(page, { sound = true, premium = true } = {}) {
  const list = [song(1, 'A song Spotify names', 'The First Artist', 214), song(2, 'What really comes next', 'Second Artist, Third Artist', 187), song(3, 'And the one after that', 'Fourth Artist', 241), song(4, 'Queue goes on', 'Fifth Artist', 163)];
  const asked = [];
  const headers = { 'access-control-allow-origin': '*', 'access-control-allow-headers': '*', 'access-control-allow-methods': '*' };
  await page.route('https://accounts.spotify.com/api/token', route => route.fulfill({ headers, json: { access_token: 'a', token_type: 'Bearer', expires_in: 3600, refresh_token: 'r', scope: 'user-read-playback-state user-modify-playback-state user-read-currently-playing' } }));
  await page.route('https://i.scdn.co/**', route => route.fulfill({ contentType: 'image/svg+xml', body: `<svg xmlns="http://www.w3.org/2000/svg" width="300" height="300"><rect width="300" height="300" fill="hsl(${route.request().url().slice(-1) * 77} 70% 45%)"/><circle cx="150" cy="150" r="80" fill="#fff" opacity=".8"/></svg>` }));
  await page.route('https://api.spotify.com/v1/**', route => {
    const url = new URL(route.request().url());
    asked.push(`${route.request().method()} ${url.pathname.slice(3)}${url.search}`);
    if (route.request().method() === 'OPTIONS') return route.fulfill({ status: 204, headers });
    if (route.request().method() !== 'GET') return premium ? route.fulfill({ status: 204, headers }) : route.fulfill({ status: 403, headers, json: { error: { status: 403, message: 'Premium required', reason: 'PREMIUM_REQUIRED' } } });
    if (url.pathname.endsWith('/queue')) return route.fulfill({ headers, json: { currently_playing: list[0], queue: list.slice(1) } });
    return route.fulfill({ headers, json: { device: { id: 'd', name: 'Web Player (Chrome)', type: 'Computer', is_active: true, is_restricted: false, volume_percent: 70, supports_volume: true }, is_playing: true, progress_ms: 73000, timestamp: Date.now(), item: list[0], shuffle_state: false, repeat_state: 'off', currently_playing_type: 'track', actions: { disallows: {} } } });
  });
  await page.addInitScript(sound => {
    localStorage.setItem('waveline.spotify.refresh', JSON.stringify({ refreshToken: 'r', clientId: '0123456789abcdef0123456789abcdef', signedInAt: Date.now() }));
    navigator.mediaDevices.getDisplayMedia = async options => {
      window.asked = options;
      const context = new AudioContext(), out = context.createMediaStreamDestination(), gain = context.createGain();
      gain.connect(out);
      gain.gain.value = 0;
      for (const [type, hz] of [['sawtooth', 55], ['square', 220], ['sawtooth', 660], ['triangle', 1760]]) { const voice = context.createOscillator(); voice.type = type; voice.frequency.value = hz; voice.connect(gain); voice.start(); }
      if (sound) setInterval(() => { gain.gain.setValueAtTime(.4, context.currentTime); gain.gain.exponentialRampToValueAtTime(.02, context.currentTime + .4); }, 480);
      const picture = Object.assign(document.createElement('canvas'), { width: 2, height: 2 });
      picture.getContext('2d');
      const video = picture.captureStream().getVideoTracks()[0];
      video.getSettings = () => ({ displaySurface: 'browser' });
      const audio = out.stream.getAudioTracks()[0];
      audio.getSettings = () => ({ suppressLocalAudioPlayback: true, channelCount: 2, sampleRate: 48000 });
      return new MediaStream([video, audio]);
    };
  }, sound);
  return asked;
}
const ID = '0123456789abcdef0123456789abcdef';
const tab = (store = {}, before) => ({ viewport: wide, before, store: { scene: 'planet', guided: true, ...store }, async run(page) { await page.getByRole('button', { name: 'Listen to a tab' }).click(); await page.waitForTimeout(5000); await page.mouse.move(180, 400); await page.mouse.move(200, 420); await page.waitForTimeout(500); } });
const press = (...keys) => async page => { await page.mouse.move(700, 400); for (const key of keys) { await page.keyboard.press(key); await page.waitForTimeout(900); } };
Object.assign(shots, {
  skins: { ...scene('skull', 9), after: async page => { await press('l')(page); await page.getByRole('tab', { name: 'Skins' }).click(); await page.waitForTimeout(700); await page.getByRole('button', { name: 'Drowned' }).click(); await page.waitForTimeout(2500); } },
  mix: { ...scene('swarm', 9), after: async page => { await press('l')(page); await page.getByRole('tab', { name: 'Mix' }).click(); await page.waitForTimeout(700); } },
  warning: { ...scene('skull', 3), after: async page => { await press('m')(page); await page.waitForTimeout(600); } },
  tv: { ...scene('skull', 3), after: async page => { await press('m')(page); await page.getByRole('button', { name: 'Start TV mode' }).click(); await page.waitForTimeout(3000); } },
  spotify: tab({ spotify: ID }, signedIn),
  'spotify-queue': { ...tab({ spotify: ID }, signedIn), after: press('q') },
  'spotify-phone': { ...tab({ spotify: ID }, signedIn), viewport: phone },
  tab: tab({}, async page => { await signedIn(page); await page.addInitScript(() => localStorage.removeItem('waveline.spotify.refresh')); }),
  'tab-queue': { ...tab({}, async page => { await signedIn(page); await page.addInitScript(() => localStorage.removeItem('waveline.spotify.refresh')); }), after: press('q') },
  connect: { viewport: wide, run: async page => { await page.waitForTimeout(900); await page.keyboard.press('?'); await page.getByRole('button', { name: 'Set up Spotify' }).click(); await page.waitForTimeout(900); } },
  'connect-ready': { viewport: wide, store: { spotify: ID }, run: async page => { await page.waitForTimeout(900); await page.getByRole('button', { name: 'Connect Spotify' }).click(); await page.waitForTimeout(900); } },
  strobe: { ...scene('planet', 4), after: async page => { await press('l')(page); await page.getByRole('tab', { name: 'Mix' }).click(); await page.getByRole('button', { name: 'Strobe', exact: true }).click(); await page.waitForTimeout(700); } },
});
module.exports = { signedIn };
if (require.main === module) (async () => {
  mkdirSync(out, { recursive: true });
  const names = process.argv.slice(2).length ? process.argv.slice(2) : Object.keys(shots);
  const browser = await chromium.launch({ channel: 'chrome', headless: false, args: ['--headless=new', '--mute-audio', '--autoplay-policy=no-user-gesture-required', '--use-angle=d3d11', '--enable-gpu'] });
  // Three at a time keeps the graphics card quick enough for each.
  const queue = [...names];
  await Promise.all(Array.from({ length: 3 }, async () => {
    for (let name = queue.shift(); name; name = queue.shift()) {
      const { viewport, store, run, after, before } = shots[name];
      const page = await browser.newPage({ viewport });
      page.on('console', message => { if (['error', 'warning'].includes(message.type())) console.log(name, message.text().slice(0, 700)); });
      page.on('pageerror', error => console.log(name, 'ERROR', error.message));
      if (store) await page.addInitScript(value => localStorage.setItem('waveline.stage', JSON.stringify(value)), store);
      await before?.(page);
      await page.goto(origin);
      await page.waitForFunction(() => document.documentElement.dataset.ready);
      await run(page);
      await after?.(page);
      await page.screenshot({ path: path.join(out, `${name}.png`) });
      console.log('done', name);
      await page.close();
    }
  }));
  await browser.close();
})().catch(error => { console.error(error); process.exit(1); });
