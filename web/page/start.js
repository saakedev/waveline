// A browser can't open a Rust program by itself. This and public/count.js are all the JavaScript written by hand.

// What this browser can share decides which buttons there are, and they should be right from the start.
const page = document.documentElement, is = names => names.test(navigator.userAgent);
const tabs = !!navigator.mediaDevices?.getDisplayMedia && is(/Chrom|Edg/) && !is(/Android|iPhone|iPad|Firefox/);
page.toggleAttribute('data-tabs', tabs);
page.toggleAttribute('data-computers', tabs && is(/Windows|Macintosh|CrOS/));
page.toggleAttribute('data-windows', is(/Windows/));
// An iPad calls itself a Mac too. It has a screen to touch, and no Mac has one.
page.toggleAttribute('data-mac', is(/Macintosh/) && !(navigator.maxTouchPoints > 1));
page.toggleAttribute('data-linux', is(/Linux/) && !is(/Android|CrOS/));

// Where the planet is goes by what is being read, and its picture is on the page before the program is. Until the
// program is here to say what is read, this does.
const main = document.getElementById('start'), parts = [...main.querySelectorAll('[data-look]')];
const read = () => {
  const line = main.scrollTop + main.clientHeight * 3 / 5;
  page.dataset.part = (parts.filter(part => part.offsetTop < line).pop() ?? parts[0]).id;
};
main.addEventListener('scroll', read, { passive: true });
read();

// Whoever presses a button before the program is here only has to press it once.
let early;
const wait = event => { early = event.target.closest('[data-do]') ?? early; };
document.addEventListener('click', wait);

try {
  const { default: open, start } = await import('{glue}');
  await open({ module_or_path: new URL('{program}', import.meta.url) });
  start(new URL('{work}', import.meta.url).href);
  main.removeEventListener('scroll', read);
  document.removeEventListener('click', wait);
  early?.click();
} catch (error) {
  console.error(error);
  const trouble = document.getElementById('trouble');
  trouble.textContent = document.createElement('canvas').getContext('webgl2')
    ? 'Waveline could not start here. Reload the page, or try another browser.'
    : 'This browser can’t draw Waveline. Switch on hardware acceleration in its settings, or try Chrome or Edge.';
  trouble.hidden = false;
  document.querySelectorAll('[data-do=play], .try').forEach(way => way.remove());
  page.dataset.broken = '';
}
// Opened part-way down, the picture of the planet has stayed away until now.
page.dataset.read = '';

// Only one set of controls surrounds the planet at a time. Bring the first
// one as the window approaches, then the others when someone reaches for them.
const app = document.getElementById('app');
const faces = new Map([...app.querySelectorAll('[data-face]')].map(face => [face.dataset.face, face]));
const loadFace = name => {
  const face = faces.get(name);
  // The wallpaper has no controls. Already requested pictures stay responsive.
  if (!face) return;
  faces.delete(name);
  for (const part of face.children) for (const attr of ['srcset', 'src']) if (part.dataset[attr]) part[attr] = part.dataset[attr];
};
const near = new IntersectionObserver(([{ isIntersecting }]) => {
  if (!isIntersecting) return;
  near.disconnect();
  loadFace(app.dataset.show);
}, { root: main, rootMargin: '100% 0px' });
near.observe(app.querySelector('.window'));
for (const button of app.querySelectorAll('[data-do^="show "]')) {
  const prepare = () => loadFace(button.dataset.do.slice(5));
  button.addEventListener('pointerenter', prepare, { once: true });
  button.addEventListener('focus', prepare, { once: true });
}
// The app owns the selection, including clicks made while it was loading.
new MutationObserver(() => loadFace(app.dataset.show)).observe(app, { attributes: true, attributeFilter: ['data-show'] });
