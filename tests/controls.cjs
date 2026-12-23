// Presses the new controls and checks what they do: node tests/controls.cjs [spotify|free|tab|songs|tv|trip|skins ...]
// Spotify and the shared tab are stand-ins (tests/shots.cjs), so no account is needed and nothing is heard.
const { chromium } = require('playwright-core');
const { signedIn } = require('./shots.cjs');
const origin = process.env.ORIGIN ?? 'http://localhost:5188/';
const ID = '0123456789abcdef0123456789abcdef';
const results = [];
const check = (name, ok, more = '') => { results.push(ok); console.log(ok ? 'ok  ' : 'FAIL', name, ok ? '' : more); };
const until = async (test, ms = 6000) => { for (const end = Date.now() + ms; Date.now() < end;) { if (await test()) return true; await new Promise(done => setTimeout(done, 80)); } return false; };

const groups = {
  async spotify(page) {
    const asked = await signedIn(page);
    await open(page, { spotify: ID, guided: true });
    await page.getByRole('button', { name: 'Listen to a tab' }).click();
    check('spotify: the real song shows', await until(async () => (await page.locator('.now-words strong').textContent()) === 'A song Spotify names'));
    check('spotify: artist, cover and place in the song', /The First Artist/.test(await page.locator('.now-words').textContent()) && await page.locator('.now img').count() === 1 && await until(async () => /1:1\d \/ 3:34/.test(await page.locator('.clock').textContent())));
    check('spotify: the title links to Spotify', (await page.locator('.now-words a').getAttribute('href')).startsWith('https://open.spotify.com/track/'));
    await page.getByRole('button', { name: 'Next song' }).click();
    check('spotify: next is sent', await until(() => asked.some(line => line.startsWith('POST /me/player/next'))), asked.join('\n'));
    await page.getByRole('button', { name: 'Pause', exact: true }).click();
    check('spotify: pause is sent', await until(() => asked.some(line => line.startsWith('PUT /me/player/pause'))), asked.join('\n'));
    await page.keyboard.press('q');
    const panel = page.locator('.panel');
    check('spotify: what comes next is listed', await until(async () => /What really comes next.*And the one after that.*Queue goes on/s.test(await panel.textContent())), await panel.textContent());
    await panel.getByLabel('Spotify song link').fill('https://open.spotify.com/track/4cOdK2wGLETKBW3PvgPWqT?si=x');
    await panel.getByRole('button', { name: 'Add', exact: true }).click();
    check('spotify: a pasted link is queued', await until(() => asked.some(line => /POST \/me\/player\/queue.*4cOdK2wGLETKBW3PvgPWqT/.test(line))), asked.join('\n'));
    await page.locator('.line input').press('End');
    check('spotify: moving in the song is sent', await until(() => asked.some(line => line.startsWith('PUT /me/player/seek'))), asked.join('\n'));
    await panel.getByRole('button', { name: 'Disconnect' }).click();
    check('spotify: disconnecting forgets the sign-in', await until(() => page.evaluate(() => !localStorage.getItem('waveline.spotify.refresh'))) && await until(async () => /Listening to a tab/.test(await page.locator('.now-words').textContent())));
  },
  async free(page) {
    await signedIn(page, { premium: false });
    await open(page, { spotify: ID, guided: true });
    await page.getByRole('button', { name: 'Listen to a tab' }).click();
    await until(async () => (await page.locator('.now-words strong').textContent()) === 'A song Spotify names');
    await page.getByRole('button', { name: 'Next song' }).click();
    await page.keyboard.press('q');
    check('free account: says why it cannot be controlled', await until(async () => /only lets Premium accounts/.test(await page.locator('.panel').textContent())));
    check('free account: buttons that cannot work are gone', await until(async () => await page.getByRole('button', { name: 'Next song' }).count() === 0));
  },
  async tab(page) {
    await signedIn(page);
    await page.addInitScript(() => localStorage.removeItem('waveline.spotify.refresh'));
    // Everything on its way to the speakers is measured here and then thrown away.
    await page.addInitScript(() => {
      const connect = AudioNode.prototype.connect;
      AudioNode.prototype.connect = function (to, ...rest) {
        if (to !== this.context?.destination || this.context instanceof OfflineAudioContext || this.gain?.value === 0) return connect.call(this, to, ...rest);
        const ear = this.context.createAnalyser(), off = this.context.createGain();
        off.gain.value = 0;
        connect.call(ear, off); connect.call(off, this.context.destination);
        (window.ears ??= []).push(ear);
        return connect.call(this, ear, ...rest) && to;
      };
      window.heard = async () => { let top = 0; for (let i = 0; i < 60; i++) { for (const ear of window.ears ?? []) { const data = new Float32Array(2048); ear.getFloatTimeDomainData(data); for (const value of data) top = Math.max(top, Math.abs(value)); } await new Promise(done => setTimeout(done, 12)); } return top; };
    });
    await open(page, { guided: true, volume: .8 });
    await page.getByRole('button', { name: 'Listen to a tab' }).click();
    await page.keyboard.press('q');
    check('tab: nobody is offered Spotify before it is set up', await until(async () => await page.locator('.panel').count() === 1) && await page.getByRole('button', { name: /Connect Spotify|Set up Spotify|Is it Spotify/ }).count() === 0);
    await page.keyboard.press('q');
    await page.keyboard.press('?');
    check('tab: whoever sets it up finds it under Shortcuts', await until(async () => await page.getByRole('button', { name: 'Set up Spotify' }).count() === 1));
    await page.keyboard.press('?');
    check('tab: says honestly what it knows', await until(async () => /Listening to a tab/.test(await page.locator('.now-words').textContent())));
    await page.waitForTimeout(1200);
    check('tab: asks the browser to hush the tab', await page.evaluate(() => window.asked.audio.suppressLocalAudioPlayback === true));
    const slider = page.getByRole('slider', { name: 'Volume' });
    // On a busy computer the sound takes a while to begin.
    let loud = 0;
    for (let i = 0; i < 8 && loud <= .05; i++) loud = await page.evaluate(() => window.heard());
    await slider.fill('0.2');
    await page.waitForTimeout(1200);
    const soft = await page.evaluate(() => window.heard());
    await page.getByRole('button', { name: 'Mute' }).click();
    await page.waitForTimeout(1200);
    const none = await page.evaluate(() => window.heard());
    check('tab: the slider sets how loud it is', loud > .05 && soft < loud * .45 && soft > .001 && none < .001, JSON.stringify({ loud, soft, none }));
    check('tab: the picture keeps going when muted', await until(() => page.evaluate(() => Number(document.documentElement.style.getPropertyValue('--loud')) > .05)));
    await page.keyboard.press('q');
    check('tab: the queue says what it cannot know', /does not say which song/.test(await page.locator('.panel').textContent()));
  },
  async songs(page) {
    await open(page, {});
    await page.getByRole('button', { name: 'Play a demo' }).click();
    await until(async () => await page.getByRole('button', { name: 'Pause', exact: true }).count() === 1, 15000);
    await page.keyboard.press('q');
    const names = () => page.locator('.panel .song-words strong').allTextContents();
    await page.locator('.panel').getByRole('button', { name: 'Shuffle' }).click();
    await page.waitForTimeout(300);
    const order = await names();
    const marked = await page.locator('.panel .song', { has: page.getByText('Next', { exact: true }) }).locator('strong').textContent();
    check('songs: shuffled list is in playing order', marked === order[1], `${marked} | ${order}`);
    await page.keyboard.press('n');
    check('songs: the one marked Next is the one that plays', await until(async () => (await page.locator('.now-words strong').textContent()) === marked, 12000));
    const before = await page.getByRole('slider', { name: 'Volume' }).inputValue();
    await page.locator('body').click({ position: { x: 300, y: 300 } });
    await page.keyboard.press('ArrowDown');
    check('songs: arrow keys change the volume', Number(await page.getByRole('slider', { name: 'Volume' }).inputValue()) < Number(before));
  },
  async tv(page) {
    await open(page, {});
    await page.getByRole('button', { name: 'Play a demo' }).click();
    await until(async () => await page.getByRole('button', { name: 'Pause', exact: true }).count() === 1, 15000);
    await page.keyboard.press('m');
    const start = page.getByRole('button', { name: 'Start TV mode' });
    check('tv: the first time, it warns about flashing lights', await until(async () => await start.count() === 1) && !(await page.evaluate(() => document.fullscreenElement)));
    await page.keyboard.press('Escape');
    check('tv: Escape turns it down', await until(async () => await start.count() === 0) && await page.locator('.deck').isVisible());
    await page.keyboard.press('m');
    await start.click();
    check('tv: nothing but the picture', await until(async () => !(await page.locator('.deck').isVisible()) && !(await page.locator('.top').isVisible())));
    check('tv: fills the screen', await until(() => page.evaluate(() => Boolean(document.fullscreenElement))));
    const chosen = () => page.evaluate(() => JSON.parse(localStorage.getItem('waveline.stage')));
    const first = await chosen();
    await page.keyboard.press('ArrowRight');
    check('tv: right arrow changes the scene', await until(async () => (await chosen()).scene !== first.scene && (await chosen()).scene));
    const second = await chosen();
    await page.keyboard.press('ArrowUp');
    check('tv: up arrow changes the skin', await until(async () => { const now = await chosen(); return now.light !== second.light || now.trail !== second.trail || now.texture !== second.texture; }));
    await page.keyboard.press('Enter');
    check('tv: Enter pauses', await until(() => page.evaluate(() => document.documentElement.style.getPropertyValue('--loud') === '0')));
    await page.waitForTimeout(5400);
    check('tv: the way out fades away', !(await page.locator('.tv-bar').getAttribute('data-seen')));
    await page.keyboard.press('Escape');
    check('tv: Escape leaves', await until(async () => await page.locator('.deck').isVisible() && !(await page.evaluate(() => Boolean(document.fullscreenElement)))));
    await page.keyboard.press('m');
    check('tv: it does not ask twice', await until(async () => !(await page.locator('.deck').isVisible())) && await start.count() === 0);
  },
  async trip(page) {
    await open(page, {});
    await page.getByRole('button', { name: 'Play a demo' }).click();
    await until(async () => await page.getByRole('button', { name: 'Pause', exact: true }).count() === 1, 15000);
    const kept = name => page.evaluate(key => JSON.parse(localStorage.getItem('waveline.stage') ?? '{}')[key], name);
    const panel = page.locator('.panel');
    const start = page.locator('dialog').getByRole('button', { name: 'Start TV mode' });
    const dark = async () => { await until(async () => await panel.count() === 0); await page.keyboard.press('l'); await panel.getByRole('tab', { name: 'TV' }).click(); };
    await dark();
    await panel.getByRole('button', { name: 'Keep them out' }).click();
    check('company: can be kept out', await until(async () => (await kept('company')) === false));
    await panel.getByRole('button', { name: 'Let them in' }).click();
    check('company: and let back in', await until(async () => (await kept('company')) === true));
    await panel.getByRole('button', { name: '30 minutes' }).click();
    check('trip: warns about flashing lights first', await until(async () => await start.count() === 1));
    await page.keyboard.press('Escape');
    check('trip: turning it down starts nothing', await until(async () => await start.count() === 0) && await page.locator('.deck').isVisible());
    await page.keyboard.press('m');
    await start.click();
    check('trip: and TV mode by itself is no trip', await until(async () => !(await page.locator('.deck').isVisible())) && !/of the trip/.test(await page.locator('.tv-bar').textContent()));
    await page.keyboard.press('Escape');
    await until(() => page.locator('.deck').isVisible());
    await dark();
    await panel.getByRole('button', { name: '30 minutes' }).click();
    check('trip: goes to TV mode and says how long is left', await until(async () => /30 min of the trip left/.test(await page.locator('.tv-bar').textContent().catch(() => ''))));
    await page.keyboard.press('Escape');
    check('trip: leaving TV mode ends it', await until(() => page.locator('.deck').isVisible()));
    await dark();
    check('trip: and it can be taken again', await until(async () => await panel.getByRole('button', { name: '15 minutes' }).count() === 1));
  },
  async skins(page) {
    await open(page, {});
    await page.getByRole('button', { name: 'Play a demo' }).click();
    await until(async () => await page.getByRole('button', { name: 'Pause', exact: true }).count() === 1, 15000);
    await page.keyboard.press('l');
    const panel = page.locator('.panel');
    await panel.getByRole('tab', { name: 'Skins' }).click();
    const all = await panel.locator('.scene').count();
    for (let i = 0; i < all; i++) { await panel.locator('.scene').nth(i).click(); await page.waitForTimeout(260); }
    check(`skins: all ${all} can be worn, one at a time`, await panel.locator('.scene[aria-pressed=true]').count() === 1);
    const pictures = () => page.evaluate(async () => { const all = [...document.querySelectorAll('.panel .scene img')]; for (const image of all) { image.loading = 'eager'; await image.decode().catch(() => {}); } return all.every(image => image.naturalWidth > 0); });
    check('skins: every picture loads', await pictures());
    await panel.getByRole('tab', { name: 'Scenes' }).click();
    const scenes = await panel.locator('.scene').count();
    check('skins: every scene has its picture', await pictures());
    for (let i = 0; i < scenes; i++) { await panel.locator('.scene').nth(i).click(); await page.waitForTimeout(700); }
    check(`skins: all ${scenes} scenes open`, await panel.locator('.scene').last().getAttribute('aria-pressed') === 'true');
    await panel.getByRole('tab', { name: 'Mix' }).click();
    await panel.getByRole('button', { name: 'Strobe', exact: true }).click();
    check('strobe: warns first', await page.getByRole('heading', { name: 'Hard flashing ahead' }).isVisible());
    await page.getByRole('button', { name: 'Keep it off' }).click();
    check('strobe: stays off', await panel.getByRole('button', { name: 'Strobe', exact: true }).getAttribute('aria-pressed') === 'false');
    const chosen = await page.evaluate(() => { const { scene, light, texture, trail } = JSON.parse(localStorage.getItem('waveline.stage')); return JSON.stringify([scene, light, texture, trail]); });
    await page.reload();
    await page.waitForFunction(() => document.documentElement.dataset.ready);
    check('skins: the choice is kept', await page.evaluate(was => { const { scene, light, texture, trail } = JSON.parse(localStorage.getItem('waveline.stage')); return was === JSON.stringify([scene, light, texture, trail]); }, chosen));
  },
};
async function open(page, store) {
  await page.addInitScript(value => { if (!localStorage.getItem('waveline.stage')) localStorage.setItem('waveline.stage', JSON.stringify(value)); }, store);
  await page.goto(origin);
  await page.waitForFunction(() => document.documentElement.dataset.ready, null, { timeout: 30000 });
}
(async () => {
  const names = process.argv.slice(2).length ? process.argv.slice(2) : Object.keys(groups);
  const browser = await chromium.launch({ channel: 'chrome', headless: false, args: ['--headless=new', '--mute-audio', '--autoplay-policy=no-user-gesture-required', '--use-angle=d3d11', '--enable-gpu'] });
  await Promise.all(names.map(async name => {
    const context = await browser.newContext({ viewport: { width: 1440, height: 900 } });
    const page = await context.newPage();
    page.on('pageerror', error => check(`${name}: no errors`, false, error.message));
    page.on('console', message => { if (message.type() === 'error' && !/ERR_NAME_NOT_RESOLVED|status of 403/.test(message.text())) check(`${name}: no errors`, false, message.text().slice(0, 400)); });
    await groups[name](page).catch(error => check(`${name}: finished`, false, error.message.slice(0, 600)));
    await context.close();
  }));
  await browser.close();
  console.log(`${results.filter(Boolean).length} of ${results.length} passed`);
  process.exit(results.every(Boolean) ? 0 : 1);
})();
