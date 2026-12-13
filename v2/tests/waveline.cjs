const assert = require('node:assert/strict');
const { createHash } = require('node:crypto');
const { execFileSync } = require('node:child_process');
const { readFile } = require('node:fs/promises');
const http = require('node:http');
const path = require('node:path');
const { chromium } = require('playwright-core');

const app = path.resolve(__dirname, '..');
const previousRevision = 'e7cc97296e9b978de6b25244faede62428add834';
const types = {
  'index.html': 'text/html', 'style.css': 'text/css', 'visualizer.js': 'text/javascript', 'beat.js': 'text/javascript',
  'app.js': 'text/javascript', 'spotify.js': 'text/javascript', 'spotify.css': 'text/css',
  'fonts/big-shoulders-display-latin-wght.woff2': 'font/woff2',
  'fonts/ibm-plex-mono-latin-400.woff2': 'font/woff2', 'fonts/ibm-plex-mono-latin-500.woff2': 'font/woff2',
};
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

async function downloadPng(page, width = 1200, height = width) {
  const event = page.waitForEvent('download');
  await page.getByRole('button', { name: 'Save PNG' }).click();
  const download = await event;
  const chunks = [];
  for await (const chunk of await download.createReadStream()) chunks.push(chunk);
  const png = Buffer.concat(chunks);
  assert.equal(png.subarray(1, 4).toString(), 'PNG');
  assert.equal(png.readUInt32BE(16), width);
  assert.equal(png.readUInt32BE(20), height);
  return { name: download.suggestedFilename(), png };
}

// Downsample a PNG's region to 48 × 48 RGBA in the page for coarse comparisons.
function pngMap(page, png, [x, y, width, height]) {
  return page.evaluate(async ({ data, box }) => {
    const image = new Image();
    image.src = 'data:image/png;base64,' + data;
    await image.decode();
    const small = document.createElement('canvas');
    small.width = small.height = 48;
    const pixels = small.getContext('2d');
    pixels.drawImage(image, ...box, 0, 0, 48, 48);
    return Array.from(pixels.getImageData(0, 0, 48, 48).data);
  }, { data: png.toString('base64'), box: [x, y, width, height] });
}

async function save(page) {
  const { name, png } = await downloadPng(page);
  return [name, createHash('sha256').update(png).digest('hex')];
}

async function sameCover(page, actual, expected) {
  assert.equal(actual.name, expected.name);
  const [changed, maxDelta] = await page.evaluate(async inputs => {
    const canvas = document.createElement('canvas');
    canvas.width = canvas.height = 1200;
    const ctx = canvas.getContext('2d', { willReadFrequently: true });
    const frames = [];
    for (const input of inputs) {
      const image = new Image();
      image.src = 'data:image/png;base64,' + input;
      await image.decode();
      ctx.drawImage(image, 0, 0);
      frames.push(ctx.getImageData(0, 0, 1200, 1200).data);
    }
    let changedPixels = 0;
    let max = 0;
    const [first, second] = frames;
    for (let i = 0; i < frames[0].length; i += 4) {
      const delta = Math.max(Math.abs(first[i] - second[i]), Math.abs(first[i + 1] - second[i + 1]),
        Math.abs(first[i + 2] - second[i + 2]), Math.abs(first[i + 3] - second[i + 3]));
      if (delta) changedPixels++;
      max = Math.max(max, delta);
    }
    return [changedPixels, max];
  }, [actual.png.toString('base64'), expected.png.toString('base64')]);
  // Chromium's rasterizer can round a small number of antialiased edge pixels differently.
  assert.ok(changed <= 144 && maxDelta <= 1, `Cover pixels changed: ${changed}, largest channel delta: ${maxDelta}`);
}

async function visualFingerprint(page) {
  return page.locator('#visualizer').evaluate(canvas => {
    const sample = document.createElement('canvas');
    sample.width = 64;
    sample.height = 40;
    const context = sample.getContext('2d');
    context.drawImage(canvas, 0, 0, sample.width, sample.height);
    const pixels = context.getImageData(0, 0, sample.width, sample.height).data;
    let hash = 2166136261;
    let lit = 0;
    for (let i = 0; i < pixels.length; i += 4) {
      if (pixels[i] + pixels[i + 1] + pixels[i + 2] > 70) lit++;
      for (let channel = 0; channel < 3; channel++) hash = Math.imul(hash ^ pixels[i + channel], 16777619);
    }
    return { hash: hash >>> 0, lit };
  });
}

