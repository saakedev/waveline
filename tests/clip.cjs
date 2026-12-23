// A clip of a song from the queue has picture and sound: node tests/clip.cjs
const { chromium } = require('playwright-core');
const path = require('node:path');
(async () => {
  const browser = await chromium.launch({ channel: 'chrome', headless: false, args: ['--headless=new', '--mute-audio', '--use-angle=d3d11', '--enable-gpu'] });
  const page = await browser.newPage({ viewport: { width: 1920, height: 1080 }, acceptDownloads: true });
  await page.goto(process.env.ORIGIN ?? 'http://localhost:5188/');
  await page.waitForFunction(() => document.documentElement.dataset.ready);
  await page.getByRole('button', { name: 'Play a demo' }).click();
  await page.waitForTimeout(17000);
  const saved = page.waitForEvent('download', { timeout: 40000 });
  await page.keyboard.press('r');
  const plan = (process.env.PLAN ?? '1,2').split(',');
  for (const key of plan) { await page.keyboard.press(key); await page.waitForTimeout(15000 / plan.length); }
  const clip = await saved;
  await clip.saveAs(path.join(__dirname, '..', 'shots', clip.suggestedFilename()));
  console.log(clip.suggestedFilename(), await page.locator('.notes p').textContent());
  await browser.close();
})().catch(error => { console.error(error); process.exit(1); });
