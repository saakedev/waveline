// X-ray photographs of flowers that never stop opening, each one growing out of the heart of the last.
// Petals are curved 3D glass surfaces drawn additively: brighter where they overlap and turn edge-on,
// with botanical veins that carry each note outward from a moist, watchful centre.
import type { Kit, Scene } from '../engine';
import { COMMON } from '../glsl';

const GENS = 4;
const PETALS_PER_GEN = 48;
const LOOSE_PETALS = 30;
const TOTAL_PETALS = GENS * PETALS_PER_GEN + LOOSE_PETALS;

const P_SEGS_U = 32;
const P_SEGS_V = 20;

const FILAMENTS_PER_GEN = 48;
const TOTAL_FILAMENTS = GENS * FILAMENTS_PER_GEN;
const FIL_SEGS = 30;

const CORE_U = 20;
const CORE_V = 36;

const POLLEN_COUNT = 18000;
const ANTHER_POINTS = TOTAL_FILAMENTS * 24;
const TOTAL_POINTS = POLLEN_COUNT + ANTHER_POINTS;

const SHARED = `
uniform float uFallFrac, uGenBase, uBreath, uDropBurst, uTight, uTear;

float uhash(uint x) {
  x = x * 747796405u + 2891336453u;
  uint w = ((x >> ((x >> 28u) + 4u)) ^ x) * 277803737u;
  return float((w >> 22u) ^ w) * (1. / 4294967296.);
}
float ghash(float a, float b) {
  uint x = uint(int(mod(a, 8192.) + 8192.)) * 374761393u + uint(int(mod(b, 8192.) + 8192.)) * 668265263u;
  return uhash(x);
}

struct Species {
  float rose;
  float lily;
  float dahlia;
  float passion;
  float orchid;
  float peony;
};

Species getSpecies(float ch) {
  float m = mod(ch, 6.);
  float d0 = min(abs(m - 0.), 6. - abs(m - 0.));
  float d1 = min(abs(m - 1.), 6. - abs(m - 1.));
  float d2 = min(abs(m - 2.), 6. - abs(m - 2.));
  float d3 = min(abs(m - 3.), 6. - abs(m - 3.));
  float d4 = min(abs(m - 4.), 6. - abs(m - 4.));
  float d5 = min(abs(m - 5.), 6. - abs(m - 5.));
  vec3 a = max(vec3(0.), 1. - vec3(d0, d1, d2));
  vec3 b = max(vec3(0.), 1. - vec3(d3, d4, d5));
  a = a * a * (3. - 2. * a);
  b = b * b * (3. - 2. * b);
  float s = max(1e-4, a.x + a.y + a.z + b.x + b.y + b.z);
  Species sp;
  sp.rose = a.x / s;
  sp.lily = a.y / s;
  sp.dahlia = a.z / s;
  sp.passion = b.x / s;
  sp.orchid = b.y / s;
  sp.peony = b.z / s;
  return sp;
}

struct GenPose {
  float genId;
  float age;
  float scale;
  float z;
  float roll;
  float tiltX;
  float tiltY;
  vec2 drift;
  float fade;
  float bloom;
  float focusZ;
  float densityNorm;
  Species sp;
};

GenPose getGenPose(int slot) {
  GenPose G;
  G.genId = mod(uGenBase + float(slot), 4096.);
  G.age = float(slot) - uFallFrac;
  float s1 = ghash(G.genId, 11.);
  float s2 = ghash(G.genId, 27.);
  float s3 = ghash(G.genId, 43.);

  // Exponential macro zoom: hero sharp layer at age ~1.0 sits cleanly surrounded by pure black.
  float breathScale = 1. - uBreath * 0.11 + uDropBurst * 0.16;
  G.scale = pow(2.22, 0.96 - G.age) * 0.64 * breathScale;
  G.z = 1.05 - G.age * 1.05;
  G.focusZ = 0.05;

  // Species evolves slowly with chapter; inner buds gently preview the incoming species.
  float chOff = max(0., G.age - 1.35) * 0.06;
  G.sp = getSpecies(chapter + chOff);

  float activeCount = 34. * G.sp.rose + 9. * G.sp.lily + 44. * G.sp.dahlia
                    + 20. * G.sp.passion + 12. * G.sp.orchid + 36. * G.sp.peony;
  // Normalize X-ray optical density so dense species (Dahlia, Peony, Rose) stay jewel-sharp on pure black.
  G.densityNorm = 1.0 / (0.48 + pow(activeCount / 10., 0.68) * 0.72);
  // Extra density trim on Dahlia's tightly stacked quills.
  G.densityNorm *= (1.0 - 0.28 * G.sp.dahlia - 0.16 * G.sp.rose - 0.18 * G.sp.peony);

  // Slow non-repeating drift & asymmetric tilt.
  float tSlow = travel * 0.13 + time * 0.06;
  G.roll = s1 * 6.283185 + tSlow * (0.42 + 0.28 * s2) * (s3 > 0.5 ? 1. : -1.) + G.age * 0.55;
  // Orchid prefers staying upright/watching so its bilateral face reads unmistakably!
  float upright = G.sp.orchid * 0.85;
  G.roll = mix(G.roll, sin(time * 0.11 + s1 * 6.28) * 0.26, upright);
  G.tiltX = (s2 - 0.5) * 0.34 + sin(time * 0.087 + s1 * 6.28) * 0.11 + 0.06;
  G.tiltY = (s3 - 0.5) * 0.34 + cos(time * 0.071 + s2 * 6.28) * 0.11;
  float align = smoothstep(0.6, 2.2, G.age) * 0.5 + uTight * 0.55 + upright * 0.45;
  G.tiltX *= (1. - align * 0.62);
  G.tiltY *= (1. - align * 0.62);

  G.drift = vec2(
    sin(time * 0.083 + s1 * 6.28) * 0.04,
    cos(time * 0.061 + s2 * 6.28) * 0.032
  ) * (1. - uTight * 0.65);

  // Clean fade in from deep heart, clean fade out well BEFORE camera clipping plane!
  float fadeIn = smoothstep(3.15, 1.95, G.age);
  float fadeOut = smoothstep(-0.35, 0.55, G.age);
  // Outer sweeping foreground petals keep faint ghostly rim presence only (never solid fog!).
  float foreGhost = mix(0.28, 1.0, smoothstep(-0.1, 0.72, G.age));
  G.fade = fadeIn * fadeOut * foreGhost;

  float naturalOpen = smoothstep(2.75, 0.35, G.age) * 1.16 + max(0., 0.45 - G.age) * 0.40;
  G.bloom = mix(naturalOpen, 0.15 + 0.05 * sin(time * 6. + G.genId), uTight * 0.88);
  G.bloom += uDropBurst * (0.48 + 0.22 * (1. - smoothstep(0., 2.2, G.age)));
  return G;
}

vec3 worldToCam(vec3 p) {
  // The eye drifts around it.
  p.xz = turn(.34 * sin(time * .13) + .1 * sin(time * .31)) * p.xz;
  p.yz = turn(.26 * sin(time * .097 + 1.)) * p.yz;
  p.xy = turn(travel * .045) * p.xy;
  p.x += rest * 0.13;
  p.y += rest * 0.15;
  return p;
}

vec2 projectP(vec3 p, out float depth) {
  float camZ = 2.95;
  depth = max(0.45, camZ - p.z);
  float near = 1. / depth;
  float zoom = (size.x < size.y ? 2.4 : 3.3) * (1. + uTight * .25);
  vec2 at = p.xy * near * zoom;
  at.x *= size.y / size.x;
  if (size.x < size.y) at *= mix(1., 1.16, 1. - size.x / size.y);
  return at;
}

vec3 applyGenPose(vec3 local, GenPose G) {
  vec3 p = local;
  p.xy = turn(G.roll) * p.xy;
  p.yz = turn(G.tiltX) * p.yz;
  p.xz = turn(G.tiltY) * p.xz;
  p *= G.scale;
  p.xy += G.drift;
  p.z += G.z;
  return worldToCam(p);
}

struct PetalInfo {
  float angle;
  float ringNorm;
  float band;
  float widthScale;
  float lenScale;
  float openBase;
  float bloom;
  float curl;
  float cup;
  float flute;
  float ruffleAmp;
  float ruffleFreq;
  float notch;
  float twist;
  float asymmetry;
  float seed;
  float seed2;
  float used;
  float orchidRole;
  float densityNorm;
  vec2 heardVal;
};

PetalInfo getPetalInfo(int pIdx, GenPose G, out float kickWave) {
  PetalInfo P;
  Species sp = G.sp;
  float fi = float(pIdx);
  P.seed = ghash(G.genId * 13.7 + fi, 53.);
  P.seed2 = ghash(G.genId * 7.3 + fi, 97.);
  P.densityNorm = G.densityNorm;
  float golden = fi * 2.3999632;

  float countRose = 34.;
  float countLily = 9.;     // 2 dramatic whorls of 3 + 1 inner whorl of 3
  float countDahlia = 44.;  // Dense hypnotic tubular quills
  float countPass = 20.;    // 2 tiers of 5 wide + inner accent whorl
  float countOrchid = 12.;  // 2 nested bilateral faces
  float countPeony = 36.;   // Lush irregular tissue tiers
  float activeCount = countRose * sp.rose + countLily * sp.lily + countDahlia * sp.dahlia
                    + countPass * sp.passion + countOrchid * sp.orchid + countPeony * sp.peony;
  P.used = smoothstep(activeCount + 1.0, activeCount - 1.0, fi);

  P.ringNorm = pow(clamp(fi / max(1., activeCount - 1.), 0., 1.), mix(0.88, 1.08, sp.rose + sp.peony));
  P.band = clamp(P.ringNorm * 0.86 + 0.06 + (P.seed - 0.5) * 0.08, 0.02, 0.98);
  P.heardVal = heard(P.band, 0.06 + P.ringNorm * 0.28);

  // Kick breathing wave travelling outward from the center!
  float wavePos = clamp(1. - kick * 0.9, 0., 1.2);
  float ringRipple = exp(-pow((P.ringNorm - (1. - wavePos)) / 0.28, 2.)) * kick;
  kickWave = clamp(uBreath * 0.7 + ringRipple * 1.1, 0., 1.6);

  // --- Angles per species ---
  float aRose = golden + (P.seed - 0.5) * 0.22;
  float lilyWhorl = floor(fi / 3.);
  float lilyIdx = mod(fi, 3.);
  float aLily = (lilyIdx / 3.) * 6.283185 + lilyWhorl * 1.047198 + (P.seed - 0.5) * 0.09;
  float aDahlia = golden + (P.seed - 0.5) * 0.05;
  float passTier = floor(fi / 5.);
  float passIdx = mod(fi, 5.);
  float aPass = (passIdx / 5.) * 6.283185 + passTier * 0.628318 + (P.seed - 0.5) * 0.05;

  float orchFace = floor(fi / 6.);
  float orchPart = mod(fi, 6.);
  P.orchidRole = orchPart;
  float aOrch = 1.5708;
  if (orchPart > 0.5 && orchPart < 1.5) aOrch = 0.22;
  else if (orchPart > 1.5 && orchPart < 2.5) aOrch = 2.92;
  else if (orchPart > 2.5 && orchPart < 3.5) aOrch = -0.66;
  else if (orchPart > 3.5 && orchPart < 4.5) aOrch = -2.48;
  else if (orchPart >= 4.5) aOrch = -1.5708;
  aOrch += orchFace * 0.16 + (P.seed - 0.5) * 0.09;
  float aPeony = golden + sin(fi * 0.85) * 0.32 + (P.seed - 0.5) * 0.24;

  P.angle = aRose * sp.rose + aLily * sp.lily + aDahlia * sp.dahlia
          + aPass * sp.passion + aOrch * sp.orchid + aPeony * sp.peony;

  // --- Proportions ---
  float rGrow = 0.38 + 0.68 * P.ringNorm;
  float wRose = 0.42 * (0.62 + 0.52 * P.ringNorm);
  float lRose = 0.68 * rGrow;
  float wLily = 0.22 * (0.85 + 0.22 * P.ringNorm);
  float lLily = 1.18 * (0.84 + 0.24 * (1. - step(6., fi)));
  float wDahlia = 0.125 * (0.72 + 0.42 * P.ringNorm);
  float lDahlia = 0.88 * (0.38 + 0.72 * P.ringNorm);
  float wPass = 0.25 * (0.80 + 0.25 * smoothstep(5., 15., fi));
  float lPass = 0.96 * (0.82 + 0.20 * (1. - passTier * 0.20));
  float isLip = step(4.5, orchPart);
  float isWing = step(0.5, orchPart) * step(orchPart, 2.5);
  float wOrch = mix(0.28, mix(0.46, 0.40, isLip), max(isWing, isLip));
  float lOrch = mix(0.92, mix(1.02, 0.68, isLip), max(isWing, isLip)) * (1. - orchFace * 0.22);
  float wPeony = 0.50 * (0.62 + 0.52 * P.ringNorm);
  float lPeony = 0.84 * (0.46 + 0.62 * P.ringNorm);

  P.widthScale = (wRose * sp.rose + wLily * sp.lily + wDahlia * sp.dahlia
                + wPass * sp.passion + wOrch * sp.orchid + wPeony * sp.peony) * (0.84 + 0.32 * P.seed);
  P.lenScale = (lRose * sp.rose + lLily * sp.lily + lDahlia * sp.dahlia
              + lPass * sp.passion + lOrch * sp.orchid + lPeony * sp.peony) * (0.84 + 0.30 * P.seed2);

  // Polar opening angle (0 = tight bud forward, PI/2 = flat, >PI/2 = eerily over-opened!)
  float openBase = mix(0.26, 1.54, pow(P.ringNorm, 0.74)) * G.bloom;
  float spOpenMul = 1.02 * sp.rose + 1.24 * sp.lily + 0.94 * sp.dahlia + 1.22 * sp.passion + 1.04 * sp.orchid + 1.06 * sp.peony;
  openBase *= spOpenMul;
  // Strong kick inhale / exhale breathing shape change!
  openBase += P.heardVal.y * 0.36 + P.heardVal.x * 0.08 - kickWave * 0.42 * (1. - P.ringNorm * 0.4);
  openBase = clamp(openBase, 0.08, 2.32);
  openBase = mix(openBase, max(0.32, openBase * 0.68), sp.orchid * isLip);
  // Tremble during build-up tension.
  openBase += sin(time * 43. + fi * 2.1 + G.genId * 3.1) * uTight * uTight * 0.05;
  P.openBase = openBase;
  P.bloom = G.bloom;

  P.curl = (0.78 * sp.rose + 0.95 * sp.lily + 0.10 * sp.dahlia + 0.38 * sp.passion + (0.48 + 0.55 * isLip) * sp.orchid + 0.45 * sp.peony);
  P.curl *= (0.75 + 0.52 * P.seed2) * (0.32 + 0.78 * smoothstep(0.15, 1.15, G.bloom));
  P.cup = (0.34 * sp.rose + 0.10 * sp.lily + 0.58 * sp.dahlia + 0.08 * sp.passion + (0.18 + 0.45 * isLip) * sp.orchid + 0.28 * sp.peony);
  P.flute = (0.06 * sp.rose + 0.18 * sp.lily + 0.52 * sp.dahlia + 0.08 * sp.passion + 0.12 * sp.orchid + 0.14 * sp.peony);
  P.ruffleAmp = (0.055 * sp.rose + 0.058 * sp.lily + 0.012 * sp.dahlia + 0.032 * sp.passion + (0.03 + 0.09 * isLip) * sp.orchid + 0.12 * sp.peony);
  P.ruffleFreq = (3.8 * sp.rose + 5.2 * sp.lily + 2.0 * sp.dahlia + 4.2 * sp.passion + 6.5 * sp.orchid + 7.8 * sp.peony) * (0.85 + 0.35 * P.seed);
  P.notch = 0.09 * sp.rose + 0.0 * sp.lily + 0.02 * sp.dahlia + 0.0 * sp.passion + 0.06 * isLip * sp.orchid + 0.16 * sp.peony;
  P.twist = (P.seed - 0.5) * (0.34 * sp.rose + 0.26 * sp.lily + 0.16 * sp.dahlia + 0.20 * sp.passion + 0.28 * sp.orchid + 0.45 * sp.peony);
  P.asymmetry = (P.seed2 - 0.5) * 0.28;
  return P;
}

vec3 petalLocal(float u, float v, PetalInfo P, Species sp) {
  float uSafe = clamp(u, 0.001, 0.999);
  float wRose = sin(pow(uSafe, 0.54) * 3.14159) * (0.72 + 0.44 * smoothstep(0.32, 0.84, uSafe));
  float wLily = pow(sin(pow(uSafe, 0.72) * 3.14159), 0.78) * (1. - 0.22 * uSafe * uSafe);
  float wDahlia = pow(sin(pow(uSafe, 0.65) * 3.14159), 0.56) * (0.74 + 0.36 * uSafe);
  float wPass = pow(sin(pow(uSafe, 0.62) * 3.14159), 0.64);
  float isLip = step(4.5, P.orchidRole);
  float wOrch = mix(pow(sin(pow(uSafe, 0.60) * 3.14159), 0.66), sin(pow(uSafe, 0.46) * 3.14159) * (0.70 + 0.55 * sin(uSafe * 3.14159)), isLip);
  float wPeony = sin(pow(uSafe, 0.52) * 3.14159) * (0.82 + 0.30 * sin(uSafe * 6.283 + P.seed * 6.28) * 0.28);

  float w = wRose * sp.rose + wLily * sp.lily + wDahlia * sp.dahlia
          + wPass * sp.passion + wOrch * sp.orchid + wPeony * sp.peony;
  // Taper cleanly to stem base so no boxy rectangle edges appear near center.
  w *= smoothstep(0., 0.14, uSafe);
  float x = (v + P.asymmetry * uSafe * uSafe) * w * P.widthScale;

  float tipRuffle = P.notch * smoothstep(0.72, 1., uSafe) * (sin(v * 9.5 + P.seed * 12.) * 0.48 - 0.55 * exp(-v * v * 12.));
  float len = P.lenScale * (uSafe + tipRuffle * 0.35);

  float theta = P.openBase * (0.42 + 0.58 * uSafe) + P.curl * pow(uSafe, 2.2);
  float noteBend = heard(P.band, uSafe * 0.36).y * 0.26 * uSafe * uSafe;
  theta += noteBend;

  // Keep slight gap around moist dark eye/mouth center.
  float rBase = 0.115 + 0.16 * P.ringNorm;
  rBase = mix(rBase, 0.065, sp.orchid * isLip);
  float radial = rBase + len * sin(theta * 0.92);
  float zSpine = len * cos(theta * 0.92);

  float absV = abs(v);
  float cup = P.cup * (v * v) * sin(uSafe * 2.8) * (1. - 0.45 * smoothstep(0.70, 1., uSafe) * sp.rose);
  float keel = -P.flute * (1. - exp(-v * v * 16.)) * (0.5 + 0.5 * sin(uSafe * 3.14159));
  // Signature rose rolled glass edge!
  float roseRoll = sp.rose * smoothstep(0.52, 1., uSafe) * pow(absV, 2.1) * 0.22 * (0.45 + 0.55 * P.bloom);
  float marginMask = pow(absV, 1.35) * smoothstep(0.16, 0.92, uSafe);
  float ruffle = sin(uSafe * P.ruffleFreq * 3.14159 + v * 2.4 + P.seed * 6.28 + time * 0.55) * P.ruffleAmp * marginMask;
  ruffle += sin(uSafe * P.ruffleFreq * 6.4 + P.seed2 * 18. - time * 0.4) * P.ruffleAmp * 0.40 * marginMask;
  float tw = P.twist * uSafe * v * 0.26;

  float bendOut = cup + keel + roseRoll + ruffle + tw;
  radial += bendOut * cos(theta);
  zSpine -= bendOut * sin(theta);

  float ca = cos(P.angle), sa = sin(P.angle);
  return vec3(radial * ca - x * sa, radial * sa + x * ca, zSpine);
}

vec3 filamentLocal(int fIdx, float s, GenPose G, out float band, out float isCorona, out float seedOut) {
  Species sp = G.sp;
  float fi = float(fIdx);
  float seed1 = ghash(G.genId * 19.3 + fi, 131.);
  float seed2 = ghash(G.genId * 31.7 + fi, 173.);
  seedOut = seed1;

  isCorona = smoothstep(0.25, 0.75, sp.passion);
  float activeF = 16. * sp.rose + 6. * sp.lily + 20. * sp.dahlia + 48. * sp.passion + 5. * sp.orchid + 28. * sp.peony;
  if (fi > activeF) return vec3(0.);

  float phi = fi / max(1., activeF) * 6.283185 + ghash(G.genId, 211.) * 6.28 + (seed1 - 0.5) * 0.20;
  phi += sp.lily * 0.5236;
  band = clamp(fract(fi * 0.173 + seed2 * 0.4) * 0.85 + 0.12, 0.08, 0.98);
  vec2 h = heard(band, s * 0.35);

  float baseR = 0.11 * sp.rose + 0.095 * sp.lily + 0.18 * sp.dahlia + 0.19 * sp.passion + 0.055 * sp.orchid + 0.14 * sp.peony;
  float len = (0.40 * sp.rose + 1.08 * sp.lily + 0.32 * sp.dahlia + 0.76 * sp.passion + 0.38 * sp.orchid + 0.42 * sp.peony) * (0.78 + 0.44 * seed2);
  len *= mix(1., 0.52, uTight) * (1. + uDropBurst * 0.42);

  // Two distinct creepy insect-leg joints curling asynchronously.
  float slowA = time * (0.52 + 0.48 * seed1) + seed2 * 6.28 + G.genId * 1.7;
  float slowB = time * (0.87 + 0.60 * seed2) + seed1 * 6.28;
  float joint1 = smoothstep(0.28, 0.40, s) * (0.28 * sin(slowA) + h.y * 0.34);
  float joint2 = smoothstep(0.66, 0.80, s) * (0.38 * cos(slowB) - 0.22 + h.y * 0.28);

  float flare = mix(0.32 + 0.46 * isCorona, 0.09, uTight) + uDropBurst * 0.62;
  flare += uBreath * 0.16 * sin(s * 3.14159);
  float tremble = sin(time * 49. + fi * 2.7) * uTight * uTight * 0.05;
  float ciliaWave = isCorona * sin(s * 11.5 - travel * 2.6 + phi * 3. + seed1 * 6.28) * 0.095 * s;

  float radial = baseR + len * pow(s, 0.82) * flare + joint1 * 0.14 - joint2 * 0.10 + tremble;
  float z = len * s * (1. - 0.38 * isCorona) * mix(0.95, 0.62, flare * 0.55) + sin(s * 2.6) * 0.06;
  float az = phi + ciliaWave + (joint1 - joint2) * 0.28 * (seed1 > 0.5 ? 1. : -1.);
  return vec3(cos(az) * radial, sin(az) * radial, z);
}
`;

