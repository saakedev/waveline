import test from 'node:test';
import assert from 'node:assert/strict';

import { createDirector, PACE_BOUNDS } from '../src/tv/director.ts';
import { keepAwake, POINTER_IDLE_MS } from '../src/tv/awake.ts';
import {
  buildSecondScreenHtml,
  buildWindowFeatures,
  formatOverlayTitle,
  pickSecondaryScreen,
  TITLE_DURATION_MS,
} from '../src/tv/window.ts';
import { createGamepadTracker, isBlockedTarget, listenRemote, mapRemoteKey } from '../src/tv/remote.ts';

function makeRng(seed = 123456789) {
  let state = seed >>> 0;
  return () => {
    state = (state * 1664525 + 1013904223) >>> 0;
    return state / 0x100000000;
  };
}

function makeFrame(overrides = {}) {
  return {
    time: 0,
    dt: 0.25,
    width: 1280,
    height: 720,
    unit: 1,
    signal: true,
    bass: 0.4,
    mid: 0.35,
    treble: 0.3,
    level: 0.45,
    energy: 0.45,
    kick: 0.2,
    beat: false,
    beats: 0,
    bpm: 120,
    spectrum: new Float32Array(64),
    bins: new Uint8Array(512),
    wave: new Float32Array(1024),
    left: new Float32Array(1024),
    right: new Float32Array(1024),
    lift: new Float32Array(64),
    hits: { low: 0, mid: 0, high: 0 },
    calm: 0.5,
    centre: 0.4,
    cue: 0,
    rest: 0,
    tension: 0,
    drop: 0,
    chapter: 0,
    chapters: 0,
    travel: 0,
    ...overrides,
  };
}

const SCENES = [
  { id: 'ember', energy: [0.0, 0.35], mood: ['warm', 'calm'] },
  { id: 'mist', energy: [0.0, 0.4], mood: ['cool', 'calm'] },
  { id: 'silk', energy: [0.2, 0.55], mood: ['warm', 'flow'] },
  { id: 'horizon', energy: [0.3, 0.65], mood: ['wide', 'flow'] },
  { id: 'pulse', energy: [0.5, 0.85], mood: ['sharp', 'drive'] },
  { id: 'storm', energy: [0.6, 1.0], mood: ['heavy', 'drive'] },
  { id: 'glass', energy: [0.35, 0.75], mood: ['bright', 'crisp'] },
  { id: 'flare', energy: [0.65, 1.0], mood: ['hot', 'peak'] },
];

const LOOKS = ['heat', 'sodium', 'club', 'reef', 'silver'];

function makeEmitter() {
  const listeners = new Map();
  return {
    addEventListener(type, fn) {
      if (!listeners.has(type)) listeners.set(type, new Set());
      listeners.get(type).add(fn);
    },
    removeEventListener(type, fn) {
      listeners.get(type)?.delete(fn);
    },
    emit(type, event = {}) {
      for (const fn of [...(listeners.get(type) ?? [])]) fn(event);
    },
    count(type) {
      return listeners.get(type)?.size ?? 0;
    },
  };
}

// ---------- director.ts ----------

