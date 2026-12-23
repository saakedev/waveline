// Falling down something's throat, one wet fold after another. The folds are lids, then a valve, then a knotted ring,
// then gills. They swallow on every kick, close tight as the song builds, and at the far end an eye is waiting. When
// the drop tears them open, it is looking at you.
import type { Kit, Scene } from '../engine';
import { COMMON } from '../glsl';

const FRAG = `#version 300 es
precision highp float;
in vec2 uv;
out vec4 color;
uniform float openEnv, eyePast;
${COMMON}

// How far it has swallowed you, and how much of its teeth it shows.
uniform float pulled, bared;
const float SPACING = 1.55;
const int FOLDS = 11;

// Smooth cyclic blend weights over 4 distinct ways of closing:
// x = two eyelids, y = three valve folds, z = puckered iris, w = overlapping gills.
vec4 chapterWeights(float ch) {
  float c = mod(ch, 4.0);
  vec4 w;
  w.x = max(0.0, 1.0 - abs(c - 0.0)) + max(0.0, 1.0 - abs(c - 4.0));
  w.y = max(0.0, 1.0 - abs(c - 1.0));
  w.z = max(0.0, 1.0 - abs(c - 2.0));
  w.w = max(0.0, 1.0 - abs(c - 3.0));
  w = w * w * (3.0 - 2.0 * w);
  return w / max(w.x + w.y + w.z + w.w, 1e-4);
}

// Non-repeating winding spine so receding folds shift off-axis and invite you around the corner.
vec2 spine(float z) {
  return vec2(
    sin(z * 0.21) * 0.44 + sin(z * 0.089 + 1.3) * 0.30,
    cos(z * 0.165 + 0.5) * 0.23 + sin(z * 0.071 - 0.8) * 0.17
  );
}

// Exact signed distance to a sharp almond eye-slit formed by two curved eyelids.
// Negative = open dark gap inside; Positive = solid wet flesh lid.
float sdLids(vec2 q, float openH, float width, float skew) {
  float x = q.x / max(width, 0.05);
  float curve = max(0.0, 1.0 - x * x);
  float topY = openH * pow(curve, 0.78) + skew * x * 0.065 + 0.025 * sin(x * 3.1 + skew * 2.0) * curve;
  float botY = -openH * pow(curve, 0.82) * (0.92 + 0.12 * sin(skew * 4.0)) + skew * x * 0.04;
  float dVert = max(q.y - topY, botY - q.y);
  float dHorz = (abs(q.x) - width) * 0.92;
  return (dHorz > 0.0 && dVert < 0.0)
    ? length(vec2(dHorz, max(0.0, max(q.y - topY, botY - q.y))))
    : max(dVert, dHorz);
}

// Exact signed distance to three muscular curved heart-valve cusps parting in a sharp Y-slit.
float sdThreeFolds(vec2 q, float openR, float seed) {
  float r = length(q);
  float a = atan(q.y, q.x) + seed * 0.9;
  float wave = cos(a * 3.0 + 0.22 * sin(a * 3.0 + seed));
  // Sharper inner pinch between the three cusps reads unmistakably as a tricuspid valve, not bubbles.
  float cusp = pow(0.5 + 0.5 * wave, 1.15);
  // Three jaws that never open evenly: a torn mouth, not three petals.
  float uneven = .74 + .26 * sin(a + seed * 5.) + .1 * sin(a * 5. + seed * 11.);
  float rim = openR * (0.46 + 0.6 * cusp) * uneven;
  return (r - rim) * .9;
}

// Exact signed distance to a puckered iris-sphincter with irregular muscular radial pleats.
float sdIrisFold(vec2 q, float openR, float seed) {
  float r = length(q);
  float a = atan(q.y, q.x);
  float oval = mix(0.84, 1.18, 0.5 + 0.5 * cos(a * 2.0 + seed * 2.3));
  // Hardly pleated: with deep pleats the teeth turn into petals.
  float pleat = 0.05 * sin(a * 7.0 + seed * 4.1)
              + 0.07 * sin(a * 3.0 - seed * 3.3)
              + 0.05 * sin(a * 5.0 + seed * 1.7);
  float squeeze = clamp(1.0 - openR * 0.55, 0.18, 1.0);
  float rim = openR * oval * (1.0 + pleat * (0.55 + 0.9 * squeeze));
  return r - rim;
}

// Exact signed distance to staggered overlapping gill curtains sliding past an S-curved cleft.
float sdGills(vec2 q, float openW, float seed) {
  float y = q.y;
  float sCurve = sin(y * 2.3 + seed * 2.1) * 0.24 + cos(y * 4.1 - seed * 1.4) * 0.07;
  float sway = 0.12 * sin(y * 3.4 + seed * 3.0);
  float wLeft = openW * (0.78 + 0.28 * sin(y * 2.9 + seed * 1.3)) + sway;
  float wRight = openW * (0.82 + 0.24 * cos(y * 2.6 - seed * 2.4)) - sway;
  float dLeft = (sCurve - wLeft) - q.x;
  float dRight = q.x - (sCurve + wRight);
  float dEnds = (abs(y) - (openW * 2.2 + 0.55)) * 0.82;
  return max(max(dLeft, dRight), dEnds);
}

// Blend all 4 anatomical closing geometries seamlessly by chapter.
float foldSDF(vec2 q, float openAmt, vec4 cw, float seed, float closeBias) {
  float d = 0.0;
  float tilt = (seed - 0.5) * 0.65;
  if (cw.x > 0.002) {
    vec2 q0 = turn(tilt * 0.55) * q;
    float h = max(0.032, openAmt * 0.66 * (1.0 - closeBias * 0.45));
    float w = max(0.28, 0.72 + openAmt * 0.95);
    d += sdLids(q0, h, w, (seed - 0.5) * 1.8) * cw.x;
  }
  if (cw.y > 0.002) {
    vec2 q1 = turn(tilt * 1.4) * q;
    d += sdThreeFolds(q1, max(0.11, openAmt * 1.08), seed) * cw.y;
  }
  if (cw.z > 0.002) {
    vec2 q2 = turn(tilt * 0.9) * q;
    d += sdIrisFold(q2, max(0.09, openAmt * 0.84), seed) * cw.z;
  }
  if (cw.w > 0.002) {
    vec2 q3 = turn(tilt * 0.85 + 0.22 * sin(seed * 6.0)) * q;
    d += sdGills(q3, max(0.055, openAmt * 0.52), seed) * cw.w;
  }
  return d;
}

vec2 foldGrad(vec2 q, float openAmt, vec4 cw, float seed, float closeBias) {
  float e = 0.0035;
  float gx = foldSDF(q + vec2(e, 0.0), openAmt, cw, seed, closeBias) - foldSDF(q - vec2(e, 0.0), openAmt, cw, seed, closeBias);
  float gy = foldSDF(q + vec2(0.0, e), openAmt, cw, seed, closeBias) - foldSDF(q - vec2(0.0, e), openAmt, cw, seed, closeBias);
  vec2 g = vec2(gx, gy);
  float len = length(g);
  return len > 1e-5 ? g / len : vec2(0.0, 1.0);
}

// Sharp branching capillary fibers along the narrow backlit lip (zero polka-dot pattern!).
float capillaryVeins(vec2 q, float d, float seed) {
  vec2 nCoord = q * 7.5 + vec2(seed * 11.3, -seed * 7.9);
  float n1 = noise(nCoord);
  float n2 = noise(nCoord * 2.15 + vec2(3.4, -2.1) + n1 * 1.8);
  float ridge = abs(sin((n1 * 3.1 + n2 * 1.7) * 3.14159));
  return smoothstep(0.08, 0.42, ridge);
}

// Draw the haunting dark wet eye behind the last fold — dissolves into pure black, NO glass marble rim!
vec4 drawEye(vec2 screenP, vec2 center, float radius, float lookAmount, float tense, float openAmt) {
  vec2 e = (screenP - center) / max(radius, 0.001);
  float r = length(e);
  if (r > 1.15) return vec4(0.0);

  float z = sqrt(max(0.0, 1.0 - r * r));
  vec3 n = normalize(vec3(e, z + 0.001));

  // Gaze turns lazily aside until build-up tension pulls it straight toward you!
  vec2 idleGaze = vec2(sin(time * 0.23) * 0.46 + cos(time * 0.13) * 0.16, sin(time * 0.17 + 1.1) * 0.24);
  vec2 gaze = mix(idleGaze, vec2(0.0, -0.02), lookAmount);
  vec2 ip = e - gaze;
  float ir = length(ip);
  float ia = atan(ip.y, ip.x);

  // Subtle predatory pupil (narrows slightly as tension mounts; breathes gently with bass/kick).
  float pupilR = mix(0.24, 0.09, tense * 0.9) + kick * 0.03 + openAmt * .14;
  float irisR = 0.56;

  // Crisp spidery iris filaments echoing Fever's sharp luminous texture.
  float f1 = 0.5 + 0.5 * sin(ia * 34.0 + noise(vec2(ia * 4.0, ir * 9.0)) * 4.5);
  float f2 = 0.5 + 0.5 * cos(ia * 57.0 - ir * 18.0 + time * 0.14);
  float striation = pow(f1, 4.0) * 0.85 + pow(f2, 7.0) * 0.65;
  float irisMask = smoothstep(irisR + 0.015, irisR - 0.03, ir) * smoothstep(pupilR - 0.01, pupilR + 0.02, ir);
  float irisFall = smoothstep(irisR, pupilR * 1.15, ir);
  float irisRing = exp(-pow((ir - irisR * 0.95) * 24.0, 2.0));
  float pupilEdge = exp(-pow((ir - pupilR) * 34.0, 2.0));

  float band = clamp(0.14 + 0.72 * (0.5 + 0.5 * sin(ia + time * 0.12)) + ir * 0.22, 0.0, 1.0);
  vec2 h = heard(band, 0.10);
  float irisLit = (0.08 + 0.92 * striation) * (0.24 + h.x * 0.65 + h.y * 1.6 + tense * 0.45);
  vec3 irisCol = hue(band) * irisMask * irisLit * (0.36 + 0.34 * (1.0 - irisFall));
  irisCol += hue(0.68) * irisRing * (0.14 + 0.32 * tense + h.y * 0.55);
  irisCol += hue(0.08) * pupilEdge * (0.12 + kick * 0.42);

  // Outer sclera fades seamlessly to pure black — only a razor-faint crescent hints at the wet orb curvature.
  float fres = pow(1.0 - max(0.0, n.z), 7.0);
  vec3 rimCol = mix(hue(0.65), vec3(0.95, 0.97, 1.0), 0.35) * fres * 0.14 * smoothstep(0.1, 0.9, e.y - e.x * 0.3);

  // Blood in the white of it, more the longer it stares.
  float vein = noise(vec2(atan(e.y, e.x) * 7. + noise(e * 9.) * 1.6, r * 3.));
  float white = smoothstep(irisR, irisR + .06, ir) * smoothstep(1., .55, r);
  rimCol += hue(.03) * white * (pow(smoothstep(.42, .5, vein) * smoothstep(.58, .5, vein), 2.) * .8 + .05) * (.25 + tense * .9 + openAmt * .5 + kick * .3);
  // Tiny pinpoint razor-sharp corneal catchlight (no giant soft white marble blob!).
  vec3 v = vec3(0.0, 0.0, 1.0);
  vec3 lDir = normalize(vec3(-0.34, 0.44, 0.83));
  float glintMain = pow(max(0.0, dot(n, normalize(lDir + v))), 1400.0) * 5.;
  float glintTight = pow(max(0.0, dot(n, normalize(lDir + v))), 180.0) * 0.12;
  vec3 lDir2 = normalize(vec3(0.42, -0.32, 0.85));
  float glintSub = 0.;
  vec3 glintCol = mix(hue(centre), vec3(1.0), 0.84) * (glintMain + glintTight + glintSub);

  float orbCov = smoothstep(0.99, 0.86, r);
  float vis = clamp(0.16 + tense * 0.92 + openAmt * 0.35, 0.0, 1.0);
  return vec4((irisCol + rimCol * (1. - eyePast) + glintCol * (1. - eyePast)) * orbCov * vis * smoothstep(1., .55, eyePast), orbCov * vis * smoothstep(1., .55, eyePast));
}

void main() {
  vec2 p = (gl_FragCoord.xy - 0.5 * size) / min(size.x, size.y);
  float px = 1.0 / min(size.x, size.y);
  float portrait = step(size.x, size.y);
  float fovScale = mix(1.0, 0.86, portrait);
  p *= fovScale;

  // Visceral kick swallow lunge + organic breathing sway.
  float gulp = kick * (1.0 - rest);
  vec2 camSway = vec2(
    sin(time * 0.24) * 0.055 + gulp * 0.036 * sin(cue * 1.57) + rest * 0.05,
    cos(time * 0.19) * 0.042 - gulp * 0.042 + rest * 0.045
  );
  float camZoom = 1.0 + gulp * 0.16;
  vec2 sp = (p - camSway) / camZoom;

  float zCam = travel * .8 + pulled;
  float tense = smoothstep(0.0, 1.0, tension);
  float openD = smoothstep(0.0, 1.0, openEnv);
  vec4 cw = chapterWeights(chapter);

  // Eye occasionally peeks from behind the last fold, locking onto you strongly at end of build-up!
  float eyeCycle = smoothstep(0.45, 0.94, sin(time * 0.22 + 0.4) * 0.5 + 0.5);
  float eyeAwake = clamp(max(eyeCycle * 0.72, smoothstep(0.15, 0.85, tense)) + openD * 0.55, 0.0, 1.0);
  // On drop, pull right past the smaller ominous eye!
  float eyeDz = mix(9.4 - tense * 1.5, 0.55, clamp(eyePast * 1.25, 0.0, 1.0));
  vec2 eyeCenter = (spine(zCam + eyeDz) - spine(zCam)) * (1.75 / max(eyeDz, 1.6));
  float eyeRadius = (0.86 / max(eyeDz + 0.75, 0.9)) * (1.35 + tense * 1.3 + eyePast * 2.4);
  float eyeLook = smoothstep(0.32, 0.9, tense);

  vec3 acc = vec3(0.0);
  float trans = 1.0;
  bool eyeDrawn = false;

  float baseIndex = floor(zCam / SPACING);
  float phase = zCam - baseIndex * SPACING;

  // Front-to-back exact-SDF compositing across 11 sculpted parting folds (ZERO stair-steps!).
  for (int i = 0; i < FOLDS; i++) {
    float fi = float(i);
    float dz = (fi + 0.55) * SPACING - phase;
    if (dz < 0.38) continue;

    if (!eyeDrawn && eyeDz < dz && eyeAwake > 0.05) {
      vec4 eye = drawEye(sp, eyeCenter, eyeRadius, eyeLook, tense, openD);
      acc += trans * eye.rgb * eyeAwake;
      trans *= (1.0 - eye.a * 0.94 * eyeAwake);
      eyeDrawn = true;
    }

    float foldId = baseIndex + fi;
    float seed = hash1(foldId * 13.71 + 4.1);
    float seed2 = hash1(foldId * 27.13 + 9.4);
    float zFold = foldId * SPACING;

    float persp = (dz + 0.55) / 2.25;
    vec2 cOff = (spine(zFold) - spine(zCam)) * 0.58;
    vec2 q = (sp * persp) - cOff * 0.38;

    float rot = (seed - 0.5) * 1.15 + sin(zFold * 0.17) * 0.35 + time * 0.025 * (seed2 - 0.5);
    q = turn(rot) * q;

    // Peristaltic kick swallow wave travelling down the folds by age = distance.
    float age = clamp(max(0.0, dz - 0.3) / 4.2, 0.0, 4.0);
    vec2 kHist = (heard(0.02, age) + heard(0.055, age) + heard(0.09, age)) * 0.3333;
    float waveSqueeze = clamp(kHist.y * 1.9 + kHist.x * 0.06 * (1.0 - rest), 0.0, 1.0);
    float nearSwallow = gulp * exp(-pow((dz - 1.35) * 0.85, 2.0));
    float sq = clamp(max(waveSqueeze, nearSwallow * 1.3), 0.0, 1.0) * (1.0 - rest * 0.85);

    // Tension closes all folds tight into parted slits; drop flings them wide open!
    float activeTight = tense * (1.0 - openD * 0.92);
    float openBase = mix(0.84, 0.25, activeTight) + openD * 1.35;
    float openAmt = max(0.06, openBase * (1.0 - sq * 0.66) + (seed2 - 0.5) * 0.18);

    float d = foldSDF(q, openAmt, cw, seed, sq);
    // Exact sub-pixel anti-aliasing + silky optical DoF softening for very close foreground folds!
    float dofBlur = smoothstep(2.0, 0.5, dz) * 0.055 + smoothstep(10.5, 17.0, dz) * 0.02;
    float aa = max(px * persp * fovScale * 1.25, 0.0018) + dofBlur;
    // Energy conservation keeps out-of-focus foreground folds dark & moody instead of bright foggy slabs!
    float dofDim = 1.0 / (1.0 + dofBlur * 85.0);

    float nearFade = smoothstep(0.42, 1.28, dz);
    float farFade = exp(-dz * dz * 0.0155);
    float vis = nearFade * farFade;

    // Teeth: they grow in from the lip, each its own length, hooked, and turned towards the way out.
    float angT = atan(q.y, q.x), reachT = (.2 + .16 * seed2) * bared * (1. + sq * .5);
    // Never so long that they fill the hole: there is always somewhere dark left to fall into.
    reachT = min(reachT, max(0., length(q) - d) * .36);
    if (d < aa && d > -reachT * 1.5 && bared > .02) {
      float many = 17. + floor(seed * 9.) + floor(cw.z * 14.), into_ = clamp(-d / max(reachT, 1e-3), 0., 1.6);
      float cellT = (angT + into_ * .16 * (seed - .5)) / 6.2831853 * many + seed * 7., idT = floor(cellT), midT = fract(cellT) - .5;
      float longT = .45 + .75 * hash1(idT * 7.7 + foldId * 3.1);
      float along = into_ / longT, halfT = .44 * pow(max(0., 1. - along), .7);
      float wideT = length(q) * 6.2831853 / many;
      float tooth = smoothstep(aa, -aa, (abs(midT + (hash1(idT + foldId) - .5) * .2) - halfT) * wideT) * step(along, 1.);
      if (tooth > .002) {
        float round_ = clamp(midT / max(halfT, .02), -1., 1.), bend = sqrt(max(0., 1. - round_ * round_));
        vec2 hT = heard(clamp(.1 + .8 * hash1(idT * 3.3), 0., 1.), dz * .12);
        vec3 bone = mix(hue(.2 + .5 * seed), vec3(1.), .5 * exp(-max(0., dz) * .35));
        float shine = pow(max(0., .8 * bend + .5 * round_), 14.);
        vec3 toothCol = bone * ((.05 + .3 * smoothstep(-.6, .9, round_ * sin(travel * .16) + bend * .4)) * smoothstep(-.15, .7, along) + shine * .5) * (.35 + hT.x * .5 + hT.y * 1.1) + hue(.02) * .1 * smoothstep(.35, 0., along);
        acc += trans * toothCol * tooth * vis * dofDim * 1.5 * exp(-max(0., dz - 1.) * .16);
        trans *= 1. - tooth * nearFade;
      }
    }
    float cov = smoothstep(-aa, aa, d);
    if (cov < 0.002) continue;

    // Early out for deep solid pitch-black flesh interior (> 0.34 behind the lip -> PURE BLACK!).
    if (d > 0.62 + dofBlur * 2.0) {
      acc += vec3(0.0);
      trans *= (1.0 - cov * nearFade);
      if (trans < 0.006) break;
      continue;
    }

    vec2 g = foldGrad(q, openAmt, cw, seed, sq);
    float lipW = 0.072 + sq * 0.02;
    float uLip = clamp(d / lipW, 0.0, 1.0);
    float nz = sqrt(max(0.03, uLip * (2.0 - uLip)));
    float ang = atan(q.y, q.x);
    float rip = sin(ang * 13.0 + d * 18.0 + seed * 12.0) * 0.045;
    vec3 n = normalize(vec3(g * (1.0 - nz) + vec2(-g.y, g.x) * rip * (1.0 - uLip * 0.7), nz));

    // Pitch band races along each rim perimeter AND down the receding passage by age!
    float rimTravel = ang * 0.5 + seed * 1.57 + 0.18 * sin(zFold * 0.31);
    float band = clamp(0.04 + 0.92 * abs(sin(rimTravel)), 0.02, 0.98);
    vec2 h = heard(band, age * 0.55);
    float noteHit = h.y;
    float noteLoud = h.x;

    // Sharp ultra-thin electric rim filament (Fever sharpness!).
    float rimThin = exp(-pow(max(0.0, d) / (0.013 + dofBlur * 1.1), 1.75));
    float rimTight = exp(-pow(max(0.0, d) / (0.0048 + dofBlur * 0.8), 2.1));

    // Very narrow backlit translucent edge fading rapidly to pure true black (no muddy brown walls!).
    float memBand = exp(-max(0.0, d) * 18.5) * smoothstep(0.0, 0.012, d);
    memBand *= (0.35 + 0.65 * capillaryVeins(q, d, seed));

    float lAng = sin(travel * 0.16 + time * 0.09) * 1.2 + 0.6;
    vec3 lDir = normalize(vec3(cos(lAng) * 0.72, sin(lAng) * 0.68, -0.58));
    vec3 v = vec3(0.0, 0.0, 1.0);
    float backDot = pow(clamp(dot(-n, lDir) * 0.6 + 0.4, 0.0, 1.0), 2.2);
    float spec = pow(max(0.0, dot(n, normalize(lDir + v))), 140.0) * 2.2;
    float sideLight = 0.2 + 0.8 * smoothstep(-0.4, 0.72, dot(g, -lDir.xy));

    vec3 localCol = hue(band);
    // Boost contrast between silent dark rims and struck notes racing down the throat!
    float musicAmp = 0.09 + noteLoud * noteLoud * 0.68 + noteHit * noteHit * 2.6 + sq * 0.2;
    float restGlow = rest * 0.10 * (0.45 + 0.55 * sin(dz * 0.55 - time * 0.65 + ang));

    vec3 memCol = localCol * memBand * (0.35 + 0.65 * backDot) * sideLight * (musicAmp * 0.48 + restGlow);
    vec3 rimCol = mix(localCol, vec3(0.95, 0.97, 1.0), 0.36) * rimTight * (0.34 + musicAmp * 0.92) * sideLight * 1.45;
    rimCol += localCol * rimThin * (0.20 + noteHit * 1.4 + sq * 0.25) * sideLight * 0.62;
    // Muscle under the skin, running away from the opening, lit only by what runs along it.
    float fibre = noise(vec2(ang * 21. + seed * 40. + sin(d * 9.) * .8, d * 5. + seed * 7.));
    fibre = pow(smoothstep(.3, .85, fibre), 2.);
    vec3 meat = mix(hue(.04), localCol, .35) * fibre * exp(-max(0., d) * 5.5) * smoothstep(0., .03, d) * smoothstep(.6, .18, d + .16 * noise(vec2(ang * 9., seed * 31.))) * sideLight * (.05 + noteLoud * noteLoud * .5 + noteHit * noteHit * 1.1 + sq * .15 + tense * .12);
    vec3 specCol = mix(localCol, vec3(0.95, 0.98, 1.0), 0.48) * spec * (1.0 - uLip * 0.65) * (0.4 + sq * 0.85);

    // ---- Irregular clusters of glistening moisture beads clinging along the wet rim ----
    float beadCell = (ang + 3.14159) * 6.5 + seed * 19.0;
    float beadIdx = floor(beadCell);
    float bHash = hash1(beadIdx * 17.3 + foldId * 31.7);
    float bJitter = (hash1(beadIdx * 43.1 + foldId * 11.9) - 0.5) * 0.68;
    float beadFrac = fract(beadCell) - 0.5 - bJitter;
    float beadOn = step(0.66, bHash);
    float beadDist = length(vec2(beadFrac * 0.085, d - (0.008 + bHash * 0.022)));
    float beadSize = (0.0032 + 0.0042 * (bHash - 0.66) * 3.0) * 1.;
    float bead = beadOn * exp(-pow(beadDist / max(beadSize, 0.0024), 2.0));
    float beadPulse = (0.25 + noteHit * 3.4 + sq * 1.5) / (1. + dofBlur * 400.);
    vec3 beadCol = mix(localCol, vec3(1.0), 0.68) * bead * beadPulse * 3.6;

    // Combine with soft-knee cap on broad glow and energy-conserving DoF dim.
    vec3 lit = (meat + memCol / (1.0 + memCol * 0.55) + rimCol + specCol + beadCol) * dofDim * vis;

    acc += trans * lit * cov;
    trans *= (1.0 - cov * nearFade);
    if (trans < 0.006) break;
  }

  if (!eyeDrawn && eyeAwake > 0.05 && trans > 0.01) {
    vec4 eye = drawEye(sp, eyeCenter, eyeRadius, eyeLook, tense, openD);
    acc += trans * eye.rgb * eyeAwake;
  }

  color = vec4(acc, 1.0);
}`;