// ---------------------------------------------------------------------------
// PETALS
// ---------------------------------------------------------------------------
const PETAL_VERT = `#version 300 es
precision highp float;
${COMMON}
${SHARED}

out vec2 vUv;
out vec3 vNormal;
out vec3 vWorld;
out float vRing;
out float vBand;
out float vSeed;
out float vFade;
out float vFocusZ;
out float vKickWave;
out float vHeardY;
out float vOrchidLip;
out float vLoose;
out float vDensity;
out vec4 vSp1;
out vec2 vSp2;

void main() {
  int inst = gl_InstanceID;
  int vi = gl_VertexID;
  int iu = vi % (${P_SEGS_U} + 1);
  int iv = vi / (${P_SEGS_U} + 1);
  float u = float(iu) / ${P_SEGS_U}.;
  float v = (float(iv) / ${P_SEGS_V}.) * 2. - 1.;

  bool isLoose = inst >= ${GENS * PETALS_PER_GEN};
  int slot = isLoose ? 0 : inst / ${PETALS_PER_GEN};
  int pIdx = isLoose ? (inst - ${GENS * PETALS_PER_GEN}) : (inst % ${PETALS_PER_GEN});

  GenPose G = getGenPose(isLoose ? 1 : slot);
  float kickWave = 0.;
  PetalInfo P;
  vec3 worldPos;
  vec3 nWorld;
  float fade;

  if (!isLoose) {
    P = getPetalInfo(pIdx, G, kickWave);
    fade = G.fade * P.used;
    if (fade < 0.004) {
      gl_Position = vec4(2., 2., 2., 1.);
      vFade = 0.;
      return;
    }
    vec3 lp = petalLocal(u, v, P, G.sp);
    float eps = 0.025;
    vec3 lu = petalLocal(min(1., u + eps), v, P, G.sp) - petalLocal(max(0., u - eps), v, P, G.sp);
    vec3 lv = petalLocal(u, min(1., v + eps), P, G.sp) - petalLocal(u, max(-1., v - eps), P, G.sp);
    vec3 ln = cross(lu, lv);
    float nLen = length(ln);
    ln = nLen > 1e-6 ? ln / nLen : vec3(0., 0., 1.);

    worldPos = applyGenPose(lp, G);
    nWorld = ln;
    nWorld.xy = turn(G.roll) * nWorld.xy;
    nWorld.yz = turn(G.tiltX) * nWorld.yz;
    nWorld.xz = turn(G.tiltY) * nWorld.xz;
  } else {
    float fi = float(pIdx);
    float s1 = uhash(uint(pIdx) * 747796405u + 101u);
    float s2 = uhash(uint(pIdx) * 2891336453u + 211u);
    float s3 = uhash(uint(pIdx) * 1013904223u + 307u);
    float stray = step(0.82, s1);
    float burst = max(uTear, stray * 0.42);
    if (burst < 0.02) {
      gl_Position = vec4(2., 2., 2., 1.);
      vFade = 0.;
      return;
    }
    float life = fract(s2 + time * (0.038 + 0.055 * s3) * stray + (1. - uTear) * 0.14 * (1. - stray));
    float flight = (1. - uTear) * (1. - stray) + life * stray;
    G.scale = 0.42 + 0.42 * s1;
    P = getPetalInfo(int(mod(fi * 3., 16.)), G, kickWave);
    P.widthScale *= 0.80;
    P.lenScale *= 0.88;
    P.used = 1.;
    P.densityNorm = 0.58;
    vec3 lp = petalLocal(u, v, P, G.sp);
    float eps = 0.03;
    vec3 lu = petalLocal(min(1., u + eps), v, P, G.sp) - lp;
    vec3 lv = petalLocal(u, min(1., v + eps), P, G.sp) - lp;
    vec3 ln = cross(lu, lv);
    float nLen = length(ln);
    ln = nLen > 1e-6 ? ln / nLen : vec3(0., 0., 1.);

    float rx = s1 * 6.28 + flight * (2.2 + 3.5 * s2);
    float ry = s2 * 6.28 + flight * (1.8 + 2.9 * s3);
    float rz = s3 * 6.28 + flight * (2.5 + 3.1 * s1);
    lp.yz = turn(rx) * lp.yz; ln.yz = turn(rx) * ln.yz;
    lp.xz = turn(ry) * lp.xz; ln.xz = turn(ry) * ln.xz;
    lp.xy = turn(rz) * lp.xy; ln.xy = turn(rz) * ln.xy;

    float ang = s1 * 6.283185 + s2 * 1.4;
    float spreadR = (0.45 + 1.85 * pow(flight, 0.72)) * (0.65 + 0.65 * s3);
    vec3 center = vec3(
      cos(ang) * spreadR,
      sin(ang) * spreadR * 0.78,
      mix(-0.4, 1.85, pow(flight, 0.68))
    );
    worldPos = worldToCam(center + lp * G.scale);
    nWorld = ln;
    fade = smoothstep(0., 0.16, burst) * smoothstep(2.15, 1.15, worldPos.z) * (stray > 0.5 ? sin(life * 3.14159) * 0.45 : smoothstep(0.95, 0.18, flight));
  }

  float depth;
  gl_Position = vec4(projectP(worldPos, depth), 0., 1.);

  vUv = vec2(u, v);
  vNormal = nWorld;
  vWorld = worldPos;
  vRing = P.ringNorm;
  vBand = P.band;
  vSeed = P.seed;
  // Whole-petal smooth fade well before camera near plane prevents sharp clipped edges!
  vFade = fade * smoothstep(2.25, 1.15, worldPos.z);
  vFocusZ = G.focusZ;
  vKickWave = kickWave;
  vHeardY = P.heardVal.y;
  vOrchidLip = G.sp.orchid * step(4.5, P.orchidRole);
  vLoose = isLoose ? 1. : 0.;
  vDensity = P.densityNorm;
  vSp1 = vec4(G.sp.rose, G.sp.lily, G.sp.dahlia, G.sp.passion);
  vSp2 = vec2(G.sp.orchid, G.sp.peony);
}`;

