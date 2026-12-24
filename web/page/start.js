// A browser can't open a Rust program by itself. This and public/count.js are all the JavaScript written by hand.

// What this browser can share decides which buttons there are, and they should be right from the start.
const page = document.documentElement, is = names => names.test(navigator.userAgent);
const tabs = !!navigator.mediaDevices?.getDisplayMedia && is(/Chrom|Edg/) && !is(/Android|iPhone|iPad|Firefox/);
page.toggleAttribute('data-tabs', tabs);
page.toggleAttribute('data-computers', tabs && is(/Windows|Macintosh|CrOS/));
page.toggleAttribute('data-windows', is(/Windows/));

// Whoever presses a button before the program is here only has to press it once.
let early;
const wait = event => { early = event.target.closest('[data-do]') ?? early; };
document.addEventListener('click', wait);

try {
  const { default: open, start } = await import('{glue}');
  await open({ module_or_path: new URL('{program}', import.meta.url) });
  start(new URL('{work}', import.meta.url).href);
  document.removeEventListener('click', wait);
  early?.click();
} catch (error) {
  console.error(error);
  const trouble = document.getElementById('trouble');
  trouble.textContent = document.createElement('canvas').getContext('webgl2')
    ? 'Waveline could not start here. Reload the page, or try another browser.'
    : 'This browser can’t draw Waveline. Switch on hardware acceleration in its settings, or try Chrome or Edge.';
  trouble.hidden = false;
  document.querySelector('.ways').remove();
}
