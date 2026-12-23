import { spawn } from 'node:child_process';
import { existsSync, mkdirSync, readFileSync, rmdirSync, rmSync, statSync, utimesSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

// Benches and films share a few browsers (bench-browser.mjs), which close themselves when nobody has used them for a while.
// Not one, for a browser sends everything to the graphics card from a single thread and would keep them all waiting.
const here = dirname(fileURLToPath(import.meta.url));
const pool = join(tmpdir(), 'waveline-bench');
let card = join(pool, 'browser.json');
export async function borrow(chromium, which = '') {
  card = join(pool, `browser${which}.json`);
  mkdirSync(pool, { recursive: true });
  for (let tries = 0; tries < 120; tries++) {
    try {
      const { at } = JSON.parse(readFileSync(card, 'utf8'));
      const browser = await chromium.connect(at, { timeout: 20000 });
      touch();
      return browser;
    } catch (error) {
      if (error.code !== 'ENOENT' && !(error instanceof SyntaxError)) rmSync(card, { force: true });
    }
    const starting = join(pool, `starting${which}`);
    try {
      mkdirSync(starting);
      spawn(process.execPath, [join(here, 'bench-browser.mjs'), card], { detached: true, stdio: 'ignore', windowsHide: true }).unref();
    } catch {
      try { if (Date.now() - statSync(starting).mtimeMs > 45000) rmdirSync(starting); } catch {}
    }
    for (let i = 0; i < 40 && !existsSync(card); i++) await new Promise(done => setTimeout(done, 250));
    if (existsSync(card)) try { rmdirSync(starting); } catch {}
  }
  throw new Error('The test browser did not start.');
}
export const touch = () => { try { utimesSync(card, new Date(), new Date()); } catch {} };
