// Builds an ink set from an album cover, or from colours the listener picks.
import { contrast, readable } from '../inks.js';
import { hexToLch, labDistance, labToLch, lchToHex, lchToLab, rgbToLab } from './oklab.js';

const SAMPLES = 6400;
const SWATCHES = 8;
const TAU = Math.PI * 2;
const YELLOW = 1.92;
const GREY = .025;

// The cover's main colours with their share of the picture, largest first. The same pixels always
// give the same colours: seeds are picked by rule, not at random.
export function quantize({ data, width, height }, count = SWATCHES) {
  const step = Math.max(1, Math.floor(Math.sqrt(width * height / SAMPLES)));
  const bins = new Map();
  for (let y = 0; y < height; y += step) {
    for (let x = 0; x < width; x += step) {
      const i = (y * width + x) * 4;
      if (data[i + 3] < 128) continue;
      const key = (data[i] >> 4) << 8 | (data[i + 1] >> 4) << 4 | data[i + 2] >> 4;
      const bin = bins.get(key) ?? { r: 0, g: 0, b: 0, weight: 0 };
      bin.r += data[i];
      bin.g += data[i + 1];
      bin.b += data[i + 2];
      bin.weight++;
      bins.set(key, bin);
    }
  }
  const points = [...bins.values()].map(({ r, g, b, weight }) => (
    { weight, lab: rgbToLab(r / weight / 255, g / weight / 255, b / weight / 255) }));
  if (!points.length) return [];
  const centers = seeds(points, count);
  let groups = [];
  for (let round = 0; round < 10; round++) {
    groups = centers.map(() => ({ weight: 0, lab: [0, 0, 0] }));
    for (const { weight, lab } of points) {
      const group = groups[nearest(centers, lab)];
      group.weight += weight;
      lab.forEach((value, axis) => { group.lab[axis] += value * weight; });
    }
    groups.forEach((group, index) => {
      if (group.weight) centers[index] = group.lab = group.lab.map(value => value / group.weight);
    });
  }
  const total = points.reduce((sum, { weight }) => sum + weight, 0);
  return groups.filter(group => group.weight)
    .map(({ weight, lab }) => ({ ...labToLch(lab), share: weight / total }))
    .sort((a, b) => b.share - a.share);
}

function nearest(centers, lab) {
  let best = 0;
  centers.forEach((center, index) => {
    if (labDistance(center, lab) < labDistance(centers[best], lab)) best = index;
  });
  return best;
}

// Start with the most common colour, then keep adding the one that is both common and far from the rest.
function seeds(points, count) {
  const chosen = [points.reduce((a, b) => (b.weight > a.weight ? b : a)).lab];
  while (chosen.length < Math.min(count, points.length)) {
    const score = ({ weight, lab }) => Math.sqrt(weight) * Math.min(...chosen.map(other => labDistance(other, lab))) ** 2;
    const best = points.reduce((a, b) => (score(b) > score(a) ? b : a));
    if (score(best) < 1e-6) break;
    chosen.push(best.lab);
  }
  return chosen;
}

export function inksFromImage(imageData, name = 'From the cover') {
  const swatches = quantize(imageData);
  return buildInks(swatches, pickGround(swatches), { id: 'artwork', name });
}

