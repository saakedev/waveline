// The built Windows app with nothing faked: node tests/app-real.cjs   (muted, on a desktop nobody sees, and it presses nothing that
// belongs to another app). The song comes from a muted browser of its own, by way of Windows.
const { chromium } = require('playwright-core');
const { launch, newProfile, until } = require('./app-launch.cjs');
const results = [];
const check = (name, ok, more = '') => { results.push(Boolean(ok)); console.log(ok ? 'ok  ' : 'FAIL', name, ok ? '' : more); };
const TITLE = `A silent song ${Date.now() % 1000}`;

// A page that plays, tells the browser what it plays, and so tells Windows. Its own sound goes nowhere.
async function playSomething() {
  const browser = await chromium.launch({ channel: 'chrome', headless: false, args: ['--headless=new', '--mute-audio', '--autoplay-policy=no-user-gesture-required'] });
  const page = await browser.newPage();
  await page.goto('data:text/html,<title>player</title>');
  await page.evaluate(async title => {
    const rate = 8000, seconds = 120, view = new DataView(new ArrayBuffer(44 + rate * seconds));
    const word = (at, text) => [...text].forEach((c, i) => view.setUint8(at + i, c.charCodeAt(0)));
    word(0, 'RIFF'); view.setUint32(4, 36 + rate * seconds, true); word(8, 'WAVEfmt '); view.setUint32(16, 16, true); view.setUint16(20, 1, true); view.setUint16(22, 1, true); view.setUint32(24, rate, true); view.setUint32(28, rate, true); view.setUint16(32, 1, true); view.setUint16(34, 8, true); word(36, 'data'); view.setUint32(40, rate * seconds, true);
    for (let i = 0; i < rate * seconds; i++) view.setUint8(44 + i, 128 + 60 * Math.sin(i / 6));
    const audio = window.player = new Audio(URL.createObjectURL(new Blob([view], { type: 'audio/wav' })));
    const cover = Object.assign(document.createElement('canvas'), { width: 256, height: 256 }), ink = cover.getContext('2d');
    ink.fillStyle = '#1b3bd6'; ink.fillRect(0, 0, 256, 256); ink.fillStyle = '#ff5fa8'; ink.fillRect(60, 60, 136, 136);
    navigator.mediaSession.metadata = new MediaMetadata({ title, artist: 'Nobody', album: 'Tests', artwork: [{ src: cover.toDataURL(), sizes: '256x256', type: 'image/png' }] });
    navigator.mediaSession.setActionHandler('nexttrack', () => { window.nexts = (window.nexts ?? 0) + 1; });
    await audio.play();
  }, TITLE);
  return { page, close: () => browser.close() };
}

(async () => {
  const profile = newProfile();
  const other = await playSomething();
  let app;
  try {
    app = await launch(profile, '1');
    const { page } = app;
    await page.waitForSelector('html[data-lit]', { state: 'attached', timeout: 40000 });
    await page.getByRole('button', { name: /^Listen to this computer/ }).click();
    const words = () => page.locator('.now-words').textContent().catch(() => '');
    const named = await until(async () => (await words()).includes(TITLE));
    check('it names what another app plays, as Windows tells it', named, await words());
    // Only ever with the song above on show, so that nobody else's music is touched.
    if (named) {
      check('with its artist and cover', /Nobody/.test(await words()) && await until(async () => await page.locator('.now img').count() === 1));
      await page.mouse.move(500, 400);
      await page.getByRole('button', { name: 'Next song' }).click();
      check('next reaches that app', await until(() => other.page.evaluate(() => window.nexts === 1)));
      if ((await words()).includes(TITLE)) await page.getByRole('button', { name: 'Pause', exact: true }).click();
      check('and so does pause', await until(() => other.page.evaluate(() => window.player.paused)));
    }

    check('the ear is on the speakers, without an error', await until(async () => await page.locator('.deck').count() === 1) && await page.locator('.notes [data-kind=problem]').count() === 0);
    const level = await page.evaluate(async () => { let top = 0; for (let i = 0; i < 40; i++) { top = Math.max(top, Number(document.documentElement.style.getPropertyValue('--loud')) || 0); await new Promise(done => setTimeout(done, 50)); } return top; });
    console.log(level > .02 ? `     something was playing out loud, and the picture moved with it (up to ${level})` : '     nothing was playing out loud just now, so what it hears is not checked');

    await page.evaluate(() => { const key = 'waveline.stage'; localStorage.setItem(key, JSON.stringify({ ...JSON.parse(localStorage.getItem(key)), warned: true })); });
    await page.reload();
    await page.waitForSelector('html[data-lit]', { state: 'attached', timeout: 40000 });
    await page.waitForSelector('.deck');
    await page.keyboard.press('l');
    await page.getByRole('tab', { name: 'TV' }).click();
    const second = app.context.waitForEvent('page', { timeout: 15000 });
    await page.getByRole('button', { name: /Show on another screen/ }).click();
    const tv = await second.catch(() => null);
    check('the window for the TV opens', Boolean(tv));
    if (tv) {
      check('and shows the moving picture', await until(() => tv.evaluate(() => { const video = document.querySelector('video'); return Boolean(video && video.videoWidth && video.currentTime > 1); }).catch(() => false)));
      await tv.close();
    }
    await page.locator('.panel').getByRole('button', { name: /Start TV mode/ }).click();
    check('TV mode starts', await until(() => page.locator('.app[data-tv]').count().then(Boolean)));
    await page.keyboard.press('Escape');
    check('and ends', await until(async () => await page.locator('.app[data-tv]').count() === 0));
  } catch (error) { check(error.message.split('\n').join(' | '), false); }
  await app?.close();
  await other.close().catch(() => {});
  await profile.remove();
  console.log(`${results.filter(Boolean).length} of ${results.length} passed`);
  process.exit(results.every(Boolean) ? 0 : 1);
})();