test('director: 2-hour simulated live set keeps spacing limits, look separation, and avoids early repeats', () => {
  const sceneEvents = [];
  const lookEvents = [];
  let now = 0;
  const director = createDirector({
    scenes: SCENES,
    looks: LOOKS,
    pace: 'normal',
    random: makeRng(42),
    onScene: id => sceneEvents.push({ t: now, id }),
    onLook: id => lookEvents.push({ t: now, id }),
  });

  const dt = 0.25;
  let beats = 0;
  let chapters = 0;
  let tension = 0;
  let drop = 0;
  const totalSeconds = 7200; // 2 hours
  const minRepeatGap = Math.floor(SCENES.length * 0.6) + 1;

  for (let step = 0; step <= totalSeconds / dt; step++) {
    now = step * dt;
    // 120 BPM = 2 beats/sec
    beats = Math.floor(now * 2);
    // Energy moves through warm-up, peak, and cool-down arcs over the 2 hours.
    const arc = 0.5 + 0.45 * Math.sin((now / 900) * Math.PI * 2);
    // Every 95 seconds: 12-second build-up followed by a drop.
    const cycle = now % 95;
    if (cycle >= 78 && cycle < 90) {
      tension = Math.min(0.95, (cycle - 78) / 10);
      drop *= Math.exp(-dt / 2.6);
    } else if (Math.abs(cycle - 90) < dt / 2) {
      drop = 1;
      tension *= 0.85;
      chapters++;
    } else {
      tension *= Math.exp(-dt / 0.8);
      drop *= Math.exp(-dt / 2.6);
      if (step > 0 && step % Math.round(52 / dt) === 0) chapters++;
    }
    const level = Math.min(1, 0.2 + arc * 0.65);
    director.update(makeFrame({ time: now, dt, beats, chapters, tension, drop, energy: arc, level }), dt);
  }

  assert.ok(sceneEvents.length >= 45, `expected many scene changes over 2h, got ${sceneEvents.length}`);
  assert.ok(lookEvents.length > 0, 'expected look changes over 2h');
  assert.ok(lookEvents.length < sceneEvents.length, `expected fewer look changes (${lookEvents.length}) than scene changes (${sceneEvents.length})`);

  // Spacing limits (min 40 s, max 150 s).
  let prev = 0;
  for (const event of sceneEvents) {
    const gap = event.t - prev;
    assert.ok(gap >= PACE_BOUNDS.normal.min - 0.001, `scene gap too short: ${gap}s at t=${event.t}`);
    assert.ok(gap <= PACE_BOUNDS.normal.max + dt, `scene gap too long: ${gap}s at t=${event.t}`);
    prev = event.t;
  }

  // No scene repeats too soon (distance >= recentLimit + 1).
  const history = [SCENES[0].id, ...sceneEvents.map(event => event.id)];
  const lastSeen = new Map();
  for (let i = 0; i < history.length; i++) {
    const id = history[i];
    if (lastSeen.has(id)) {
      const dist = i - lastSeen.get(id);
      assert.ok(dist >= minRepeatGap, `scene "${id}" repeated too early (gap=${dist}, min=${minRepeatGap}) at index ${i}`);
    }
    lastSeen.set(id, i);
  }

  // First full cycle shows every scene once before repeating.
  assert.equal(new Set(history.slice(0, SCENES.length)).size, SCENES.length, 'first cycle should visit every scene');

  // Look never changes at the exact same moment as a scene change.
  const sceneTimes = new Set(sceneEvents.map(event => event.t));
  for (const event of lookEvents) {
    assert.ok(!sceneTimes.has(event.t), `look changed at same timestamp t=${event.t} as scene`);
  }
});

test('director: waits out rising tension and changes on the drop', () => {
  const changes = [];
  let now = 0;
  const director = createDirector({
    scenes: SCENES,
    pace: 'normal',
    random: makeRng(7),
    onScene: id => changes.push({ t: now, id }),
  });

  const dt = 0.25;
  let chapters = 0;
  // Warm up to 42 s (past 40 s min) without crossing a chapter/phrase after 40 s.
  for (let i = 0; i <= 42 / dt; i++) {
    now = i * dt;
    const beats = i < 40 / dt ? Math.floor(now * 2) : 79;
    director.update(makeFrame({ time: now, dt, beats, chapters, tension: 0, drop: 0 }), dt);
  }
  assert.equal(changes.length, 0);

  // Rising tension from 42 s to 70 s with chapters and 16-beat phrases inside — none should trigger.
  for (let i = 1; i <= 28 / dt; i++) {
    now = 42 + i * dt;
    const tension = Math.min(0.95, 0.35 + i * 0.008);
    if (i === 20 || i === 60) chapters++;
    const beats = 80 + Math.floor((i * dt) * 2); // crosses 80, 96, 112, 128
    director.update(makeFrame({ time: now, dt, beats, chapters, tension, drop: 0 }), dt);
  }
  assert.equal(changes.length, 0, 'must not change scene while tension is rising');

  // The drop arrives at 70.25 s — still with high residual tension, just like story.ts produces.
  now += dt;
  director.update(makeFrame({ time: now, dt, beats: 136, chapters: chapters + 1, tension: 0.9, drop: 1 }), dt);
  assert.equal(changes.length, 1, 'should fire immediately when drop jumps');
  assert.equal(changes[0].t, now);
});