// The first colour prints the ground; the others are sorted into bright and accent.
export function inksFromColors(colors, name = 'Your colours') {
  const swatches = colors.filter(color => /^#[\da-f]{6}$/i.test(color))
    .map(color => ({ ...hexToLch(color), share: 1 / colors.length }));
  return buildInks(swatches, swatches[0], { id: 'custom', name });
}

const apart = (a, b) => labDistance(lchToLab(a), lchToLab(b));
const between = (value, low, high) => Math.min(high, Math.max(low, value));

// A cover is remembered by a strong colour that fills a good part of it, not by its black or white.
function pickGround(swatches) {
  const score = ({ L, C, share }) => share ** .45 * (C + .015) * (1 - Math.abs(between(L, .3, .85) - .56));
  return swatches.reduce((best, swatch) => (!best || score(swatch) > score(best) ? swatch : best), null);
}

function buildInks(found, picked, identity) {
  const vivid = found.reduce((best, swatch) => (swatch.C > best.C ? swatch : best), { C: 0, h: YELLOW });
  const grey = vivid.C < GREY;
  // A faded or pastel cover gets its colours mixed a little stronger, so they still read as ink.
  const strength = grey ? 0 : between(.095 / vivid.C, 1, 2);
  const swatches = found.map(swatch => ({ ...swatch, C: swatch.C * strength }));
  const chosen = picked ? swatches[found.indexOf(picked)] : null;
  const base = chosen ?? { L: .72, C: 0, h: YELLOW };
  const ground = { L: between(base.L, grey ? .55 : .4, .84), C: base.C, h: base.h };
  const others = swatches.filter(swatch => swatch !== chosen && apart(swatch, ground) > .12);

  // Deepest ink: the cover's own dark if it has one, else the ground taken down.
  const deep = swatches.filter(({ L }) => L < .36).sort((a, b) => a.L - b.L)[0];
  const dark = {
    L: between(deep?.L ?? .2, .17, .23),
    C: Math.min(.075, Math.max(deep?.C ?? 0, ground.C * .3)),
    h: deep?.C > GREY ? deep.h : ground.h,
  };
  const pale = swatches.filter(({ L }) => L > .86).sort((a, b) => b.L - a.L)[0];
  const paper = {
    L: between(pale?.L ?? .955, .94, .97),
    C: Math.min(.045, pale ? pale.C : Math.max(ground.C * .16, grey ? 0 : .025)),
    h: pale?.C > .01 ? pale.h : warm(ground.h, .6),
  };

  // The loud ink: light enough to read on the dark one and as far as possible from the ground.
  const loud = others.filter(({ L, C }) => L > .5 && C > GREY * 2)
    .map(swatch => ({ ...swatch, L: between(swatch.L, .74, .93) }))
    .filter(swatch => apart(swatch, ground) > .12)
    .sort((a, b) => rank(b, ground) - rank(a, ground))[0];
  const bright = grey ? { L: .995, C: 0, h: YELLOW }
    : loud ?? { L: ground.L > .74 ? .97 : .88, C: Math.max(.09, ground.C * .75), h: warm(ground.C > GREY ? ground.h : vivid.h, .4) };
  const spare = others.filter(({ C, L }) => C > GREY * 1.5 && L > .3)
    .map(swatch => ({ ...swatch, L: between(swatch.L, .5, .84) }))
    .filter(swatch => apart(swatch, bright) > .13 && apart(swatch, ground) > .13)
    .sort((a, b) => rank(b, ground) - rank(a, ground))[0];
  const accent = spare ?? { L: ground.L > .62 ? ground.L - .24 : ground.L + .26, C: grey ? 0 : ground.C * .62, h: ground.h };
  const mid = { L: ground.L > .6 ? ground.L - .15 : ground.L + .12, C: ground.C * .95, h: ground.h };

  const parts = { ground, dark, mid, bright, paper, accent };
  separate(parts);
  const inks = Object.fromEntries(Object.entries(parts).map(([role, color]) => [role, lchToHex(color)]));
  return repair({ ...identity, ...inks }, parts);
}

const rank = (swatch, ground) => (apart(swatch, ground) + swatch.C * 1.8) * (swatch.share ?? 1) ** .2;

// Lighter colours drift towards yellow, the way mixed inks do.
function warm(hue, amount) {
  const turn = ((YELLOW - hue + Math.PI * 3) % TAU) - Math.PI;
  return hue + between(turn, -amount, amount);
}

// Keep neighbouring inks from printing as one: move the later of a close pair in lightness.
function separate(parts) {
  for (const [first, second, least] of [
    ['ground', 'mid', .1], ['ground', 'bright', .14], ['ground', 'accent', .13],
    ['mid', 'accent', .09], ['bright', 'accent', .13], ['paper', 'ground', .13],
  ]) {
    const [fixed, moving] = [parts[first], parts[second]];
    const way = moving.L >= fixed.L && moving.L < .9 ? 1 : -1;
    for (let i = 0; i < 40 && apart(fixed, moving) < least; i++) moving.L = between(moving.L + way * .01, .3, .985);
  }
}

// Step a colour's lightness until it passes. `way` is the direction that helps.
function shift(color, way, passes) {
  const moved = { ...color };
  let hex = lchToHex(moved);
  while (!passes(hex) && moved.L > 0 && moved.L < 1) {
    moved.L = between(moved.L + way * .01, 0, 1);
    hex = lchToHex(moved);
  }
  return hex;
}

const TEXT = 4.6;

// Every set has to keep its text readable, whatever cover it came from.
function repair(inks, { ground, bright, accent }) {
  inks.paper = shift(hexToLch(inks.paper), 1, hex => contrast(inks.dark, hex) >= TEXT * 1.6);
  inks.bright = shift(bright, 1, hex => contrast(inks.dark, hex) >= TEXT);
  const surface = color => {
    const start = lchToHex(color);
    const text = readable(start, inks.paper, inks.dark);
    const fill = shift(color, text === inks.dark ? 1 : -1, hex => contrast(hex, text) >= TEXT);
    return [fill, text];
  };
  const [dock, onDock] = surface(ground);
  const key = [inks.bright, inks.accent, inks.paper, inks.dark].find(ink => (
    contrast(dock, ink) >= 1.9 && Math.max(contrast(ink, inks.dark), contrast(ink, inks.paper)) >= TEXT)) ?? inks.dark;
  const [desk, onDesk] = surface(accent);
  return { ...inks, ui: { dock, onDock, key, onKey: readable(key, inks.dark, inks.paper), desk, onDesk } };
}
