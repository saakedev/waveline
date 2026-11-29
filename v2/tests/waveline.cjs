const assert = require('node:assert/strict');
const { createHash } = require('node:crypto');
const { readFile } = require('node:fs/promises');
const http = require('node:http');
const path = require('node:path');
const { chromium } = require('playwright-core');

const app = path.resolve(__dirname, '..');
const types = { 'index.html': 'text/html', 'style.css': 'text/css', 'app.js': 'text/javascript' };
const route = '/lab/waveline/';
const chrome = process.env.CHROME_PATH
  ? { executablePath: process.env.CHROME_PATH }
  : { channel: 'chrome' };

function wave(name, sample, seconds = 4) {
  const rate = 24000;
  const length = Math.floor(seconds * rate);
  const buffer = Buffer.alloc(44 + length * 2);
  buffer.write('RIFF');
  buffer.writeUInt32LE(buffer.length - 8, 4);
  buffer.write('WAVEfmt ', 8);
  buffer.writeUInt32LE(16, 16);
  buffer.writeUInt16LE(1, 20);
  buffer.writeUInt16LE(1, 22);
  buffer.writeUInt32LE(rate, 24);
  buffer.writeUInt32LE(rate * 2, 28);
  buffer.writeUInt16LE(2, 32);
  buffer.writeUInt16LE(16, 34);
  buffer.write('data', 36);
  buffer.writeUInt32LE(length * 2, 40);
  for (let i = 0; i < length; i++) buffer.writeInt16LE(Math.round(sample(i / rate) * 32767), 44 + 2 * i);
  return { name, mimeType: 'audio/wav', buffer };
}

async function seek(page, ms) {
  await page.locator('#seek').evaluate((input, value) => {
    input.value = value;
    input.dispatchEvent(new Event('input', { bubbles: true }));
  }, ms);
}

async function until(page, predicate, arg) {
  // waitForFunction uses indirect eval. Poll via DevTools so the page keeps its strict CSP.
  const deadline = Date.now() + 4000;
  do {
    if (await page.evaluate(predicate, arg)) return;
    await new Promise(resolve => setTimeout(resolve, 35));
  } while (Date.now() < deadline);
  assert.fail('Timed out waiting for ' + predicate);
}

async function load(page, file) {
  await page.locator('#file').setInputFiles(file);
  await until(page, name => document.querySelector('#source-name').textContent === name, file.name);
}

function image(page, artOnly = true) {
  return page.locator('#sleeve').evaluate((canvas, core) => {
    if (!core) return canvas.toDataURL();
    const pixels = canvas.getContext('2d').getImageData(80, 120, 1040, 910).data;
    let hash = 2166136261;
    for (const value of pixels) hash = Math.imul(hash ^ value, 16777619);
    return hash >>> 0;
  }, artOnly);
}

function pixelMap(page) {
  return page.locator('#sleeve').evaluate(canvas => {
    const small = document.createElement('canvas');
    small.width = small.height = 48;
    const pixels = small.getContext('2d');
    pixels.drawImage(canvas, 0, 260, 1200, 840, 0, 0, 48, 48);
    return Array.from(pixels.getImageData(0, 0, 48, 48).data);
  });
}

function changedArea(first, second) {
  let changed = 0;
  for (let i = 0; i < first.length; i += 4) {
    const delta = Math.abs(first[i] - second[i]) + Math.abs(first[i + 1] - second[i + 1]) + Math.abs(first[i + 2] - second[i + 2]);
    if (delta > 72) changed++;
  }
  return changed / (first.length / 4);
}

async function downloadPng(page) {
  const event = page.waitForEvent('download');
  await page.getByRole('button', { name: 'Save PNG' }).click();
  const download = await event;
  const chunks = [];
  for await (const chunk of await download.createReadStream()) chunks.push(chunk);
  const png = Buffer.concat(chunks);
  assert.equal(png.subarray(1, 4).toString(), 'PNG');
  assert.equal(png.readUInt32BE(16), 1200);
  assert.equal(png.readUInt32BE(20), 1200);
  return { name: download.suggestedFilename(), png };
}

async function save(page) {
  const { name, png } = await downloadPng(page);
  return [name, createHash('sha256').update(png).digest('hex')];
}