async function verifyListening(page, context, origin) {
  await context.grantPermissions(['microphone'], { origin });
  await page.evaluate(() => {
    audit.localPlays = 0;
    window.addEventListener('waveline:local-play', () => audit.localPlays++);
  });
  const livePlay = page.locator('#live-play');
  const stage = page.locator('#visualizer');
  const listenModes = page.locator('[data-visual-mode]');
  const fingerprints = [];
  const receivedTrack = wave('Listener test.wav', t => t < 2 ? 0 : .65 * Math.sin(2 * Math.PI * 579 * t)
    + .2 * Math.sin(2 * Math.PI * 4100 * t), 40);
  const pressed = id => page.locator(id).getAttribute('aria-pressed');
  assert.equal(await page.getByRole('group', { name: 'Audio source' }).getByRole('button').count(), 4);
  assert.equal(await pressed('#live-demo'), 'true');
  const chooser = page.waitForEvent('filechooser');
  await page.locator('#live-upload').click();
  await (await chooser).setFiles(receivedTrack);
  await until(page, () => document.querySelector('#live-track').textContent === 'Listener test.wav');
  assert.equal(await pressed('#live-upload'), 'true');
  assert.equal(await pressed('#live-demo'), 'false');
  await livePlay.click();
  await until(page, () => Number(document.querySelector('#live-seek').value) > 200);
  assert.equal(await page.locator('#live-levels').textContent(), 'Bass 0% · Mid 0% · Treble 0%');
  const listenSeek = page.getByRole('slider', { name: 'Listening position' });
  await listenSeek.focus();
  await page.keyboard.press('Shift+ArrowRight');
  await until(page, () => /Bass [1-9]/.test(document.querySelector('#live-levels').textContent));
  for (const mode of await listenModes.all()) {
    await mode.click();
    assert.equal(await mode.getAttribute('aria-pressed'), 'true');
    assert.equal(await page.locator('[data-visual-mode][aria-pressed="true"]').count(), 1);
    await page.waitForTimeout(150);
    const fingerprint = await visualFingerprint(page);
    assert.ok(fingerprint.lit > 8, `Mode paints: ${await mode.textContent()}`);
    fingerprints.push(fingerprint.hash);
  }
  assert.equal(new Set(fingerprints).size, 6);
  const visualToggle = page.locator('#visual-pause');
  assert.equal(await visualToggle.textContent(), 'Pause visuals');
  await page.emulateMedia({ reducedMotion: 'reduce' });
  await until(page, () => document.querySelector('#visual-pause').textContent === 'Play visuals');
  const still = await visualFingerprint(page);
  await page.waitForTimeout(230);
  assert.equal((await visualFingerprint(page)).hash, still.hash, 'Reduced motion holds a still frame');
  assert.ok(still.lit > 8, 'The still frame keeps the picture');
  await page.locator('[data-visual-mode="spectrum"]').click();
  assert.ok((await visualFingerprint(page)).lit > 8, 'A paused mode change paints a still frame');
  await visualToggle.click();
  assert.equal(await visualToggle.textContent(), 'Pause visuals');
  const moving = await visualFingerprint(page);
  await page.waitForTimeout(230);
  assert.notEqual((await visualFingerprint(page)).hash, moving.hash, 'Play visuals animates under reduced motion');
  await visualToggle.click();
  assert.equal(await visualToggle.textContent(), 'Play visuals');
  const held = await visualFingerprint(page);
  await page.emulateMedia({ reducedMotion: 'no-preference' });
  await page.waitForTimeout(230);
  assert.equal((await visualFingerprint(page)).hash, held.hash, 'A chosen pause outlasts the system setting');
  await visualToggle.click();
  assert.equal(await page.evaluate(() => localStorage.getItem('waveline.visuals')), 'play');
  await page.locator('[data-visual-mode="ditherPulse"]').click();

  const record = page.locator('#record-clip');
  const recorded = page.waitForEvent('download');
  await record.click();
  await until(page, () => document.querySelector('#record-clip').ariaPressed === 'true');
  assert.match(await record.textContent(), /^Stop clip · 1[45] s$/);
  await page.waitForTimeout(1400);
  await record.click();
  const clip = await recorded;
  assert.equal(clip.suggestedFilename(), 'listener-test-clip.webm');
  const clipChunks = [];
  for await (const chunk of await clip.createReadStream()) clipChunks.push(chunk);
  const webm = Buffer.concat(clipChunks);
  assert.equal(webm.readUInt32BE(0), 0x1a45dfa3, 'The clip is a WebM (EBML) file');
  assert.ok(webm.length > 2000, `The clip holds recorded frames (${webm.length} bytes)`);
  assert.deepEqual(await page.evaluate(() => audit.recordings[0].sort()), ['audio', 'video']);
  assert.equal(await record.textContent(), 'Record clip');
  console.log(`PASS ${webm.length} byte WebM clip with video and audio tracks`);

  const enter = page.locator('#fullscreen');
  const initialHeight = (await stage.boundingBox()).height;
  await enter.click();
  await until(page, () => document.fullscreenElement?.id === 'listener');
  assert.ok((await stage.boundingBox()).height > initialHeight);
  assert.ok(await livePlay.isVisible());
  await enter.click();
  await until(page, () => !document.fullscreenElement);
  await page.locator('#listener').evaluate(listener => {
    listener.requestFullscreen = () => Promise.reject(new DOMException('', 'NotAllowedError'));
  });
  await enter.click();
  await until(page, () => document.querySelector('#listener').classList.contains('is-theater'));
  assert.ok(await page.locator('#cover-studio').evaluate(studio => studio.inert));
  await page.keyboard.press('Escape');
  assert.equal(await enter.getAttribute('aria-pressed'), 'false');

  const along = page.locator('#play-along');
  await along.click();
  await until(page, () => document.querySelector('#play-along').ariaPressed === 'true');
  assert.equal(await livePlay.textContent(), 'Pause track');
  assert.equal(await page.evaluate(() => audit.localPlays), 1);
  await page.locator('#spotify-player').evaluate(root => {
    root.dispatchEvent(new Event('waveline:spotify-play', { bubbles: true }));
  });
  assert.equal(await livePlay.textContent(), 'Play track');
  assert.equal(await along.getAttribute('aria-pressed'), 'true');
  assert.equal(await pressed('#source-spotify'), 'true', 'Spotify playback selects the Spotify source');
  assert.ok(await page.locator('#source-note').isVisible());
  await along.click();
  await until(page, () => audit.micStreams[0].getTracks().every(track => track.readyState === 'ended'));

  const mic = page.locator('#mic');
  await page.evaluate(() => { audit.denyMic = true; });
  await mic.click();
  await until(page, () => /denied/.test(document.querySelector('#live-error').textContent));
  assert.equal(await mic.getAttribute('aria-pressed'), 'false');
  await page.evaluate(() => { audit.denyMic = false; audit.holdMic = true; });
  await mic.click();
  await until(page, () => Boolean(audit.releaseMic));
  await mic.click();
  await page.evaluate(() => { audit.holdMic = false; audit.releaseMic(); });
  await until(page, () => audit.micStreams[1].getTracks().every(track => track.readyState === 'ended'));
  assert.equal(await mic.getAttribute('aria-pressed'), 'false');
  await mic.click();
  await until(page, () => document.querySelector('#mic').ariaPressed === 'true');
  await until(page, () => /Bass [1-9]/.test(document.querySelector('#live-levels').textContent));
  await livePlay.click();
  assert.equal(await page.evaluate(() => audit.localPlays), 2);
  await until(page, () => audit.micStreams[2].getTracks().every(track => track.readyState === 'ended'));
  await mic.click();
  // The track keeps playing until the browser grants the mic, so wait for the mic itself.
  await until(page, () => document.querySelector('#mic').textContent === 'Stop mic');
  assert.equal(await livePlay.textContent(), 'Play track');
  await page.evaluate(() => dispatchEvent(new Event('pagehide')));
  await until(page, () => audit.analyser.context.state === 'closed'
    && audit.micStreams[3].getTracks().every(track => track.readyState === 'ended'));
  await page.evaluate(() => dispatchEvent(new PageTransitionEvent('pageshow', { persisted: true })));
  await page.locator('#live-demo').click();
  assert.equal(await livePlay.textContent(), 'Play demo');
  assert.equal(await pressed('#live-demo'), 'true');
  await mic.click();
  await until(page, () => document.querySelector('#mic').ariaPressed === 'true');
  assert.equal(await pressed('#live-demo'), 'false');
  await page.locator('#source-spotify').click();
  assert.equal(await pressed('#source-spotify'), 'true');
  assert.equal(await mic.getAttribute('aria-pressed'), 'false', 'Choosing Spotify stops the mic');
  assert.equal(await page.locator('#live-status').textContent(), 'Spotify player');
  assert.equal(await page.evaluate(() => document.activeElement.id), 'spotify');
  assert.match(await page.locator('#source-note').textContent(), /own player/);
  await page.locator('#live-demo').click();
  assert.equal(await pressed('#live-demo'), 'true');
  assert.equal(await page.locator('#source-note').isVisible(), false);
  console.log('PASS source switcher: demo, file, mic and Spotify each select one source');
  console.log('PASS six live modes, listening upload and seek, live silence, reduced motion, full screen, Spotify handoff, microphone denial/cancel, Play Along and teardown');
}