test('director: handles beatless music and spoken word via quiet moments', () => {
  const changes = [];
  let now = 0;
  const director = createDirector({
    scenes: SCENES,
    pace: 'normal',
    random: makeRng(99),
    onScene: id => changes.push({ t: now, id }),
  });

  const dt = 0.25;
  // 100 s of beatless audio with a quiet breath at 55 s.
  for (let i = 0; i <= 100 / dt; i++) {
    now = i * dt;
    const inPause = now >= 55 && now < 56.5;
    const level = inPause ? 0.02 : 0.42;
    director.update(makeFrame({ time: now, dt, beats: 0, chapters: 0, energy: level, level }), dt);
  }
  assert.ok(changes.length >= 1, 'should switch at a quiet moment when there is no beat');
  assert.ok(changes[0].t >= 55 && changes[0].t <= 56.5, `expected change during quiet pause, got t=${changes[0].t}`);
});

test('director: freezes during silence/pause and does not churn in dead air', () => {
  const changes = [];
  let now = 0;
  const director = createDirector({
    scenes: SCENES,
    pace: 'quick',
    random: makeRng(11),
    onScene: id => changes.push({ t: now, id }),
  });

  const dt = 0.5;
  // Play 10 s, then silence (signal: false) for 10 min, then live dead air (level: 0) for 10 min.
  for (let i = 0; i < 20; i++) {
    now += dt;
    director.update(makeFrame({ time: now, dt, beats: i, level: 0.4, energy: 0.4 }), dt);
  }
  for (let i = 0; i < 1200; i++) {
    now += dt;
    director.update(makeFrame({ time: now, dt, signal: false, rest: 1, level: 0, energy: 0 }), dt);
  }
  for (let i = 0; i < 1200; i++) {
    now += dt;
    director.update(makeFrame({ time: now, dt, signal: true, rest: 0, level: 0.001, energy: 0.001 }), dt);
  }
  assert.equal(changes.length, 0, 'silence and dead air must not trigger scene changes');

  // Music comes back for another 20 s (quick min is 20 s; ~16 s accumulated so far).
  for (let i = 0; i < 40; i++) {
    now += dt;
    director.update(makeFrame({ time: now, dt, signal: true, rest: 0, beats: 20 + i, level: 0.5, energy: 0.5 }), dt);
  }
  assert.ok(changes.length >= 1, 'should resume advancing once audio returns');
});