const PETAL_FRAG = `#version 300 es
precision highp float;
${COMMON}
uniform float uTight;

in vec2 vUv;
in vec3 vNormal;
in vec3 vWorld;
in float vRing;
in float vBand;
in float vSeed;
in float vFade;
in float vFocusZ;
in float vKickWave;
in float vHeardY;
in float vOrchidLip;
in float vLoose;
in float vDensity;
in vec4 vSp1;
in vec2 vSp2;
out vec4 color;

float veins(vec2 uv, float seed, out float midrib, out float fineNet) {
  float u = uv.x;
  float v = uv.y;
  float av = abs(v);
  float sRose = vSp1.x, sLily = vSp1.y, sDahlia = vSp1.z, sPass = vSp1.w, sOrchid = vSp2.x, sPeony = vSp2.y;

  float midW = mix(0.048, 0.010, u);
  midrib = exp(-pow(av / midW, 1.75)) * smoothstep(0., 0.06, u) * smoothstep(1.02, 0.85, u);

  // Rose & Peony: sweeping dichotomous fanning veins.
  float fanCoord = av * 9.5 - pow(u, 0.72) * 5.2 + sin(u * 6. + seed * 6.28) * 0.16;
  float fanPrimary = pow(max(0., cos(fanCoord * 3.14159)), 20.);
  float fanSub = pow(max(0., cos((fanCoord * 2.1 + u * 2.8) * 3.14159)), 26.) * 0.6;
  float roseV = (fanPrimary + fanSub * smoothstep(0.25, 0.85, u)) * (0.45 + 0.55 * smoothstep(0., 0.15, u));

  // Lily: sleek parallel arched veins converging at tip.
  float lilyCoord = v * (6.5 + 1.5 * sin(seed * 9.)) * (1. - 0.14 * u);
  float lilyV = pow(max(0., cos(lilyCoord * 3.14159)), 22.) * (0.65 + 0.35 * smoothstep(0., 0.2, u));

  // Dahlia: sharp hollow fluted ribs.
  float dahliaV = pow(max(0., cos(v * 9.5 * 3.14159)), 22.) * (0.5 + 0.5 * u);

  // Passion flower: ornate diamond reticulate web lattice.
  float pA = pow(max(0., cos((v * 7.5 + u * 6.2) * 3.14159)), 18.);
  float pB = pow(max(0., cos((v * 7.5 - u * 6.2) * 3.14159)), 18.);
  float passV = max(pA, pB) * 0.95;

  // Orchid: branching arches + crisp dappled throat spots on labellum lip.
  float orchCoord = av * 6.2 - pow(u, 0.65) * 2.6;
  float orchV = pow(max(0., cos(orchCoord * 3.14159)), 18.) + 0.38 * pow(max(0., cos((u * 14. + av * 5.) * 3.14159)), 26.);
  float spots = vOrchidLip * smoothstep(0.76, 0.96, sin(u * 38. + sin(v * 17.) * 2.) * sin(v * 26. + seed * 12.)) * smoothstep(0.65, 0.12, u);
  orchV += spots * 1.25;

  fineNet = pow(max(0., cos((u * 26. + sin(av * 9. + seed * 7.) * 0.6) * 3.14159)), 22.) * 0.48;

  return roseV * (sRose + sPeony * 1.1) + lilyV * sLily + dahliaV * sDahlia + passV * sPass + orchV * sOrchid;
}

void main() {
  if (vFade < 0.004) discard;
  float u = vUv.x;
  float v = vUv.y;
  float av = abs(v);

  vec3 N = normalize(vNormal);
  vec3 V = normalize(vec3(0., 0., 2.95) - vWorld);
  float ndv = abs(dot(N, V));
  // Steep Fresnel power: flat glass stays obsidian smoke-thin, curled/edge-on rims blaze razor bright!
  float fresnel = pow(clamp(1. - ndv, 0., 1.), 2.9);
  float grazing = pow(clamp(1. - ndv, 0., 1.), 6.2);

  float dof = clamp(abs(vWorld.z - vFocusZ) * 0.78 + (vLoose * 0.35), 0., 1.35);
  float sharpMask = 1. - smoothstep(0.14, 0.92, dof);

  float edgeFeather = mix(0.025, 0.24, smoothstep(0.1, 1.05, dof));
  float margin = smoothstep(1., 1. - edgeFeather, av) * smoothstep(1., 1. - edgeFeather * 0.7, u) * smoothstep(0., 0.08, u);
  float edgeRim = exp(-pow((1. - av) / mix(0.045, 0.15, dof), 1.8)) * smoothstep(0., 0.12, u);
  float tipRim = exp(-pow((1. - u) / mix(0.048, 0.16, dof), 1.8));

  float midrib = 0., fineNet = 0.;
  float vMask = veins(vUv, vSeed, midrib, fineNet);
  float veinSharp = mix(0.24, 1.0, sharpMask);
  float tissue = 0.72 + 0.28 * noise(vec2(u * 14. + vSeed * 9., v * 11.));

  vec2 hFlow = heard(vBand, u * 0.56);
  float notePulse = smoothstep(0.08, 0.95, hFlow.y);
  float baseQuiet = 0.35 + 0.65 * hFlow.x;

  // Smoke-thin glass interior -> obsidian black around & inside petals, glowing veins & edges!
  float interior = (0.0028 + 0.0032 * baseQuiet) * tissue * (1. - u * 0.42);
  float vascular = (midrib * 0.072 + vMask * 0.068 * veinSharp + fineNet * 0.026 * sharpMask) * (0.45 + notePulse * 2.1 + vKickWave * 0.35);
  float contour = (fresnel * 0.13 + grazing * 0.30 + (edgeRim * 0.095 + tipRim * 0.08) * (0.55 + 0.9 * sharpMask)) * (0.68 + 0.35 * vHeardY + 0.28 * vKickWave);
  float baseGlow = exp(-u * 5.2) * (0.012 + 0.018 * vKickWave);

  float lum = (interior + vascular + contour + baseGlow) * margin * vFade * vDensity;
  // Tight bud layers overlap tightly -> dim slightly so bud folds read crisp & moody, never blown white!
  lum *= mix(1.0, 0.60, uTight);
  lum *= mix(1.0, 0.62, smoothstep(0.32, 1.25, dof));
  lum *= (0.95 + rest * 0.22);

  // Subtle vignette falloff keeps corners pure TV black.
  vec2 ndc = (gl_FragCoord.xy / size) * 2. - 1.;
  float screenEdge = smoothstep(1.38, 0.72, length(ndc * vec2(0.88, 1.0)));
  lum *= mix(0.28, 1.0, screenEdge);

  float colBand = clamp(vRing * 0.66 + u * 0.22 + fresnel * 0.16 + notePulse * 0.08, 0.02, 0.98);
  vec3 tint = hue(colBand);
  vec3 rimTint = mix(tint, hue(clamp(colBand + 0.18, 0., 1.)), 0.55);
  vec3 col = mix(tint, rimTint, clamp(fresnel * 0.78 + midrib * 0.45, 0., 1.));

  color = vec4(col * (lum * 1.5 + lum * lum * 5.), 1.);
}`;

