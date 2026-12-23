// The real thing: a second tab plays, Waveline is asked to listen to it. node tests/tab.cjs [spotify|drm|silent|deny]
// Chrome picks the tab by its title, so only the browser's own window is skipped. Nothing is heard in the room.
const { chromium } = require('playwright-core');
const http = require('node:http');
const path = require('node:path');

const which = process.argv[2] ?? 'spotify';
const pages = {
  spotify: '<title>SRC-TAB</title><iframe id="f" src="https://open.spotify.com/embed/track/4cOdK2wGLETKBW3PvgPWqT" width="600" height="200" allow="autoplay; encrypted-media"></iframe>',
  drm: `<title>SRC-TAB</title><video id="v"></video><script src="https://cdn.jsdelivr.net/npm/shaka-player@4.11.7/dist/shaka-player.compiled.js"></script><script>
    window.go = async () => { const p = new shaka.Player(); await p.attach(v); p.configure({ drm: { servers: { 'com.widevine.alpha': 'https://cwip-shaka-proxy.appspot.com/no_auth' } } });
    await p.load('https://storage.googleapis.com/shaka-demo-assets/angel-one-widevine/dash.mpd'); await v.play(); }</script>`,
  silent: '<title>SRC-TAB</title>',
};
// Waveline plays the shared tab itself now, so its own volume at zero keeps the room quiet.
const quiet = () => {
  if (!localStorage.getItem('waveline.stage')) localStorage.setItem('waveline.stage', JSON.stringify({ volume: 0 }));
  const real = navigator.mediaDevices.getDisplayMedia.bind(navigator.mediaDevices);
  navigator.mediaDevices.getDisplayMedia = async options => {
    window.asked = { audio: options.audio, controller: Boolean(options.controller) };
    const stream = await real(options);
    const track = stream.getAudioTracks()[0];
    if (track) { const { suppressLocalAudioPlayback, channelCount, sampleRate, echoCancellation, noiseSuppression, autoGainControl } = track.getSettings(); window.got = { surface: stream.getVideoTracks()[0]?.getSettings().displaySurface, suppressLocalAudioPlayback, channelCount, sampleRate, echoCancellation, noiseSuppression, autoGainControl }; }
    return stream;
  };
};
(async () => {
  const server = http.createServer((_, res) => res.setHeader('content-type', 'text/html').end(pages[which] ?? pages.silent)).listen(0, '127.0.0.1');
  await new Promise(resolve => server.once('listening', resolve));
  const browser = await chromium.launch({ channel: 'chrome', headless: false, ignoreDefaultArgs: ['--disable-component-update'], args: ['--mute-audio', which === 'deny' ? '--auto-select-tab-capture-source-by-title=NO-SUCH-TAB' : '--auto-select-tab-capture-source-by-title=SRC-TAB', '--window-position=-2600,0', '--window-size=1460,1000', '--disable-backgrounding-occluded-windows', '--disable-renderer-backgrounding'] });
  const dead = setTimeout(() => { console.log(which, 'TIMEOUT'); process.exit(1); }, 55000);
  const context = await browser.newContext({ viewport: { width: 1440, height: 900 }, acceptDownloads: true });
  const tab = await context.newPage();
  await tab.goto(`http://localhost:${server.address().port}/`);
  await tab.waitForTimeout(3500);
  const page = await context.newPage();
  page.on('pageerror', error => console.log('ERROR', error.message));
  await page.addInitScript(quiet);
  await page.goto(process.env.ORIGIN ?? 'http://localhost:5188/');
  await page.waitForFunction(() => document.documentElement.dataset.ready);
  await page.getByRole('button', { name: 'Listen to a tab' }).click();
  await page.getByRole('button', { name: 'Choose the tab' }).click();
  await page.waitForTimeout(1500);
  if (which === 'spotify') await tab.frameLocator('#f').locator('[data-testid="play-pause-button"]').first().evaluate(button => button.click());
  if (which === 'drm') await tab.evaluate(() => window.go());
  const loud = [];
  for (let i = 0; i < 40; i++) { loud.push(Number(await page.evaluate(() => document.documentElement.style.getPropertyValue('--loud')))); await page.waitForTimeout(150); }
  console.log(which, JSON.stringify({
    asked: await page.evaluate(() => window.asked), got: await page.evaluate(() => window.got), slider: await page.getByRole('slider', { name: 'Volume' }).count(), title: await page.locator('.now-words strong').textContent().catch(() => null),
    under: await page.locator('.now-words [role=status]').textContent({ timeout: 500 }).catch(() => null), trouble: await page.locator('.trouble').textContent({ timeout: 500 }).catch(() => null),
    loudest: Math.max(...loud), moving: new Set(loud).size, front: await page.evaluate(() => document.visibilityState),
  }));
  await page.screenshot({ path: path.join(__dirname, '..', 'shots', `tab-${which}.png`) });
  if (which === 'spotify' || which === 'drm') {
    const saved = page.waitForEvent('download', { timeout: 15000 });
    await page.getByRole('button', { name: 'Clip' }).click();
    await page.waitForTimeout(3000);
    await page.keyboard.press('r');
    const clip = await saved;
    await clip.saveAs(path.join(__dirname, '..', 'shots', `tab-${which}-${clip.suggestedFilename()}`));
    console.log(which, 'clip', clip.suggestedFilename(), '|', await page.locator('.notes p').textContent());
  }
  clearTimeout(dead);
  await browser.close();
  server.close();
})().catch(error => { console.error(which, error.message.slice(0, 500)); process.exit(1); });
