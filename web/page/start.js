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

// The controls around the planet are large pictures. They come once the program is here and somebody gets near them, or
// a slow phone would wait longer for its first planet.
const near = new IntersectionObserver(([{ isIntersecting }]) => {
  if (!isIntersecting) return;
  near.disconnect();
  for (const part of document.querySelectorAll('.face > *')) for (const name of ['srcset', 'src']) if (part.dataset[name]) part[name] = part.dataset[name];
}, { root: main, rootMargin: '100% 0px' });
near.observe(document.querySelector('.window'));
