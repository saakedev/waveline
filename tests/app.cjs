// Opens the built Windows app and uses it: node tests/app.cjs [pictures folder]   (needs `npm run app:build`)
// The sound is made up and never played, and what Windows says is a stand-in, so nobody's music is touched.
const path = require('node:path');
const { launch, newProfile, until } = require('./app-launch.cjs');
const results = [];
const check = (name, ok, more = '') => { results.push(Boolean(ok)); console.log(ok ? 'ok  ' : 'FAIL', name, ok ? '' : more); };
const pictures = process.argv[2];
const COVER = 'data:image/svg+xml;base64,' + Buffer.from('<svg xmlns="http://www.w3.org/2000/svg" width="200" height="200"><rect width="200" height="200" fill="#1b3bd6"/><circle cx="100" cy="100" r="55" fill="#ff5fa8"/></svg>').toString('base64');

(async () => {
  const profile = newProfile();
  let app;
  try {
    app = await launch(profile, 'tone');
    let { page } = app;
    const problems = [];
    page.on('pageerror', error => problems.push(error.message));
    page.on('console', message => { if (message.type() === 'error') problems.push(message.text()); });
    const picture = name => pictures && page.screenshot({ path: path.join(pictures, `app-${name}.png`) });
    const lit = () => page.waitForSelector('html[data-ready][data-lit]', { state: 'attached', timeout: 40000 });
    await lit();
    check('it opens from its own files, not from a website', (await page.evaluate(() => location.href)).startsWith('https://tauri.localhost/'));
    check('nothing is listened to before somebody says so', await page.locator('.deck').count() === 0);
    check('there is no tab to choose and no login', await page.getByRole('button', { name: /Listen to a tab|Log in/ }).count() === 0);
    check('the page may not ask the app for more than it needs', await page.evaluate(() => window.__TAURI__.core.invoke('plugin:window|set_title', { value: 'x' }).then(() => false, () => true)));

    // From here on Windows says what this test tells it to.
    await page.addInitScript(() => {
      const real = window.wavelineApp;
      window.pressed = [];
      window.wavelineApp = { ...real, playing(listener) { window.say = listener; }, press: (...what) => window.pressed.push(what.filter(item => item != null).join(' ')) };
    });
    await page.reload();
    await lit();
    await page.waitForTimeout(1500);
    await picture('start');
    const say = now => page.evaluate(next => window.say(next), now && { app: 'Spotify.exe', artist: '', album: '', art: '', playing: true, position: 61, duration: 214, at: Date.now(), toggles: true, next: true, previous: true, seeks: true, ...now });
    const pressed = what => until(() => page.evaluate(one => window.pressed.some(item => item.startsWith(one)), what));
    const words = () => page.locator('.now-words').textContent().catch(() => '');

    await page.getByRole('button', { name: /^Listen to this computer/ }).click();
    check('one tap and it listens, with nothing asked', await until(async () => /Listening to this computer/.test(await words())), await page.locator('body').textContent());
    const levels = await page.evaluate(async () => { const all = []; for (let i = 0; i < 80; i++) { all.push(Number(document.documentElement.style.getPropertyValue('--loud')) || 0); await new Promise(done => setTimeout(done, 50)); } return all; });
    const [low, high] = [Math.min(...levels.slice(10)), Math.max(...levels)];
    check(`the sound reaches the picture and moves it (${low} to ${high})`, high > .15 && low < high / 2);
    check('and its beat is heard', await until(async () => /1[12]\d BPM/.test(await page.locator('.deck').textContent()), 20000), await page.locator('.deck').textContent());
    await say({ title: 'A song Windows names', artist: 'Somebody', art: COVER });
    check('the song, its artist and its cover show', await until(async () => /A song Windows names.*Somebody/s.test(await words())) && await page.locator('.now img').count() === 1);
    check('and where it is', await until(async () => /1:0\d \/ 3:34/.test(await page.locator('.clock').textContent())));
    await page.waitForTimeout(1200);
    await picture('song');
    await page.mouse.move(500, 500);
    await page.getByRole('button', { name: 'Pause', exact: true }).click();
    check('pause goes to the app that plays', await pressed('toggle'));
    await page.getByRole('button', { name: 'Next song' }).click();
    check('and so does next', await pressed('next'));
    await page.locator('.line input').press('End');
    check('and a place in the song', await pressed('seek 2'));
    await say(null);
    check('when no app says so, it says what it hears', await until(async () => /Listening to this computer/.test(await words())));
    await page.getByRole('button', { name: 'Stop listening' }).click();
    check('stopping goes back to the start', await until(async () => await page.locator('.deck').count() === 0));
    check('no errors', !problems.length, problems.join('\n'));
    await page.getByRole('button', { name: 'Close', exact: true }).click();
    check('the button in the corner closes it', await until(() => app.over));

    app = await launch(profile, 'tone');
    ({ page } = app);
    check('the next time it listens by itself', await until(async () => await page.locator('.deck').count() === 1, 40000));
  } catch (error) { check(error.message.split('\n').join(' | '), false); }
  await app?.close();
  await profile.remove();
  console.log(`${results.filter(Boolean).length} of ${results.length} passed`);
  process.exit(results.every(Boolean) ? 0 : 1);
})();
