// Counts visits and which buttons get pressed, so there is an answer to "does anybody use this?".
// No cookies, no names, nothing about what somebody listens to. privacy.html says it in plain words.
// Only on Waveline's own two addresses: a copy of this page somewhere else sends nothing.

const OURS = { 'wavelineapp.com': '', 'studio.saake.dev': '/waveline' };
const SITE = '8ada26e7-0df8-4d8d-98ec-07a6f600e1d5', OUT = 'waveline-uncounted';

// Whether this browser asked to be left out, here or in its settings.
export const isOut = () => {
  if (navigator.globalPrivacyControl || navigator.doNotTrack === '1') return 'browser';
  try { return localStorage.getItem(OUT) ? 'here' : ''; } catch { return ''; }
};
export const leave = out => { try { out ? localStorage.setItem(OUT, '1') : localStorage.removeItem(OUT); } catch { /* then it stays as it is */ } };

const base = OURS[location.hostname], asked = new URLSearchParams(location.search);
// Somebody coming back from Spotify's login is not a new visit, and what stands in the address then is nobody's business.
const returning = ['code', 'state', 'error'].some(name => asked.has(name));
const here = () => {
  const tags = new URLSearchParams([...asked].filter(([name]) => /^utm_(source|medium|campaign|content|term)$/.test(name))).toString();
  return location.pathname.slice(base.length).replace(/index\.html$/, '') + (tags && '?' + tags);
};
const from = () => { try { const { host, origin, pathname } = new URL(document.referrer); return host === location.host ? '' : origin + pathname; } catch { return ''; } };

export function count(name, data) {
  if (base === undefined || navigator.webdriver || isOut()) return;
  const payload = { website: SITE, hostname: location.hostname, url: here(), referrer: from(), title: document.title, screen: `${screen.width}x${screen.height}`, language: navigator.language, name, data };
  fetch(base + '/hello', { method: 'POST', keepalive: true, headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ type: 'event', payload }) }).catch(() => {});
}

// These are presses, not promises: whether a download arrived or a star was given, only GitHub knows.
const PRESSED = {
  files: 'Pressed Open your music', microphone: 'Pressed Microphone', choose: 'Pressed Choose the tab',
  computer: 'Pressed Hear this computer', send: 'Pressed Send it to my PC', 'log-in': 'Pressed Spotify login',
};
// Before anything else hears of the press: the button may be gone right after it.
document.addEventListener('click', event => {
  const to = event.target.closest?.('a[href]'), link = to?.href ?? '', does = event.target.closest?.('[data-do]')?.dataset.do ?? '';
  if (link.endsWith('/Waveline-Setup.exe')) count('Clicked download');
  else if (link.endsWith('/Waveline.dmg')) count('Clicked download for Mac');
  else if (/\/Waveline-linux-x86_64\.(deb|tar\.gz)$/.test(link)) count('Clicked download for Linux');
  else if (link.includes('github.com/saakedev/waveline/releases')) count('Opened the releases');
  else if (/github\.com\/saakedev\/waveline\/?$/.test(link) && /star/i.test(to.ariaLabel ?? to.textContent)) count('Clicked star');
  else if (link.includes('github.com/saakedev/waveline')) count('Opened GitHub');
  else if (does.startsWith('wear ')) count('Changed the look', { look: does.slice(5) });
  // Somebody asked whether it works with something, out of a list of our own.
  else if (does.startsWith('ask ')) count('Asked if it works with', { what: does.slice(4) });
  else if (does === 'play') count(event.target.closest('[data-do]').hasAttribute('data-own') ? 'Pressed Play own music' : 'Pressed Play a demo');
  else if (Object.hasOwn(PRESSED, does)) count(PRESSED[does]);
}, true);

if (!returning) count();

// Whether anybody finds out that the planet can be played. Once a visit, and not which notes.
const first = document.getElementById('start');
if (first) new MutationObserver((_, seen) => { if (first.hasAttribute('data-played')) { seen.disconnect(); count('Played the planet'); } }).observe(first, { attributeFilter: ['data-played'] });

// How long the music ran while somebody was looking, in rough steps.
const start = document.getElementById('start'), steps = [1, 5, 15, 30, 60];
let minutes = 0;
if (start) setInterval(() => {
  if (document.hidden || !start.hasAttribute('data-gone')) return;
  minutes += 1;
  if (steps.includes(minutes)) count('Watched', { minutes });
}, 60_000);