// ---------------------------------------------------------------------------
// CORE: Moist, unsettling inner mouth/eye ovary with pleated radial folds & dark void throat
// ---------------------------------------------------------------------------
const CORE_VERT = `#version 300 es
precision highp float;
${COMMON}
${SHARED}

out vec2 vUv;
out vec3 vNormal;
out vec3 vWorld;
out float vFade;
out float vFocusZ;

vec3 coreLocal(float u, float v, GenPose G) {
  float phi = v * 6.283185;
  Species sp = G.sp;

  // Slightly oval slit like a mouth or eye; breathes open/shut on kick!
  float eyeSlit = sp.rose * 0.68 + sp.orchid * 0.50 + sp.lily * 0.80 + sp.dahlia * 0.95 + sp.passion * 0.90 + sp.peony * 0.74;
  float breathOpen = 1. + uBreath * 0.48 + uDropBurst * 0.62 - uTight * 0.48;
  float slitX = 1. + (1. - eyeSlit) * 0.55;
  float slitY = eyeSlit;

  float baseR = (0.068 + 0.195 * pow(u, 0.82)) * (0.88 + 0.20 * sp.passion + 0.14 * sp.dahlia);
  float r = baseR * breathOpen;

  float pleats = sin(phi * (9. + 7. * sp.passion) + u * 5. + time * 0.44) * 0.014 * u;
  float wetLip = exp(-pow((u - 0.52) / 0.22, 2.)) * 0.06;
  float zCol = sp.passion * 0.22 * (1. - u * 0.7);
  float z = -0.10 * (1. - u) + wetLip + pleats * 0.7 + zCol + uBreath * 0.04;
  z -= exp(-u * 6.5) * 0.15;

  return vec3(cos(phi) * (r + pleats) * slitX, sin(phi) * (r + pleats) * slitY, z);
}

void main() {
  int slot = gl_InstanceID;
  int vi = gl_VertexID;
  int iu = vi % (${CORE_U} + 1);
  int iv = vi / (${CORE_U} + 1);
  float u = float(iu) / ${CORE_U}.;
  float v = float(iv) / ${CORE_V}.;

  GenPose G = getGenPose(slot);
  if (G.fade < 0.004) {
    gl_Position = vec4(2., 2., 2., 1.);
    vFade = 0.;
    return;
  }

  vec3 lp = coreLocal(u, v, G);
  float eps = 0.02;
  vec3 lu = coreLocal(min(1., u + eps), v, G) - coreLocal(max(0., u - eps), v, G);
  vec3 lv = coreLocal(u, fract(v + eps), G) - coreLocal(u, fract(v - eps), G);
  vec3 ln = cross(lu, lv);
  ln = length(ln) > 1e-6 ? normalize(ln) : vec3(0., 0., 1.);

  vec3 wp = applyGenPose(lp, G);
  ln.xy = turn(G.roll) * ln.xy;
  ln.yz = turn(G.tiltX) * ln.yz;
  ln.xz = turn(G.tiltY) * ln.xz;

  float depth;
  gl_Position = vec4(projectP(wp, depth), 0., 1.);
  vUv = vec2(u, v);
  vNormal = ln;
  vWorld = wp;
  vFade = G.fade * smoothstep(2.2, 1.15, wp.z);
  vFocusZ = G.focusZ;
}`;

