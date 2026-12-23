// The picture never stops when a scene is opened for the first time: node tests/smooth.cjs
const { chromium } = require('playwright-core');
(async () => {
  const browser = await chromium.launch({ channel: 'chrome', headless: false, args: ['--headless=new', '--mute-audio', '--use-angle=d3d11', '--enable-gpu', '--disable-gpu-shader-disk-cache'] });
  try {
    for (const half of [0, 0, 1]) {
      const wait = 6000;
      const page = await (await browser.newContext({ viewport: { width: 1920, height: 1080 } })).newPage();
      page.on('pageerror', error => console.log('ERROR', error.message));
      page.on('console', message => message.type() === 'error' && console.log('ERROR', message.text()));
      await page.goto(process.env.ORIGIN ?? 'http://localhost:5188/');
      await page.waitForFunction(() => document.documentElement.dataset.ready);
      await page.getByRole('button', { name: 'Play a demo' }).click();
      await page.waitForTimeout(wait);
      await page.evaluate(() => { window.gaps = []; let last = performance.now(); const step = now => { window.gaps.push(now - last); last = now; requestAnimationFrame(step); }; requestAnimationFrame(step); });
      const worst = {};
      // The number keys reach nine scenes. The other half is opened one after another, with time to be made.
      const keys = half ? ['9', ...Array(9).fill('v')] : ['2', '3', '4', '5', '6', '7', '8', '9', '1', '3'];
      for (const key of keys) {
        await page.evaluate(() => { window.gaps.length = 0; });
        await page.keyboard.press(key);
        await page.waitForTimeout(half ? 4000 : 1500);
        worst[half ? await page.evaluate(() => JSON.parse(localStorage.getItem('waveline.stage')).scene) : key] = await page.evaluate(() => Math.round(Math.max(...window.gaps)));
      }
      console.log(`opened ${wait} ms after play, longest gap in ms per scene:`, JSON.stringify(worst));
      await page.context().close();
    }
  } finally { await browser.close(); }
})().catch(error => { console.error(error); process.exit(1); });
