// The ways in that can go wrong, files, the queue, the keyboard and small screens: node tests/paths.cjs
const { chromium } = require('playwright-core');
const path = require('node:path');
const shot = name => path.join(__dirname, '..', 'shots', `${name}.png`);
const ORIGIN = process.env.ORIGIN ?? 'http://localhost:5188/';
const results = [];
const check = (name, ok, seen = '') => results.push([ok ? 'PASS' : 'FAIL', name, ok ? '' : JSON.stringify(seen)]);

// A second of a tone per beat, as a WAV file.
function wav(seconds = 6, rate = 22050) {
  const data = Buffer.alloc(44 + seconds * rate * 2);
  data.write('RIFF', 0); data.writeUInt32LE(data.length - 8, 4); data.write('WAVEfmt ', 8); data.writeUInt32LE(16, 16);
  data.writeUInt16LE(1, 20); data.writeUInt16LE(1, 22); data.writeUInt32LE(rate, 24); data.writeUInt32LE(rate * 2, 28);
  data.writeUInt16LE(2, 32); data.writeUInt16LE(16, 34); data.write('data', 36); data.writeUInt32LE(seconds * rate * 2, 40);
  for (let i = 0; i < seconds * rate; i++) data.writeInt16LE(Math.round(Math.sin(i / rate * 2 * Math.PI * 220) * 16000 * Math.exp(-4 * ((i / rate * 2) % 1))), 44 + i * 2);
  return data;
}