const CORE_FRAG = `#version 300 es
precision highp float;
${COMMON}
uniform float uBreath, uDropBurst, uTight;

in vec2 vUv;
in vec3 vNormal;
in vec3 vWorld;
in float vFade;
in float vFocusZ;
out vec4 color;

void main() {
  if (vFade < 0.004) discard;
  float u = vUv.x;
  float phi = vUv.y * 6.283185;
  vec3 N = normalize(vNormal);
  vec3 V = normalize(vec3(0., 0., 2.95) - vWorld);
  float ndv = abs(dot(N, V));
  float fresnel = pow(clamp(1. - ndv, 0., 1.), 2.4);

  // Pure black central pupil/throat void staring straight out of the flower!
  float pupilVoid = smoothstep(0.20, 0.38, u);
  float irisFibres = pow(max(0., cos(phi * 20. + sin(u * 14. + time * 0.6) * 0.85)), 12.) * smoothstep(0.22, 0.58, u) * smoothstep(1., 0.62, u);
  float lipRing = exp(-pow((u - 0.54) / 0.13, 2.));
  vec2 hLow = heard(0.08 + u * 0.14, 0.1);
  vec3 L = normalize(vec3(0.35 * sin(time * 0.37), 0.55, 0.78));
  float spec = pow(max(0., dot(reflect(-L, N), V)), 26.) * (0.4 + 0.65 * lipRing);

  float lum = (0.008 + irisFibres * 0.12 + lipRing * (0.055 + hLow.y * 0.22 + uBreath * 0.10) + fresnel * 0.18 + spec * 0.52);
  lum *= (1. + uTight * 0.55 + uDropBurst * 0.35);
  lum *= pupilVoid * smoothstep(1., 0.80, u) * vFade;

  vec3 col = hue(clamp(0.02 + u * 0.22 + spec * 0.28 + hLow.y * 0.14, 0., 1.));
  color = vec4(col * (lum * 1.5 + lum * lum * 5.), 1.);
}`;

