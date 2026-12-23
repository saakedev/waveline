// Waveline and its second-screen window together, for as long as a party: does anything pile up, and does the picture
// come back when the graphics card gives up? node tests/two.cjs [minutes] [song.mp3 ...]   COPIES=2 opens the page twice.
const { chromium } = require('playwright-core');
const { execFile } = require('node:child_process');
const ORIGIN = process.env.ORIGIN ?? 'http://localhost:5191/';
const [minutes = '10', ...songs] = process.argv.slice(2), COPIES = Number(process.env.COPIES ?? 1);
const [width, height] = (process.env.SIZE ?? '1920x1080').split('x').map(Number);

// Counts what the page asks of the graphics card and what it gives back.
const count = () => {
  localStorage.setItem('waveline.stage', JSON.stringify({ volume: 0, warned: true, auto: 'quick', scene: 'planet' }));
  const kept = window.kept = { Texture: 0, Buffer: 0, Program: 0, Framebuffer: 0, VertexArray: 0, lost: 0, back: 0, frames: 0, contexts: 0 };
  const proto = WebGL2RenderingContext.prototype;
  for (const kind of ['Texture', 'Buffer', 'Program', 'Framebuffer', 'VertexArray']) {
    const [create, remove] = [proto[`create${kind}`], proto[`delete${kind}`]], alive = new WeakSet();
    proto[`create${kind}`] = function () { const made = create.call(this); if (made) { alive.add(made); kept[kind]++; } return made; };
    proto[`delete${kind}`] = function (item) { if (item && alive.delete(item)) kept[kind]--; return remove.call(this, item); };
  }
  document.addEventListener('webglcontextlost', () => { kept.lost++; for (const kind of ['Texture', 'Buffer', 'Program', 'Framebuffer', 'VertexArray']) kept[kind] = 0; }, true);
  document.addEventListener('webglcontextrestored', () => kept.back++, true);
  const step = () => { kept.frames++; requestAnimationFrame(step); };
  requestAnimationFrame(step);
};
const memory = pid => new Promise(done => execFile('powershell', ['-NoProfile', '-Command',
  `(Get-Counter '\\GPU Process Memory(pid_${pid}_*)\\Dedicated Usage').CounterSamples | Measure-Object CookedValue -Sum | % Sum`], (_, out) => done(Math.round(Number(out) / 2 ** 20) || 0)));

