// Decides when TV mode changes scene and look by listening to the song's structure.
// Keeps changes on musical moments, respects spacing limits, waits out rising tension,
// and walks a shuffled bag so nothing repeats too soon.
import type { Frame } from '../stage/frame';

export type Pace = 'slow' | 'normal' | 'quick';

export interface PaceBounds {
  min: number;
  max: number;
}

export const PACE_BOUNDS: Record<Pace, PaceBounds> = {
  slow: { min: 70, max: 240 },
  normal: { min: 40, max: 150 },
  quick: { min: 20, max: 75 },
};

export interface SceneSpec {
  id: string;
  energy: [number, number];
  mood: string[];
}

export interface DirectorOptions {
  scenes: SceneSpec[];
  looks?: string[];
  initialScene?: string;
  initialLook?: string;
  pace?: Pace;
  min?: number;
  max?: number;
  random?: () => number;
  onScene(id: string): void;
  onLook?(id: string): void;
}

export interface Director {
  update(frame: Frame, dt: number): void;
  songChanged(): void;
  skip(): string | null;
  hold(on: boolean): void;
  setPace(pace: Pace): void;
  readonly scene: string | null;
  readonly look: string | null;
  readonly held: boolean;
  readonly pace: Pace;
  readonly bounds: PaceBounds;
}

const ease = (dt: number, seconds: number) => 1 - Math.exp(-dt / seconds);
const clamp = (value: number, low: number, high: number) => Math.min(high, Math.max(low, value));

const SURPRISE_CHANCE = 0.2;
const NO_BEAT_SECONDS = 8;
const SILENCE_PAUSE_SECONDS = 6;
const SONG_CHAPTER_TTL = 25;

// Builds a bounded shuffled bag that skips the most recently seen items so repeats stay far apart.
function makeBag(rng: () => number, items: string[]) {
  const recentLimit = items.length <= 1
    ? 0
    : Math.min(items.length - 1, Math.max(items.length === 3 ? 2 : 1, Math.floor(items.length * 0.6)));
  const recent: string[] = [];
  let bag: string[] = [];

  const shuffle = (list: string[]) => {
    const out = list.slice();
    for (let i = out.length - 1; i > 0; i--) {
      const j = Math.floor(clamp(rng(), 0, 0.999999999) * (i + 1));
      [out[i], out[j]] = [out[j], out[i]];
    }
    return out;
  };

  const remember = (id: string) => {
    const at = recent.indexOf(id);
    if (at >= 0) recent.splice(at, 1);
    recent.push(id);
    while (recent.length > recentLimit) recent.shift();
    const inBag = bag.indexOf(id);
    if (inBag >= 0) bag.splice(inBag, 1);
  };

  const refill = (current: string | null) => {
    const blocked = new Set(recent);
    if (current) blocked.add(current);
    let pool = items.filter(id => !blocked.has(id));
    if (!pool.length) pool = items.filter(id => id !== current);
    if (!pool.length) pool = items.slice();
    bag = shuffle(pool);
  };

  return {
    remember,
    candidates(current: string | null) {
      if (!bag.length) refill(current);
      if (current && bag.length > 1) {
        const filtered = bag.filter(id => id !== current);
        if (filtered.length) return filtered;
      }
      return bag;
    },
  };
}

function energyFit(scene: SceneSpec, energy: number): number {
  const [low, high] = scene.energy;
  const dist = energy < low ? low - energy : energy > high ? energy - high : 0;
  const base = Math.max(0.08, 1 - dist * 2.4);
  return base * base * base;
}

function weightedPick<T>(rng: () => number, items: T[], weightOf: (item: T) => number): T {
  let total = 0;
  const weights = items.map(item => {
    const w = Math.max(0, weightOf(item));
    total += w;
    return w;
  });
  if (total <= 0) return items[Math.floor(clamp(rng(), 0, 0.999999999) * items.length)];
  let aim = clamp(rng(), 0, 0.999999999) * total;
  for (let i = 0; i < items.length; i++) {
    aim -= weights[i];
    if (aim <= 0) return items[i];
  }
  return items[items.length - 1];
}