let browser;
(async () => {
  browser = await chromium.launch({ channel: 'chrome', headless: false, args: ['--headless=new', '--mute-audio', '--use-angle=d3d11', '--enable-gpu'] });
  async function open(options = {}, before) {
    const context = await browser.newContext({ viewport: { width: 1440, height: 900 }, ...options });
    const page = await context.newPage();
    page.setDefaultTimeout(15000);
    // Catching the file picker has to be on before the key is pressed.
    page.on('filechooser', () => {});
    page.on('pageerror', error => check(`no page errors`, false, error.message));
    if (before) await page.addInitScript(before);
    await page.goto(ORIGIN);
    await page.waitForFunction(() => document.documentElement.dataset.ready);
    return page;
  }
  const listen = async page => {
    await page.getByRole('button', { name: /^Listen to a tab/ }).first().click();
    await page.getByRole('button', { name: 'Choose the tab' }).click();
  };
  // The picker is made when the button is pressed, so it is caught rather than found.
  async function choose(page, files) {
    const [picker] = await Promise.all([page.waitForEvent('filechooser'), page.keyboard.press('a')]);
    await picker.setFiles(files);
  }
  const trouble = page => page.locator('.guide .trouble').textContent({ timeout: 5000 }).catch(() => 'nothing shown');

  const sharing = [
    ['cancelled share', () => { navigator.mediaDevices.getDisplayMedia = async () => { throw new DOMException('', 'NotAllowedError'); }; }, /Nothing was shared/],
    ['share without sound', () => { navigator.mediaDevices.getDisplayMedia = async () => document.createElement('canvas').getContext('2d').canvas.captureStream(); }, /without its sound/],
    ['share not possible', () => { navigator.mediaDevices.getDisplayMedia = async () => { throw new DOMException('', 'NotReadableError'); }; }, /would not share/],
  ];
  // node tests/paths.cjs [ways|files|sizes]; they can run side by side.
  const part = process.argv[2];
  if (!part || part === 'ways') await Promise.all([
    ...sharing.map(async ([name, before, words]) => {
      const page = await open({}, before);
      await listen(page);
      const said = await trouble(page);
      check(name, words.test(said), said);
      if (name === 'share without sound') await page.screenshot({ path: shot('no-sound') });
      await page.keyboard.press('Escape');
      check(`${name}: Escape closes the guide`, await page.locator('.guide[open]').count() === 0);
      await page.context().close();
    }),
    (async () => {
      const page = await open({}, () => {
        navigator.mediaDevices.getDisplayMedia = async () => {
          const context = new AudioContext(), node = context.createOscillator(), out = context.createMediaStreamDestination();
          node.connect(out); node.start();
          window.shared = out.stream.getAudioTracks()[0];
          return new MediaStream([window.shared, document.createElement('canvas').getContext('2d').canvas.captureStream().getVideoTracks()[0]]);
        };
      });
      await listen(page);
      await page.waitForTimeout(1500);
      check('tab goes live', /Live/.test(await page.locator('body').innerText()), await page.locator('body').innerText());
      await page.evaluate(() => window.shared.dispatchEvent(new Event('ended')));
      const said = await trouble(page);
      check('tab stopped sharing', /sharing stopped/.test(said), said);
    })(),
    (async () => {
      const page = await open();
      const seen = [];
      for (let i = 0; i < 7; i++) {
        await page.keyboard.press('Tab');
        seen.push(await page.evaluate(() => { const el = document.activeElement; if (el === document.body) return ['', true]; const style = getComputedStyle(el); return [el.getAttribute('aria-label') || el.textContent.trim().slice(0, 20), style.outlineStyle !== 'none' && parseFloat(style.outlineWidth) > 0 || style.boxShadow !== 'none']; }));
      }
      check('keyboard focus is always visible', seen.every(([name, ring]) => !name || ring), seen);
      const names = await page.evaluate(() => [...document.querySelectorAll('button, a, input')].filter(el => !(el.getAttribute('aria-label') || el.textContent.trim() || el.labels?.length || el.type === 'file')).map(el => el.outerHTML.slice(0, 90)));
      check('every control has a name', names.length === 0, names);
    })(),
  ]);
  if (!part || part === 'files') {
      const page = await open({ reducedMotion: 'reduce' });
      await choose(page, [{ name: 'First song.wav', mimeType: 'audio/wav', buffer: wav() }, { name: 'Second song.wav', mimeType: 'audio/wav', buffer: wav() }]);
      await page.waitForTimeout(2500);
      check('an opened file plays', /First song/.test(await page.locator('body').innerText()), await page.locator('body').innerText());
      await page.keyboard.press('q');
      await page.waitForTimeout(400);
      const list = await page.locator('body').innerText();
      check('both files are in the queue', /Second song/.test(list), list);
      await page.keyboard.press('Escape');
      await page.waitForTimeout(6000);
      check('the next song follows', /Second song/.test(await page.locator('body').innerText()));
      await page.reload();
      await page.waitForFunction(() => document.documentElement.dataset.ready);
      await page.waitForTimeout(800);
      const after = await page.locator('body').innerText();
      check('songs come back after a reload', /Play “(First|Second) song”/.test(after), after);
      await page.screenshot({ path: shot('returning') });
      await page.getByRole('button', { name: /^Play “/ }).click();
      await page.waitForTimeout(1500);
      check('and play again', /0:0[1-9]/.test(await page.locator('.clock').innerText()), await page.locator('.clock').innerText());
      await choose(page, [{ name: 'notes.txt', mimeType: 'text/plain', buffer: Buffer.from('hello') }]);
      await page.waitForTimeout(800);
      const said = await page.locator('.notes').innerText().catch(() => '');
      check('a file that is not music is explained', said.length > 5, said);
  }
  if (!part || part === 'sizes') for (const [width, height] of [[320, 568], [390, 844], [844, 390], [1024, 640]]) {
      const page = await open({ viewport: { width, height } });
      const out = () => page.evaluate(() => [...document.querySelectorAll('button, a, h1, input[type=range]')].filter(el => { const b = el.getBoundingClientRect(); return b.width && getComputedStyle(el).visibility !== 'hidden' && (b.right > innerWidth + 1 || b.left < -1 || b.bottom > innerHeight + 1 || b.top < -1); }).map(el => (el.getAttribute('aria-label') || el.textContent).slice(0, 24)));
      const start = await out();
      await page.screenshot({ path: shot(`size-${width}-start`) });
      check(`${width}x${height} start fits`, start.length === 0, start);
      const gap = await page.evaluate(() => document.querySelector('.pitch h1').getBoundingClientRect().top - document.querySelector('.brand').getBoundingClientRect().bottom);
      check(`${width}x${height} headline is clear of the name`, gap > 0 || width > 760, gap);
      await page.getByRole('button', { name: 'Play a demo' }).click();
      await page.waitForTimeout(5000);
      await page.mouse.move(width / 2, height / 2);
      await page.waitForTimeout(300);
      const playing = await out();
      await page.screenshot({ path: shot(`size-${width}-play`) });
      check(`${width}x${height} playing fits`, playing.length === 0, playing);
      await page.context().close();
  }
  await browser.close();
  for (const row of results) console.log(...row);
  process.exit(results.some(([state]) => state === 'FAIL') ? 1 : 0);
})().catch(error => { for (const row of results) console.log(...row); console.error(error); setTimeout(() => process.exit(1), 4000); void browser?.close().finally(() => process.exit(1)); });
process.on('unhandledRejection', error => { console.error(error); setTimeout(() => process.exit(1), 4000); void browser?.close().finally(() => process.exit(1)); });