export default function create({ make, full, solid, frame }: Kit): Scene {
  const scene = make(null, FRAG);
  let openEnv = 0;
  let eyePast = 0;
  let owed = 0;
  let pulled = 0;
  let bared = .4;

  return {
    draw() {
      if (frame.dt > 0) {
        // It swallows on the beat: a gulp drags you past the next ring of teeth, and then it holds you there.
        if (frame.beat && frame.tension < .7) owed += .22 + frame.energy * .4;
        owed += frame.dt * frame.drop * 3.4;
        const gulp = owed * (1 - Math.exp(-frame.dt / .22));
        owed -= gulp;
        pulled += gulp;
        const show = frame.rest > .5 ? .35 : .7 + frame.energy * .25 + frame.tension * .45;
        bared += (show - bared) * (1 - Math.exp(-frame.dt / .4));
        const rate = frame.drop > openEnv ? 0.52 : 1.0;
        openEnv += (frame.drop - openEnv) * (1 - Math.exp(-frame.dt / rate));
        if (frame.drop > 0.45) {
          eyePast = Math.min(1, eyePast + frame.dt * 0.72);
        } else {
          eyePast *= Math.exp(-frame.dt / 0.9);
        }
      }
      solid();
      const set = scene.use();
      set.openEnv(openEnv);
      set.eyePast(eyePast);
      set.pulled(pulled);
      set.bared(bared);
      full();
    },
    dispose() {
      scene.dispose();
    },
  };
}
