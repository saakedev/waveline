// A light is five colours from the lowest note to the highest, in linear light. Some lights stand still,
// some move on their own, and some turn into another set of colours whenever the song turns a corner.
import type { Frame } from './frame';

export type Rgb = [number, number, number];
export interface Light {
  id: string; name: string; stops: Rgb[];
  // The colours of this moment, for lights that move.
  live?(time: number, frame: Frame): Rgb[];
  // How the finished picture is developed: how hard the shadows fall, how much colour is taken out,
  // how far red and blue drift apart towards the edges, how rough the grain is. 0 to 1 each.
  grade?: [number, number, number, number];
}

// A colour of full strength. turn: 0 red, .33 green, .66 blue. Yellow and cyan are held back a little and
// blue is lifted, so every turn of the wheel looks about as bright on a screen.
function wheel(turn: number, pale = 0, power = 1): Rgb {
  const part = (shift: number) => Math.max(0, Math.min(1, Math.abs(((turn + shift) % 1 + 1) % 1 * 6 - 3) - 1)) ** 1.8;
  const rgb = [part(0), part(2 / 3), part(1 / 3)].map(value => value * (1 - pale) + pale) as Rgb;
  const bright = rgb[0] * .3 + rgb[1] * .55 + rgb[2] * .15;
  return rgb.map(value => value * power * (.72 + .28 * (.42 / Math.max(.16, bright)))) as Rgb;
}

// The colours a thin film of oil throws back at one thickness.
const film = (thickness: number): Rgb => [650, 532, 450].map(wave => (Math.sin(Math.PI * thickness / wave) ** 2) ** 2.4 * 1.05 + .004) as Rgb;

const PARTS: Rgb[][] = [
  [[1, .03, .01], [1, .16, 0], [1, .5, .04], [1, .05, .35], [.45, .02, 1]],
  [[.02, .05, 1], [0, .4, 1], [0, 1, .62], [.55, 1, .12], [1, .95, .4]],
  [[1, 0, .3], [.75, 0, 1], [.1, .1, 1], [0, .75, 1], [.6, 1, .95]],
  [[.1, .6, 0], [.6, 1, 0], [1, .75, 0], [1, .12, .02], [1, .02, .5]],
  [[.35, 0, 1], [1, 0, .75], [1, .15, .1], [1, .6, 0], [.95, 1, .55]],
  [[.9, .01, .01], [.95, .02, .12], [1, .5, .32], [.1, .85, .9], [0, .3, 1]],
];

export const LIGHTS: Light[] = [
  { id: 'heat', name: 'Heat', stops: [[1, .035, .004], [1, .17, .008], [1, .56, .09], [.95, .12, .42], [.24, .08, 1]] },
  { id: 'turns', name: 'Chameleon', stops: PARTS[0], live: (_, frame) => PARTS[((frame.chapters % PARTS.length) + PARTS.length) % PARTS.length] },
  {
    id: 'acid', name: 'Acid', stops: [0, 1, 2, 3, 4].map(i => wheel(.27 + i * .19)),
    live: (time, frame) => [0, 1, 2, 3, 4].map(i => wheel(.27 + i * (.19 + .05 * Math.sin(time * .07)) + time * .035 + frame.travel * .02)),
  },
  { id: 'black', name: 'Blacklight', stops: [[.2, 0, 1], [.62, 0, 1], [1, .02, .42], [1, .3, 0], [.38, 1, .02]] },
  {
    id: 'oil', name: 'Oil slick', stops: [0, 1, 2, 3, 4].map(i => film(560 + i * 140)), grade: [.12, 0, .15, 0],
    live: (time, frame) => [0, 1, 2, 3, 4].map(i => film(640 + i * 125 + Math.sin(time * .13 + i * .8) * 90 + Math.sin(frame.travel * .3) * 70)),
  },
  {
    id: 'aurora', name: 'Aurora', stops: [[.02, .3, .3], [0, 1, .3], [.03, .9, .62], [.3, .25, 1], [.95, .12, .7]],
    live: (time) => {
      const sway = Math.sin(time * .19) * .5 + .5, slow = Math.sin(time * .083 + 1) * .5 + .5;
      return [[.01, .22 + slow * .2, .3], [0, 1, .16 + sway * .4], [.02 + slow * .3, .9 - slow * .4, .6 + slow * .3], [.25 + sway * .3, .3 - sway * .15, 1], [1, .08 + slow * .2, .5 + sway * .4]];
    },
  },
  { id: 'candy', name: 'Candy', stops: [[1, .01, .28], [1, .1, .1], [1, .5, .02], [0, .92, .42], [.1, .35, 1]] },
  { id: 'infra', name: 'Infrared', stops: [[.5, 0, .05], [1, 0, .12], [1, .1, .42], [1, .78, .8], [.05, .85, .95]] },
  { id: 'blood', name: 'Blood', stops: [[.42, 0, 0], [.8, .002, .002], [1, .012, .008], [1, .09, .03], [1, .72, .62]], grade: [.42, 0, .3, .25] },
  { id: 'deep', name: 'Abyss', stops: [[0, .03, .42], [0, .16, .9], [0, .62, 1], [.2, 1, .82], [1, .42, .06]], grade: [.15, 0, .1, 0] },
  { id: 'venom', name: 'Venom', stops: [[.24, 0, .6], [.05, .45, .02], [.2, 1, 0], [.72, 1, .06], [.75, .3, 1]] },
  { id: 'gold', name: 'Gold', stops: [[.6, .12, .006], [1, .3, .02], [1, .5, .07], [1, .7, .18], [1, .84, .42]], grade: [.2, 0, 0, 0] },
  { id: 'ice', name: 'Ice', stops: [[.02, .08, .6], [.03, .3, .95], [.2, .7, 1], [.45, .85, 1], [.42, .36, 1]], grade: [.2, 0, .2, 0] },
  // Not a clean grey: a dead room with one failing lamp. Only edges catch it, and they come apart.
  { id: 'silver', name: 'Silver', stops: [[.1, .115, .13], [.24, .27, .31], [.62, .64, .62], [.9, .95, 1], [1, 1, 1]], grade: [.66, 1, .8, .75] },
];

const toSrgb = (value: number) => (value <= .0031308 ? value * 12.92 : 1.055 * value ** (1 / 2.4) - .055);
const toLinear = (value: number) => (value <= .04045 ? value / 12.92 : ((value + .055) / 1.055) ** 2.4);

export const css = (rgb: Rgb) => `rgb(${rgb.map(value => Math.round(toSrgb(Math.min(1, value)) * 255)).join(' ')})`;

export function sample({ stops }: { stops: Rgb[] }, at: number): Rgb {
  const x = Math.min(.9999, Math.max(0, at)) * 4;
  const i = Math.floor(x);
  return stops[i].map((value, c) => value + (stops[i + 1][c] - value) * (x - i)) as Rgb;
}

// Turns five hex colours from a cover into light: as bright as each can be, so black covers still glow.
export function lightFromColours(colours: string[]): Light {
  const stops = colours.map(hex => {
    const rgb = [1, 3, 5].map(i => toLinear(parseInt(hex.slice(i, i + 2), 16) / 255));
    const top = Math.max(...rgb, .02);
    return rgb.map(value => .015 + (value / top) ** 1.25 * .985) as Rgb;
  });
  return { id: 'cover', name: 'Cover', stops };
}
