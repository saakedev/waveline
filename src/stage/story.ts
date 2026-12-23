// Where the song is in its story. Volume says how loud a moment is; this says whether something is building,
// has just broken loose, or has turned into another part.
import type { Frame } from './frame';

const GROUPS = 8;
const ease = (dt: number, seconds: number) => 1 - Math.exp(-dt / seconds);
const clamp = (value: number) => Math.min(1, Math.max(0, value));

export function createStory() {
  const quick = new Float32Array(GROUPS + 1);
  const slow = new Float32Array(GROUPS + 1);
  let low = { now: 0, before: 0, usual: 0 };
  let high = { now: 0, before: 0 };
  let since = { drop: 99, chapter: 0 };
  let awake = 0;
  let chapters = -1;
  let calmed = 0;
  let coming = Infinity;

  return {
    update(frame: Frame, dt: number) {
      const { spectrum } = frame;
      if (chapters < 0) chapters = frame.chapters;
      since.drop += dt;
      since.chapter += dt;
      awake += dt;
      const fast = awake < 1 ? 1 : ease(dt, 1.4);
      const long = awake < 1 ? 1 : ease(dt, 11);
      let apart = 0;
      let size = .08;
      for (let g = 0; g <= GROUPS; g++) {
        let value = frame.level;
        if (g < GROUPS) {
          value = 0;
          for (let i = g * 8; i < g * 8 + 8; i++) value += spectrum[i] / 8;
        }
        quick[g] += (value - quick[g]) * fast;
        slow[g] += (value - slow[g]) * long;
        apart += Math.abs(quick[g] - slow[g]);
        size += slow[g];
      }
      const bass = (spectrum[2] + spectrum[4] + spectrum[6] + spectrum[8] + spectrum[10]) / 5;
      const top = (spectrum[40] + spectrum[46] + spectrum[52] + spectrum[58]) / 4;
      low.now += (bass - low.now) * ease(dt, .16);
      low.before += (bass - low.before) * ease(dt, 2.6);
      low.usual += (bass - low.usual) * ease(dt, 14);
      high.now += (top - high.now) * ease(dt, 1.2);
      high.before += (top - high.before) * ease(dt, 7);

      // The floor falls away while the top keeps climbing: something is coming.
      const building = clamp((low.usual - low.before) * 2.6) * clamp(frame.level * 3) + clamp((high.now - high.before) * 5) * .8;
      // Not in the first moments of a song, which always climb, and not right after something broke loose:
      // then the scenes should let go, however much is still going on.
      let aim = clamp(building) * clamp((awake - 5) / 6) * clamp((since.drop - 5) / 6);
      // A song that is known: the climb is as long as it ought to be, and it is over on the very beat.
      const { ahead } = frame;
      const due = coming < .25 && ahead > coming + 1;
      coming = ahead;
      if (ahead < 14) aim = Math.max(aim, clamp((14 - ahead) / 12) ** 1.4 * clamp((since.drop - 5) / 4));
      frame.tension += (aim - frame.tension) * ease(dt, aim > frame.tension ? 1.8 : since.drop < 1 ? .16 : .5);
      calmed = Math.max(calmed * Math.exp(-dt / 4), frame.tension, clamp((.28 - low.before) * 3) * (awake > 4 ? 1 : 0));

      frame.drop *= Math.exp(-dt / 2.6);
      const jump = low.now - low.before;
      if (due ? since.drop > 5 : ahead > 5 && awake > 3 && since.drop > 7 && jump > .16 && low.now > .34 && calmed > .22) {
        frame.drop = 1;
        since.drop = 0;
        calmed = 0;
        chapters++;
        since.chapter = 0;
      } else if (since.chapter > 14 && apart / size > .3) {
        chapters++;
        since.chapter = 0;
        for (let g = 0; g <= GROUPS; g++) slow[g] = quick[g];
      }
      frame.chapters = chapters;
      frame.chapter += (chapters - frame.chapter) * ease(dt, .9);
      frame.travel += dt * (.12 + frame.energy * .9 + frame.bass * .35 + frame.drop * 1.3) * (1 - frame.tension * .45);
    },
    // Nothing plays: time still moves, slowly.
    rest(frame: Frame, dt: number) {
      awake = 0;
      coming = Infinity;
      frame.tension *= Math.exp(-dt);
      frame.drop *= Math.exp(-dt);
      frame.travel += dt * .1;
    },
  };
}