// ---------------------------------------------------------------------------
// FILAMENTS
// ---------------------------------------------------------------------------
const FIL_VERT = `#version 300 es
precision highp float;
${COMMON}
${SHARED}

out float vAcross;
out float vS;
out vec3 vTone;

void main() {
  int inst = gl_InstanceID;
  int slot = inst / ${FILAMENTS_PER_GEN};
  int fIdx = inst % ${FILAMENTS_PER_GEN};
  float s = float(gl_VertexID / 2) / ${(FIL_SEGS - 1).toFixed(1)};
  float side = float(gl_VertexID % 2) * 2. - 1.;

  GenPose G = getGenPose(slot);
  if (G.fade < 0.004) {
    gl_Position = vec4(2., 2., 2., 1.);
    vTone = vec3(0.);
    return;
  }

  float band, isCorona, seed;
  vec3 lp = filamentLocal(fIdx, s, G, band, isCorona, seed);
  if (length(lp) < 1e-4) {
    gl_Position = vec4(2., 2., 2., 1.);
    vTone = vec3(0.);
    return;
  }
  float b2, c2, sd2;
  vec3 lq = filamentLocal(fIdx, min(1., s + 1. / ${(FIL_SEGS - 1).toFixed(1)}), G, b2, c2, sd2);

  vec3 wp = applyGenPose(lp, G);
  vec3 wq = applyGenPose(lq, G);
  float dA, dB;
  vec2 a = projectP(wp, dA);
  vec2 b = projectP(wq, dB);
  vec2 dir = (b - a) * size;
  float len = length(dir);
  vec2 along = len > 1e-4 ? dir / len : vec2(0., 1.);
  vec2 perp = vec2(-along.y, along.x);

  float dof = abs(wp.z - G.focusZ);
  float sharpW = mix(1.85, 0.70, s) * max(unit, 0.62) * (1. + 0.30 * isCorona);
  float blur = min(14., dof * 3.2 * unit);
  float width = sharpW + blur;

  gl_Position = vec4(a + perp * side * width * 2. / size, 0., 1.);
  vAcross = side;
  vS = s;

  vec2 h = heard(band, s * 0.42);
  float thin = sharpW / width;
  float ends = smoothstep(0., 0.08, s) * smoothstep(1., 0.88, s);
  float lum = (0.042 + h.y * h.y * 0.48 + uBreath * 0.14 + uTight * 0.12) * ends * thin * G.fade;
  lum *= smoothstep(2.25, 1.15, wp.z);
  vTone = hue(clamp(band * 0.7 + s * 0.25, 0., 1.)) * lum;
}`;