(async () => {
  const browser = await chromium.launch({ channel: 'chrome', headless: false, args: ['--headless=new', '--mute-audio', '--use-angle=d3d11', '--enable-gpu', '--disable-popup-blocking', '--disable-backgrounding-occluded-windows', '--disable-renderer-backgrounding'] });
  const problems = [], said = [];
  try {
    const cdp = await browser.newBrowserCDPSession();
    const gpu = async () => (await cdp.send('SystemInfo.getProcessInfo')).processInfo.find(item => item.type === 'GPU')?.id;
    const context = await browser.newContext({ viewport: { width, height } });
    const open = async n => {
      const page = await context.newPage();
      page.on('pageerror', error => problems.push(`${n}: ${error.message}`));
      page.on('crash', () => problems.push(`${n}: the tab crashed`));
      page.on('console', message => ['error', 'warning'].includes(message.type()) && said.push(message.text().slice(0, 200)));
      page.on('filechooser', () => {});
      await page.addInitScript(count);
      await page.goto(ORIGIN);
      await page.waitForFunction(() => document.documentElement.dataset.ready);
      if (songs.length) {
        const [picker] = await Promise.all([page.waitForEvent('filechooser'), page.keyboard.press('a')]);
        await picker.setFiles(songs);
      } else await page.getByRole('button', { name: 'Play a demo' }).click();
      await page.waitForTimeout(2500);
      await page.keyboard.press('l');
      const [screen] = await Promise.all([context.waitForEvent('page', { timeout: 15000 }), page.getByRole('button', { name: 'Show on another screen' }).click()]);
      await page.keyboard.press('Escape');
      await screen.setViewportSize({ width, height });
      return { page, screen };
    };
    const windows = [];
    for (let n = 1; n <= COPIES; n++) windows.push(await open(n));
    const look = async () => {
      const at = await gpu(), rows = [];
      for (const { page, screen } of windows) {
        const kept = await page.evaluate(() => ({ ...window.kept, scene: JSON.parse(localStorage.getItem('waveline.stage')).scene, heap: Math.round(performance.memory.usedJSHeapSize / 2 ** 20) }));
        const copy = await screen.evaluate(() => { const video = document.querySelector('video'); return { shown: video.getVideoPlaybackQuality().totalVideoFrames, width: video.videoWidth }; });
        rows.push({ kept, copy });
      }
      return { at, memory: await memory(at), rows };
    };
    const history = [];
    const began = Date.now();
    let last = await look();
    for (let i = 0; Date.now() - began < Number(minutes) * 60000; i++) {
      const since = Date.now();
      // The autopilot changes scenes by itself. A few extra steps make sure every scene comes past more than once.
      for (let k = 0; k < 3; k++) { await windows[0].page.waitForTimeout(6500); for (const { page } of windows) await page.keyboard.press(']'); }
      const now = await look(), seconds = (Date.now() - since) / 1000;
      history.push(now);
      console.log(`${((Date.now() - began) / 60000).toFixed(1)} min  graphics memory ${now.memory} MB  ${now.rows.map(({ kept, copy }, n) =>
        `[${kept.scene}: ${kept.Texture} textures, ${kept.Program} programs, ${kept.Buffer} buffers, ${kept.Framebuffer} targets, heap ${kept.heap} MB, ${Math.round((kept.frames - last.rows[n].kept.frames) / seconds)} fps, second screen ${Math.round((copy.shown - last.rows[n].copy.shown) / seconds)} fps at ${copy.width}, lost ${kept.lost}]`).join(' ')}`);
      for (const [n, { copy, kept }] of now.rows.entries()) { if (copy.shown === last.rows[n].copy.shown) problems.push(`the second screen stood still at ${i}`); if (kept.lost) problems.push('the picture was lost'); }
      if (problems.length > 5) break;
      last = now;
    }
    // Once every scene has been kept and let go, the numbers have to stay level.
    const third = Math.floor(history.length / 3), most = list => Math.max(...list.map(item => item.memory)), textures = list => Math.max(...list.map(item => item.rows[0].kept.Texture));
    const [middle, end] = [history.slice(third, third * 2), history.slice(-third)];
    console.log(`graphics memory at most: middle ${most(middle)} MB, end ${most(end)} MB; textures at most: middle ${textures(middle)}, end ${textures(end)}`);
    if (most(end) > most(middle) * 1.2 + 50) problems.push('graphics memory keeps growing');
    if (textures(end) > textures(middle) + 6) problems.push('textures pile up');
    // The graphics process dies, as it does when a driver restarts.
    await cdp.send('Browser.crashGpuProcess').catch(() => {});
    await windows[0].page.waitForTimeout(9000);
    const before = await look();
    await windows[0].page.waitForTimeout(3000);
    const after = await look();
    for (const [n, row] of after.rows.entries()) {
      const light = await windows[n].page.evaluate(() => { const c = Object.assign(document.createElement('canvas'), { width: 64, height: 36 }), x = c.getContext('2d'); return new Promise(done => requestAnimationFrame(() => { x.drawImage(document.querySelector('canvas'), 0, 0, 64, 36); done(Math.max(...x.getImageData(0, 0, 64, 36).data.filter((_, i) => i % 4 < 3))); })); });
      const copied = row.copy.shown - before.rows[n].copy.shown;
      console.log(`after the graphics process died: lost ${row.kept.lost}, back ${row.kept.back}, brightest point ${light}, second screen got ${copied} new pictures in 3 s`);
      if (!row.kept.back) problems.push('the picture did not come back');
      if (copied < 30) problems.push('the second screen did not come back');
    }
  } catch (error) { problems.push(error.message); } finally { await browser.close(); }
  console.log(`${problems.length ? `FAIL ${[...new Set(problems)].join('; ')}` : 'PASS'}   messages: ${[...new Set(said)].join(' | ').slice(0, 600) || 'none'}`);
  process.exit(problems.length ? 1 : 0);
})();
