import { useEffect, useRef } from 'react';
import { css, sample } from '../stage/lights';
import type { Frame } from '../stage/frame';
import { audio, drops, engine, light, on, player, settings, source, useStudio } from '../studio';

export const clock = (seconds: number) => `${Math.floor(Math.max(0, seconds) / 60)}:${String(Math.floor(Math.max(0, seconds)) % 60).padStart(2, '0')}`;

const STRANDS = [1, .66, .34];

// How loud each part is next to the rest of the song. Most songs are loud nearly all the time, so the
// quietest and loudest moments are pulled apart; otherwise every song draws the same line.
function outline(loud: Float32Array) {
  const even = loud.map((_, i) => {
    let sum = 0;
    let count = 0;
    for (let j = Math.max(0, i - 4); j <= Math.min(loud.length - 1, i + 4); j++, count++) sum += loud[j];
    return sum / count;
  });
  const order = [...even].sort((a, b) => a - b);
  const [low, high] = [order[Math.floor(order.length * .06)], order[Math.floor(order.length * .97)]];
  return even.map(value => .07 + .93 * Math.min(1, Math.max(0, (value - low) / Math.max(.05, high - low))) ** 1.5);
}

// The whole song as one line. Loud parts swing wide and quiet parts lie flat; what has played is lit in
// the colour of its sound. For a tab or the microphone the same line shows the last seconds, running left.
// Where the song breaks open is marked before it gets there: a notch in the edge that opens as the moment comes closer.
export function Line() {
  useStudio();
  const canvas = useRef<HTMLCanvasElement>(null);
  const range = useRef<HTMLInputElement>(null);
  const hover = useRef<HTMLOutputElement>(null);
  const live = source() === 'live';
  const peaks = player.loaded?.peaks ?? null;
  const tone = settings.light;
  const bar = useRef<HTMLElement>(null);
  const seekable = Boolean(on()?.seek);
  const breaks = drops();
  const marks = useRef(breaks);
  marks.current = breaks;

  useEffect(() => {
    const view = canvas.current!;
    const ctx = view.getContext('2d')!;
    const lit = document.createElement('canvas');
    const dim = document.createElement('canvas');
    const shape = peaks && outline(peaks.loud);
    const past = new Float32Array(400);
    const tones = new Float32Array(400);
    let write = 0;
    let gathered = 0;
    let [w, h, ratio] = [0, 0, 1];

    // Each strand is the wave again, a little smaller, like an echo.
    const trace = (to: CanvasRenderingContext2D, loud: (x: number) => number, strength: number, from = 0, until = w) => {
      to.beginPath();
      for (let x = from; x <= until; x += 1.5) {
        const y = h / 2 + Math.sin(x * .27) * loud(x / w) * strength * h * .47;
        if (x === from) to.moveTo(x, y); else to.lineTo(x, y);
      }
      to.stroke();
    };
    const at = (list: Float32Array, x: number) => {
      const i = Math.min(list.length - 1.001, Math.max(0, x * (list.length - 1)));
      const low = Math.floor(i);
      return list[low] + (list[low + 1] - list[low]) * (i - low);
    };

    function paint() {
      const box = view.getBoundingClientRect();
      ratio = Math.min(2, devicePixelRatio || 1);
      [w, h] = [box.width, box.height];
      for (const item of [view, lit, dim]) Object.assign(item, { width: Math.round(w * ratio), height: Math.round(h * ratio) });
      ctx.setTransform(ratio, 0, 0, ratio, 0, 0);
      if (live || !w) return;
      const loud = (x: number) => (shape ? at(shape, x) * Math.min(1, x * 60, (1 - x) * 60) : .02);
      for (const [surface, on] of [[lit, true], [dim, false]] as const) {
        const to = surface.getContext('2d')!;
        to.setTransform(ratio, 0, 0, ratio, 0, 0);
        to.lineJoin = 'round';
        if (on) {
          const fill = to.createLinearGradient(0, 0, w, 0);
          for (let i = 0; i <= 90; i++) fill.addColorStop(i / 90, css(sample(light(), peaks ? at(peaks.bright, i / 90) * 1.15 - .1 : .4)));
          to.strokeStyle = fill;
        } else to.strokeStyle = '#fff';
        STRANDS.forEach((strength, i) => {
          to.globalAlpha = (on ? [.95, .6, .4] : [.3, .17, .1])[i];
          to.lineWidth = [1.3, 1, .8][i];
          trace(to, loud, strength);
        });
      }
    }

    function draw(frame: Frame) {
      ctx.clearRect(0, 0, w, h);
      if (live) {
        gathered += frame.dt;
        while (gathered > 1 / 50) {
          gathered -= 1 / 50;
          past[write] = frame.signal ? Math.min(1, frame.level * .85 + frame.kick * .25) : 0;
          tones[write] = frame.centre;
          write = (write + 1) % past.length;
        }
        const step = w / (past.length - 1);
        ctx.lineJoin = 'round';
        STRANDS.forEach((strength, s) => {
          ctx.lineWidth = [1.3, 1, .8][s];
          for (let from = 0; from < past.length - 1; from += 8) {
            const index = (write + from) % past.length;
            ctx.strokeStyle = css(sample(engine!, tones[index]));
            ctx.globalAlpha = [.95, .55, .35][s] * (.12 + .88 * (from / past.length) ** 1.6);
            ctx.beginPath();
            for (let i = from; i <= Math.min(past.length - 1, from + 8); i += .5) {
              const j = Math.floor(i);
              const value = past[(write + j) % past.length];
              const y = h / 2 + Math.sin((i * step + frame.time * 60) * .19) * value * strength * h * .46;
              if (i === from) ctx.moveTo(i * step, y); else ctx.lineTo(i * step, y);
            }
            ctx.stroke();
          }
        });
        ctx.globalAlpha = 1;
        return;
      }
      if (!w) return;
      const { duration } = audio;
      const x = duration ? audio.position / duration * w : 0;
      ctx.drawImage(dim, 0, 0, w, h);
      if (x > .5) {
        const cut = Math.round(x * ratio);
        ctx.clearRect(0, 0, x, h);
        ctx.drawImage(lit, 0, 0, cut, lit.height, 0, 0, cut / ratio, h);
      }
      for (const drop of duration ? marks.current : []) {
        const to = drop / duration * w, left = drop - audio.position;
        const near = left > 0 ? Math.max(0, 1 - left / 14) ** 2 : 0, gone = left <= 0 ? Math.exp(left / 1.2) : 0;
        const reach = 7 + near * h * .2 + gone * h * .3;
        ctx.fillStyle = near || gone > .02 ? css(sample(engine!, .15)) : '#fff';
        ctx.globalAlpha = left <= 0 ? .28 + gone * .72 : .55 + near * .45;
        for (const [edge, way] of [[0, 1], [h, -1]]) {
          ctx.beginPath();
          ctx.moveTo(to - 3.5 - near * 3, edge);
          ctx.lineTo(to + 3.5 + near * 3, edge);
          ctx.lineTo(to, edge + way * reach);
          ctx.fill();
        }
      }
      ctx.globalAlpha = 1;
      // The playhead is the brightest thing on the line.
      const loud = shape ? at(shape, x / w) : 0;
      const y = h / 2;
      const glow = Math.min(h / 2, (9 + frame.kick * 9 + frame.level * 8) * 2.2);
      const spot = ctx.createRadialGradient(x, y, 0, x, y, glow);
      const colour = css(sample(engine!, frame.centre));
      spot.addColorStop(0, '#fff');
      spot.addColorStop(.12, colour);
      spot.addColorStop(1, 'transparent');
      ctx.globalCompositeOperation = 'lighter';
      ctx.fillStyle = spot;
      ctx.fillRect(x - glow, 0, glow * 2, h);
      ctx.globalCompositeOperation = 'source-over';
      ctx.fillStyle = '#fff';
      const tall = Math.max(7, loud * h * .46);
      ctx.fillRect(x - .75, y - tall, 1.5, tall * 2);
    }

    paint();
    const size = new ResizeObserver(paint);
    size.observe(view);
    const off = engine?.onFrame(draw) ?? (() => {});
    // The slider follows by itself, so React does not have to draw sixty times a second.
    const follow = window.setInterval(() => {
      const now = on();
      const [at, whole] = [now?.position() ?? 0, now?.item?.seconds ?? 0];
      if (bar.current) bar.current.style.scale = `${whole ? Math.min(1, at / whole) : 0} 1`;
      const input = range.current;
      if (!input || input.matches(':active')) return;
      input.max = String(whole);
      input.value = String(at);
      input.setAttribute('aria-valuetext', `${clock(at)} of ${clock(whole)}`);
    }, 250);
    return () => { size.disconnect(); off(); clearInterval(follow); };
  }, [live, peaks, tone]);
  const known = live && on()?.item;

  return (
    <div className="line">
      <canvas ref={canvas} aria-hidden="true" />
      {known && <i className="line-bar" ref={bar} aria-hidden="true" />}
      {seekable && (
        <>
          <input ref={range} type="range" min={0} max={0} step={.1} defaultValue={0} aria-label="Position in the song"
            onInput={event => { if (!live) audio.seek(Number(event.currentTarget.value)); }}
            onChange={() => {}}
            onPointerUp={event => { if (live) on()?.seek?.(Number(event.currentTarget.value)); }}
            onKeyUp={event => { if (live && /^(Arrow|Page|Home|End)/.test(event.key)) on()?.seek?.(Number(event.currentTarget.value)); }}
            onPointerMove={event => {
              const x = event.clientX / window.innerWidth;
              const at = x * (on()?.item?.seconds ?? 0), reach = 8 / window.innerWidth * (on()?.item?.seconds ?? 0);
              hover.current!.textContent = clock(at) + (!live && marks.current.some(drop => Math.abs(drop - at) < reach) ? ', the drop' : '');
              hover.current!.style.left = `${Math.min(97, Math.max(3, x * 100))}%`;
            }} />
          <output ref={hover} className="line-time" aria-hidden="true" />
        </>
      )}
    </div>
  );
}