const FIL_FRAG = `#version 300 es
precision highp float;
in float vAcross;
in float vS;
in vec3 vTone;
out vec4 color;
void main() {
  float fall = exp(-vAcross * vAcross * 3.3) * 1.35;
  color = vec4(vTone * fall * 2.6, 1.);
}`;

// ---------------------------------------------------------------------------
// POINTS: Bilobed pollen sacs & bokeh pollen cloud
// ---------------------------------------------------------------------------
const POINT_VERT = `#version 300 es
precision highp float;
${COMMON}
${SHARED}

out vec3 vTone;
out float vSoft;
flat out vec4 vEye; // is it an eye, how open, which one, how far off the focus

void main() {
  vEye = vec4(0.);
  float eyeSize = 0.;
  int id = gl_VertexID;
  uint uid = uint(id);
  float s1 = uhash(uid * 747796405u + 17u);
  float s2 = uhash(uid * 2891336453u + 59u);
  float s3 = uhash(uid * 1013904223u + 89u);

  vec3 wp;
  float focusZ = 0.05;
  vec3 col;
  float lit;
  float grainBase = 1.0 * max(unit, 0.58);

  if (id < ${POLLEN_COUNT}) {
    float burstMask = step(0.22, s1);
    float life = fract(s2 + time * (0.024 + 0.042 * s3) + uDropBurst * 0.35 * burstMask);
    float ang = s1 * 6.283185 * 7. + life * 1.4 + travel * 0.08;
    float spread = (0.14 + pow(life, 0.72) * (1.2 + uDropBurst * 1.55)) * (0.55 + 0.9 * s3);
    float z = mix(-1.4, 2.15, pow(life, 0.85)) + (s2 - 0.5) * 0.55;
    wp = vec3(
      cos(ang) * spread + sin(time * 0.23 + s3 * 6.28) * 0.09,
      sin(ang) * spread * 0.82 + cos(time * 0.19 + s1 * 6.28) * 0.08,
      z
    );
    wp.xy *= mix(1., 0.36, uTight);
    wp = worldToCam(wp);
    float band = clamp(s3 * 0.92 + 0.04, 0., 1.);
    vec2 h = heard(band, life * 0.5);
    float twinkle = 0.4 + 0.6 * sin(time * (1.8 + 2.5 * s2) + s1 * 62.8);
    lit = (0.012 + uDropBurst * 0.075 * burstMask + h.y * 0.065 + kick * 0.025) * twinkle * sin(life * 3.14159);
    lit *= (0.8 + rest * 0.4);
    col = hue(band);
    grainBase = (0.75 + 1.05 * s2 * s2) * max(unit, 0.58);
  } else {
    int aid = id - ${POLLEN_COUNT};
    int inst = aid / 24;
    int sub = aid % 24;
    int slot = inst / ${FILAMENTS_PER_GEN};
    int fIdx = inst % ${FILAMENTS_PER_GEN};
    GenPose G = getGenPose(slot);
    focusZ = G.focusZ;
    float band, isCorona, seed;
    vec3 tip = filamentLocal(fIdx, 1.0, G, band, isCorona, seed);
    if (sub > 0 || length(tip) < 1e-4 || G.fade < 0.01) {
      gl_Position = vec4(2., 2., 2., 1.);
      vTone = vec3(0.);
      vSoft = 0.;
      return;
    }
    // Every stalk ends in an eye. A few are awake; the drop opens all of them at once.
    float mine = fract(seed * 57.31);
    float open = smoothstep(.0, .04, abs(fract(time * .13 + mine * 7.) - .5) - .02) * smoothstep(mine - .1, mine, .25 + 1.1 * max(uTear, uDropBurst)) * (1. - smoothstep(.3, .8, uTight));
    wp = applyGenPose(tip, G);
    eyeSize = mix(.1, .05, isCorona) * (.6 + .8 * mine) * (1. + .2 * uBreath + .4 * uDropBurst) * mix(.3, 1., open);
    vEye = vec4(1., open, mine, 0.);
    vec2 h = heard(band, 0.05);
    lit = (0.24 + h.y * 0.9 + uBreath * 0.28 + uDropBurst * 0.48) * G.fade * smoothstep(2.25, 1.15, wp.z);
    col = hue(clamp(band * 0.5 + 0.05 + isCorona * 0.45, 0., 1.));
    grainBase = 1.2 * max(unit, 0.62);
  }

  float depth;
  gl_Position = vec4(projectP(wp, depth), 0., 1.);
  float dof = abs(wp.z - focusZ);
  float nearBoost = smoothstep(1.0, 2.15, wp.z) * 14.;
  vSoft = min(22., (dof * 4.2 + nearBoost) * unit);
  gl_PointSize = grainBase * 2. + vSoft * 2.;
  float area = grainBase / (grainBase + vSoft);
  vTone = col * lit * area * area * 2.0;
  if (vEye.x > 0.) {
    float d2;
    float px = length((projectP(wp + vec3(eyeSize, 0., 0.), d2) - gl_Position.xy) * size * .5);
    gl_PointSize = min(px * 2.4, 400.);
    vEye.w = clamp(vSoft / max(px, 1.), 0., 1.);
    vTone = col * min(lit, .9) * mix(.35, 1.1, vEye.y) * (1. - .7 * vEye.w);
  }
}`;

