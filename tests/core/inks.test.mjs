import assert from 'node:assert/strict';
import { test } from 'node:test';
import { INKS, contrast, hexToRgb } from '../../core/inks.js';
import { inksFromColors, inksFromImage } from '../../core/sleeve/artwork.js';

// `top` printed thinly over `under`, as an opacity in the stylesheet does.
function thin(top, under, amount) {
  const [a, b] = [hexToRgb(top), hexToRgb(under)];
  return `#${a.map((value, i) => Math.round((value * amount + b[i] * (1 - amount)) * 255).toString(16).padStart(2, '0')).join('')}`;
}

// Every pair of text and surface that the stylesheets print, also under the mouse and pressed.
const pairs = ({ ui, dark, paper, bright }) => ({
  'text and icons on the dock': [ui.dock, ui.onDock],
  'icon on the play key': [ui.key, ui.onKey],
  'text on panels and in the sleeve room': [ui.desk, ui.onDesk],
  'text on pressed buttons and the song that plays': [ui.onDesk, ui.desk],
  'text on the stage bars': [dark, paper],
  'selected text on the stage bars': [dark, bright],
  'text on the welcome card and pressed stage buttons': [bright, dark],
  'text in messages and the help sheet': [paper, dark],
});
const check = (inks, name) => {
  for (const [pair, [surface, text]] of Object.entries(pairs(inks))) {
    assert.ok(contrast(surface, text) >= 4.5, `${name}, ${pair}: ${contrast(surface, text).toFixed(2)}`);
  }
};

for (const inks of Object.values(INKS)) {
  test(`${inks.name} keeps its text readable`, () => {
    check(inks, inks.name);
    const { ui } = inks;
    assert.ok(contrast(ui.desk, thin(ui.onDesk, ui.desk, .82)) >= 4.5, 'placeholders in fields');
    assert.ok(contrast(ui.dock, ui.key) >= 1.8, `play key against the dock: ${contrast(ui.dock, ui.key).toFixed(2)}`);
  });
}

function dice(seed) {
  return () => {
    seed = Math.imul(seed ^ seed >>> 15, 0x2c1b3c6d) + 0x9e3779b9 | 0;
    return (seed >>> 0) / 4294967296;
  };
}
const hex = random => `#${Math.floor(random() * 0x1000000).toString(16).padStart(6, '0')}`;

test('inks that people mix keep their text readable', () => {
  const random = dice(5);
  const extremes = ['#000000', '#ffffff', '#808080', '#ff0000', '#00ff00', '#0000ff', '#ffff00', '#00ffff', '#ff00ff'];
  for (const a of extremes) for (const b of extremes) for (const c of extremes) check(inksFromColors([a, b, c]), `${a} ${b} ${c}`);
  for (let i = 0; i < 1500; i++) {
    const colors = [hex(random), hex(random), hex(random)];
    check(inksFromColors(colors), colors.join(' '));
  }
});

test('inks from covers keep their text readable', () => {
  const random = dice(9);
  for (let i = 0; i < 160; i++) {
    const colors = Array.from({ length: 1 + Math.floor(random() * 6) }, () => hexToRgb(hex(random)).map(value => value * 255));
    const data = new Uint8ClampedArray(32 * 32 * 4);
    for (let at = 0; at < data.length; at += 4) data.set([...colors[Math.floor(random() ** 2 * colors.length)], 255], at);
    check(inksFromImage({ data, width: 32, height: 32 }), `cover ${i}`);
  }
  check(inksFromImage({ data: new Uint8ClampedArray(64), width: 4, height: 4 }), 'a cover without a single pixel');
});
