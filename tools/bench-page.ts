import { createEngine } from '../src/stage/engine';
import { LIGHTS } from '../src/stage/lights';
import { TEXTURES } from '../src/stage/textures';
import { SKINS } from '../src/stage/skins';
import { TRAILS } from '../src/stage/trails';
import create from 'the-scene';
import { createSong } from './song';

const AT = [4, 9, 15.5, 19.9, 23, 27.6, 28.15, 29.2, 32, 34.1, 37, 39.8];

Object.assign(window, { async bench({ width, height, light, texture, sizes, part, still, each, trail, cells, speed, deep, change }: { deep: number; change: boolean; speed: boolean; cells: boolean; trail: string; width: number; height: number; light: string; texture: string; sizes: [number, number]; part: number; still: number; each: string }) {
  const canvas = document.querySelector('canvas')!;
  Object.assign(canvas.style, { width: `${width}px`, height: `${height}px` });
  const song = createSong();
  const engine = createEngine(canvas, song, ['x', 'y'].slice(0, change ? 2 : 1).map(id => ({ id, name: id, load: async () => ({ default: create }) })));
  engine.setDeep(deep);
  engine.setLight(LIGHTS.find(item => item.id === light) ?? LIGHTS[0]);
  if (!TEXTURES.some(item => item.id === texture)) throw new Error(`No texture ${texture}`);
  engine.setTexture(texture);
  engine.setTrail(trail);
  engine.setSize([width, height]);
  engine.frame.chapters = engine.frame.chapter = part;
  const began = performance.now();
  await engine.setScene('x');
  const ready = performance.now() - began;
  // One exact moment: a small picture for the Scenes panel, or the same moment in every light or texture.
  if (still) {
    let i = 0;
    for (; i < still * 60; i++) { engine.step(i * 1000 / 60, 1 / 60); if (i % 120 === 0) await new Promise(resolve => setTimeout(resolve)); }
    const pictures: Record<string, string> = {};
    const list = each === 'lights' ? LIGHTS : each === 'textures' ? TEXTURES : each === 'trails' ? TRAILS : each === 'skins' ? SKINS : [null];
    const cols = each ? 4 : 1, w = each ? 640 : 480, h = Math.round(w * height / width);
    const sheet = Object.assign(document.createElement('canvas'), { width: w * cols, height: h * Math.ceil(list.length / cols) });
    const ctx = sheet.getContext('2d')!;
    ctx.imageSmoothingQuality = 'high';
    for (const [n, item] of list.entries()) {
      if (item) {
        if (each === 'lights') engine.setLight(item as (typeof LIGHTS)[0]); else if (each === 'skins') { const skin = item as (typeof SKINS)[0]; engine.setLight(LIGHTS.find(({ id }) => id === skin.light)!); engine.setTexture(skin.texture); engine.setTrail(skin.trail); }
        else if (each === 'trails') engine.setTrail(item.id); else engine.setTexture(item.id);
        for (let k = 0; k < (each === 'trails' || each === 'skins' ? 150 : 90); k++, i++) { engine.step(i * 1000 / 60, 1 / 60); if (k === 20) await new Promise(resolve => setTimeout(resolve, each === 'skins' || each === 'textures' ? 700 : 60)); }
      }
      if (cells && item) {
        const cell = Object.assign(document.createElement('canvas'), { width: 400, height: 225 });
        const pen = cell.getContext('2d')!;
        pen.imageSmoothingQuality = 'high';
        pen.drawImage(canvas, 0, 0, 400, 225);
        pictures[item.id] = cell.toDataURL('image/webp', .8);
      }
      ctx.drawImage(canvas, n % cols * w, Math.floor(n / cols) * h, w, h);
      if (item) { ctx.fillStyle = '#fff'; ctx.font = '18px sans-serif'; ctx.fillText(item.name, n % cols * w + 10, Math.floor(n / cols) * h + 24); }
    }
    return { picture: sheet.toDataURL(each ? 'image/jpeg' : 'image/webp', each ? .9 : .82), pictures, numbers: { readyMs: Math.round(ready) } };
  }
  const gl = canvas.getContext('webgl2')!;
  // How long the graphics card really needs. Commands are only handed over when a frame is drawn, so wait for a finished
  // pixel: a stretch of frames at each of the moments on the sheet, all of the work inside the stopwatch.
  if (speed) {
    const cost: number[] = [];
    const pixel = new Uint8Array(4), STRETCH = 40;
    const settle = () => { gl.bindFramebuffer(gl.FRAMEBUFFER, null); gl.readPixels(0, 0, 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, pixel); };
    for (let i = 0, m = 0; m < AT.length; i++) {
      engine.step(i * 1000 / 60, 1 / 60);
      if (i % 60 === 0) await new Promise(resolve => setTimeout(resolve));
      if (i < AT[m] * 60) continue;
      // In the middle of melting into another scene.
      if (change) { await engine.setScene(m % 2 ? 'x' : 'y'); engine.step(++i * 1000 / 60, 1 / 60); }
      settle();
      const from = performance.now();
      for (let k = 0; k < STRETCH; k++) engine.step(++i * 1000 / 60, 1 / 60);
      settle();
      cost.push((performance.now() - from) / STRETCH);
      m++;
    }
    return { picture: canvas.toDataURL('image/jpeg', .9), numbers: { readyMs: Math.round(ready), msPerFrame: +(cost.reduce((a, b) => a + b, 0) / cost.length).toFixed(2), msAtWorst: +Math.max(...cost).toFixed(2), worstAtSecond: AT[cost.indexOf(Math.max(...cost))] } };
  }
  const [cols, w] = [3, sizes[0]];
  const h = Math.round(w * height / width);
  const sheet = Object.assign(document.createElement('canvas'), { width: w * cols, height: h * Math.ceil(AT.length / cols) });
  const ctx = sheet.getContext('2d')!;
  const small = Object.assign(document.createElement('canvas'), { width: 48, height: 27 });
  const eye = small.getContext('2d', { willReadFrequently: true })!;
  const light_: number[] = [], move: number[] = [], kick: number[] = [], loud: number[] = [];
  let before: Uint8ClampedArray | null = null;
  let shot = 0;
  const errors = new Set<number>();
  for (let i = 0; i < 40 * 60; i++) {
    const now = i * 1000 / 60;
    engine.step(now, 1 / 60);
    if (i % 20 === 0) { gl.finish(); const error = gl.getError(); if (error) errors.add(error); }
    if (i % 4 === 0) {
      eye.drawImage(canvas, 0, 0, 48, 27);
      const { data } = eye.getImageData(0, 0, 48, 27);
      let sum = 0, changed = 0;
      for (let p = 0; p < data.length; p += 4) {
        const lum = (data[p] * .2126 + data[p + 1] * .7152 + data[p + 2] * .0722) / 255;
        sum += lum;
        if (before) changed += Math.abs(data[p] - before[p]) + Math.abs(data[p + 1] - before[p + 1]) + Math.abs(data[p + 2] - before[p + 2]);
      }
      before = data;
      light_.push(sum / 1296); move.push(changed / 1296 / 765); kick.push(engine.frame.kick); loud.push(engine.frame.level);
      if (i % 120 === 0) await new Promise(resolve => setTimeout(resolve));
    }
    if (shot < AT.length && now / 1000 >= AT[shot]) {
      const x = shot % cols * w, y = Math.floor(shot / cols) * h;
      ctx.drawImage(canvas, x, y, w, h);
      ctx.fillStyle = '#fff'; ctx.font = '13px sans-serif';
      ctx.fillText(`${AT[shot]} s ${AT[shot] < 8 ? 'opening' : AT[shot] < 20 ? 'groove' : AT[shot] < 28 ? 'build-up' : 'drop'}`, x + 8, y + h - 8);
      shot++;
    }
  }
  const mean = (list: number[], from = 0, to = 40) => { const part = list.slice(from * 15, to * 15); return part.reduce((a, b) => a + b, 0) / part.length; };
  // Does more happen in the picture just after a kick than between kicks? 1 means no difference.
  const hit = move.slice(28 * 15).filter((_, i) => kick[28 * 15 + i] > .5 || kick[28 * 15 + i - 1] > .5);
  const quiet = move.slice(28 * 15).filter((_, i) => kick[28 * 15 + i] < .12);
  const avg = (list: number[]) => list.reduce((a, b) => a + b, 0) / (list.length || 1);
  let rise = 0;
  for (let i = 3; i < light_.length; i++) rise = Math.max(rise, light_[i] - light_[i - 3]);
  return { picture: sheet.toDataURL('image/jpeg', .9), numbers: {
    readyMs: Math.round(ready),  glErrors: [...errors],
    brightness: { opening: +mean(light_, 1, 8).toFixed(3), groove: +mean(light_, 9, 20).toFixed(3), buildUp: +mean(light_, 21, 28).toFixed(3), drop: +mean(light_, 28, 34).toFixed(3) },
    movement: { opening: +(mean(move, 1, 8) * 100).toFixed(2), groove: +(mean(move, 9, 20) * 100).toFixed(2), buildUp: +(mean(move, 21, 28) * 100).toFixed(2), drop: +(mean(move, 28, 34) * 100).toFixed(2) },
    kickMovesPicture: +(avg(hit) / (avg(quiet) || 1)).toFixed(2), biggestBrightnessRiseIn200ms: +rise.toFixed(3),
  } };
} });