const POINT_FRAG = `#version 300 es
precision highp float;
in vec3 vTone;
in float vSoft;
flat in vec4 vEye;
uniform float time, uBreath;
out vec4 color;
void main() {
  if (vEye.x > 0.) {
    vec2 q = (gl_PointCoord - .5) * vec2(2., -2.) * 1.15;
    float soft = .05 + vEye.w * .6;
    // The lids: two arcs meeting in a point at each corner.
    float lid = (1. - q.x * q.x) * .62 * vEye.y;
    q.y += (1. - q.x * q.x) * .3 * (1. - vEye.y);
    float inside = smoothstep(-soft, soft, lid - abs(q.y)) * step(abs(q.x), 1.);
    float rim = exp(-abs(abs(q.y) - lid) / (soft * .9)) * smoothstep(1.02, .8, abs(q.x));
    // They all look the same way, and all look away at once.
    float turnAt = floor(time * .7), go = smoothstep(0., .12, fract(time * .7));
    vec2 was = sin((turnAt - 1.) * vec2(2.4, 5.1)), now = sin(turnAt * vec2(2.4, 5.1));
    vec2 p = q - mix(was, now, go) * vec2(.3, .12);
    float r = length(p), a = atan(p.y, p.x);
    // Fibres of uneven length and strength, no two eyes alike, running in to a slit that widens with the bass.
    float w = a + .35 * sin(a * 3. + vEye.z * 50.) + .12 * sin(r * 22. + vEye.z * 31.);
    float fib = .5 + .5 * sin(w * 23. + vEye.z * 90.) * (.55 + .45 * sin(w * 9. + vEye.z * 17.));
    fib = mix(fib, .5 + .5 * sin(w * 41. - r * 9.), .35);
    float wide = 4.6 - 2.6 * clamp(uBreath, 0., 1.) - vEye.z;
    float slit = smoothstep(.0, soft * 1.2, length(p * vec2(max(wide, 1.3), 1.)) - .42);
    float iris = smoothstep(.52 + soft, .52 - soft, r) * (.1 + .9 * fib * fib) * mix(1.5, .35, smoothstep(.12, .52, r))
      + exp(-abs(r - .5) / .035) * .35;
    float shade = smoothstep(-.02, .5, lid - q.y) * .8 + .2;
    float wet = smoothstep(.1 + soft * .5, .02, length(q - vec2(-.17, .2))) * 1.6;
    float it = inside * ((iris * slit * 2.6 + .035) * shade + wet) + rim * .8;
    color = vec4(vTone * it, inside * smoothstep(0., .3, vEye.y) * (1. - vEye.w * .8));
    return;
  }
  float d = length(gl_PointCoord - .5) * 2.;
  float shape = mix(exp(-d * d * 3.5), smoothstep(1., 0.78, d) * 0.66, clamp(vSoft / 6., 0., 1.));
  color = vec4(vTone * shape * 2.2, 0.);
}`;

function buildGridIndices(segsU: number, segsV: number): Uint16Array {
  const idx = new Uint16Array(segsU * segsV * 6);
  let k = 0;
  const row = segsU + 1;
  for (let iv = 0; iv < segsV; iv++) {
    for (let iu = 0; iu < segsU; iu++) {
      const a = iv * row + iu;
      const b = a + 1;
      const c = a + row;
      const d = c + 1;
      idx[k++] = a; idx[k++] = b; idx[k++] = c;
      idx[k++] = b; idx[k++] = d; idx[k++] = c;
    }
  }
  return idx;
}

export default function create({ gl, make, add, frame }: Kit): Scene {
  const petals = make(PETAL_VERT, PETAL_FRAG);
  const cores = make(CORE_VERT, CORE_FRAG);
  const filaments = make(FIL_VERT, FIL_FRAG);
  const points = make(POINT_VERT, POINT_FRAG);

  const petalIbo = gl.createBuffer();
  const petalIdx = buildGridIndices(P_SEGS_U, P_SEGS_V);
  gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, petalIbo);
  gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, petalIdx, gl.STATIC_DRAW);

  const coreIbo = gl.createBuffer();
  const coreIdx = buildGridIndices(CORE_U, CORE_V);
  gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, coreIbo);
  gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, coreIdx, gl.STATIC_DRAW);

  const empty = gl.createVertexArray();

  let fall = 0;
  let breath = 0;
  let dropBurst = 0;
  let tight = 0;
  let tear = 0;

  return {
    draw() {
      const dt = frame.dt;
      const speedAim = frame.signal
        ? (0.16 + frame.energy * 0.34 + frame.kick * 0.2 + frame.drop * 0.8) * (1 - frame.tension * 0.72)
        : 0.06;
      fall += speedAim * dt;
      const genBase = Math.floor(fall) % 4096;
      const fallFrac = fall - Math.floor(fall);

      const breathAim = Math.min(1.4, frame.kick * 1.15 + frame.bass * 0.20);
      breath += (breathAim - breath) * (1 - Math.exp(-dt / (breathAim > breath ? 0.032 : 0.17)));

      tight += (frame.tension - tight) * (1 - Math.exp(-dt / 0.28));

      const dropAim = frame.drop * frame.drop * (3 - 2 * frame.drop);
      dropBurst += (dropAim - dropBurst) * (1 - Math.exp(-dt / (dropAim > dropBurst ? 0.24 : 0.55)));
      const tearAim = Math.max(frame.drop > 0.05 ? Math.min(1, frame.drop * 1.2) : 0, tear * Math.exp(-dt / 2.2));
      tear += (tearAim - tear) * (1 - Math.exp(-dt / (tearAim > tear ? 0.22 : 0.9)));

      const applyShared = (set: ReturnType<typeof petals.use>) => {
        set.uFallFrac(fallFrac);
        set.uGenBase(genBase);
        set.uBreath(breath);
        set.uDropBurst(dropBurst);
        set.uTight(tight);
        set.uTear(tear);
      };

      gl.disable(gl.DEPTH_TEST);
      gl.disable(gl.CULL_FACE);
      add();
      gl.bindVertexArray(empty);

      applyShared(petals.use());
      gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, petalIbo);
      gl.drawElementsInstanced(gl.TRIANGLES, petalIdx.length, gl.UNSIGNED_SHORT, 0, TOTAL_PETALS);

      applyShared(cores.use());
      gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, coreIbo);
      gl.drawElementsInstanced(gl.TRIANGLES, coreIdx.length, gl.UNSIGNED_SHORT, 0, GENS);

      applyShared(filaments.use());
      gl.drawArraysInstanced(gl.TRIANGLE_STRIP, 0, FIL_SEGS * 2, TOTAL_FILAMENTS);

      // Dust adds its light; an eye covers what is behind it.
      gl.blendFuncSeparate(gl.ONE, gl.ONE_MINUS_SRC_ALPHA, gl.ZERO, gl.ONE);
      applyShared(points.use());
      gl.drawArrays(gl.POINTS, 0, TOTAL_POINTS);
    },
    dispose() {
      petals.dispose();
      cores.dispose();
      filaments.dispose();
      points.dispose();
      gl.deleteBuffer(petalIbo);
      gl.deleteBuffer(coreIbo);
      gl.deleteVertexArray(empty);
    },
  };
}
