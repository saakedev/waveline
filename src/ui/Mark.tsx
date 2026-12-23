import { useEffect, useRef } from 'react';
import { engine } from '../studio';

// The planet's edge, lit from behind. At rest it is always this one shape; with music it gives way to the sound.
const STEPS = 72;
const outline = (swell = 1, turn = 0, push?: (at: number) => number) => {
  let d = '';
  for (let i = 0; i < STEPS; i++) {
    const a = i / STEPS * Math.PI * 2;
    const bend = Math.sin(a * 3 + turn) * .5 + Math.sin(a * 2 - 1.1 + turn * .7) * .35 + Math.sin(a * 5 + 2 - turn * .5) * .18;
    const r = 33 * (1 + .13 * swell * bend + (push?.(a) ?? 0));
    d += `${i ? 'L' : 'M'}${(50 + Math.cos(a) * r).toFixed(2)} ${(50 + Math.sin(a) * r).toFixed(2)}`;
  }
  return `${d}Z`;
};
const REST = outline();

export function Mark({ live = false }: { live?: boolean }) {
  const rings = useRef<(SVGPathElement | null)[]>([]);
  useEffect(() => {
    if (!live || matchMedia('(prefers-reduced-motion: reduce)').matches) return;
    let off = () => {};
    let [swell, turn, still] = [1, 0, false];
    // The engine starts with the canvas, which mounts in the same pass.
    const wait = requestAnimationFrame(() => {
      off = engine?.onFrame(({ dt, signal, level, kick, spectrum }) => {
        if (!signal && still) return;
        const aim = signal ? .7 + level * 1.1 + kick * .7 : 1;
        swell += (aim - swell) * (aim > swell ? .3 : .07);
        // Without music it turns back the short way and rests.
        if (signal) turn += dt * (.35 + level * 1.4);
        else { turn = Math.atan2(Math.sin(turn), Math.cos(turn)) * Math.exp(-dt * 2.5); }
        still = !signal && Math.abs(turn) < .002 && Math.abs(swell - 1) < .002;
        const d = still ? REST : outline(swell, turn, signal ? a => spectrum[Math.floor((1 - Math.abs(Math.cos(a / 2))) * 50)] * .09 : undefined);
        for (const ring of rings.current) ring?.setAttribute('d', d);
      }) ?? off;
    });
    return () => { cancelAnimationFrame(wait); off(); };
  }, [live]);
  return (
    <svg className="mark" viewBox="10 10 80 80" aria-hidden="true">
      <defs>
        <linearGradient id="mark-light" gradientUnits="userSpaceOnUse" x1="27" y1="17" x2="67" y2="83">
          <stop offset="0" stopColor="#6b3cff" /><stop offset=".3" stopColor="#d43f9c" /><stop offset=".62" stopColor="#ffc552" /><stop offset="1" stopColor="#ff4d0c" />
        </linearGradient>
        <filter id="mark-glow" x="-60%" y="-60%" width="220%" height="220%"><feGaussianBlur stdDeviation="5" /></filter>
      </defs>
      <path ref={path => { rings.current[0] = path; }} d={REST} strokeWidth="8" filter="url(#mark-glow)" opacity=".9" />
      <path ref={path => { rings.current[1] = path; }} d={REST} strokeWidth="4.6" />
    </svg>
  );
}
