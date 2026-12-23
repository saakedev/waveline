// One browser for every bench on this computer. Starting one for each run left dozens of them dying at the same time.
// It is started by the first bench that needs it and ends itself, and everything it opened, after two quiet minutes.
import { chromium } from 'playwright-core';
import { spawnSync } from 'node:child_process';
import { rmSync, statSync, writeFileSync } from 'node:fs';

const file = process.argv[2];
const server = await chromium.launchServer({ channel: 'chrome', headless: false, args: ['--headless=new', '--mute-audio', '--use-angle=d3d11', '--enable-gpu'] });
const { pid } = server.process();
let over = false;
async function end() {
  if (over) return;
  over = true;
  rmSync(file, { force: true });
  await Promise.race([server.close().catch(() => {}), new Promise(done => setTimeout(done, 8000))]);
  spawnSync('taskkill', ['/PID', String(pid), '/T', '/F'], { stdio: 'ignore' });
  process.exit();
}
server.on('close', () => { rmSync(file, { force: true }); process.exit(); });
for (const signal of ['SIGINT', 'SIGTERM', 'SIGHUP', 'SIGBREAK']) process.on(signal, end);
writeFileSync(file, JSON.stringify({ at: server.wsEndpoint(), pid, keeper: process.pid }));
// A bench touches the file while it works. A browser is also replaced after half an hour, before it grows stale.
const born = Date.now();
setInterval(() => {
  try {
    const quiet = Date.now() - statSync(file).mtimeMs;
    if (quiet > 120000 || (Date.now() - born > 1800000 && quiet > 15000)) void end();
  } catch { void end(); }
}, 5000);