test('director: songChanged counts as a chapter, hold freezes changes, skip jumps now', () => {
  const changes = [];
  const looks = [];
  let now = 0;
  const director = createDirector({
    scenes: SCENES,
    looks: LOOKS,
    pace: 'normal',
    random: makeRng(55),
    onScene: id => changes.push({ t: now, id }),
    onLook: id => looks.push({ t: now, id }),
  });

  const dt = 0.5;
  for (let i = 0; i <= 40; i++) {
    now = i * dt;
    director.update(makeFrame({ time: now, dt, beats: 0, level: 0.4, energy: 0.4 }), dt);
  }
  // Too early for songChanged to fire before min (40 s).
  director.songChanged();
  now += dt;
  director.update(makeFrame({ time: now, dt, beats: 0, level: 0.4, energy: 0.4 }), dt);
  assert.equal(changes.length, 0);

  // Reach 41 s — latched song change fires even with no beat/chapter change.
  for (let i = 0; i < 44; i++) {
    now += dt;
    director.update(makeFrame({ time: now, dt, beats: 0, level: 0.4, energy: 0.4 }), dt);
  }
  assert.equal(changes.length, 1, 'latched songChanged should trigger once min elapses');

  // Hold stays put well past max (150 s).
  director.hold(true);
  assert.equal(director.held, true);
  for (let i = 0; i < 400; i++) {
    now += dt;
    director.update(makeFrame({ time: now, dt, beats: i, chapters: Math.floor(i / 20), drop: i % 100 === 0 ? 1 : 0 }), dt);
  }
  assert.equal(changes.length, 1, 'hold must prevent automatic scene changes');
  assert.equal(looks.length, 0, 'hold must prevent automatic look changes');

  // Manual skip still jumps immediately and never touches look.
  const before = director.scene;
  const skipped = director.skip();
  assert.ok(skipped && skipped !== before);
  assert.equal(changes.length, 2);
  assert.equal(looks.length, 0);
});

test('director: deterministic with injected random, pace changes live, and energy preference works', () => {
  const run = seed => {
    const out = [];
    const director = createDirector({
      scenes: SCENES,
      looks: LOOKS,
      pace: 'quick',
      random: makeRng(seed),
      onScene: id => out.push(`s:${id}`),
      onLook: id => out.push(`l:${id}`),
    });
    for (let i = 0; i < 1600; i++) {
      director.update(makeFrame({ time: i * 0.5, dt: 0.5, beats: i, chapters: Math.floor(i / 30), energy: 0.85, level: 0.85 }), 0.5);
    }
    return out;
  };
  assert.deepEqual(run(2025), run(2025));

  // Pace updates live.
  const director = createDirector({ scenes: SCENES, pace: 'slow', random: makeRng(1), onScene: () => {} });
  assert.deepEqual(director.bounds, PACE_BOUNDS.slow);
  director.setPace('quick');
  assert.deepEqual(director.bounds, PACE_BOUNDS.quick);

  // Energy preference: calm audio prefers calm scenes over peak scenes across many seeds.
  const byId = new Map(SCENES.map(scene => [scene.id, scene]));
  let calmEnergySum = 0;
  let loudEnergySum = 0;
  const trials = 120;
  for (let seed = 1; seed <= trials; seed++) {
    const calmDir = createDirector({ scenes: SCENES, random: makeRng(seed), onScene: () => {} });
    const loudDir = createDirector({ scenes: SCENES, random: makeRng(seed), onScene: () => {} });
    for (let i = 0; i < 4; i++) {
      calmDir.update(makeFrame({ energy: 0.1, level: 0.1 }), 0.25);
      loudDir.update(makeFrame({ energy: 0.9, level: 0.9 }), 0.25);
    }
    const calmPick = byId.get(calmDir.skip());
    const loudPick = byId.get(loudDir.skip());
    calmEnergySum += (calmPick.energy[0] + calmPick.energy[1]) / 2;
    loudEnergySum += (loudPick.energy[0] + loudPick.energy[1]) / 2;
  }
  assert.ok(loudEnergySum / trials > calmEnergySum / trials + 0.1, 'loud songs should lean toward higher-energy scenes');
});

test('director: handles counter resets and bad dt gracefully', () => {
  const changes = [];
  const director = createDirector({ scenes: SCENES, pace: 'quick', random: makeRng(3), onScene: id => changes.push(id) });
  director.update(makeFrame({ beats: 0, chapters: 0 }), 0.5);
  director.update(makeFrame({ beats: 100, chapters: 5 }), Number.NaN);
  director.update(makeFrame({ beats: 100, chapters: 5 }), -1);
  // Advance past min with a counter reset back to 0.
  for (let i = 0; i < 50; i++) {
    director.update(makeFrame({ beats: 200 + i, chapters: 5 }), 0.5);
  }
  director.update(makeFrame({ beats: 0, chapters: 0 }), 0.5);
  assert.ok(changes.length >= 1);
  assert.equal(changes.length, 1, 'counter reset back to 0 should not fire a false extra jump');
});

