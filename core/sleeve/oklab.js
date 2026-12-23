// OKLab and OKLCH: equal steps look equal, so lightness can move without a colour changing its name.
import { hexToRgb } from '../inks.js';

const linear = value => (value <= .04045 ? value / 12.92 : ((value + .055) / 1.055) ** 2.4);
const encoded = value => (value <= .0031308 ? value * 12.92 : 1.055 * value ** (1 / 2.4) - .055);

export function rgbToLab(r, g, b) {
  const [lr, lg, lb] = [linear(r), linear(g), linear(b)];
  const l = Math.cbrt(.4122214708 * lr + .5363325363 * lg + .0514459929 * lb);
  const m = Math.cbrt(.2119034982 * lr + .6806995451 * lg + .1073969566 * lb);
  const s = Math.cbrt(.0883024619 * lr + .2817188376 * lg + .6299787005 * lb);
  return [
    .2104542553 * l + .793617785 * m - .0040720468 * s,
    1.9779984951 * l - 2.428592205 * m + .4505937099 * s,
    .0259040371 * l + .7827717662 * m - .808675766 * s,
  ];
}

function labToRgb([L, a, b]) {
  const l = (L + .3963377774 * a + .2158037573 * b) ** 3;
  const m = (L - .1055613458 * a - .0638541728 * b) ** 3;
  const s = (L - .0894841775 * a - 1.291485548 * b) ** 3;
  return [
    4.0767416621 * l - 3.3077115913 * m + .2309699292 * s,
    -1.2684380046 * l + 2.6097574011 * m - .3413193965 * s,
    -.0041960863 * l - .7034186147 * m + 1.707614701 * s,
  ];
}

export function labToLch([L, a, b]) {
  return { L, C: Math.hypot(a, b), h: Math.atan2(b, a) };
}

export const lchToLab = ({ L, C, h }) => [L, C * Math.cos(h), C * Math.sin(h)];
export const hexToLch = hex => labToLch(rgbToLab(...hexToRgb(hex)));

// Colours outside the screen's range lose chroma until they fit; hue and lightness stay.
export function lchToHex({ L, C, h }) {
  const light = Math.min(1, Math.max(0, L));
  let chroma = C;
  let rgb = labToRgb(lchToLab({ L: light, C: chroma, h }));
  while (chroma > .002 && rgb.some(value => value < -.0005 || value > 1.0005)) {
    chroma *= .96;
    rgb = labToRgb(lchToLab({ L: light, C: chroma, h }));
  }
  return '#' + rgb.map(value => Math.round(encoded(Math.min(1, Math.max(0, value))) * 255).toString(16).padStart(2, '0')).join('');
}

export function labDistance(first, second) {
  return Math.hypot(first[0] - second[0], first[1] - second[1], first[2] - second[2]);
}
