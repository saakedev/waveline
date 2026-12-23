// Starts the built Windows app for a test: muted, on a desktop nobody sees (unseen.ps1), with a profile of its own and a
// door for Playwright.
const { chromium } = require('playwright-core');
const { spawn } = require('node:child_process');
const { mkdtempSync, rmSync } = require('node:fs');
const { createServer } = require('node:net');
const { tmpdir } = require('node:os');
const path = require('node:path');

const program = process.env.WAVELINE_APP ?? path.join(__dirname, '..', 'desktop', 'target', 'release', 'waveline.exe');
const wait = ms => new Promise(done => setTimeout(done, ms));
const freePort = () => new Promise(done => { const server = createServer().listen(0, '127.0.0.1', () => { const { port } = server.address(); server.close(() => done(port)); }); });

exports.until = async (test, ms = 15000) => { for (const end = Date.now() + ms; Date.now() < end;) { if (await test()) return true; await wait(100); } return false; };
exports.newProfile = () => {
  const folder = mkdtempSync(path.join(tmpdir(), 'waveline-app-'));
  return { folder, remove: async () => { await wait(1200); rmSync(folder, { recursive: true, force: true, maxRetries: 8, retryDelay: 500 }); } };
};
// sound: 'tone' for a made-up sound, '1' for what the computer really plays.
exports.launch = async (profile, sound) => {
  const port = await freePort();
  const child = spawn('powershell', ['-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', path.join(__dirname, 'unseen.ps1'), program], { windowsHide: true, stdio: ['ignore', 'pipe', 'inherit'], env: { ...process.env, WAVELINE_TEST: sound, WAVELINE_TEST_FLAGS: `--remote-debugging-port=${port}`, WAVELINE_TEST_PROFILE: profile.folder } });
  let over = false, id = 0;
  child.on('exit', () => { over = true; });
  child.stdout.on('data', text => { id ||= Number(text); });
  let browser;
  for (const end = Date.now() + 40000; !browser;) {
    try { browser = await chromium.connectOverCDP(`http://127.0.0.1:${port}`); } catch (error) { if (over || Date.now() > end) throw new Error(over ? 'The app closed by itself' : error.message); await wait(300); }
  }
  const context = browser.contexts()[0];
  while (!context.pages().length) await wait(100);
  const page = context.pages()[0];
  page.setDefaultTimeout(15000);
  return { page, context, id, get over() { return over; }, async close() { await browser.close().catch(() => {}); if (!over && id) try { process.kill(id); } catch {} } };
};
