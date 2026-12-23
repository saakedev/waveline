// The BUILT app has to hear the beat of a song: npm run build, npm run preview, then ORIGIN=http://localhost:5189/ node tests/beats.cjs
// The bundler once wrapped the beat finder in a way that made it vanish from the published app while it worked in development.
const { chromium } = require('playwright-core');
const ORIGIN = process.env.ORIGIN ?? 'http://localhost:5189/';

// Fourteen seconds of kicks at 120 a minute, with a quiet pad between them.
function kicks(seconds = 14, rate = 44100) {
  const data = Buffer.alloc(44 + seconds * rate * 2);
  data.write('RIFF', 0); data.writeUInt32LE(data.length - 8, 4); data.write('WAVEfmt ', 8); data.writeUInt32LE(16, 16);
  data.writeUInt16LE(1, 20); data.writeUInt16LE(1, 22); data.writeUInt32LE(rate, 24); data.writeUInt32LE(rate * 2, 28);
  data.writeUInt16LE(2, 32); data.writeUInt16LE(16, 34); data.write('data', 36); data.writeUInt32LE(seconds * rate * 2, 40);
  for (let i = 0; i < seconds * rate; i++) {
    const t = (i / rate) % .5;
    const kick = Math.sin(2 * Math.PI * (52 * t + 9 * (1 - Math.exp(-t * 28)))) * Math.exp(-t * 11), pad = Math.sin(i / rate * 2 * Math.PI * 440) * .04;
    data.writeInt16LE(Math.round((kick * .85 + pad) * 30000), 44 + i * 2);
  }
  return data;
}

(async () => {
  const browser = await chromium.launch({ channel: 'chrome', headless: false, args: ['--headless=new', '--mute-audio', '--use-angle=d3d11', '--enable-gpu'] });
  let ok = false, seen = 'no tempo shown';
  try {
    const page = await browser.newPage({ viewport: { width: 1440, height: 900 } });
    page.on('filechooser', () => {});
    await page.goto(ORIGIN);
    await page.waitForFunction(() => document.documentElement.dataset.ready);
    const served = await page.evaluate(() => Boolean(document.querySelector('script[src*="/assets/"]')));
    const [picker] = await Promise.all([page.waitForEvent('filechooser'), page.keyboard.press('a')]);
    await picker.setFiles({ name: 'kicks.wav', mimeType: 'audio/wav', buffer: kicks() });
    seen = await page.locator('.tempo').first().textContent({ timeout: 12000 }).catch(() => seen);
    const bpm = Number(seen.match(/\d+/)?.[0]);
    ok = served && bpm > 115 && bpm < 125 && await page.evaluate(() => typeof globalThis.WavelineBeat === 'object');
    if (!served) seen = 'this is the development server; the built app is what has to be tested';
  } finally { await browser.close(); }
  console.log(`${ok ? 'PASS' : 'FAIL'} the built app hears the beat (${seen.trim()})`);
  process.exit(ok ? 0 : 1);
})();