async function main() {
  const previousFiles = new Map();
  for (const name of ['index.html', 'style.css', 'app.js']) {
    try {
      previousFiles.set(name, execFileSync('git', ['show', previousRevision + ':v2/' + name], {
        cwd: app,
        stdio: ['ignore', 'pipe', 'ignore'],
      }));
    } catch (cause) {
      throw new Error('Use a Git checkout containing ' + previousRevision + ' to compare prior cover exports.', { cause });
    }
  }

  const requests = [];
  const server = http.createServer(async (req, res) => {
    requests.push(req.url);
    const previous = req.url.startsWith('/previous/');
    const requested = previous ? req.url.slice('/previous/'.length)
      : req.url.startsWith(route) ? req.url.slice(route.length) : req.url.slice(1);
    const name = requested || 'index.html';
    if (!Object.hasOwn(types, name)) {
      res.writeHead(req.url === '/favicon.ico' ? 204 : 404).end();
      return;
    }
    try {
      // Exercise the event contract without opening Spotify or relying on its implementation.
      const file = ['spotify.js', 'spotify.css'].includes(name) ? ''
        : previous ? previousFiles.get(name) : await readFile(path.join(app, name));
      if (file === undefined) return res.writeHead(404).end();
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
    browser = await chromium.launch({ ...chrome, args: ['--use-fake-device-for-media-stream'] });
    const context = await browser.newContext({ viewport: { width: 1440, height: 900 } });
    await context.addInitScript(() => {
      window.audit = { violations: [], blobUrls: [] };
      addEventListener('securitypolicyviolation', event => audit.violations.push(event.violatedDirective));
      const createURL = URL.createObjectURL;
      URL.createObjectURL = function (blob) {
        audit.blobUrls.push(blob.type);
        return createURL.call(this, blob);
      };
      const createAnalyser = AudioContext.prototype.createAnalyser;
      AudioContext.prototype.createAnalyser = function () {
        const analyser = createAnalyser.call(this);
        audit.analyser = analyser;
        return analyser;
      };
      if (window.MediaRecorder) {
        window.MediaRecorder = class extends MediaRecorder {
          constructor(stream, options) {
            super(stream, options);
            (audit.recordings ??= []).push(stream.getTracks().map(track => track.kind));
          }
        };
      }
      const getUserMedia = navigator.mediaDevices.getUserMedia.bind(navigator.mediaDevices);
      navigator.mediaDevices.getUserMedia = async constraints => {
        if (audit.denyMic) throw new DOMException('Denied for test', 'NotAllowedError');
        const stream = await getUserMedia(constraints);
        (audit.micStreams ??= []).push(stream);
        if (audit.holdMic) await new Promise(resolve => { audit.releaseMic = resolve; });
        return stream;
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
    assert.equal(await page.locator('#spotify > #spotify-player').count(), 1);
    assert.equal(await page.getByRole('link', { name: 'Spotify', exact: true }).getAttribute('href'), '#spotify');
    assert.ok(await page.locator('.spotify-initial').isVisible());
    await page.setViewportSize({ width: 1280, height: 720 });
    const desktopPlayer = await page.locator('#listener').boundingBox();
    const desktopSpotify = await page.locator('#spotify').boundingBox();
    assert.ok(desktopPlayer.x + desktopPlayer.width <= desktopSpotify.x && desktopPlayer.y === desktopSpotify.y);
    assert.ok(desktopPlayer.y + desktopPlayer.height < 720, 'The complete listener fits on desktop entry');
    await page.setViewportSize({ width: 1440, height: 900 });
    assert.deepEqual(await page.locator('script[defer]').evaluateAll(scripts => scripts.map(script => script.getAttribute('src'))),
      ['./beat.js', './visualizer.js', './app.js', './spotify.js']);
    assert.equal(await page.locator('[data-visual-mode]').count(), 6);
    assert.match(await page.locator('link[rel="icon"]').getAttribute('href', { timeout: 300 }), /^data:image\/svg\+xml,/);
    assert.match(await page.locator('#source-name').textContent(), /demo/i);
    assert.equal(await page.getByRole('link', { name: 'Back to Lab' }).getAttribute('href'), 'https://saake.dev/lab/');
    const title = page.getByRole('textbox', { name: 'Cover title' });
    const treatment = name => page.getByRole('radio', { name, exact: true });
    assert.equal(await title.inputValue(), 'After Hours');
    const play = page.getByRole('button', { name: 'Play', exact: true });
    const pause = page.getByRole('button', { name: 'Pause', exact: true });
    const livePlay = page.locator('#live-play');
    const listening = await context.newPage();
    listening.on('pageerror', error => failures.push(error.message));
    assert.equal((await listening.goto(origin + '/')).status(), 200);
    await verifyListening(listening, context, origin);
    await listening.close();
    const noRecorder = await context.newPage();
    await noRecorder.addInitScript(() => { delete window.MediaRecorder; });
    await noRecorder.goto(origin + '/');
    assert.equal(await noRecorder.locator('#record-clip').isDisabled(), true);
    assert.match(await noRecorder.locator('#clip-note').textContent(), /cannot record video/);
    await noRecorder.close();
    console.log('PASS clip recording reports when the browser cannot record');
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

    // The demo's kick repeats every 0.56 s: 107 BPM, measured from the decoded audio.
    const tempo = page.locator('#live-tempo');
    assert.equal(await tempo.textContent(), '107 BPM');
    const kick = t => {
      const p = t % .5;
      return .7 * Math.sin(2 * Math.PI * (50 * p + 3 * (1 - Math.exp(-p * 25)))) * Math.exp(-p * 18);
    };
    await load(page, wave('Clicks 120.wav', kick, 12));
    assert.equal(await tempo.textContent(), '120 BPM');
    await play.click();
    await until(page, () => document.querySelector('#beat-dot').dataset.beat === 'true');
    await pause.click();
    await load(page, wave('steady.wav', t => .5 * Math.sin(2 * Math.PI * 110 * t)));
    assert.equal(await tempo.textContent(), 'Tempo —');
    await play.click();
    await until(page, () => document.querySelector('#live-tempo').textContent === 'Tempo detecting…');
    await pause.click();
    console.log('PASS whole-track tempo, live beat pulses and an honest detecting state without a beat');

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
    const lowExport = await downloadPng(page);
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
    await sameCover(page, await downloadPng(page), lowExport);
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
    const halftonePng = await downloadPng(page);
    await treatment('Type Mosaic').check();
    const mosaic = await pixelMap(page);
    assert.ok(changedArea(secondContour, halftone) > .35);
    assert.ok(changedArea(halftone, mosaic) > .35);
    assert.ok(changedArea(secondContour, mosaic) > .35);
    assert.ok(!(await downloadPng(page)).png.equals(halftonePng.png), 'Downloaded PNG pixels differ between treatments');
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
    await sameCover(page, await downloadPng(page), halftonePng);
    console.log(`PASS all three treatments, keyboard selection, palette, custom title and pinned export. Contrasting passages changed ${Math.round(passageDelta * 100)}% of sampled art`);

    const square = await downloadPng(page);
    const squareMap = await pngMap(page, square.png, [0, 0, 1200, 1200]);
    await page.getByRole('radio', { name: /3000 × 3000/ }).check();
    assert.equal(await page.locator('#export-size').textContent(), '3000 × 3000 px');
    const master = await downloadPng(page, 3000);
    assert.equal(master.name, 'night-signal-halftone-cobalt-00m06s100-3000.png');
    const masterDelta = changedArea(squareMap, await pngMap(page, master.png, [0, 0, 3000, 3000]));
    assert.ok(masterDelta < .04, `The 3000 px master redraws the same artwork (${masterDelta})`);
    await page.getByRole('radio', { name: /Story 9:16/ }).check();
    const story = await downloadPng(page, 1080, 1920);
    assert.equal(story.name, 'night-signal-halftone-cobalt-00m06s100-story.png');
    const storyDelta = changedArea(squareMap, await pngMap(page, story.png, [0, 330, 1080, 1080]));
    assert.ok(storyDelta < .04, `The story page carries the sleeve (${storyDelta})`);
    await page.getByRole('radio', { name: /1200 × 1200/ }).check();
    assert.equal((await downloadPng(page)).name, square.name);
    console.log(`PASS 3000 × 3000 master and 1080 × 1920 story exports (art deltas ${masterDelta}, ${storyDelta})`);
    await load(page, split);

    const bad = { name: 'broken.wav', mimeType: 'audio/wav', buffer: Buffer.from('invalid PCM') };
    const empty = { name: 'empty.wav', mimeType: 'audio/wav', buffer: Buffer.alloc(0) };
    const text = { name: 'notes.txt', mimeType: 'text/plain', buffer: Buffer.from('not audio') };
    const reasons = { [bad.name]: /cannot decode/, [empty.name]: /is empty/, [text.name]: /not an audio file/ };
    for (const file of [bad, empty, text]) {
      await page.locator('#file').setInputFiles(file);
      await until(page, name => document.querySelector('#error').textContent.includes(name), file.name);
      assert.equal(await page.locator('#source-name').textContent(), split.name);
      assert.match(await page.locator('#live-error').textContent(), reasons[file.name]);
      assert.equal(await page.locator('#error').getAttribute('role'), null, 'The error is announced once, by the listener');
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
    await page.locator('#demo').click();
    await page.evaluate(() => audit.release());
    await page.waitForTimeout(120);
    assert.match(await page.locator('#source-name').textContent(), /demo/i);
    console.log('PASS invalid and empty files, stale decode after newer file or demo');

    await page.setViewportSize({ width: 390, height: 844 });
    await page.evaluate(() => scrollTo(0, 0));
    const firstPlay = await livePlay.boundingBox();
    assert.ok(firstPlay.y >= 0 && firstPlay.y + firstPlay.height <= 844, 'Play fits in the first 390 × 844 viewport');
    assert.ok((await page.locator('#spotify').boundingBox()).y > firstPlay.y + firstPlay.height, 'Mobile stacks Spotify after the visualizer and transport');
    await page.getByRole('link', { name: 'Spotify', exact: true }).click();
    assert.equal(new URL(page.url()).hash, '#spotify');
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
    assert.equal(mobile.transition, 0, 'Reduced motion turns off interface transitions');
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

    const previous = await context.newPage();
    assert.equal((await previous.goto(origin + '/previous/')).status(), 200);
    await page.setViewportSize({ width: 1440, height: 900 });
    for (const studio of [previous, page]) {
      await load(studio, low);
      await seek(studio, 1720);
    }
    for (const [treatmentName, paletteName] of [
      ['Contour', 'Cobalt'], ['Halftone', 'Vermilion'], ['Type Mosaic', 'Acid'],
    ]) {
      for (const studio of [previous, page]) {
        await studio.getByRole('radio', { name: treatmentName, exact: true }).check();
        await studio.getByRole('radio', { name: paletteName, exact: true }).check();
      }
      await sameCover(page, await downloadPng(page), await downloadPng(previous));
    }
    await previous.close();
    console.log('PASS previous cover studio export compatibility across all treatments');
  } finally {
    await browser?.close();
    await new Promise(resolve => server.close(resolve));
  }
}

if (require.main === module) {
  main().catch(error => { console.error(error); process.exitCode = 1; });
}

module.exports = { wave, seek, load, downloadPng };
