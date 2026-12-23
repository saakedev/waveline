// Films the stage with a real song, smoothly, however busy the computer is:
//   node tools/film.mjs <song> --scenes planet,fever [--from 30] [--seconds 24] [--size 1920x1080] [--light heat,silver] [--texture clean] [--skins haunted,acid] [--intensity .5] [--unlimited] [--mbps 16] [--out film.mp4]
// The scenes share the time equally. The song's own sound is laid under the film.
import { build } from 'vite';
import { chromium } from 'playwright-core';
import { spawnSync } from 'node:child_process';
import { appendFileSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { borrow, touch } from './borrow.mjs';

const here = dirname(fileURLToPath(import.meta.url));
const args = process.argv.slice(2);
const flag = (name, usual) => { const i = args.indexOf(`--${name}`); return i < 0 ? usual : args[i + 1]; };
const song = resolve(args[0]);
const scenes = flag('scenes', 'planet').split(',');
const lights = flag('light', 'heat').split(',');
const skins = flag('skins', '').split(',');
const [width, height] = flag('size', '1920x1080').split('x').map(Number);
const seconds = Number(flag('seconds', 24));
const from = Number(flag('from', 0));
const out = resolve(flag('out', `shots/film-${scenes.join('-')}.mp4`));
const raw = `${out}.h264`;

const made = await build({
  configFile: false, logLevel: 'error', root: here, css: { postcss: {} }, publicDir: false,
  resolve: { alias: { '@core': resolve(here, '../core') } },
  build: { write: false, minify: false, lib: { entry: resolve(here, 'film-page.ts'), formats: ['iife'], name: 'x' }, rollupOptions: { output: { codeSplitting: false } } },
});
const script = [made].flat()[0].output.find(item => item.type === 'chunk').code;
// Windows gives out process numbers in steps of four.
const browser = await borrow(chromium, `-film-${Math.floor(process.pid / 4) % 3}`);
const busy = setInterval(touch, 5000);
const context = await browser.newContext({ viewport: { width, height } });
let code = 0;
try {
  const page = await context.newPage();
  page.on('console', message => { if (message.type() === 'error') console.log(message.text().slice(0, 800)); });
  // Encoding video needs a page with a safe address, so this one is answered from here.
  await page.route('https://film.test/**', route => (route.request().url().endsWith('/song')
    ? route.fulfill({ body: readFileSync(song), contentType: 'audio/mpeg' })
    : route.fulfill({ body: '<!doctype html><body style="margin:0;background:#000"><canvas></canvas>', contentType: 'text/html' })));
  await page.goto('https://film.test/');
  writeFileSync(raw, '');
  await page.exposeFunction('keep', part => appendFileSync(raw, Buffer.from(part, 'base64')));
  await page.addScriptTag({ content: script });
  const cuts = scenes.map((scene, i) => ({ at: i * seconds / scenes.length, scene, light: lights[i % lights.length], skin: skins[i % skins.length] }));
  const began = Date.now();
  const { story, held, beats, seconds: length } = await page.evaluate(plan => window.film(plan), { song: 'https://film.test/song', from, seconds, width, height, mbps: Number(flag('mbps', 16)), intensity: Number(flag('intensity', .5)), limit: !args.includes('--unlimited'), texture: flag('texture', 'clean'), guest: Number(flag('guest', -1)), deep: Number(flag('deep', 0)), ahead: args.includes('--ahead'), cuts });
  const joined = spawnSync('ffmpeg', ['-loglevel', 'error', '-y', '-r', '60', '-i', raw, '-ss', String(from), '-t', String(length), '-i', song, '-map', '0:v', '-map', '1:a', '-c:v', 'copy', '-c:a', 'aac', '-b:a', '192k', '-shortest', '-movflags', '+faststart', out], { encoding: 'utf8' });
  if (joined.status) throw new Error(joined.stderr);
  // How often the limiter had to step in over more than a twentieth of the picture. A scene that needs it often looks worse for it.
  for (const [i, what] of ['brightness', 'red'].entries()) if (held.length) console.log(`held back, ${what}: ${Math.round(held.filter(one => one[i] > .05).length / held.length * 100)}% of the time, at most ${Math.round(Math.max(...held.map(one => one[i])) * 100)}% of the picture`);
  console.log(`beats heard: ${beats}, hardest drop: ${Math.max(...story.map(({ drop }) => drop))}`);
  console.log(story.filter((_, i) => i % 2 === 0).map(({ at, tension, drop, chapters }) => `${at}s t${tension} d${drop} c${chapters}`).join(' | '));
  console.log(`${out} (${length.toFixed(1)} s of film in ${((Date.now() - began) / 1000).toFixed(0)} s)`);
} catch (error) {
  console.error(String(error.message ?? error).slice(0, 2000));
  code = 1;
} finally {
  clearInterval(busy);
  await Promise.race([context.close().catch(() => {}), new Promise(done => setTimeout(done, 8000))]);
  touch();
  rmSync(raw, { force: true });
}
process.exit(code);
