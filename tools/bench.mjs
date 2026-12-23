// Plays a made-up song through one scene and shows what it does:
//   node <this folder>/bench.mjs <scene file.ts> [--out sheet.jpg] [--light heat] [--texture clean] [--size 960x540] [--full] [--textures file.ts] [--part 3] [--speed]
// Add --still 32 for one small picture of that moment, or --still 32 --each lights (or textures, trails) for that moment in all of them.
// Saves twelve pictures on one sheet and prints numbers. --speed instead measures how long the graphics card needs for a frame, alone and with every pixel finished.
import { borrow, touch } from './borrow.mjs';
import { mkdirSync, rmdirSync, statSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { basename, dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));
const args = process.argv.slice(2);
const flag = (name, usual) => { const i = args.indexOf(`--${name}`); return i < 0 ? usual : args[i + 1]; };
const file = args[0] && resolve(args[0]);
if (!file) { console.error('Give a scene file.'); process.exit(2); }
const [width, height] = flag('size', '960x540').split('x').map(Number);
const out = resolve(flag('out', join(tmpdir(), `bench-${basename(file, '.ts')}.jpg`)));

// Pictures may be made six at a time. Speed can only be measured alone, so --speed waits for the turn that every
// heavy job on this computer shares: a folder that exists while somebody works.
const speed = args.includes('--speed');
const places = speed ? [process.env.HEAVY_LOCK ?? join(tmpdir(), 'waveline-speed')] : [1, 2, 3, 4, 5, 6].map(n => join(tmpdir(), 'waveline-bench', String(n)));
let lock = '';
mkdirSync(dirname(places[0]), { recursive: true });
mkdirSync(join(tmpdir(), 'waveline-bench'), { recursive: true });
for (let waited = 0; !lock; waited++) {
  for (const place of places) {
    try { mkdirSync(place); lock = place; break; } catch {
      try { if (Date.now() - statSync(place).mtimeMs > (speed ? 900000 : 180000)) rmdirSync(place); } catch {}
    }
  }
  if (lock) break;
  if (waited > 1200) { console.error('The computer stayed busy for 20 minutes. Try again later.'); process.exit(3); }
  if (waited === 5) console.error('Waiting for a free place...');
  await new Promise(done => setTimeout(done, args.includes('--soon') ? 120 : 700 + Math.random() * 600));
}
const free = () => { try { rmdirSync(lock); } catch {} };
for (const signal of ['SIGINT', 'SIGTERM', 'SIGHUP', 'SIGBREAK']) process.on(signal, () => { free(); process.exit(1); });

let context;
let code = 0;
try {
  const [{ build }, { chromium }] = await Promise.all([import('vite'), import('playwright-core')]);
  // Another copy of the textures can be tried without changing this one.
  const other = flag('textures', '') && resolve(flag('textures', ''));
  const swap = { name: 'swap', enforce: 'pre', resolveId: id => (other && /(^|\/)textures$/.test(id) ? other : null) };
  const made = await build({
    plugins: [swap],
    configFile: false, logLevel: 'error', root: here, css: { postcss: {} }, publicDir: false,
    resolve: { alias: { '@core': resolve(here, '../core'), 'the-scene': file } },
    build: { write: false, minify: false, lib: { entry: join(here, 'bench-page.ts'), formats: ['iife'], name: 'x' }, rollupOptions: { output: { codeSplitting: false } } },
  });
  const script = [made].flat()[0].output.find(item => item.type === 'chunk').code;
  const browser = await borrow(chromium, speed ? '' : ['', '-2', '-3'][(Number(basename(lock)) - 1) % 3]);
  const busy = setInterval(touch, 5000);
  busy.unref();
  context = await browser.newContext({ viewport: { width: Math.max(width, 960), height: Math.max(height, 540) } });
  const page = await context.newPage();
  page.on('console', message => { if (['error', 'warning'].includes(message.type())) console.log(message.text().slice(0, 1500)); });
  await page.setContent('<!doctype html><body style="margin:0;background:#000"><canvas></canvas>');
  await page.addScriptTag({ content: script });
  const work = page.evaluate(options => window.bench(options), { width, height, light: flag('light', 'heat'), texture: flag('texture', 'clean'), part: Number(flag('part', 0)), still: Number(flag('still', 0)), each: flag('each', ''), trail: flag('trail', 'none'), cells: args.includes('--cells'), speed, deep: Number(flag('deep', 0)), change: args.includes('--change'), sizes: args.includes('--full') ? [960] : [560] });
  const { picture, pictures, numbers } = await Promise.race([work, new Promise((_, no) => setTimeout(() => no(new Error('Too slow: the scene did not finish in 80 seconds.')), 80000))]);
  mkdirSync(dirname(out), { recursive: true });
  writeFileSync(out, Buffer.from(picture.split(',')[1], 'base64'));
  // --cells <folder>: each of them as its own small picture too.
  if (args.includes('--cells')) {
    mkdirSync(resolve(flag('cells', '')), { recursive: true });
    for (const [id, data] of Object.entries(pictures)) writeFileSync(join(resolve(flag('cells', '')), `${id}.webp`), Buffer.from(data.split(',')[1], 'base64'));
  }
  console.log(JSON.stringify(numbers, null, 1));
  console.log(out);
} catch (error) {
  console.error(String(error.message ?? error).slice(0, 3000));
  code = 1;
} finally {
  await Promise.race([context?.close().catch(() => {}), new Promise(done => setTimeout(done, 8000))]);
  touch();
  free();
}
process.exit(code);