// ---------- awake.ts ----------

test('awake: wake lock re-asks on visibilitychange, hides pointer after 2.5 s, and cleans up safely', async () => {
  const doc = makeEmitter();
  doc.visibilityState = 'visible';
  doc.documentElement = { style: { cursor: 'default' } };
  const win = makeEmitter();

  let requests = 0;
  let releases = 0;
  let lastSentinel = null;
  const wakeLock = {
    async request(type) {
      assert.equal(type, 'screen');
      requests++;
      const emitter = makeEmitter();
      const sentinel = {
        ...emitter,
        async release() {
          releases++;
          emitter.emit('release');
        },
      };
      lastSentinel = sentinel;
      return sentinel;
    },
  };

  let timerSeq = 0;
  const timers = new Map();
  const stop = keepAwake(true, {
    wakeLock,
    document: doc,
    window: win,
    setTimeout(fn, ms) {
      const id = ++timerSeq;
      timers.set(id, { fn, ms });
      return id;
    },
    clearTimeout(id) {
      timers.delete(id);
    },
  });

  await Promise.resolve();
  assert.equal(requests, 1);
  assert.equal(timers.size, 1);
  assert.equal([...timers.values()][0].ms, POINTER_IDLE_MS);

  // Fire idle timer -> hides cursor.
  const firstTimer = [...timers.values()][0];
  timers.clear();
  firstTimer.fn();
  assert.equal(doc.documentElement.style.cursor, 'none');

  // Movement restores cursor and schedules a fresh timer.
  win.emit('pointermove');
  assert.equal(doc.documentElement.style.cursor, 'default');
  assert.equal(timers.size, 1);

  // Browser drops wake lock while hidden -> re-asks on visible only.
  await lastSentinel.release();
  doc.visibilityState = 'hidden';
  doc.emit('visibilitychange');
  await Promise.resolve();
  assert.equal(requests, 1);

  doc.visibilityState = 'visible';
  doc.emit('visibilitychange');
  await Promise.resolve();
  assert.equal(requests, 2);

  // Cleanup releases lock, restores cursor, and removes listeners.
  const hideAgain = [...timers.values()][0];
  timers.clear();
  hideAgain.fn();
  assert.equal(doc.documentElement.style.cursor, 'none');
  stop();
  await Promise.resolve();
  assert.equal(doc.documentElement.style.cursor, 'default');
  assert.equal(releases, 2);
  assert.equal(doc.count('visibilitychange'), 0);
  assert.equal(win.count('pointermove'), 0);

  // keepAwake(false) and missing APIs are harmless no-ops.
  const noop = keepAwake(false, { wakeLock, document: doc, window: win });
  noop();
  assert.equal(requests, 2);
  const harmless = keepAwake(true, { wakeLock: null, document: null, window: null });
  harmless();
});

test('awake: releases wake lock if disposed before request resolves', async () => {
  let resolveRequest;
  let released = 0;
  const wakeLock = {
    request() {
      return new Promise(resolve => {
        resolveRequest = resolve;
      });
    },
  };
  const stop = keepAwake(true, { wakeLock, document: null, window: null });
  stop();
  resolveRequest({ async release() { released++; } });
  await Promise.resolve();
  await Promise.resolve();
  assert.equal(released, 1);
});

// ---------- window.ts ----------

