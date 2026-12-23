// Vessels (round 2): a real, enormous wet human heart hanging in the dark,
// raymarched as a full-screen distance field with epicardial fat, helical muscle,
// raised coronary vessels, and torn great-vessel stumps. Drawn 3D vessel tubes
// erupt from the stumps and surface like roots, carrying pitch-mapped blood light
// via heard(band, age) as age grows along each branch.
// Chapters: 0 hanging giant (tears open on drop & stays open), 1 inside among the
// valve strings, 2 a dozen small hearts hanging from one web beating in turn,
// 3 overgrown so vessels grip the screen's edges.
import type { Kit, Scene } from '../engine';
import { COMMON, WALK } from '../glsl';

type Vec3 = [number, number, number];

// ── Deterministic PRNG & Vector helpers ──────────────────────────────────────
function makeRng(seed: number) {
  let s = seed >>> 0;
  return () => {
    s = (s + 0x6d2b79f5) >>> 0;
    let t = Math.imul(s ^ (s >>> 15), 1 | s);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

const add3 = (a: Vec3, b: Vec3): Vec3 => [a[0] + b[0], a[1] + b[1], a[2] + b[2]];
const sub3 = (a: Vec3, b: Vec3): Vec3 => [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
const mul3 = (a: Vec3, s: number): Vec3 => [a[0] * s, a[1] * s, a[2] * s];
const len3 = (a: Vec3) => Math.hypot(a[0], a[1], a[2]) || 1e-6;
const norm3 = (a: Vec3): Vec3 => { const l = len3(a); return [a[0] / l, a[1] / l, a[2] / l]; };
const cross3 = (a: Vec3, b: Vec3): Vec3 => [
  a[1] * b[2] - a[2] * b[1],
  a[2] * b[0] - a[0] * b[2],
  a[0] * b[1] - a[1] * b[0],
];
const mixVal = (a: number, b: number, t: number) => a + (b - a) * t;
const mix3 = (a: Vec3, b: Vec3, t: number): Vec3 => [
  a[0] + (b[0] - a[0]) * t,
  a[1] + (b[1] - a[1]) * t,
  a[2] + (b[2] - a[2]) * t,
];

function perpFrame(dir: Vec3): [Vec3, Vec3] {
  const up: Vec3 = Math.abs(dir[1]) < 0.88 ? [0, 1, 0] : [1, 0, 0];
  const right = norm3(cross3(dir, up));
  const fwd = norm3(cross3(right, dir));
  return [right, fwd];
}

function catmullRom(pts: Vec3[], t: number): Vec3 {
  const n = pts.length - 1;
  const f = Math.min(n - 1e-5, Math.max(0, t * n));
  const i = Math.floor(f);
  const u = f - i;
  const p0 = pts[Math.max(0, i - 1)];
  const p1 = pts[i];
  const p2 = pts[Math.min(n, i + 1)];
  const p3 = pts[Math.min(n, i + 2)];
  const u2 = u * u;
  const u3 = u2 * u;
  return [0, 1, 2].map(k =>
    0.5 * (
      2 * p1[k] +
      (-p0[k] + p2[k]) * u +
      (2 * p0[k] - 5 * p1[k] + 4 * p2[k] - p3[k]) * u2 +
      (-p0[k] + 3 * p1[k] - 3 * p2[k] + p3[k]) * u3
    ),
  ) as Vec3;
}

// ── Shared layout for the 12 small hearts (Chapter 2) ────────────────────────
// Asymmetric, staggered depths & heights hanging from gnarly diagonal roots!
const MINI_COUNT = 12;
function buildMiniHearts() {
  const rng = makeRng(0x91e4a7);
  const coords: Array<[number, number, number, number]> = [
    [-1.55, 0.58, -0.55, 0.34],
    [-0.92, -0.18, 0.85, 0.39],
    [-0.38, 0.68, -0.12, 0.32],
    [0.28, -0.34, 1.05, 0.42],
    [0.86, 0.42, -0.42, 0.36],
    [1.48, -0.08, 0.18, 0.35],
    [-1.18, -0.78, -0.68, 0.30],
    [-0.22, -0.82, -0.25, 0.33],
    [0.64, -0.86, -0.72, 0.29],
    [1.26, 0.82, -1.05, 0.28],
    [-0.62, 0.14, -1.22, 0.31],
    [0.34, 0.18, -0.95, 0.33],
  ];
  return coords.map(([x, y, z, scale], i) => ({
    p: [x + (rng() - 0.5) * 0.12, y + (rng() - 0.5) * 0.12, z + (rng() - 0.5) * 0.15] as Vec3,
    scale,
    yaw: (rng() - 0.5) * 1.45,
    phase: i / MINI_COUNT,
    band: (i + 0.5) / MINI_COUNT,
  }));
}

// ── Vessel tube geometry builder ─────────────────────────────────────────────
// mode: 0 = main roots (ch 0 & 3), 1 = inside strings/veins (ch 1),
//       2 = web linking 12 hearts (ch 2), 3 = overgrowth gripping edges (ch 3)
interface TubeData {
  aPos: Float32Array;
  aPrev: Float32Array;
  aNext: Float32Array;
  aMeta: Float32Array; // side, radius, dist, band
  aInfo: Float32Array; // tAlong, mode, gen, seed
  indices: Uint32Array;
  idxCount: number;
}

interface Branch {
  pts: Vec3[];
  radii: number[];
  distStart: number;
  distEnd: number;
  band: number;
  mode: number;
  gen: number;
  seed: number;
}

function buildVessels(minis: ReturnType<typeof buildMiniHearts>): TubeData {
  const rng = makeRng(0x4c91b3);
  const branches: Branch[] = [];

  function growRoot(
    origin: Vec3,
    dir: Vec3,
    length: number,
    r0: number,
    r1: number,
    dist0: number,
    gen: number,
    maxGen: number,
    band: number,
    mode: number,
    spread: number,
    grav: number,
    curlAmp = 0.38,
    anchorBack?: Vec3,
    biasVec: Vec3 = [0, 0, 0],
  ) {
    const ctrlCount = gen === 0 ? 6 : 4;
    const ctrl: Vec3[] = anchorBack ? [anchorBack, origin] : [origin];
    let p = origin;
    let d = norm3(dir);
    const step = length / (ctrlCount - 1);
    const [rx, fx] = perpFrame(d);
    const ph = rng() * Math.PI * 2;
    const s1 = rng() < 0.5 ? -1 : 1;
    const s2 = rng() < 0.5 ? -1 : 1;

    for (let i = 1; i < ctrlCount; i++) {
      const f = i / (ctrlCount - 1);
      const b1 = Math.sin(f * Math.PI * 1.45 + ph) * curlAmp * (0.65 + gen * 0.16) * s1;
      const b2 = Math.cos(f * Math.PI * 1.15 + ph * 0.7) * curlAmp * 0.72 * s2;
      d = norm3(add3(
        add3(d, add3(mul3(rx, b1), mul3(fx, b2))),
        add3(mul3(biasVec, 0.25), [0, grav * f, 0]),
      ));
      p = add3(p, mul3(d, step));
      ctrl.push(p);
    }

    const segs = gen === 0 ? 24 : gen === 1 ? 16 : gen === 2 ? 12 : 8;
    const pts: Vec3[] = [];
    const radii: number[] = [];
    let dist = dist0;
    for (let i = 0; i <= segs; i++) {
      const t = i / segs;
      const pt = catmullRom(ctrl, t);
      if (i > 0) dist += len3(sub3(pt, pts[i - 1]));
      pts.push(pt);
      radii.push(r0 * Math.pow(r1 / Math.max(r0, 1e-4), Math.pow(t, 0.85)));
    }

    branches.push({
      pts, radii, distStart: dist0, distEnd: dist,
      band: Math.min(0.99, Math.max(0.01, band)),
      mode, gen, seed: rng(),
    });

    if (gen >= maxGen || length < 0.12) return;
    const kids = gen === 0 ? 3 : gen === 1 ? (rng() < 0.72 ? 2 : 3) : (rng() < 0.65 ? 2 : 1);
    const baseAz = rng() * Math.PI * 2;
    for (let k = 0; k < kids; k++) {
      const mainCont = k === 0 && rng() < 0.78;
      const forkF = mainCont ? 0.94 : 0.28 + rng() * 0.56;
      const idx = Math.min(segs - 1, Math.max(2, Math.round(forkF * segs)));
      const childOrigin = pts[idx];
      const back = pts[Math.max(0, idx - 1)];
      const tang = norm3(sub3(pts[Math.min(segs, idx + 1)], back));
      const [lr, lf] = perpFrame(tang);
      const az = baseAz + k * (2.05 + rng() * 0.9);
      const side = norm3(add3(mul3(lr, Math.cos(az)), mul3(lf, Math.sin(az))));
      const tilt = mainCont ? 0.18 + rng() * 0.26 : spread * (0.55 + rng() * 0.55);
      const cDir = norm3(add3(mul3(tang, Math.cos(tilt)), mul3(side, Math.sin(tilt))));
      const cr0 = radii[idx] * (mainCont ? 0.80 : 0.50 + rng() * 0.20);
      const cr1 = cr0 * (gen >= maxGen - 1 ? 0.12 : 0.45 + rng() * 0.2);
      const cLen = length * (mainCont ? 0.84 + rng() * 0.24 : 0.58 + rng() * 0.30);
      const cDist = dist0 + (dist - dist0) * (idx / segs);
      const cBand = Math.min(0.98, Math.max(0.02, band + (mainCont ? 0.04 : 0.10 + (rng() - 0.35) * 0.18)));
      growRoot(
        childOrigin, cDir, cLen, cr0, cr1, cDist, gen + 1, maxGen,
        cBand, mode, spread * 1.06, grav * (mainCont ? 0.8 : 1.08), curlAmp * 1.12, back,
        add3(mul3(side, 0.22), mul3(biasVec, 0.35)),
      );
    }
  }

  // ── MODE 0: Giant heart's stump vessels & radiating root canopy ──────────
  const stumpRoots: Array<{ o: Vec3; d: Vec3; len: number; r: number; band: number; grav: number; curl?: number }> = [
    // Aortic arch branches rising high into the dark
    { o: [0.06, 0.87, -0.05], d: [0.34, 0.90, 0.22], len: 1.65, r: 0.056, band: 0.04, grav: 0.10 },
    { o: [-0.08, 0.92, -0.10], d: [-0.14, 0.95, 0.16], len: 1.80, r: 0.048, band: 0.12, grav: 0.08 },
    { o: [-0.26, 0.86, -0.15], d: [-0.74, 0.62, -0.22], len: 1.90, r: 0.052, band: 0.20, grav: -0.08 },
    // Descending aorta plunging deep below
    { o: [-0.27, 0.34, -0.34], d: [-0.22, -0.94, -0.26], len: 2.30, r: 0.072, band: 0.02, grav: -0.22 },
    // Superior & Inferior Vena Cava
    { o: [-0.46, 0.70, -0.04], d: [-0.52, 0.80, 0.20], len: 1.85, r: 0.060, band: 0.68, grav: 0.06 },
    { o: [-0.44, -0.24, -0.26], d: [-0.58, -0.76, -0.18], len: 2.00, r: 0.054, band: 0.78, grav: -0.18 },
    // Pulmonary arteries sweeping wide left & right
    { o: [0.38, 0.54, 0.02], d: [0.92, 0.26, -0.22], len: 2.15, r: 0.054, band: 0.54, grav: -0.12 },
    { o: [-0.24, 0.54, 0.16], d: [-0.88, 0.24, 0.32], len: 2.00, r: 0.050, band: 0.84, grav: -0.10 },
    // Posterior pulmonary veins reaching out sideways & backward
    { o: [0.46, 0.22, -0.26], d: [0.88, -0.14, -0.44], len: 1.90, r: 0.042, band: 0.40, grav: -0.14 },
    { o: [0.42, -0.02, -0.30], d: [0.80, -0.48, -0.32], len: 1.80, r: 0.038, band: 0.32, grav: -0.18 },
    { o: [-0.40, 0.16, -0.30], d: [-0.86, -0.18, -0.46], len: 1.90, r: 0.040, band: 0.90, grav: -0.16 },
  ];
  for (const s of stumpRoots) {
    growRoot(s.o, s.d, s.len, s.r, s.r * 0.20, 0.10, 0, 3, s.band, 0, 0.70, s.grav, s.curl ?? 0.40);
  }

  // Secondary root tendrils bursting radially OUT & BACK into the black (keeps front tear clear!)
  for (let i = 0; i < 16; i++) {
    const a = (i / 16) * Math.PI * 2 + (rng() - 0.5) * 0.25;
    const elev = (rng() - 0.42) * 1.1;
    const dir = norm3([Math.cos(a) * Math.cos(elev), Math.sin(elev), -0.22 - Math.abs(Math.sin(a)) * 0.58]);
    const origin = add3([0, 0.02, -0.18], mul3(dir, 0.36 + rng() * 0.14));
    growRoot(
      origin, dir, 1.45 + rng() * 0.90,
      0.017 + rng() * 0.018, 0.0022,
      0.24 + rng() * 0.2, 1, 3,
      (i / 16 + rng() * 0.08) % 1, 0, 0.72, -0.06 + (rng() - 0.5) * 0.2, 0.50,
    );
  }

  // Subtle near-field out-of-focus framing roots sweeping past the OUTER lens corners (clear of the tear!)
  const nearFrame: Array<{ o: Vec3; d: Vec3; r: number; band: number }> = [
    { o: [-1.85, -1.02, 1.38], d: [0.58, 0.56, -0.58], r: 0.056, band: 0.18 },
    { o: [1.92, 0.96, 1.30], d: [-0.55, -0.54, -0.62], r: 0.048, band: 0.62 },
    { o: [1.82, -1.10, 1.44], d: [-0.48, 0.62, -0.60], r: 0.042, band: 0.86 },
  ];
  for (const nf of nearFrame) {
    growRoot(nf.o, nf.d, 1.45, nf.r, 0.006, 0.65, 1, 2, nf.band, 0, 0.58, 0.02, 0.44);
  }

  // ── MODE 1: Inside the heart — irregular chordae tendineae & wall veins ──
  // Glistening pale fibrous tendon cords fanned naturally across the 3 draped valve rims
  for (let v = 0; v < 3; v++) {
    const baseAng = (v / 3) * Math.PI * 2 + 0.52;
    for (let k = 0; k < 12; k++) {
      const f = (k / 11) - 0.5;
      const a = baseAng + f * 1.72 + (rng() - 0.5) * 0.18;
      const rTip = 0.42 + Math.abs(f) * 0.22 + (rng() - 0.5) * 0.10;
      const tip: Vec3 = [Math.cos(a) * rTip, 0.26 + Math.sin(a) * rTip * 0.42, -0.56 + (rng() - 0.5) * 0.24];
      const mAng = a + (rng() - 0.5) * 0.72;
      const mR = 0.88 + rng() * 0.68;
      const base: Vec3 = [
        Math.cos(mAng) * mR,
        -0.78 + Math.sin(mAng) * 0.28 + (rng() - 0.5) * 0.24,
        0.18 + (rng() - 0.5) * 1.25,
      ];
      const mid1 = mix3(tip, base, 0.30);
      mid1[0] += (rng() - 0.5) * 0.18;
      mid1[1] += (rng() - 0.5) * 0.14;
      const mid2 = mix3(tip, base, 0.68);
      mid2[0] += (rng() - 0.5) * 0.20;
      mid2[1] -= 0.06;
      const segs = 14;
      const pts: Vec3[] = [];
      const radii: number[] = [];
      let dist = 0.10;
      for (let s = 0; s <= segs; s++) {
        const t = s / segs;
        const pt = catmullRom([tip, mid1, mid2, base], t);
        if (s > 0) dist += len3(sub3(pt, pts[s - 1]));
        pts.push(pt);
        // Very fine taut cords near cusps widening slightly at muscular papillary insertion
        radii.push(0.0055 + 0.0095 * Math.pow(t, 1.55) + 0.003 * Math.pow(1 - t, 3));
      }
      branches.push({
        pts, radii, distStart: 0.10, distEnd: dist,
        band: 0.20 + ((v * 12 + k) / 36) * 0.68,
        mode: 1, gen: 0, seed: rng(),
      });
    }
  }
  // Sweeping dark fleshy wall arches & creeping endocardial veins across the lens periphery
  for (let i = 0; i < 20; i++) {
    const a = (i / 20) * Math.PI * 2 + (rng() - 0.5) * 0.24;
    const z0 = 1.05 + rng() * 0.90;
    const origin: Vec3 = [Math.cos(a) * 1.15, Math.sin(a) * 0.86, z0];
    const dir = norm3([-Math.cos(a) * 0.28 + (rng() - 0.5) * 0.36, -Math.sin(a) * 0.24 + (rng() - 0.5) * 0.36, -1.0]);
    growRoot(origin, dir, 1.95 + rng() * 0.8, 0.018 + rng() * 0.014, 0.003, 0.2 + rng() * 0.3, 1, 2, (i / 20 + rng() * 0.1) % 1, 1, 0.58, 0.0, 0.36);
  }

  // ── MODE 2: Asymmetric tangled root web suspending 12 small hearts ───────
  // Two thick gnarly overhead root trunks sweeping far off-screen past both frame edges!
  const spineL: Vec3[] = [[-5.4, 2.35, -0.5], [-2.8, 1.68, -0.1], [-1.3, 1.18, -0.35], [-0.1, 1.34, -0.55], [1.4, 1.72, -0.70], [4.8, 2.45, -0.3]];
  const spineR: Vec3[] = [[5.5, 1.92, 0.2], [2.8, 1.32, -0.1], [1.2, 0.96, -0.22], [-0.2, 1.24, 0.25], [-1.7, 1.58, -0.55], [-5.2, 2.15, -0.9]];
  for (const [si, sp] of [spineL, spineR].entries()) {
    const pts: Vec3[] = [];
    const radii: number[] = [];
    let d = 0.02;
    for (let s = 0; s <= 32; s++) {
      const t = s / 32;
      const pt = catmullRom(sp, t);
      if (s > 0) d += len3(sub3(pt, pts[s - 1]));
      pts.push(pt);
      radii.push(0.082 - 0.030 * Math.sin(t * Math.PI));
    }
    branches.push({ pts, radii, distStart: 0.02, distEnd: d, band: si === 0 ? 0.08 : 0.72, mode: 2, gen: 0, seed: rng() });
  }

  for (let i = 0; i < minis.length; i++) {
    const m = minis[i];
    const sp = i % 2 === 0 ? spineL : spineR;
    const anchor = catmullRom(sp, 0.24 + (i / minis.length) * 0.54);
    const heartTop: Vec3 = [m.p[0], m.p[1] + m.scale * 0.68, m.p[2]];
    const c1 = mix3(anchor, heartTop, 0.36);
    c1[0] += (rng() - 0.5) * 0.42;
    c1[2] += (rng() - 0.5) * 0.34;
    const c2 = mix3(anchor, heartTop, 0.72);
    c2[0] += (rng() - 0.5) * 0.32;
    const segs = 16;
    const pts: Vec3[] = [];
    const radii: number[] = [];
    let dist = 0.08;
    for (let s = 0; s <= segs; s++) {
      const t = s / segs;
      const pt = catmullRom([anchor, c1, c2, heartTop], t);
      if (s > 0) dist += len3(sub3(pt, pts[s - 1]));
      pts.push(pt);
      radii.push(0.040 * (1 - t * 0.38) + 0.016 * Math.pow(t, 4));
    }
    branches.push({ pts, radii, distStart: 0.08, distEnd: dist, band: m.band, mode: 2, gen: 0, seed: rng() });

    // Hanging dark root tendrils beneath each miniature heart
    growRoot(
      [m.p[0], m.p[1] - m.scale * 0.68, m.p[2]],
      [(rng() - 0.5) * 0.42, -1, (rng() - 0.5) * 0.38],
      0.65 + rng() * 0.85, 0.022 * (m.scale / 0.34), 0.0028, dist + 0.12, 1, 2,
      (m.band + 0.06) % 1, 2, 0.68, -0.34, 0.45,
    );

    // Cross-web cords connecting nearby hearts asymmetrically
    for (const off of [1, 4]) {
      const nb = minis[(i + off) % minis.length];
      const a0: Vec3 = [m.p[0], m.p[1] + m.scale * 0.22, m.p[2]];
      const a1: Vec3 = [nb.p[0], nb.p[1] + nb.scale * 0.18, nb.p[2]];
      const sag = 0.18 + len3(sub3(a1, a0)) * 0.26;
      const mid = mix3(a0, a1, 0.5);
      mid[1] -= sag;
      mid[2] += (rng() - 0.5) * 0.28;
      const q1 = mix3(a0, mid, 0.55); q1[1] -= sag * 0.16;
      const q2 = mix3(mid, a1, 0.45); q2[1] -= sag * 0.16;
      const sPts: Vec3[] = [];
      const sRad: number[] = [];
      let sd = 0.18;
      for (let s = 0; s <= 14; s++) {
        const t = s / 14;
        const pt = catmullRom([a0, q1, q2, a1], t);
        if (s > 0) sd += len3(sub3(pt, sPts[s - 1]));
        sPts.push(pt);
        sRad.push(0.015 + 0.009 * Math.abs(t - 0.5) * 2);
      }
      branches.push({ pts: sPts, radii: sRad, distStart: 0.18, distEnd: sd, band: (m.band + nb.band) * 0.5, mode: 2, gen: 1, seed: rng() });
    }
  }

  // ── MODE 3: Overgrown vessels gripping the heart & screen edges ──────────
  for (let i = 0; i < 20; i++) {
    const startAng = (i / 20) * Math.PI * 2;
    const dirSign = i % 2 === 0 ? 1 : -1;
    const ctrl: Vec3[] = [];
    for (let k = 0; k <= 6; k++) {
      const f = k / 6;
      const ang = startAng + f * dirSign * (1.85 + (i % 3) * 0.45);
      const y = -0.88 + f * 1.65 + Math.sin(f * Math.PI * 2 + i) * 0.14;
      const waist = 0.72 - 0.14 * Math.pow(y, 2);
      const r = waist + 0.05 + (f * 0.16);
      ctrl.push([Math.cos(ang) * r, y, Math.sin(ang) * r * 0.90]);
    }
    const segs = 22;
    const pts: Vec3[] = [];
    const radii: number[] = [];
    let d = 0.08 + rng() * 0.12;
    for (let s = 0; s <= segs; s++) {
      const t = s / segs;
      const pt = catmullRom(ctrl, t);
      if (s > 0) d += len3(sub3(pt, pts[s - 1]));
      pts.push(pt);
      radii.push((0.036 + 0.026 * Math.sin(t * Math.PI)) * (0.75 + 0.5 * rng()));
    }
    branches.push({ pts, radii, distStart: 0.08, distEnd: d, band: (i / 20), mode: 3, gen: 0, seed: rng() });
    const sp = 6 + (i % 9);
    const org = pts[sp];
    const outward = norm3([org[0], org[1] * 0.65, org[2] + 0.35]);
    growRoot(org, outward, 1.6 + rng() * 0.65, radii[sp] * 0.78, 0.010, d * 0.5, 1, 2, (i / 20 + 0.12) % 1, 3, 0.58, 0.0, 0.38);
  }
  // Huge wet foreground roots clawing onto all four edges of the screen!
  const edgeClaws: Array<{ o: Vec3; d: Vec3; r: number; band: number }> = [
    { o: [-1.78, 0.94, 1.38], d: [0.85, -0.34, -0.45], r: 0.095, band: 0.06 },
    { o: [-1.85, -0.46, 1.40], d: [0.88, 0.30, -0.40], r: 0.088, band: 0.18 },
    { o: [-1.14, -1.20, 1.38], d: [0.42, 0.85, -0.32], r: 0.092, band: 0.32 },
    { o: [1.80, 0.82, 1.36], d: [-0.84, -0.32, -0.44], r: 0.094, band: 0.48 },
    { o: [1.86, -0.58, 1.40], d: [-0.86, 0.32, -0.38], r: 0.086, band: 0.64 },
    { o: [1.06, 1.20, 1.38], d: [-0.36, -0.86, -0.35], r: 0.084, band: 0.78 },
    { o: [-0.62, 1.22, 1.42], d: [0.24, -0.88, -0.40], r: 0.080, band: 0.88 },
    { o: [0.58, -1.20, 1.40], d: [-0.20, 0.88, -0.42], r: 0.082, band: 0.94 },
  ];
  for (const ec of edgeClaws) {
    growRoot(ec.o, ec.d, 1.68, ec.r, 0.018, 0.45, 0, 2, ec.band, 3, 0.54, 0.0, 0.44);
  }

  // Sort branches so thicker primary trunks draw before fine capillary tips
  branches.sort((a, b) => a.gen - b.gen);

  let vertCount = 0;
  let idxCount = 0;
  for (const b of branches) {
    vertCount += b.pts.length * 2;
    idxCount += (b.pts.length - 1) * 6;
  }

  const aPos = new Float32Array(vertCount * 3);
  const aPrev = new Float32Array(vertCount * 3);
  const aNext = new Float32Array(vertCount * 3);
  const aMeta = new Float32Array(vertCount * 4);
  const aInfo = new Float32Array(vertCount * 4);
  const indices = new Uint32Array(idxCount);

  let vi = 0;
  let ii = 0;
  for (const b of branches) {
    const baseV = vi;
    const n = b.pts.length;
    for (let s = 0; s < n; s++) {
      const t = s / Math.max(1, n - 1);
      const p = b.pts[s];
      const pPrev = s > 0 ? b.pts[s - 1] : add3(b.pts[0], sub3(b.pts[0], b.pts[1]));
      const pNext = s + 1 < n ? b.pts[s + 1] : add3(b.pts[n - 1], sub3(b.pts[n - 1], b.pts[n - 2]));
      const dist = mixVal(b.distStart, b.distEnd, t);

      for (let side = -1; side <= 1; side += 2) {
        aPos[vi * 3] = p[0]; aPos[vi * 3 + 1] = p[1]; aPos[vi * 3 + 2] = p[2];
        aPrev[vi * 3] = pPrev[0]; aPrev[vi * 3 + 1] = pPrev[1]; aPrev[vi * 3 + 2] = pPrev[2];
        aNext[vi * 3] = pNext[0]; aNext[vi * 3 + 1] = pNext[1]; aNext[vi * 3 + 2] = pNext[2];
        aMeta[vi * 4] = side; aMeta[vi * 4 + 1] = b.radii[s]; aMeta[vi * 4 + 2] = dist; aMeta[vi * 4 + 3] = b.band;
        aInfo[vi * 4] = t; aInfo[vi * 4 + 1] = b.mode; aInfo[vi * 4 + 2] = b.gen; aInfo[vi * 4 + 3] = b.seed;
        vi++;
      }
      if (s < n - 1) {
        const a = baseV + s * 2;
        indices[ii++] = a; indices[ii++] = a + 1; indices[ii++] = a + 2;
        indices[ii++] = a + 1; indices[ii++] = a + 3; indices[ii++] = a + 2;
      }
    }
  }

  return { aPos, aPrev, aNext, aMeta, aInfo, indices, idxCount };
}

// ── Single lean raymarched SDF shader (compiles fast & runs < 2 ms @ 1080p) ─
const HEART_FRAG = `#version 300 es
precision highp float;
in vec2 uv; out vec4 color;
${COMMON}${WALK}
uniform vec3 camPos, camTarget, keyDir, rimDir;
uniform float camFov, beatV, beatA, beatWave, flutter, tear, valveOpen, blackout, heartScale;
uniform highp int mode;
uniform vec4 miniPos[${MINI_COUNT}];
uniform vec4 miniInfo[${MINI_COUNT}];

float smin(float a, float b, float k) {
  float h = max(k - abs(a - b), 0.0) / k;
  return min(a, b) - h * h * k * 0.25;
}
float ellip(vec3 p, vec3 r) {
  float k0 = length(p / r);
  return k0 * (k0 - 1.0) / max(length(p / (r * r)), 1e-4);
}
float cap(vec3 p, vec3 a, vec3 b, float ra, float rb) {
  vec3 pa = p - a, ba = b - a;
  float h = clamp(dot(pa, ba) / dot(ba, ba), 0.0, 1.0);
  return length(pa - ba * h) - mix(ra, rb, h);
}
float stump(vec3 p, vec3 a, vec3 b, float rO, float rI) {
  vec3 ba = b - a;
  float l = length(ba);
  float h = dot(p - a, ba) / (l * l);
  float rad = length((p - a) - ba * clamp(h, 0.0, 1.0));
  float jag = 0.035 * sin(p.x * 34.0 + p.z * 29.0) * smoothstep(0.65, 1.0, h);
  float solid = max(rad - rO, (abs(h - 0.5) - 0.5 - jag) * l);
  return max(solid, -max(-(rad - rI), -(h - 0.12) * l));
}

// Something small, pale & fragile curled tightly inside — ONE cohesive hunched body
float curledThing(vec3 p) {
  p -= vec3(0.01, -0.10, -0.02);
  p.xz = turn(0.45 + sin(time * 0.45) * 0.08) * p.xz;
  p.xy = turn(0.18) * p.xy;
  p /= 1.0 + 0.04 * sin(time * 1.4) + 0.045 * beatV;
  // Curved thick spine + hunched shoulders + neck smoothly connected into bowed head
  float torso = cap(p, vec3(-0.08, -0.12, -0.04), vec3(-0.04, 0.05, -0.02), 0.082, 0.072);
  float neck = cap(p, vec3(-0.04, 0.05, -0.02), vec3(0.04, 0.14, 0.04), 0.056, 0.048);
  float head = ellip(p - vec3(0.07, 0.16, 0.07), vec3(0.082, 0.094, 0.086));
  // Folded knees tucked tightly into belly & thin arms clasping shins
  float thigh = cap(p, vec3(-0.04, -0.12, 0.00), vec3(0.09, -0.05, 0.09), 0.048, 0.038);
  float shin = cap(p, vec3(0.09, -0.05, 0.09), vec3(0.01, -0.18, 0.03), 0.036, 0.022);
  float arm = cap(p, vec3(0.00, 0.06, 0.02), vec3(0.09, -0.01, 0.09), 0.028, 0.020);
  float body = smin(smin(torso, neck, 0.055), head, 0.052);
  body = smin(body, smin(thigh, shin, 0.034), 0.040);
  return smin(body, arm, 0.030);
}

// Three broad organic draped wet meat valve curtains slamming open & shut
float valvesSDF(vec3 p, float openAmt) {
  float d = 99.0;
  float sweep = mix(0.11, 0.27, openAmt);
  float dropY = mix(0.24, 0.14, openAmt);
  for (int i = ZERO; i < 3; i++) {
    float a = float(i) * 2.094395 + 0.52;
    vec2 dir = vec2(cos(a), sin(a));
    vec2 side = vec2(-dir.y, dir.x);
    vec3 lp = p - vec3(dir.x * sweep, dropY, -0.04 + dir.y * sweep);
    float across = dot(lp.xz, side);
    float rad = dot(lp.xz, dir) - (0.04 * sin(across * 16.0 + float(i)) + (0.35 - lp.y) * 0.18 * (1.0 - openAmt));
    vec3 q = vec3(across, lp.y + across * across * 0.9, rad);
    float cusp = ellip(q, vec3(0.22, 0.19, 0.034));
    d = smin(d, cusp, 0.045);
  }
  return d;
}

float smax(float a, float b, float k) { return -smin(-a, -b, k); }

vec2 hitInfo; // x = mat, y = extra (fatWeight or cluster band)

float map(vec3 pIn) {
  if (mode == 1) {
    float sq = 1.0 - beatV * 0.10 - flutter * 0.016 * sin(pIn.z * 16.0 + time * 34.0);
    vec3 q = pIn; q.xy *= 1.0 / sq; q.xy = turn(pIn.z * 0.14 + beatV * 0.08) * q.xy;
    float wall = -ellip(q - vec3(0.0, 0.08, 0.25), vec3(1.56, 1.26, 2.48));
    wall += sin(q.x * 5.8 + q.z * 2.4) * sin(q.y * 5.2 - q.z * 2.2) * 0.12 + sin(q.x * 13.0 - q.y * 9.0) * 0.05;
    float crag = sin(q.x * 20.0 + q.z * 15.0) * sin(q.y * 17.0) * 0.04;
    wall = smin(wall, min(min(
      ellip(q - vec3(-0.84, -0.68, 0.32), vec3(0.32, 0.44, 0.36)) + crag,
      ellip(q - vec3(0.88, -0.64, 0.24), vec3(0.34, 0.40, 0.36)) - crag),
      ellip(q - vec3(-0.10, -0.86, -0.18), vec3(0.40, 0.36, 0.38)) + crag), 0.24);
    float d = wall * sq; hitInfo = vec2(3.0, 0.0);
    float vd = valvesSDF((pIn - vec3(0.0, 0.20, -0.58)) * 0.46, valveOpen) / 0.46;
    if (vd < d) { d = vd; hitInfo = vec2(4.0, 0.0); }
    float cd = curledThing((pIn - vec3(0.0, -0.14, -1.16)) * 0.56) / 0.56;
    if (cd < d) { d = cd; hitInfo = vec2(5.0, 0.0); }
    return d;
  }

  if (mode == 2) {
    float best = 99.0; float bestBand = 0.0;
    for (int i = ZERO; i < ${MINI_COUNT}; i++) {
      vec4 mp = miniPos[i]; vec3 off = pIn - mp.xyz;
      float br = length(off) - mp.w * 1.12;
      if (br > best + 0.05) continue;
      vec4 mi = miniInfo[i];
      off.xz = turn(mi.x + mi.y * 0.26) * off.xz * (1.0 - mi.y * 0.14);
      off.xy = turn(-0.32) * off.xy;
      vec3 lp = off / mp.w;
      float cone = mix(1.0, 0.44, smoothstep(0.18, -0.78, lp.y));
      float d = smin(
        ellip((lp - vec3(0.0, -0.10, 0.0)) / vec3(cone, 1.0, cone * 0.92), vec3(0.56, 0.70, 0.48)) * min(cone, 0.9),
        ellip(lp - vec3(0.0, 0.38, -0.02), vec3(0.48, 0.26, 0.30)), 0.16);
      d = smin(d, cap(lp, vec3(-0.02, 0.44, -0.02), vec3(0.08, 0.86, -0.08), 0.14, 0.11), 0.08) * mp.w;
      if (d < best) { best = d; bestBand = mi.z; }
    }
    hitInfo = vec2(0.0, bestBand);
    return best;
  }

  // Main colossal sculpted wet human heart (Chapters 0 & 3)
  float br = length(pIn - vec3(0.0, 0.06, -0.08)) - 1.42 * heartScale;
  if (br > 0.28) { hitInfo = vec2(0.0, 0.0); return br; }

  vec3 p = pIn / heartScale;
  float h = clamp((p.y + 0.78) / 1.32, 0.0, 1.0);
  float localSq = clamp(beatV * exp(-pow((h - beatWave * 0.85) * 1.4, 2.0) * 1.35 + 0.25), -0.25, 1.35);
  float vMask = smoothstep(0.84, 0.26, h);
  p.xz = turn(localSq * vMask * 0.36 * (1.0 - h)) * p.xz;
  p.xz *= 1.0 - localSq * vMask * 0.14 - beatA * smoothstep(0.45, 0.90, h) * 0.13
        + flutter * sin(p.y * 32.0 + time * 46.0) * 0.008;
  p.y *= 1.0 - localSq * vMask * 0.045;

  vec3 v = p; v.xy = turn(-0.30) * v.xy; v.yz = turn(0.14) * v.yz;
  // Single cohesive muscular ventricular mass tapering to ONE rounded blunt apex (no W-notch!)
  float taper = mix(1.0, 0.42, smoothstep(0.24, -0.78, v.y));
  float lv = ellip((v - vec3(0.04, -0.14, 0.0)) / vec3(taper * 1.02, 1.0, taper * 0.92), vec3(0.50, 0.70, 0.47)) * min(taper * 0.92, 0.94);
  float rv = ellip((v - vec3(-0.18, -0.02, 0.12)) / vec3(mix(1.0, 0.62, smoothstep(0.24, -0.52, v.y)), 1.0, 0.88), vec3(0.42, 0.50, 0.37)) * 0.86;
  float body = smin(lv, rv, 0.24);
  float atria = smin(
    ellip(p - vec3(-0.34, 0.30, -0.04), vec3(0.30, 0.28, 0.28)),
    ellip(p - vec3(0.28, 0.30, -0.12), vec3(0.29, 0.27, 0.27)), 0.20);
  float heart = smin(body, atria, 0.22);

  // Softly curved organic AV & interventricular sulcus grooves (no straight horizontal pinch!)
  float warp = sin(v.x * 7.5 + v.z * 5.8) * 0.075 + cos(v.z * 10.5 - v.y * 7.2) * 0.042;
  float avDist = abs(v.y - 0.26 + warp);
  heart += max(0.0, 0.036 - avDist) * smoothstep(0.84, 0.50, length(v.xz)) * 0.32;
  float sulcDist = abs((v.x - 0.01) + (v.y + 0.10) * 0.24 - sin(v.y * 6.0 + v.z * 3.0) * 0.048);
  heart += max(0.0, 0.052 - sulcDist) * smoothstep(0.08, 0.34, v.z) * smoothstep(0.42, -0.46, v.y) * 0.44;

  // Clumpy irregular epicardial fat pads clinging to grooves & base (NO straight belt!)
  float fatClump = sin(v.x * 13.0 + v.y * 10.0 + warp * 12.0) * cos(v.z * 12.0 - v.y * 9.0 + v.x * 7.0);
  float fatPatch = smoothstep(0.18, -0.01, sulcDist) * smoothstep(0.08, 0.32, v.z) * smoothstep(0.42, -0.48, v.y);
  float avPatch = smoothstep(0.15, -0.01, avDist) * smoothstep(-0.18, 0.24, v.z) * 0.85;
  float fatW = clamp(max(fatPatch, avPatch) * smoothstep(-0.15, 0.65, fatClump + 0.28), 0.0, 1.0);

  // 6 sculpted torn hollow great-vessel stumps (no atan() inside march loop!)
  float stumps = smin(
    cap(p, vec3(-0.02, 0.34, -0.02), vec3(0.08, 0.76, -0.02), 0.15, 0.135),
    stump(p, vec3(0.08, 0.74, -0.02), vec3(-0.24, 0.34, -0.32), 0.132, 0.075), 0.08);
  stumps = min(stumps, min(
    stump(p, vec3(0.04, 0.74, -0.04), vec3(0.06, 0.96, -0.05), 0.062, 0.036),
    stump(p, vec3(-0.10, 0.78, -0.10), vec3(-0.24, 0.95, -0.15), 0.056, 0.032)));
  stumps = smin(stumps, min(
    stump(p, vec3(-0.04, 0.34, 0.12), vec3(0.38, 0.56, 0.02), 0.105, 0.062),
    stump(p, vec3(-0.38, 0.36, -0.05), vec3(-0.46, 0.74, -0.04), 0.122, 0.076)), 0.06);
  stumps = min(stumps, stump(p, vec3(-0.36, -0.04, -0.18), vec3(-0.44, -0.28, -0.26), 0.108, 0.068));

  float d = smin(heart, stumps, 0.085);
  float mat = stumps < heart + 0.02 ? 2.0 : 0.0;
  d -= fatW * 0.018 * step(mat, 1.5);

  if (v.z > 0.16 && v.y < 0.32 && v.y > -0.66 && mat < 1.5) {
    float cx = (v.x - 0.02) + (v.y + 0.12) * 0.26 - sin(v.y * 12.0) * 0.028;
    float cor = length(vec2(cx, heart + 0.004)) - mix(0.020, 0.008, smoothstep(0.28, -0.62, v.y));
    if (cor < d + 0.03) { d = smin(d, cor, 0.016); if (cor < 0.008) mat = 6.0; }
  }

  if (tear > 0.01) {
    float jag = sin(p.y * 19.0 + p.x * 6.0) * 0.042 + sin(p.y * 46.0 + 1.3) * 0.020;
    float openW = (0.04 + 0.31 * tear) * smoothstep(0.49 * tear, 0.04, abs(p.y + 0.05));
    float slit = max(abs(p.x - 0.01 - p.y * 0.14 - jag) - openW,
                     max(abs(p.y + 0.05) - 0.45 * tear, -(p.z - 0.04)));
    // Keep thick curved wet posterior wall SOLID (cavity stops at z = -0.22!)
    float cavity = ellip(p - vec3(0.01, -0.05, 0.08), vec3(0.32 * tear + 0.06, 0.45, 0.29));
    float cutVol = smin(cavity, slit, 0.075);
    float carved = smax(d, -cutVol, 0.036);
    if (carved > d + 0.002) { d = carved; mat = 3.0; fatW = 0.0; }
    float vd = valvesSDF(p - vec3(0.0, -0.02, 0.10), valveOpen);
    if (vd < d) { d = vd; mat = 4.0; fatW = 0.0; }
    float cd = curledThing(p);
    if (cd < d) { d = cd; mat = 5.0; fatW = 0.0; }
  }
  hitInfo = vec2(mat, fatW);
  return d * heartScale;
}

float quickBump(vec3 p, float mat, float fatW) {
  // Organic mottled wet muscle bundles (no uniform corduroy stripes!)
  float n1 = noise(p.xy * 7.5 + p.z * 5.2);
  float n2 = noise(p.yz * 15.0 - p.x * 11.0 + n1 * 2.2);
  float bundle = sin((p.y * 18.0 + p.x * 9.0) + n1 * 6.4) * (0.45 + 0.55 * n2);
  float grain = (n2 - 0.5) * 1.15;
  float fatLob = abs(noise(p.xy * 18.0 + p.z * 14.0) - 0.5) * 2.1 + (n2 - 0.5) * 0.5;
  return mat > 4.5 ? grain * 0.16 : mat > 2.5 && mat < 3.5 ? bundle * 0.25 + grain * 0.85 : mix(bundle * 0.34 + grain * 0.52, fatLob * 0.72, fatW);
}

void main() {
  if (blackout > 0.99) { color = vec4(0.0, 0.0, 0.0, 99.0); return; }
  vec2 aspect = vec2(size.x / size.y, 1.0);
  vec2 sc = (pixel() / size * 2.0 - 1.0 - vec2(rest * 0.16, rest * 0.12)) * aspect * (size.x < size.y ? 1.12 : 1.0);
  vec3 fwd = normalize(camTarget - camPos);
  vec3 right = normalize(cross(fwd, abs(fwd.y) > 0.95 ? vec3(0.0, 0.0, 1.0) : vec3(0.0, 1.0, 0.0)));
  vec3 up = cross(right, fwd);
  vec3 rd = normalize(sc.x * right + sc.y * up + fwd * camFov);

  float t = max(0.05, ahead().x), wide = beam(2.3 / size.y / camFov); bool hit = false;
  float maxT = mode == 2 ? 9.4 : 6.4;
  for (int i = ZERO; i < 48 && t < maxT; i++) {
    float d = map(camPos + rd * t);
    if (d < max(0.0016 * t + 0.0005, wide * t)) {
      if (i == 0 && t > 0.05) { t = 0.05; continue; } // the ray ahead went too far
      hit = true; break;
    }
    t += (d - wide * t) * 0.86;
  }
  if (scout > .5) { color = vec4(t * .995, 0., 0., 1.); return; }
  if (!hit) { color = vec4(0.0, 0.0, 0.0, 99.0); return; }

  vec3 p = camPos + rd * t;
  vec2 hi = hitInfo;
  float e = 0.0024 * t + 0.0008;
  // Which way the surface faces, then how much room there is in front of it, close by and further out.
  vec3 n = vec3(0.0);
  float occ = 1.0, occW = 1.0;
  for (int i = ZERO; i < 6; i++) {
    float reach = i == 4 ? 0.14 : 0.30, d = map(i < 4 ? p + corner(i) * e : p + n * reach);
    if (i < 3) n += corner(i) * d;
    else if (i == 3) n = normalize(n + corner(i) * d);
    else if (i == 4) { occ = clamp(d / reach, 0.10, 1.0); occW = occ; if (mode == 2) break; }
    else occW = clamp(d / reach, 0.14, 1.0);
  }

  float fatW = (hi.x < 0.5 && mode != 2) ? smoothstep(0.24, 0.78, hi.y) : 0.0;
  float b0 = quickBump(p, hi.x, fatW);
  float bX = quickBump(p + right * 0.007, hi.x, fatW);
  float bY = quickBump(p + up * 0.007, hi.x, fatW);
  n = normalize(n - (right * (bX - b0) + up * (bY - b0)) * (hi.x > 4.5 ? 0.5 : 1.15));

  vec3 view = -rd;
  float ndv = max(0.0, dot(n, view));
  occ *= 0.40 + 0.60 * occW;

  vec3 oxblood = hue(0.01 + 0.030 * clamp(b0 * 0.5 + 0.5, 0.0, 1.0)) * vec3(1.0, 0.58, 0.38);
  vec3 fatCol = mix(hue(0.42), hue(0.52), 0.35) * vec3(0.92, 0.72, 0.44);
  vec3 valveCol = mix(hue(0.05), hue(0.42), 0.25) * 0.22;
  vec3 embryoCol = mix(hue(0.14), hue(0.44), 0.36) * 0.28;
  vec3 baseCol = mix(oxblood * 0.20, fatCol * 0.24, fatW);
  float rough = mix(48.0, 28.0, fatW), sssStr = mix(0.22, 0.30, fatW), specStr = mix(0.85, 0.90, fatW);

  if (hi.x > 1.5 && hi.x < 2.5) { baseCol = mix(hue(0.02), hue(0.92), 0.20) * 0.20; rough = 58.0; specStr = 0.95; }
  else if (hi.x > 2.5 && hi.x < 3.5) { baseCol = hue(0.01) * 0.095; rough = 46.0; sssStr = 0.24; specStr = 0.42; }
  else if (hi.x > 3.5 && hi.x < 4.5) { baseCol = valveCol; rough = 62.0; sssStr = 0.45; specStr = 0.72; }
  else if (hi.x > 4.5 && hi.x < 5.5) { baseCol = embryoCol; rough = 32.0; sssStr = 0.55; specStr = 0.48; }
  else if (hi.x > 5.5) { baseCol = mix(hue(0.90), hue(0.03), 0.55) * 0.22; rough = 78.0; specStr = 1.25; }

  float miniGlow = 0.0;
  if (mode == 2) {
    vec2 mh = heard(hi.y, 0.04);
    baseCol = mix(oxblood * 0.20, hue(hi.y) * 0.30, 0.38);
    miniGlow = mh.y * mh.y * 0.44;
  }

  // Stronger chiaroscuro: half the enormous heart drops deep into pitch black!
  float dKey = pow(max(0.0, dot(n, keyDir)), 1.35);
  vec3 hKey = normalize(keyDir + view);
  vec3 hRim = normalize(rimDir + view);
  float specKey = pow(max(0.0, dot(n, hKey)), rough);
  float specCoat = pow(max(0.0, dot(n, hKey)), 240.0) * 1.75;
  float fres = pow(1.0 - ndv, 5.2);
  float sss = pow(clamp(dot(view, -keyDir + n * 0.55), 0.0, 1.0), 3.0) * sssStr;

  vec3 sum = baseCol * (0.010 + dKey * 1.02) * occ;
  sum += hue(0.02) * sss * (0.35 + 0.65 * occW);
  sum += mix(hue(0.42), vec3(1.0), 0.56) * (specKey * 0.32 + specCoat) * specStr * occ;
  sum += mix(hue(0.86), vec3(0.88), 0.16) * (max(0.0, dot(n, rimDir)) * 0.08 + fres * 0.18 + pow(max(0.0, dot(n, hRim)), rough * 0.9) * (mode == 1 ? 0.14 : 0.28)) * occ;
  if (mode == 1) sum *= 0.72;

  if (hi.x < 0.5 || hi.x > 5.5) {
    float age = clamp((0.6 - p.y) * 0.65, 0.0, 2.0);
    vec2 vh = heard(hi.x > 5.5 ? 0.10 : clamp(abs(atan(p.x, p.z)) / 3.1416, 0.05, 0.95), age);
    float veinLine = smoothstep(0.07, 0.0, abs(noise(p.xy * 5.2 + p.z * 4.5) - 0.5));
    sum += mix(hue(0.88), hue(0.02), 0.52) * veinLine * (0.04 + vh.y * vh.y * 0.55) * (1.0 - fatW * 0.65) * occ;
  }

  if (tear > 0.05 || mode == 1) {
    vec3 coreAt = mode == 1 ? vec3(0.0, -0.08, -1.14) : vec3(0.02, -0.10, -0.08);
    float dCore = length(p - coreAt);
    float innerVis = mode == 1 ? 1.0 : tear * smoothstep(0.85, 0.18, dCore);
    if (hi.x > 4.5 && hi.x < 5.5) sum += embryoCol * (0.7 + fres * 1.6) * innerVis * 0.6;
    else sum += hue(0.04) * (0.26 / (0.34 + dCore * dCore * 3.0)) * innerVis * occ * 0.7;
  }
  sum += hue(hi.y) * miniGlow * (0.20 + 0.80 * fres);
  sum *= mode == 1 ? smoothstep(4.9, 1.3, t) : mode == 2 ? smoothstep(8.2, 2.5, t) : smoothstep(5.8, 1.9, t);
  color = vec4(max(sum * (1.0 - blackout) * 1.35, vec3(0.0)), t);
}`;

// ── Simple blit shader to copy heartTarget.rgb to canvas ─────────────────────
const BLIT_FRAG = `#version 300 es
precision highp float;
in vec2 uv;
out vec4 color;
uniform sampler2D src;
void main() {
  color = vec4(texture(src, uv).rgb, 1.0);
}`;

// ── Drawn 3D curved vessel tubes with wet shading & heard(band, age) blood ───
const TUBE_VERT = `#version 300 es
precision highp float;
${COMMON}
layout(location = 0) in vec3 aPos;
layout(location = 1) in vec3 aPrev;
layout(location = 2) in vec3 aNext;
layout(location = 3) in vec4 aMeta; // side, radius, dist, band
layout(location = 4) in vec4 aInfo; // tAlong, mode, gen, seed

uniform vec3 camPos, camTarget;
uniform float camFov, beatV, flutter, heartScale, edgeGrip;
uniform highp int mode;

out float vSide;
out float vBlur;
out float vDist;
out float vBand;
out float vT;
out float vGen;
out float vSeed;
out float vDepth;
out float vKeep;
out float vAlpha;
out float vEdge;

vec3 deformPt(vec3 p, float dist, float m, float seed) {
  if (m > 2.5) {
    float sq = 1.0 - beatV * 0.08;
    p.xy *= sq;
    p.xy = turn(beatV * 0.04 * (seed - 0.5)) * p.xy;
    p.x += sin(travel * 0.25 + p.y * 2.2 + seed * 11.0) * 0.03;
    return p;
  }
  if (m > 0.5 && m < 1.5) {
    float tighten = 1.0 - beatV * 0.06;
    p.xy *= tighten;
    p.x += flutter * sin(time * 42.0 + seed * 29.0 + p.z * 14.0) * 0.012;
    return p;
  }
  if (m > 1.5 && m < 2.5) {
    p.x += sin(travel * 0.22 + p.y * 1.4 + seed * 9.0) * 0.04;
    p.z += cos(travel * 0.19 + p.x * 1.2 + seed * 7.0) * 0.03;
    return p;
  }
  float nearHeart = exp(-dist * dist * 1.9);
  p *= mix(1.0, heartScale, nearHeart);
  p.xz = turn(beatV * nearHeart * 0.12 * smoothstep(0.6, -0.4, p.y)) * p.xz;
  float sway = (0.018 + 0.055 * dist) * (1.0 - tension * 0.45);
  p.x += sin(travel * 0.26 + p.y * 1.5 + seed * 8.0) * sway;
  p.y += cos(travel * 0.21 + p.x * 1.4 + seed * 5.0) * sway * 0.65;
  return p;
}

void main() {
  float m = aInfo.y;
  bool visible = (mode == 0 && m < 0.5)
              || (mode == 1 && m > 0.5 && m < 1.5)
              || (mode == 2 && m > 1.5 && m < 2.5)
              || (mode == 3 && (m < 0.5 || m > 2.5));
  if (!visible) { gl_Position = vec4(2.0, 2.0, 0.0, 1.0); return; }

  float side = aMeta.x;
  float baseR = aMeta.y;
  float dist = aMeta.z;
  float band = aMeta.w;
  float tAlong = aInfo.x;
  float gen = aInfo.z;
  float seed = aInfo.w;

  float age = clamp(dist * 0.92, 0.0, 3.8);
  vec2 h = heard(band, age);
  float bulge = 1.0 + h.y * 0.55 + beatV * exp(-dist * 1.4) * 0.22;

  vec3 w0 = deformPt(aPos, dist, m, seed);
  vec3 wP = deformPt(aPrev, dist, m, seed);
  vec3 wN = deformPt(aNext, dist, m, seed);

  vec3 fwd = normalize(camTarget - camPos);
  vec3 wUp = abs(fwd.y) > 0.95 ? vec3(0.0, 0.0, 1.0) : vec3(0.0, 1.0, 0.0);
  vec3 right = normalize(cross(fwd, wUp));
  vec3 up = cross(right, fwd);

  vec3 r0 = w0 - camPos, rP = wP - camPos, rN = wN - camPos;
  vec3 v0 = vec3(dot(r0, right), dot(r0, up), dot(r0, fwd));
  vec3 vP = vec3(dot(rP, right), dot(rP, up), dot(rP, fwd));
  vec3 vN = vec3(dot(rN, right), dot(rN, up), dot(rN, fwd));

  if (v0.z < 0.16) { gl_Position = vec4(2.0, 2.0, 0.0, 1.0); return; }
  float z = v0.z;
  vec2 aspect = vec2(size.x / size.y, 1.0);
  float tallScale = size.x < size.y ? 1.12 : 1.0;
  vec2 restOff = vec2(rest * 0.16, rest * 0.12);

  vec2 s0 = v0.xy * camFov / (z * tallScale) + restOff;
  vec2 sP = vP.xy * camFov / (max(0.16, vP.z) * tallScale) + restOff;
  vec2 sN = vN.xy * camFov / (max(0.16, vN.z) * tallScale) + restOff;
  vec2 tan2 = normalize(sN - sP + vec2(1e-5));
  vec2 nrm2 = vec2(-tan2.y, tan2.x);

  float focus = mode == 2 ? 3.5 : mode == 1 ? 1.65 : mode == 3 ? 2.10 : 2.45;
  float coc = abs(z - focus) * 0.42;
  float blur = clamp(coc / (0.28 + 0.06 * z), 0.0, 1.0);

  float minR = max(unit, 0.6) * 0.0028;
  float coreR = max(minR, baseR * bulge * camFov / (z * tallScale) * (m > 2.5 ? 1.15 : 1.0));
  float padBlur = min(m > 2.5 ? 0.030 : 0.048, coc * (m > 2.5 ? 0.013 : 0.020));
  float drawR = coreR + padBlur;

  vec2 p = s0 + nrm2 * side * drawR;
  gl_Position = vec4(p.x / aspect.x, p.y, 0.0, 1.0);

  vSide = side;
  vBlur = blur;
  vDist = dist;
  vBand = band;
  vT = tAlong;
  vGen = gen;
  vSeed = seed;
  vDepth = z;
  vKeep = clamp(coreR / max(drawR, 1e-6), 0.16, 1.0);
  vAlpha = smoothstep(0.16, 0.48, z);
  vEdge = m > 2.5 ? 1.0 : 0.0;
}`;

const TUBE_FRAG = `#version 300 es
precision highp float;
${COMMON}
uniform sampler2D heartTex;
uniform float blackout, beatV;
uniform highp int mode;

in float vSide;
in float vBlur;
in float vDist;
in float vBand;
in float vT;
in float vGen;
in float vSeed;
in float vDepth;
in float vKeep;
in float vAlpha;
in float vEdge;
out vec4 color;

void main() {
  if (blackout > 0.99) discard;

  ivec2 px = ivec2(gl_FragCoord.xy);
  float sceneD = texelFetch(heartTex, px, 0).a;
  if (vDepth > sceneD + 0.05) discard;
  float behind = 1.0 - smoothstep(-0.03, 0.05, vDepth - sceneD); // it sinks into the muscle

  float x = abs(vSide);
  float nz = sqrt(max(0.0, 1.0 - x * x));
  float edge = smoothstep(1.0, 0.62 - vBlur * 0.35, x);
  if (edge <= 0.002) discard;

  // Travelling blood light: each vessel is a pitch, age grows along it!
  float age = clamp(vDist * 0.92 + x * 0.04, 0.0, 3.85);
  vec2 h = heard(vBand, age);
  float played = clamp(h.y * 1.35, 0.0, 1.65);
  float pulseWave = played * played * 0.85 + h.x * h.x * 0.12;

  float flow = 0.72 + 0.28 * sin(vDist * 26.0 - travel * 5.2 + vSeed * 21.0);

  float tipFade = mode == 1 ? smoothstep(0.0, 0.08, vT) * smoothstep(1.0, 0.90, vT)
                : mode == 2 ? 1.0
                : smoothstep(1.0, 0.32, vT) * (vGen < 0.5 ? smoothstep(0.0, 0.14, vT) : smoothstep(0.0, 0.03, vT));
  float farFade = smoothstep(mode == 2 ? 8.2 : 5.8, 1.6, vDepth);

  float isTendon = (mode == 1 && vGen < 0.5) ? 1.0 : 0.0;
  vec3 skinCol = isTendon > 0.5
    ? mix(hue(0.06), vec3(0.84, 0.76, 0.72), 0.42) * (0.05 + 0.12 * nz)
    : mix(hue(0.02), hue(0.90), 0.22) * (0.025 + 0.075 * nz);

  float spec = pow(max(0.0, 1.0 - abs(vSide - 0.36) * 3.2), 10.0) * (1.0 - vBlur * 0.72);
  float rim = pow(1.0 - nz, 3.2) * (0.06 + 0.12 * isTendon);

  float bloodMask = exp(-x * x * mix(4.8, 2.2, vBlur));
  vec3 bloodCol = hue(clamp(vBand + played * 0.05, 0.0, 1.0));
  vec3 lit = skinCol
           + mix(hue(0.44), vec3(1.0), 0.55) * spec * (0.34 + 0.28 * isTendon + vEdge * 0.22)
           + hue(0.88) * rim * (0.18 + 0.18 * isTendon) * (0.28 + 0.22 * level) * (1.0 - vEdge * 0.45)
           + bloodCol * bloodMask * (0.022 + pulseWave * 0.85 * flow) * (isTendon > 0.5 ? 0.14 : (vEdge > 0.5 ? 0.52 : 0.74));

  float alpha = behind * edge * vKeep * vAlpha * tipFade * farFade * (isTendon > 0.5 ? 0.88 : 0.88) * (1.0 - blackout);
  color = vec4(lit * alpha * (1.0 - blackout), alpha);
}`;

// ── Scene controller ─────────────────────────────────────────────────────────
export default function create({ gl, make, walk, full, solid, canvas, frame }: Kit): Scene {
  const minis = buildMiniHearts();
  const geo = buildVessels(minis);

  const heartProg = make(null, HEART_FRAG);
  const blitProg = make(null, BLIT_FRAG);
  const tubeProg = make(TUBE_VERT, TUBE_FRAG);

  const bufs: WebGLBuffer[] = [];
  const upload = (loc: number, data: Float32Array, comps: number) => {
    const b = gl.createBuffer()!;
    bufs.push(b);
    gl.bindBuffer(gl.ARRAY_BUFFER, b);
    gl.bufferData(gl.ARRAY_BUFFER, data, gl.STATIC_DRAW);
    gl.enableVertexAttribArray(loc);
    gl.vertexAttribPointer(loc, comps, gl.FLOAT, false, 0, 0);
  };

  const tubeVao = gl.createVertexArray()!;
  gl.bindVertexArray(tubeVao);
  upload(0, geo.aPos, 3);
  upload(1, geo.aPrev, 3);
  upload(2, geo.aNext, 3);
  upload(3, geo.aMeta, 4);
  upload(4, geo.aInfo, 4);
  const idxBuf = gl.createBuffer()!;
  bufs.push(idxBuf);
  gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, idxBuf);
  gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, geo.indices, gl.STATIC_DRAW);
  gl.bindVertexArray(null);

  let rtW = 0;
  let rtH = 0;
  let heartTarget = { fbo: null as WebGLFramebuffer | null, texture: null as WebGLTexture | null, width: 0, height: 0, bind() {}, dispose() {} };

  const miniPosArr = new Float32Array(MINI_COUNT * 4);
  const miniInfoArr = new Float32Array(MINI_COUNT * 4);
  const miniBeats = new Float32Array(MINI_COUNT);
  const miniVel = new Float32Array(MINI_COUNT);

  for (let i = 0; i < MINI_COUNT; i++) {
    miniPosArr[i * 4] = minis[i].p[0];
    miniPosArr[i * 4 + 1] = minis[i].p[1];
    miniPosArr[i * 4 + 2] = minis[i].p[2];
    miniPosArr[i * 4 + 3] = minis[i].scale;
    miniInfoArr[i * 4] = minis[i].yaw;
    miniInfoArr[i * 4 + 2] = minis[i].band;
    miniInfoArr[i * 4 + 3] = minis[i].phase;
  }

  // Cardiac & story state
  let beatClock = 99;
  let prevBeat = -1;
  let lastDrop = 0;
  let dropClock = 99;
  let viewMode = -1;
  let lastChapter = -1;
  let tear = 0;             // stays open until next chapter!
  let beatV = 0;
  let beatA = 0;
  let idleClock = 0;
  let fastClock = 0;
  let camPos: Vec3 = [0.22, 0.14, 2.52];
  let camTarget: Vec3 = [0.0, 0.02, -0.06];

  // Exact muscle twitch curve: ~120 ms sharp squeeze upwards, slow relaxation with damped wobble
  const twitch = (age: number, amp: number, shallow = 1.0) => {
    if (age < 0 || age > 1.4) return 0;
    if (age < 0.12) {
      const k = age / 0.12;
      return amp * shallow * Math.sin(k * Math.PI * 0.5);
    }
    const r = age - 0.12;
    return amp * shallow * Math.exp(-r * 4.4) * (0.86 + 0.14 * Math.cos(r * 22.0));
  };

  return {
    draw() {
      const { dt, time, travel, kick, tension, drop, rest, energy, width, height } = frame;
      if (viewMode < 0) {
        viewMode = ((frame.chapters % 4) + 4) % 4;
        lastChapter = frame.chapters;
      }

      if (width !== rtW || height !== rtH) {
        heartTarget.dispose();
        rtW = width;
        rtH = height;
        const tex = gl.createTexture()!;
        gl.bindTexture(gl.TEXTURE_2D, tex);
        const canFloat = Boolean(gl.getExtension('EXT_color_buffer_float') || gl.getExtension('EXT_color_buffer_half_float'));
        gl.texImage2D(gl.TEXTURE_2D, 0, canFloat ? gl.RGBA16F : gl.RGBA8, width, height, 0, gl.RGBA, canFloat ? gl.HALF_FLOAT : gl.UNSIGNED_BYTE, null);
        gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.NEAREST);
        gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.NEAREST);
        gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
        gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
        const fbo = gl.createFramebuffer()!;
        gl.bindFramebuffer(gl.FRAMEBUFFER, fbo);
        gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, tex, 0);
        heartTarget = {
          fbo, texture: tex, width, height,
          bind() { gl.bindFramebuffer(gl.FRAMEBUFFER, fbo); gl.viewport(0, 0, width, height); },
          dispose() { gl.deleteFramebuffer(fbo); gl.deleteTexture(tex); },
        };
      }

      // story.ts bumps chapters on the SAME frame as drop = 1!
      // Intercept drops so we ALWAYS show the 0.5 s complete darkness -> tear open along seam!
      const dropHit = drop > lastDrop + 0.25;
      lastDrop = drop;
      if (dropHit) {
        dropClock = 0;
        lastChapter = frame.chapters;
        // Cut to the colossal heart for the seismic tear-open moment!
        viewMode = 0;
      } else if (frame.chapters !== lastChapter) {
        lastChapter = frame.chapters;
        // Move to the next situation once the torn-open heart part ends
        viewMode = ((frame.chapters % 4) + 4) % 4;
        tear = 0;
      }
      if (dt > 0) dropClock += dt;

      const inBlackout = dropClock < 0.50;

      // Slightly softer ramp out of blackout so flash guard never dims the reveal
      const emerge = dropClock >= 0.50 ? Math.min(1.0, (dropClock - 0.50) / 0.24) : 0.0;

      // Seismic beat rips the heart open right after the 0.5 s darkness stop & stays open until next chapter!
      if (dropClock >= 0.50 && dropClock - dt < 0.50) {
        beatClock = 0;
        tear = 1.0;
      }

      if (dt > 0) {
        beatClock += dt;
        if ((frame.beat && frame.beats !== prevBeat && kick > 0.22) || (kick > 0.72 && beatClock > 0.26)) {
          prevBeat = frame.beats;
          beatClock = 0;
        }
        if (tension > 0.25) {
          const rate = 2.1 + tension * 3.4;
          fastClock += dt * rate;
          if (fastClock >= 1.0) {
            fastClock -= 1.0;
            beatClock = 0;
          }
        } else {
          fastClock = 0;
        }
        idleClock += dt * 0.82;
      }

      const shallow = tension > 0.25 ? mixVal(1.0, 0.52, tension) : 1.0;
      const idleLub = Math.max(0, twitch(idleClock % 1.0, 0.72, 1.0));
      const vRaw = rest > 0.5
        ? idleLub
        : Math.max(twitch(beatClock, 1.0 + (dropClock >= 0.5 && dropClock < 1.2 ? 0.55 : 0.0), shallow), kick * 0.85 * shallow);
      beatV = inBlackout ? 0.0 : vRaw;

      const period = frame.bpm > 30 ? 60 / frame.bpm : 0.484;
      const prePhase = rest > 0.5
        ? (idleClock + 0.14) % 1.0
        : (beatClock + 0.12) % Math.max(0.26, period);
      beatA = inBlackout ? 0.0 : twitch(prePhase, 0.88, shallow);

      const beatWave = Math.min(1.15, beatClock / 0.12);
      const flutter = tension * tension * (0.55 + 0.45 * Math.sin(time * 28.0));
      const valveOpen = Math.max(0.0, Math.min(1.0, 1.0 - beatV * 1.15));

      for (let i = 0; i < MINI_COUNT; i++) {
        const ph = (time * (frame.bpm > 30 ? frame.bpm / 60 : 1.8) * 0.5 + minis[i].phase) % 1.0;
        const target = twitch(ph * 0.9, 0.92 + energy * 0.35, 1.0);
        if (dt > 0) {
          miniVel[i] += ((target - miniBeats[i]) * 52 - miniVel[i] * 8.5) * dt;
          miniBeats[i] = Math.max(-0.15, miniBeats[i] + miniVel[i] * dt);
        } else {
          miniBeats[i] = target;
        }
        miniInfoArr[i * 4 + 1] = inBlackout ? 0 : miniBeats[i];
      }

      // Camera per chapter situation — richer slow climbing orbit for landscape moments
      const o1 = travel * 0.16;
      const o2 = travel * 0.097 + 1.4;
      const o3 = travel * 0.061 + 3.1;
      let aimPos: Vec3 = [0.22, 0.14, 2.52];
      let aimTgt: Vec3 = [0.0, 0.02, -0.06];
      let camFov = 1.65;
      let heartScale = 1.08;

      if (viewMode === 0) {
        // Closer climbing orbit so at times the heart reads as a dark wet landscape; swings open on tear!
        const openView = tear * 0.88;
        const yaw = mixVal(Math.sin(o1) * 1.08 + Math.sin(o3) * 0.36, Math.sin(o1 * 0.9) * 0.5, openView);
        // The open wound draws the eye in: the camera sinks into it and comes back out, as far as the song travels.
        const sink = 0.5 - 0.5 * Math.cos(o1 * 2.6);
        const climb = mixVal(Math.sin(o2) * 0.76 + 0.08, 0.02 + Math.sin(o2 * 0.6) * 0.10, openView);
        const dist = mixVal(1.78 + Math.cos(o3 * 0.9) * 0.34 - tension * 0.18, 2.0 - sink * 0.95, openView) + rest * 0.34;
        aimPos = [Math.sin(yaw) * dist, climb, Math.cos(yaw) * dist];
        aimTgt = [0.0, mixVal(0.06 + Math.sin(o2) * 0.16, 0.0, openView), -0.04];
        camFov = 1.60;
        heartScale = 1.18 + (dropClock >= 0.5 && dropClock < 1.2 ? 0.10 : 0.0);
      } else if (viewMode === 1) {
        // Inside, among the valve strings
        aimPos = [Math.sin(o1 * 0.65) * 0.28, -0.14 + Math.sin(o2 * 0.8) * 0.14, 1.38 + Math.cos(o3) * 0.16];
        aimTgt = [Math.sin(o3 * 0.5) * 0.10, -0.04, -0.96];
        camFov = 1.48;
      } else if (viewMode === 2) {
        // Closer staggered view through the hanging web of 12 beating hearts
        const yaw = Math.sin(o1 * 0.55) * 0.48;
        const dist = 3.15 - tension * 0.28 + rest * 0.35;
        aimPos = [Math.sin(yaw) * dist, 0.06 + Math.sin(o2 * 0.7) * 0.32, Math.cos(yaw) * dist - 0.10];
        aimTgt = [0.0, -0.06, -0.25];
        camFov = 1.56;
      } else {
        // Overgrown: huge close heart, vessels gripping all four edges of the screen
        const yaw = Math.sin(o1 * 0.65) * 0.44;
        const dist = 1.96 - tension * 0.16;
        aimPos = [Math.sin(yaw) * dist, 0.02 + Math.sin(o2 * 0.8) * 0.20, Math.cos(yaw) * dist];
        aimTgt = [0.0, 0.02, -0.04];
        camFov = 1.48;
        heartScale = 1.32;
      }

      const camEase = dt > 0 ? (dropHit ? 1 : 1 - Math.exp(-dt / 1.4)) : 1;
      camPos = mix3(camPos, aimPos, camEase);
      camTarget = mix3(camTarget, aimTgt, camEase);

      // Side-swept dramatic key light for deep half-lit chiaroscuro
      const kAng = 0.88 + Math.sin(time * 0.13) * 0.38;
      const keyDir = norm3([Math.sin(kAng) * 0.95, 0.42 + Math.sin(time * 0.09) * 0.22, Math.cos(kAng) * 0.68]);
      const rimDir = norm3([-keyDir[0] * 0.90, 0.30, -0.78]);
      const effBlackout = inBlackout ? 1.0 : 1.0 - emerge;

      // ── Pass 1: Raymarched solid wet heart into heartTarget (depth in .a) ──
      solid();
      heartTarget.bind();
      gl.clearColor(0, 0, 0, 99);
      gl.clear(gl.COLOR_BUFFER_BIT);
      const setH = heartProg.use();
      setH.camPos(camPos);
      setH.camTarget(camTarget);
      setH.camFov(camFov);
      setH.beatV(beatV);
      setH.beatA(beatA);
      setH.beatWave(beatWave);
      setH.flutter(flutter);
      setH.tear(viewMode === 0 ? tear : 0.0);
      setH.valveOpen(valveOpen);
      setH.blackout(effBlackout);
      setH.heartScale(heartScale);
      setH.mode(viewMode);
      setH.keyDir(keyDir);
      setH.rimDir(rimDir);
      setH.miniPos(miniPosArr);
      setH.miniInfo(miniInfoArr);
      walk(setH, { to: heartTarget });

      // ── Pass 2: Blit solid heart onto stage buffer ─────────────────────────
      solid();
      canvas();
      const setB = blitProg.use();
      setB.src(heartTarget.texture, 0);
      full();

      // ── Pass 3: Drawn 3D vessel tubes occluded cleanly by heartTarget.a ───
      gl.enable(gl.BLEND);
      gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
      const setT = tubeProg.use();
      setT.heartTex(heartTarget.texture, 0);
      setT.camPos(camPos);
      setT.camTarget(camTarget);
      setT.camFov(camFov);
      setT.beatV(beatV);
      setT.flutter(flutter);
      setT.heartScale(heartScale);
      setT.edgeGrip(viewMode === 3 ? 1.0 : 0.0);
      setT.blackout(effBlackout);
      setT.mode(viewMode);
      gl.bindVertexArray(tubeVao);
      gl.drawElements(gl.TRIANGLES, geo.idxCount, gl.UNSIGNED_INT, 0);
      gl.bindVertexArray(null);
      gl.disable(gl.BLEND);
    },
    dispose() {
      heartProg.dispose();
      blitProg.dispose();
      tubeProg.dispose();
      heartTarget.dispose();
      gl.deleteVertexArray(tubeVao);
      for (const b of bufs) gl.deleteBuffer(b);
    },
  };
}
