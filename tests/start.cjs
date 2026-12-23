// The page opens, draws its stage and plays a demo, without a single error: node tests/start.cjs
const { chromium } = require('playwright-core');
const origin = process.env.ORIGIN ?? 'http://localhost:5188/';
(async () => {
  // Also draws without a graphics card, slowly.
  const browser = await chromium.launch({ channel: 'chrome', headless: false, args: ['--headless=new', '--mute-audio', '--enable-unsafe-swiftshader', '--autoplay-policy=no-user-gesture-required'] });
  const page = await browser.newPage({ viewport: { width: 960, height: 600 } });
  page.setDefaultTimeout(60000);
  const problems = [];
  page.on('pageerror', error => problems.push(error.message));
  page.on('response', response => { if (response.status() >= 400) problems.push(`${response.status()} ${response.url()}`); });
  await page.goto(origin);
  await page.waitForSelector('html[data-ready][data-lit]', { state: 'attached' });
  if (await page.locator('.no-gl').count()) problems.push('The stage did not start');
  await page.getByRole('button', { name: 'Play a demo' }).click();
  await page.waitForFunction(() => /After Hours/.test(document.querySelector('.now-words')?.textContent ?? ''));
  await page.waitForFunction(() => Number(document.documentElement.style.getPropertyValue('--loud')) > .02);
  await browser.close();
  console.log(problems.length ? problems.join('\n') : 'It opens, draws and plays.');
  process.exit(problems.length ? 1 : 0);
})().catch(error => { console.error(error.message); process.exit(1); });
