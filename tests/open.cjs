// How long somebody waits for each scene on a computer that has never drawn it: node tests/open.cjs [scene ...]
// Every scene gets its own browser with nothing remembered. Needs the dev server. Run it alone: other work slows it.
const { chromium } = require('playwright-core');
const { readFileSync } = require('node:fs');
const path = require('node:path');
const ORIGIN = process.env.ORIGIN ?? 'http://localhost:5188/';
const all = [...readFileSync(path.join(__dirname, '../src/stage/scenes/index.ts'), 'utf8').matchAll(/\{ id: '(\w+)'(?!.*draft: true)/g)].map(([, id]) => id);
const ids = process.argv.slice(2).length ? process.argv.slice(2) : all;
const LONG = 4000;
(async () => {
  const slow = [];
  for (const id of ids) {
    const browser = await chromium.launch({ channel: 'chrome', headless: false, args: ['--headless=new', '--mute-audio', '--use-angle=d3d11', '--enable-gpu', '--disable-gpu-shader-disk-cache'] });
    try {
      const page = await browser.newPage({ viewport: { width: 1920, height: 1080 } });
      await page.route('**/empty.html', route => route.fulfill({ contentType: 'text/html', body: '<!doctype html><canvas style="width:1920px;height:1080px"></canvas>' }));
      await page.goto(`${ORIGIN}empty.html`);
      const { wait, first } = await page.evaluate(async id => {
        const [{ createEngine }, { SCENES }] = await Promise.all([import('/src/stage/engine.ts'), import('/src/stage/scenes/index.ts')]);
        const entry = SCENES.find(item => item.id === id), code = await entry.load();
        const engine = createEngine(document.querySelector('canvas'), () => null, [{ ...entry, load: async () => code }]);
        engine.setSize([1920, 1080]);
        const began = performance.now();
        await engine.setScene(id);
        const wait = performance.now() - began;
        engine.step(0, 1 / 60); engine.step(17, 1 / 60);
        const gl = engine.canvas.getContext('webgl2');
        gl.readPixels(0, 0, 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, new Uint8Array(4));
        return { wait, first: performance.now() - began - wait };
      }, id);
      console.log(`${id}: ready after ${(wait / 1000).toFixed(1)} s, then ${Math.round(first)} ms for the first pictures`);
      if (wait > LONG) slow.push(id);
    } finally { await browser.close(); }
  }
  console.log(slow.length ? `\ntoo long: ${slow.join(', ')}` : '\nall open in time');
  process.exit(slow.length ? 1 : 0);
})().catch(error => { console.error(error); process.exit(1); });