test('window: pure helpers pick secondary screen, format overlay titles, and build clean black HTML', () => {
  const primary = { left: 0, top: 0, width: 1440, height: 900, isPrimary: true };
  const tv = { left: 1440, top: 0, width: 3840, height: 2160, isPrimary: false };
  assert.equal(pickSecondaryScreen(null), null);
  assert.equal(pickSecondaryScreen({ currentScreen: primary, screens: [primary] }), null);
  assert.deepEqual(pickSecondaryScreen({ currentScreen: primary, screens: [primary, tv] }), tv);

  const features = buildWindowFeatures(tv);
  assert.match(features, /left=1440/);
  assert.match(features, /top=0/);
  assert.match(features, /width=3840/);
  assert.match(features, /height=2160/);
  assert.match(buildWindowFeatures(null), /width=1280,height=720/);

  assert.equal(formatOverlayTitle(null), null);
  assert.equal(formatOverlayTitle({ title: '   ', artist: '' }), null);
  assert.deepEqual(formatOverlayTitle({ title: '  Night Drive ', artist: '  Synth ' }), { title: 'Night Drive', artist: 'Synth' });

  const html = buildSecondScreenHtml();
  assert.match(html, /background:\s*#000/);
  assert.match(html, /<video[^>]*autoplay[^>]*muted[^>]*playsinline/);
  assert.equal(TITLE_DURATION_MS, 7000);
});

// ---------- remote.ts ----------

test('remote: maps TV remote, media, coloured, and legacy keys correctly', () => {
  assert.equal(mapRemoteKey('ArrowRight'), 'sceneNext');
  assert.equal(mapRemoteKey('ArrowLeft'), 'scenePrev');
  assert.equal(mapRemoteKey('ArrowUp'), 'lookNext');
  assert.equal(mapRemoteKey('ArrowDown'), 'lookPrev');
  assert.equal(mapRemoteKey('Enter'), 'playPause');
  assert.equal(mapRemoteKey('Escape'), 'leave');
  assert.equal(mapRemoteKey('BrowserBack'), 'leave');
  assert.equal(mapRemoteKey('MediaPlayPause'), 'playPause');
  assert.equal(mapRemoteKey('MediaTrackNext'), 'next');
  assert.equal(mapRemoteKey('MediaTrackPrevious'), 'previous');
  assert.equal(mapRemoteKey('AudioVolumeUp'), 'volumeUp');
  assert.equal(mapRemoteKey('AudioVolumeDown'), 'volumeDown');
  assert.equal(mapRemoteKey('ColorF0Red'), 'hold');
  assert.equal(mapRemoteKey('ColorF1Green'), 'lookNext');
  assert.equal(mapRemoteKey('ColorF2Yellow'), 'lookPrev');
  assert.equal(mapRemoteKey('ColorF3Blue'), 'sceneNext');
  assert.equal(mapRemoteKey('Unidentified', 10009), 'leave');
  assert.equal(mapRemoteKey('Unidentified', 403), 'hold');
  assert.equal(mapRemoteKey('a'), null);
});

test('remote: never takes keys from focused inputs or open dialogs', () => {
  const closedDoc = { querySelector: () => null };
  const openDialogDoc = { querySelector: () => ({}) };

  assert.equal(isBlockedTarget({ tagName: 'INPUT' }, 'sceneNext', closedDoc), true);
  assert.equal(isBlockedTarget({ tagName: 'TEXTAREA' }, 'playPause', closedDoc), true);
  assert.equal(isBlockedTarget({ tagName: 'SELECT' }, 'lookNext', closedDoc), true);
  assert.equal(isBlockedTarget({ tagName: 'DIV', isContentEditable: true }, 'sceneNext', closedDoc), true);
  assert.equal(isBlockedTarget({ tagName: 'BUTTON' }, 'playPause', closedDoc), true);
  assert.equal(isBlockedTarget({ tagName: 'BUTTON' }, 'sceneNext', closedDoc), false);
  assert.equal(isBlockedTarget({ tagName: 'BODY' }, 'sceneNext', openDialogDoc), true);

  const fired = [];
  const doc = makeEmitter();
  doc.querySelector = () => null;
  const win = makeEmitter();
  const stop = listenRemote(
    {
      sceneNext: () => fired.push('sceneNext'),
      volumeUp: () => fired.push('volumeUp'),
      playPause: () => fired.push('playPause'),
    },
    { document: doc, window: win, getGamepads: null },
  );

  doc.emit('keydown', { key: 'ArrowRight', target: { tagName: 'BODY' } });
  doc.emit('keydown', { key: 'ArrowRight', repeat: true, target: { tagName: 'BODY' } }); // ignored
  doc.emit('keydown', { key: 'AudioVolumeUp', repeat: true, target: { tagName: 'BODY' } }); // allowed
  doc.emit('keydown', { key: 'ArrowRight', target: { tagName: 'INPUT' } }); // blocked
  doc.emit('keydown', { key: 'Enter', target: { tagName: 'BUTTON' } }); // blocked
  doc.querySelector = () => ({});
  doc.emit('keydown', { key: 'ArrowRight', target: { tagName: 'BODY' } }); // dialog open
  stop();

  assert.deepEqual(fired, ['sceneNext', 'volumeUp']);
});

test('remote: gamepad tracker handles edge triggers, volume repeat, and stick hysteresis', () => {
  const tracker = createGamepadTracker(200);
  const pad = (pressed = [], axes = [0, 0]) => ({
    index: 0,
    buttons: Array.from({ length: 16 }, (_, i) => ({ pressed: pressed.includes(i), value: pressed.includes(i) ? 1 : 0 })),
    axes,
  });

  assert.deepEqual(tracker.poll(pad([0]), 0), ['playPause']);
  assert.deepEqual(tracker.poll(pad([0]), 50), []); // held button does not repeat
  assert.deepEqual(tracker.poll(pad([]), 100), []);
  assert.deepEqual(tracker.poll(pad([0]), 150), ['playPause']); // pressed again

  // Volume trigger repeats after interval.
  assert.deepEqual(tracker.poll(pad([7]), 200), ['volumeUp']);
  assert.deepEqual(tracker.poll(pad([7]), 300), []);
  assert.deepEqual(tracker.poll(pad([7]), 400), ['volumeUp']);

  // Stick hysteresis: deadzone ignored, full tilt fires once, mid-tilt stays latched, return resets.
  assert.deepEqual(tracker.poll(pad([], [0.4, 0]), 500), []);
  assert.deepEqual(tracker.poll(pad([], [0.85, 0]), 510), ['sceneNext']);
  assert.deepEqual(tracker.poll(pad([], [0.5, 0]), 520), []);
  assert.deepEqual(tracker.poll(pad([], [0.1, 0]), 530), []);
  assert.deepEqual(tracker.poll(pad([], [0.85, 0]), 540), ['sceneNext']);
});

test('remote: polls gamepads only while one is connected', () => {
  const doc = makeEmitter();
  doc.querySelector = () => null;
  const win = makeEmitter();
  let intervalTicks = null;
  let cleared = 0;
  win.setInterval = fn => { intervalTicks = fn; return 77; };
  win.clearInterval = () => { intervalTicks = null; cleared++; };

  let connected = [];
  const fired = [];
  const stop = listenRemote(
    { next: () => fired.push('next') },
    { document: doc, window: win, getGamepads: () => connected },
  );

  assert.equal(intervalTicks, null, 'must not poll before a gamepad connects');

  connected = [{
    index: 0,
    connected: true,
    buttons: Array.from({ length: 16 }, (_, i) => ({ pressed: i === 5 })),
    axes: [0, 0],
  }];
  win.emit('gamepadconnected', { gamepad: connected[0] });
  assert.ok(intervalTicks, 'must start polling on gamepadconnected');
  intervalTicks();
  assert.deepEqual(fired, ['next']);

  connected = [];
  win.emit('gamepaddisconnected', { gamepad: { index: 0 } });
  assert.equal(intervalTicks, null, 'must stop polling once last gamepad disconnects');
  assert.equal(cleared, 1);
  stop();
});