async function main() {
  const requests = [];
  const server = http.createServer(async (req, res) => {
    requests.push(req.url);
    const requested = req.url.startsWith(route) ? req.url.slice(route.length) : req.url.slice(1);
    const name = requested || 'index.html';
    if (!Object.hasOwn(types, name)) {
      res.writeHead(req.url === '/favicon.ico' ? 204 : 404).end();
      return;
    }
    try {
      const file = await readFile(path.join(app, name));
      res.writeHead(200, {
        'Content-Type': types[name],
        'Content-Security-Policy': "default-src 'self'; base-uri 'none'; object-src 'none'; media-src 'self'; img-src 'self' data:",
      }).end(file);
    } catch {
      res.writeHead(404).end();
    }
  });
  await new Promise(resolve => server.listen(0, '127.0.0.1', resolve));
  let browser;
  try {
    const origin = 'http://127.0.0.1:' + server.address().port;
    browser = await chromium.launch(chrome);
    const context = await browser.newContext({ viewport: { width: 1440, height: 900 } });
    await context.addInitScript(() => {
      window.audit = { violations: [], blobUrls: [] };
      addEventListener('securitypolicyviolation', event => audit.violations.push(event.violatedDirective));
      const createURL = URL.createObjectURL;
      URL.createObjectURL = function (blob) {
        audit.blobUrls.push(blob.type);
        return createURL.call(this, blob);
      };
      const createGain = AudioContext.prototype.createGain;
      AudioContext.prototype.createGain = function () {
        const gain = createGain.call(this);
        const analyser = this.createAnalyser();
        gain.connect(analyser);
        audit.analyser = analyser;
        return gain;
      };
      const decode = AudioContext.prototype.decodeAudioData;
      AudioContext.prototype.decodeAudioData = function (data) {
        const decoded = decode.call(this, data);
        if (!audit.holdNext) return decoded;
        audit.holdNext = false;
        return decoded.then(buffer => new Promise(resolve => {
          audit.release = () => resolve(buffer);
        }));
      };
    });
    const page = await context.newPage();
    const failures = [];
    page.on('pageerror', error => failures.push(error.message));
    page.on('request', request => {
      if (!request.url().startsWith(origin + '/')) failures.push(request.url());
    });
    assert.equal((await page.goto(origin + '/')).status(), 200, 'The studio is served at the production root');
    assert.match(await page.locator('link[rel="icon"]').getAttribute('href', { timeout: 300 }), /^data:image\/svg\+xml,/);
    assert.match(await page.locator('#source-name').textContent(), /demo/i);
    assert.equal(await page.getByRole('link', { name: 'Back to Lab' }).getAttribute('href'), 'https://saake.dev/lab/');
    const title = page.getByRole('textbox', { name: 'Cover title' });
    const treatment = name => page.getByRole('radio', { name, exact: true });
    assert.equal(await title.inputValue(), 'After Hours');
    const play = page.getByRole('button', { name: 'Play', exact: true });
    const pause = page.getByRole('button', { name: 'Pause', exact: true });
    await play.focus();
    await page.keyboard.press('Space');
    await until(page, () => {
      if (!audit.analyser) return false;
      const pcm = new Float32Array(audit.analyser.fftSize);
      audit.analyser.getFloatTimeDomainData(pcm);
      return pcm.some(value => Math.abs(value) > 0.005);
    });
    await until(page, () => Number(document.querySelector('#seek').value) > 100);
    await pause.click();
    const paused = await page.locator('#seek').inputValue();
    await page.waitForTimeout(250);
    assert.equal(await page.locator('#seek').inputValue(), paused);
    const volume = page.getByRole('slider', { name: 'Volume' });
    await volume.focus();
    await page.keyboard.press('Home');
    await play.click();
    await until(page, () => {
      const pcm = new Float32Array(audit.analyser.fftSize);
      audit.analyser.getFloatTimeDomainData(pcm);
      return pcm.every(value => Math.abs(value) < 0.0001);
    });
    await pause.click();
    await volume.focus();
    await page.keyboard.press('End');
    console.log('PASS demo plays audible PCM, pauses and responds to keyboard volume');

    const tone = (frequency, level = 0.5) => t => level * Math.sin(2 * Math.PI * frequency * t);
    const low = wave('low.wav', tone(110));
    const high = wave('high.wav', tone(1500));
    const chooser = page.waitForEvent('filechooser');
    await page.getByRole('button', { name: 'Browse' }).click();
    await (await chooser).setFiles(low);
    await until(page, () => document.querySelector('#source-name').textContent === 'low.wav');
    assert.equal(await title.inputValue(), 'low');
    await title.fill('Signal Study');
    await play.click();
    await pause.waitFor({ state: 'visible' });
    await seek(page, 1300);
    await until(page, () => {
      const { analyser } = audit;
      const spectrum = new Float32Array(analyser.frequencyBinCount);
      analyser.getFloatFrequencyData(spectrum);
      const bin = spectrum.indexOf(Math.max(...spectrum));
      const hz = bin * analyser.context.sampleRate / analyser.fftSize;
      return hz >= 80 && hz <= 150 && Number(document.querySelector('#seek').value) > 1350;
    });
    await pause.click();
    await page.locator('#seek').focus();
    await page.keyboard.press('End');
    assert.equal(await page.locator('#seek').inputValue(), '4000');
    await page.keyboard.press('Home');
    assert.equal(await page.locator('#seek').inputValue(), '0');
    await seek(page, 2000);
    const lowArt = await image(page);
    await page.getByRole('button', { name: 'Pin moment' }).click();
    const marked = await image(page, false);
    await seek(page, 3100);
    assert.equal(await image(page, false), marked);
    const lowPng = await save(page);
    assert.equal(lowPng[0], 'signal-study-contour-cobalt-00m02s000.png');
    assert.deepEqual(await save(page), lowPng);
    await page.getByRole('button', { name: 'Follow playhead' }).click();
    assert.notEqual(await image(page, false), marked);
    await seek(page, 3830);
    await play.click();
    await play.waitFor({ state: 'visible' });
    assert.equal(await page.locator('#seek').inputValue(), '4000');
    await play.click();
    await until(page, () => Number(document.querySelector('#seek').value) < 1000);
    await pause.click();
    console.log('PASS Browse, decoded WAV audio, live and keyboard seek, marked moment, repeat PNGs, end and restart');

    await load(page, { ...low, name: 'renamed.wav' });
    await title.fill('Signal Study');
    await seek(page, 2000);
    assert.equal(await image(page), lowArt, 'A filename does not drive the etching');
    const reloaded = await image(page, false);
    assert.equal(createHash('sha256').update(reloaded).digest('hex'), createHash('sha256').update(marked).digest('hex'), 'Reload gives the same canvas pixels');
    assert.deepEqual(await save(page), lowPng, 'The same PCM and timestamp export the same bytes after reload');
    await load(page, high);
    await title.fill('Signal Study');
    await seek(page, 2000);
    assert.notEqual(await image(page), lowArt, 'Contrasting PCM changes the etching');
    const split = wave('split.wav', t => t < 2 ? 0 : tone(360)(t), 5);
    await load(page, split);
    await seek(page, 850);
    const quiet = await image(page);
    assert.match(await page.locator('#window-mode').textContent(), /silence/i);
    await seek(page, 1000);
    assert.equal(await image(page), quiet, 'Silent artwork has no invented signal texture');
    await seek(page, 3500);
    assert.notEqual(await image(page), quiet);
    assert.doesNotMatch(await page.locator('#window-mode').textContent(), /silence/i);
    console.log('PASS identical PCM through rename, contrasting PCM, silent and sounding windows');

    const contrasts = wave('Two Passages.wav', t => t < 4
      ? tone(70, 0.65)(t) * (t % 0.66 < 0.25 ? 1 : .10)
      : tone(2200, .42)(t) * (t % .24 < .16 ? 1 : .30) + tone(4200, .15)(t), 8);
    await load(page, contrasts);
    await title.fill('Night Signal');
    await seek(page, 1650);
    const contour = await pixelMap(page);
    await seek(page, 6100);
    const secondContour = await pixelMap(page);
    const passageDelta = changedArea(contour, secondContour);
    assert.ok(passageDelta > .13, `Contrasting passages change more than the timestamp (${passageDelta})`);
    await page.getByRole('button', { name: 'Pin moment' }).click();
    await treatment('Contour').focus();
    await page.keyboard.press('ArrowRight');
    assert.ok(await treatment('Halftone').isChecked());
    const halftone = await pixelMap(page);
    const halftonePng = await save(page);
    await treatment('Type Mosaic').check();
    const mosaic = await pixelMap(page);
    assert.ok(changedArea(secondContour, halftone) > .35);
    assert.ok(changedArea(halftone, mosaic) > .35);
    assert.ok(changedArea(secondContour, mosaic) > .35);
    assert.notEqual((await save(page))[1], halftonePng[1], 'Downloaded PNG pixels differ between treatments');
    await page.getByRole('radio', { name: 'Vermilion', exact: true }).check();
    assert.ok(changedArea(mosaic, await pixelMap(page)) > .45);
    assert.equal(await page.locator('#proof-time').textContent(), '00:06.100');
    const beforeTitle = await image(page, false);
    await title.fill('Signal in the Dark');
    assert.notEqual(await image(page, false), beforeTitle);
    assert.equal((await save(page))[0], 'signal-in-the-dark-mosaic-vermilion-00m06s100.png');
    assert.match(await page.locator('#sleeve').getAttribute('aria-label'), /Signal in the Dark/);
    await page.getByRole('radio', { name: 'Cobalt', exact: true }).check();
    await treatment('Halftone').check();
    await title.fill('Night Signal');
    assert.deepEqual(await save(page), halftonePng, 'Restoring the same controls reproduces the exact print');
    console.log(`PASS all three treatments, keyboard selection, palette, custom title and pinned export. Contrasting passages changed ${Math.round(passageDelta * 100)}% of sampled art`);
    await load(page, split);

    const bad = { name: 'broken.wav', mimeType: 'audio/wav', buffer: Buffer.from('invalid PCM') };
    const empty = { name: 'empty.wav', mimeType: 'audio/wav', buffer: Buffer.alloc(0) };
    for (const file of [bad, empty]) {
      await page.locator('#file').setInputFiles(file);
      await until(page, name => document.querySelector('#error').textContent.includes(name), file.name);
      assert.equal(await page.locator('#source-name').textContent(), split.name);
      assert.equal(await play.isEnabled(), true);
    }
    await page.evaluate(() => { audit.holdNext = true; });
    await page.locator('#file').setInputFiles(low);
    await until(page, () => Boolean(audit.release));
    await load(page, high);
    await page.evaluate(() => audit.release());
    await page.waitForTimeout(160);
    assert.equal(await page.locator('#source-name').textContent(), high.name);
    await page.evaluate(() => { audit.holdNext = true; audit.release = null; });
    await page.locator('#file').setInputFiles(low);
    await until(page, () => Boolean(audit.release));
    await page.getByRole('button', { name: 'Use demo' }).click();
    await page.evaluate(() => audit.release());
    await page.waitForTimeout(120);
    assert.match(await page.locator('#source-name').textContent(), /demo/i);
    console.log('PASS invalid and empty files, stale decode after newer file or demo');

    await page.setViewportSize({ width: 390, height: 844 });
    const firstPlay = await play.boundingBox();
    assert.ok(firstPlay.y >= 0 && firstPlay.y + firstPlay.height <= 844, 'Play fits in the first 390 × 844 viewport');
    await page.emulateMedia({ reducedMotion: 'reduce' });
    await page.evaluate(({ bytes }) => {
      const data = new DataTransfer();
      data.items.add(new File([new Uint8Array(bytes)], 'dropped.wav', { type: 'audio/wav' }));
      document.querySelector('main').dispatchEvent(new DragEvent('drop', { bubbles: true, cancelable: true, dataTransfer: data }));
    }, { bytes: Array.from(low.buffer) });
    await until(page, () => document.querySelector('#source-name').textContent === 'dropped.wav');
    const mobile = await page.evaluate(() => ({
      viewport: innerWidth,
      width: document.documentElement.scrollWidth,
      canvas: document.querySelector('#sleeve').getBoundingClientRect().width,
      transition: parseFloat(getComputedStyle(document.querySelector('.save')).transitionDuration),
    }));
    assert.equal(mobile.width, mobile.viewport);
    assert.ok(mobile.canvas > 280);
    assert.ok(mobile.transition > 0.2, 'Reduced motion slows transitions');
    await page.setViewportSize({ width: 320, height: 720 });
    assert.equal(await page.evaluate(() => document.documentElement.scrollWidth), 320);
    assert.deepEqual(await page.evaluate(() => audit.violations), []);
    assert.ok((await page.evaluate(() => audit.blobUrls)).every(type => type === 'image/png'));
    assert.deepEqual(failures, []);
    assert.ok(!requests.includes('/favicon.ico'), 'The first direct visit never requests /favicon.ico');
    console.log(`PASS mobile drop, Play bottom at ${Math.round(firstPlay.y + firstPlay.height)} of 844 px, reduced motion, strict CSP and no favicon request`);
    assert.equal((await page.goto(origin + route)).status(), 200);
    assert.equal(await play.isEnabled(), true);
    assert.ok(requests.includes('/lab/waveline/style.css') && requests.includes('/lab/waveline/app.js'));
    assert.deepEqual(failures, []);
    assert.deepEqual(await page.evaluate(() => audit.violations), []);
    console.log('PASS legacy path loads its own relative assets under strict CSP');

  } finally {
    await browser?.close();
    await new Promise(resolve => server.close(resolve));
  }
}

if (require.main === module) {
  main().catch(error => { console.error(error); process.exitCode = 1; });
}

module.exports = { wave, seek, load, downloadPng };
