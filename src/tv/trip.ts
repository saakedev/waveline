// A trip: an evening with a beginning, a middle and an end. It starts so gently that nobody can say when it began, goes
// a long way out, and brings everybody back. Only time with music in it counts.
import type { Pace } from './director';

export const TRIPS = [15, 30, 60] as const;
const smooth = (from: number, to: number, x: number) => { const t = Math.min(1, Math.max(0, (x - from) / (to - from))); return t * t * (3 - 2 * t); };

// How far from solid the picture is, `part` of the way through.
export function depth(part: number): number {
  const up = smooth(.05, .52, part) ** 1.25, down = 1 - smooth(.74, .97, part);
  // The top comes in waves.
  return up * down * (1 - .22 * (.5 - .5 * Math.cos((part - .52) * 6.283 * 6)) * smooth(.5, .56, part));
}
export const paceAt = (part: number): Pace => (part < .22 || part > .84 ? 'slow' : part > .45 && part < .74 ? 'quick' : 'normal');

export interface Trip { minutes: number; seconds: number; readonly part: number; readonly left: number; depth: number; pace: Pace }
export function createTrip(minutes: number): Trip & { update(dt: number): boolean } {
  return {
    minutes, seconds: 0, depth: 0, pace: 'slow',
    get part() { return Math.min(1, this.seconds / (minutes * 60)); },
    get left() { return Math.max(0, Math.ceil(minutes - this.seconds / 60)); },
    // False once it is over.
    update(dt) {
      this.seconds += dt;
      this.depth = depth(this.part);
      this.pace = paceAt(this.part);
      return this.part < 1;
    },
  };
}