export function createDirector(options: DirectorOptions): Director {
  const scenes = options.scenes.slice();
  const byId = new Map(scenes.map(scene => [scene.id, scene]));
  const looks = (options.looks ?? []).slice();
  const rng = options.random ?? Math.random;

  let pace: Pace = options.pace ?? 'normal';
  const defaultBounds = PACE_BOUNDS[pace];
  let bounds: PaceBounds = {
    min: Math.max(1, options.min ?? defaultBounds.min),
    max: Math.max(options.min ?? defaultBounds.min, options.max ?? defaultBounds.max),
  };

  let currentScene: string | null = options.initialScene && byId.has(options.initialScene)
    ? options.initialScene
    : scenes[0]?.id ?? null;
  let currentLook: string | null = options.initialLook && looks.includes(options.initialLook)
    ? options.initialLook
    : looks[0] ?? null;

  const sceneBag = makeBag(rng, scenes.map(scene => scene.id));
  if (currentScene) sceneBag.remember(currentScene);
  const lookBag = makeBag(rng, looks);
  if (currentLook) lookBag.remember(currentLook);

  let held = false;
  let seen = false;
  let prevDrop = 0;
  let prevChapters = 0;
  let prevBeats = 0;
  let tensionSlow = 0;
  let energyAvg = 0.45;
  let shortLevel = 0;
  let longLevel = 0;
  let sinceBeat = 0;
  let silentFor = 0;
  let quietFor = 0;

  let sinceScene = 0;
  let sinceLook = 0;
  let scenesSinceLook = 0;
  let pendingSongChapter = false;
  let songChapterAge = 0;

  const lookTiming = () => {
    const min = Math.max(bounds.min * 2.2, 95);
    const max = Math.max(bounds.max * 2.2, min + 60);
    const gap = Math.max(8, Math.min(20, bounds.min * 0.3));
    return { min, max, gap };
  };

  function pickScene(): string | null {
    if (!scenes.length) return null;
    if (scenes.length === 1) return scenes[0].id;
    const pool = sceneBag.candidates(currentScene);
    const surprise = rng() < SURPRISE_CHANCE;
    if (surprise) {
      return pool[Math.floor(clamp(rng(), 0, 0.999999999) * pool.length)];
    }
    const nowMoods = new Set(currentScene ? byId.get(currentScene)?.mood ?? [] : []);
    return weightedPick(rng, pool, id => {
      const spec = byId.get(id)!;
      // A different mood makes the cut feel fresh when energy fits equally.
      const sharesMood = nowMoods.size > 0 && spec.mood.some(tag => nowMoods.has(tag));
      return energyFit(spec, energyAvg) * (sharesMood ? 0.8 : 1);
    });
  }

  function applyScene(id: string) {
    currentScene = id;
    sceneBag.remember(id);
    sinceScene = 0;
    scenesSinceLook++;
    pendingSongChapter = false;
    songChapterAge = 0;
    options.onScene(id);
  }

  function applyLook() {
    if (looks.length < 2 || !options.onLook) return false;
    const pool = lookBag.candidates(currentLook);
    const next = pool[Math.floor(clamp(rng(), 0, 0.999999999) * pool.length)];
    if (!next || next === currentLook) return false;
    currentLook = next;
    lookBag.remember(next);
    sinceLook = 0;
    scenesSinceLook = 0;
    options.onLook(next);
    return true;
  }

  function update(frame: Frame, dt: number) {
    if (!Number.isFinite(dt) || dt <= 0) return;
    const step = Math.min(dt, 10);

    if (!seen) {
      seen = true;
      prevDrop = frame.drop;
      prevChapters = frame.chapters;
      prevBeats = frame.beats;
      tensionSlow = frame.tension;
      energyAvg = clamp(frame.energy, 0, 1);
      shortLevel = frame.level;
      longLevel = Math.max(0.05, frame.level);
      return;
    }

    // Track story edges even while silent or paused so resuming does not fire stale jumps.
    const isDrop = frame.drop >= 0.5 && frame.drop - prevDrop >= 0.35;
    const chapterReset = frame.chapters < prevChapters;
    const isChapter = (!chapterReset && frame.chapters > prevChapters);
    const beatReset = frame.beats < prevBeats;
    const beatAdvanced = !beatReset && frame.beats > prevBeats;
    const isPhrase = beatAdvanced && frame.beats > 0 && Math.floor(frame.beats / 16) > Math.floor(prevBeats / 16);

    prevDrop = frame.drop;
    prevChapters = frame.chapters;
    prevBeats = frame.beats;

    // Pause timers during dead air so an empty room does not churn through scenes.
    const hasAudio = frame.signal && frame.rest < 0.85;
    if (hasAudio && frame.level < 0.004) silentFor += step;
    else silentFor = 0;
    const playing = hasAudio && silentFor < SILENCE_PAUSE_SECONDS;

    if (!playing) {
      tensionSlow += (frame.tension - tensionSlow) * ease(step, 1.2);
      return;
    }

    sinceScene += step;
    sinceLook += step;
    if (beatAdvanced || beatReset) sinceBeat = 0;
    else sinceBeat += step;

    if (pendingSongChapter) {
      songChapterAge += step;
      if (songChapterAge > SONG_CHAPTER_TTL) pendingSongChapter = false;
    }

    energyAvg += (clamp(frame.energy, 0, 1) - energyAvg) * ease(step, 8);
    shortLevel += (frame.level - shortLevel) * ease(step, 0.6);
    longLevel += (frame.level - longLevel) * ease(step, 10);
    tensionSlow += (frame.tension - tensionSlow) * ease(step, 1.2);

    if (frame.level < 0.04) quietFor += step;
    else quietFor = 0;

    // Elevated tension that has not fallen back means a build-up is still waiting for its drop.
    const tensionBuilding = frame.tension > 0.35 && frame.tension >= tensionSlow - 0.02;
    const noBeat = sinceBeat >= NO_BEAT_SECONDS;
    const isQuiet = noBeat && (
      quietFor >= 0.35
      || (shortLevel <= 0.28 && longLevel > 0.08 && shortLevel < longLevel * 0.65)
    );
    const musicalMoment = isDrop || isChapter || pendingSongChapter || isPhrase || isQuiet;

    if (held) return;

    let changedScene = false;
    if (scenes.length >= 2 && sinceScene >= bounds.min) {
      if (isDrop) {
        const next = pickScene();
        if (next) { applyScene(next); changedScene = true; }
      } else if (sinceScene >= bounds.max) {
        const next = pickScene();
        if (next) { applyScene(next); changedScene = true; }
      } else if (!tensionBuilding && (isChapter || pendingSongChapter || isPhrase || isQuiet)) {
        const next = pickScene();
        if (next) { applyScene(next); changedScene = true; }
      }
    }

    // Looks move slower than scenes and never on the same moment.
    if (changedScene || looks.length < 2 || !options.onLook) return;
    const look = lookTiming();
    if (sinceLook < look.min || sinceScene < look.gap) return;
    const due = scenesSinceLook >= 2 || scenes.length < 2 || sinceLook >= look.max;
    if (!due) return;
    if (isDrop || sinceLook >= look.max || (!tensionBuilding && musicalMoment)) {
      applyLook();
    }
  }

  return {
    update,
    songChanged() {
      pendingSongChapter = true;
      songChapterAge = 0;
    },
    skip() {
      const next = pickScene();
      if (!next) return null;
      applyScene(next);
      return next;
    },
    hold(on: boolean) {
      held = Boolean(on);
    },
    setPace(next: Pace) {
      pace = next;
      bounds = { ...PACE_BOUNDS[next] };
    },
    get scene() { return currentScene; },
    get look() { return currentLook; },
    get held() { return held; },
    get pace() { return pace; },
    get bounds() { return { ...bounds }; },
  };
}
