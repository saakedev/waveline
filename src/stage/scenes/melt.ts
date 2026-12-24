// Melt: a monumental face sculpted from wet blacklight contour bands that never stops melting.
// Architecture (3 fast passes, zero redundant height-field evaluation):
//   1. SCULPT_FRAG -> surf target (height, ao, eyeMask, mouthMask) — evaluated once per pixel
//   2. ADVECT_FRAG -> fb pair (melted feedback buffer advected down off the chin, spiraling into eyes, bursting on drops)
//   3. DISPLAY_FRAG -> canvas (full-res 3D relief shading from 3 surf texel reads, wet speculars, sharp bands, foreground drips)
import type { Kit, Scene } from '../engine';
import { COMMON } from '../glsl';

const MAX_SURF = 960;
const MAX_FB = 512;

// Shared GLSL helpers (strictly spec-compliant: smoothstep always has edge0 < edge1).
const HELPERS = `
const float PI = 3.14159265;
const float TAU = 6.28318530;

// Spec-compliant falling step (avoids undefined behavior of smoothstep(hi, lo, x) in GLSL ES 3.00).
float fall(float hi, float lo, float x) {
  return 1. - smoothstep(lo, hi, x);
}
float fbm2(vec2 p) {
  return .62 * noise(p) + .38 * noise(mat2(1.65, 1.15, -1.15, 1.65) * p + 7.3);
}
`;

const BANDS = `
${HELPERS}
// How far the bands and the eyes have run. Added up picture by picture: time multiplied by something that changes
// would race the faster the longer it has been on.
uniform vec2 gone;

// Compute psychedelic blacklight contour bands, counter-rotating eye spirals, and throat echoes from baked surf data.
vec3 evalBands(vec2 p, vec4 surf, vec2 eyeC, float flowT, float bandFreq, float pull, float burst, float blink, float restVal, float dripExtra, float isTwins, out float ridgeOut) {
  float h = surf.r;
  float ao = surf.g;
  float eyeMask = surf.b;
  float mouthMask = surf.a;
  ridgeOut = 0.;
  // Strict true-black mask: nothing renders outside the sculpted face & drips.
  float edgeMask = smoothstep(.018, .062, h);
  if (edgeMask < .002 && eyeMask < .02) return vec3(0.);

  // Slow marbled oil warp that never loops — stronger on forehead/cheeks, tighter near eyes/lips so face stays crisp.
  float featKeep = clamp(eyeMask + mouthMask + fall(.14, .02, length(p - vec2(0., -.11))) * .8, 0., 1.);
  float marbleAmt = mix(1.0, .34, featKeep);
  vec2 w = vec2(
    fbm2(p * 2.15 + vec2(flowT * .14, -flowT * .10)),
    fbm2(p * 2.15 + vec2(4.7 - flowT * .09, 2.3 + flowT * .12))
  ) - .5;
  w *= marbleAmt;

  // Build-up pulls bands inward and straight toward the two eyes.
  float eDistL = length(p - vec2(-eyeC.x, eyeC.y));
  float eDistR = length(p - vec2(eyeC.x, eyeC.y));
  float eDist = min(eDistL, eDistR);
  float dripZone = fall(-.22, -.88, p.y) * fall(.62, .05, abs(p.x)) * edgeMask;

  // Contour coordinate = 3D relief height + flowing lava phase + marbled warp + eye suction during build-up.
  float lavaFlow = -gone.x + p.y * (.50 + dripZone * 1.15);
  float phase = h * bandFreq + lavaFlow + (w.x * 1.25 + w.y * .95) * mix(1.0, .28, pull) + pull * eDist * 6.8;

  float fBand = fract(phase);
  // Crisp silk-screened 1960s blacklight bands with WIDE pure-black valleys between them (>= 58% black!).
  float duty = mix(.33, .19, pull);
  float edge = .042;
  float halfD = duty * .5;
  float bandMask = smoothstep(.5 - halfD - edge, .5 - halfD + edge, fBand)
                 * fall(.5 + halfD + edge, .5 + halfD - edge, fBand);
  float bevel = sin(clamp((fBand - (.5 - halfD)) / max(duty, .05), 0., 1.) * PI);
  bandMask *= .48 + .52 * bevel;

  // Low notes live low/outer near hue(0.); high notes shimmer high/near eyes near hue(1.).
  float bandId = fract(floor(phase) * .231 + h * .76 + clamp((p.y + .72) * .62, 0., 1.) * .42);
  // Music visibly travels along the bands downward off the chin and outward across the face.
  float age = clamp(max(0., .68 - p.y) * 1.15 + length(p) * .42 + abs(w.x) * .45, 0., 3.2);
  vec2 hd = heard(bandId, age);
  float played = hd.y * hd.y * 1.95 + hd.x * .35;
  played = played / (1. + played * .60);

  vec3 col = hue(fract(bandId * .95 + w.y * .22));
  // Subtle iridescent marbled ribbon highlight inside bright bands.
  float fine = smoothstep(.72, .96, sin(phase * TAU * 2. + w.x * 5.2));
  col = mix(col, hue(fract(bandId + .42)), fine * .32 * (1. - restVal * .7));

  // Steady base light keeps flash guard quiet while notes race vividly along every band.
  vec3 outCol = col * bandMask * (.44 + .58 * played);

  // Drop bursts dark cracks open right along the contour band seams!
  if (burst > .01) {
    float crack = fall(.18, .02, abs(fBand - .05)) * burst;
    outCol *= 1. - crack * .95;
    outCol += hue(fract(bandId + .5)) * fall(.042, .0, abs(fBand - .09)) * burst * .78;
  }

  // Hypnotic counter-rotating spiral irises inside deep shadowed eye sockets.
  if (eyeMask > .02) {
    float eyeSide = p.x < 0. ? -1. : 1.;
    vec2 eUV = (p - vec2(eyeSide * eyeC.x, eyeC.y)) / (isTwins > .5 ? .105 : .120);
    float r = max(length(eUV), .02);
    float ang = atan(eUV.y, eUV.x);
    float spin = gone.y * eyeSide;
    float sPhase = log(r) * 3.1 + (ang * 3. + spin) / TAU;
    float sBand = smoothstep(.05, .42, sin(sPhase * TAU));
    // Crisp dilated black pupil staring dead at the viewer.
    float pupil = smoothstep(.23 - pull * .07, .35 - pull * .07, r);
    // Dark sclera edge keeps the eye reading as an ominous almond eye.
    float scleraFade = fall(1.10, .72, r);
    vec2 eh = heard(clamp(.62 + .34 * fract(sPhase), 0., 1.), clamp(r * 1.4, 0., 2.5));
    vec3 eyeCol = hue(fract(.66 + .38 * fract(sPhase * 1.3) + w.x * .14));
    float irisRing = exp(-pow((r - .44) / .09, 2.)) * (.65 + .85 * eh.y);
    vec3 iris = (eyeCol * sBand * (.85 + .95 * eh.y) + hue(fract(.88 + .12 * eh.x)) * irisRing) * pupil * scleraFade;
    // Deep black border right under upper eyelid.
    float lidShadow = fall(.52, -.30, eUV.y);
    outCol = mix(outCol * .08, iris * (1.38 - restVal * .7) * (.42 + .58 * lidShadow), eyeMask * (1. - blink * .92));
  }

  // Singing mouth cavity: pitch-black throat with faint receding echoes of the mids.
  if (mouthMask > .04) {
    vec2 mh = heard(.48 + .15 * sin(p.x * 7.), clamp((1. - mouthMask) * .8, 0., 2.));
    float throat = fall(.82, .18, fract(length(p - vec2(0., -.37)) * 12. + flowT * 1.1));
    vec3 echo = hue(.08 + .24 * mh.x) * throat * (.03 + .24 * mh.y * mh.y) * mouthMask;
    outCol = mix(outCol * .04, echo, mouthMask * .96);
  }

  // Glossy vertical lava bands running down the dripping stalactites off the chin.
  if (dripZone > .05) {
    float dBand = fract(p.y * 4.4 - flowT * .72 + sin(p.x * 14.) * .85);
    float dLine = smoothstep(.30, .62, dBand) * fall(.95, .74, dBand);
    vec2 dh = heard(clamp(.05 + .25 * abs(p.x), 0., 1.), clamp(abs(p.y) * 1.25, 0., 3.));
    outCol += hue(fract(.04 + .26 * dLine + p.y * .15)) * dLine * dripZone * (.22 + .38 * dh.y) * (.65 + dripExtra * .55);
  }

  ridgeOut = bandMask * edgeMask;
  return outCol * ao * edgeMask;
}
`;

// Pass 1: Bake the 3D relief height field, ambient occlusion, eye mask, and mouth mask ONCE per pixel.
const SCULPT_FRAG = `#version 300 es
precision highp float;
in vec2 uv; out vec4 color;
${COMMON}
${HELPERS}
uniform vec4 forms;      // fromId, toId, morph, rest
uniform vec4 motion;     // flowT, wobble, jaw, eyeOpen
uniform vec4 state;      // blink, bandFreq, pull, burst
uniform vec4 cam;        // offX, offY, zoom, dripExtra
uniform vec4 plunge;     // active(0..1), eyeSide(-1/+1), oldForm, newForm
uniform vec2 aspectFit;

// Safe smooth max that NEVER inflates pure-black zero background!
float smax0(float a, float b, float k) {
  if (a <= .001) return b;
  if (b <= .001) return a;
  float h = max(k - abs(a - b), 0.) / k;
  return max(a, b) + h * h * k * .25;
}
float bump(vec2 p, vec2 c, vec2 r, float z) {
  vec2 q = (p - c) / r;
  return z * exp(-dot(q, q));
}
float ridge(vec2 p, vec2 a, vec2 b, float r, float zA, float zB) {
  vec2 pa = p - a, ba = b - a;
  float t = clamp(dot(pa, ba) / max(dot(ba, ba), 1e-5), 0., 1.);
  float d = length(pa - ba * t) / r;
  return mix(zA, zB, t) * exp(-d * d * 1.45);
}
float rim(vec2 p, vec2 c, vec2 r, float width, float z) {
  float d = length((p - c) / r) - 1.;
  return z * exp(-(d * d) / max(width * width, 1e-4));
}

// Form 0: Sovereign human face mask (extracted so Legion can reuse it without GLSL recursion).
vec4 formMaskBase(vec2 p, float jaw, float eyeOpen, float blink) {
  vec2 m = vec2(abs(p.x), p.y);
  float h = 0., ao = 1., eyeM = 0., mouthM = 0.;
  float stretch = jaw * .16;
  // Broad, monumental cranial mask.
  vec2 hq = (p - vec2(0., .06 - stretch * .30)) / vec2(.66, .82 + stretch * .52);
  float r2 = dot(hq, hq);
  h = r2 < 1. ? .56 * sqrt(max(0., 1. - r2)) : 0.;
  float narrow = mix(.72, 1.04, smoothstep(-.74 - stretch, .16, p.y));
  vec2 jq = (p - vec2(0., -.20 - stretch * .32)) / vec2(.56 * narrow, .64 + stretch * .42);
  float jr2 = dot(jq, jq);
  float jh = jr2 < 1. ? .46 * (1. - jr2) * fall(.52, .08, jq.y) : 0.;
  h = smax0(h, jh, .14);
  if (h < .004) return vec4(0., 1., 0., 0.);
  // Subtle forehead dome + sunken temples for skull-under-skin weight.
  h += bump(p, vec2(0., .44), vec2(.42, .26), .16);
  h -= bump(m, vec2(.52, .26), vec2(.16, .24), .16);
  // Fierce regal brow ridge.
  h += ridge(m, vec2(.02, .25), vec2(.38, .29), .078, .17, .12);
  h += ridge(m, vec2(.38, .29), vec2(.49, .18), .068, .12, .06);
  // Deep cavernous orbital sockets.
  float sock = bump(m, vec2(.24, .11), vec2(.16, .108), .38);
  h -= sock; ao *= 1. - smoothstep(.04, .30, sock) * .78;
  // Sculpted high cheekbones sweeping sharply back.
  h += ridge(m, vec2(.18, -.06), vec2(.48, .02), .095, .17, .12);
  // Hollow lower cheeks for dramatic blacklight shading.
  h -= bump(m, vec2(.36, -.28), vec2(.16, .20), .14);
  ao *= 1. - bump(m, vec2(.36, -.28), vec2(.16, .20), .38);
  // Strong straight nose bridge, rounded tip, flared nostrils, black nostril caves.
  h += ridge(p, vec2(0., .25), vec2(0., -.11), .056, .13, .28);
  h += bump(p, vec2(0., -.12), vec2(.072, .060), .18);
  h += bump(m, vec2(.086, -.145), vec2(.048, .040), .10);
  float nos = bump(m, vec2(.046, -.175), vec2(.026, .018), .19);
  h -= nos; ao *= 1. - smoothstep(.02, .13, nos) * .92;
  // Philtrum & full parted singing lips.
  h -= bump(p, vec2(0., -.245), vec2(.032, .044), .048);
  float my = -.37 - jaw * .08, mh = .034 + jaw * .138, mw = .188 - jaw * .016;
  float mLen = length((p - vec2(0., my)) / vec2(mw, mh));
  h += ridge(m, vec2(0., my + mh * .86), vec2(mw * .95, my + .008), .046, .15, .055);
  h += ridge(m, vec2(0., my - mh * .94), vec2(mw * .90, my - .015), .052, .165, .055);
  float hole = fall(1.02, .30, mLen);
  h -= hole * (.30 + jaw * .34);
  mouthM = fall(.96, .52, mLen) * smoothstep(.01, .085, mh);
  ao *= 1. - mouthM * .96;
  // Subtle upper teeth glint ridge inside wide open mouth.
  float teeth = smoothstep(.03, .14, jaw) * smoothstep(.13, .0, abs(p.x)) * exp(-pow((p.y - (my + mh * .68)) / .018, 2.));
  h += teeth * .055 * (.6 + .4 * cos(p.x * 90.));
  // Strong sculpted chin.
  h += bump(p, vec2(0., -.60 - jaw * .17), vec2(.17, .12), .20);
  // Fierce almond eyes + sculpted eyelid folds.
  float openA = clamp(eyeOpen * (1. - blink * .94), .02, 1.15);
  float lidH = .016 + openA * .066;
  vec2 ep = turn(-.12) * (m - vec2(.24, .115));
  ep /= vec2(.132, lidH);
  float eR = length(vec2(ep.x, ep.y - .18 * (1. - ep.x * ep.x) * .28));
  eyeM = fall(1.02, .56, eR) * smoothstep(.04, .16, openA);
  h += rim(turn(-.12) * (m - vec2(.24, .115)), vec2(0.), vec2(.138, lidH * 1.18), .28, .095 * (.5 + .5 * openA));
  h += eyeM * .10 * max(0., 1. - eR * eR * .6);
  float lash = exp(-pow((m.y - .112 + .022 * pow((m.x - .24) / .12, 2.)) / .012, 2.)) * fall(.14, .08, abs(m.x - .24));
  h -= lash * blink * .07; ao *= 1. - lash * blink * .80;
  h *= smoothstep(.015, .09, h);
  return vec4(max(0., h), clamp(ao, 0., 1.), clamp(eyeM, 0., 1.), clamp(mouthM, 0., 1.));
}

// Evaluate one of the 5 iconic forms -> vec4(height, ao, eyeMask, mouthMask).
vec4 evalForm(int id, vec2 p, float jaw, float eyeOpen, float blink) {
  vec2 m = vec2(abs(p.x), p.y);
  float h = 0., ao = 1., eyeM = 0., mouthM = 0.;

  if (id == 0) {
    return formMaskBase(p, jaw, eyeOpen, blink);
  } else if (id == 1) {
    // Form 1: Cathedral skull — cavernous black orbits, sharp zygomatic arches, nasal aperture, teeth grin.
    float stretch = jaw * .20;
    vec2 cr = (p - vec2(0., .16)) / vec2(.62, .68);
    h = dot(cr, cr) < 1. ? .62 * sqrt(max(0., 1. - dot(cr, cr))) : 0.;
    vec2 fc = (p - vec2(0., -.24 - stretch * .3)) / vec2(.38, .44 + stretch * .25);
    h = smax0(h, dot(fc, fc) < 1. ? .48 * (1. - dot(fc, fc)) : 0., .14);
    vec2 md = (p - vec2(0., -.54 - stretch * .6)) / vec2(.32, .22);
    h = smax0(h, dot(md, md) < 1. ? .42 * (1. - dot(md, md)) : 0., .11);
    if (h < .004) return vec4(0., 1., 0., 0.);
    h -= bump(m, vec2(.52, .18), vec2(.16, .22), .24);
    h += ridge(m, vec2(.04, .28), vec2(.38, .22), .07, .22, .18);
    h -= bump(p, vec2(0., .24), vec2(.06, .06), .08);
    vec2 orbP = (m - vec2(.225, .07)) / vec2(.155, .135);
    float orbD = length(orbP + vec2(0., .12 * orbP.x * orbP.x));
    float orbit = fall(1.08, .35, orbD);
    h -= orbit * .58;
    h += rim(m, vec2(.225, .07), vec2(.17, .148), .22, .14);
    ao *= 1. - smoothstep(.2, .85, orbit) * .90;
    eyeM = fall(.74, .28, orbD) * clamp(.3 + eyeOpen * .75, .25, 1.) * (1. - blink * .85);
    h += ridge(m, vec2(.19, -.08), vec2(.50, -.04), .068, .24, .18);
    h -= bump(m, vec2(.36, -.26), vec2(.14, .16), .28);
    ao *= 1. - bump(m, vec2(.36, -.26), vec2(.15, .17), .66);
    vec2 np = vec2(m.x, (p.y + .105) * 1.15);
    float noseH = fall(1.05, .3, length(vec2(np.x / (.085 - max(0., np.y) * .42), np.y / .115)));
    h -= noseH * .44; ao *= 1. - noseH * .94;
    h += ridge(p, vec2(0., .19), vec2(0., .01), .036, .16, .13);
    float gy = -.37 - stretch * .35, gh = .052 + jaw * .135;
    float grin = fall(1.02, .45, length((p - vec2(0., gy)) / vec2(.25, gh)));
    float teeth = fall(.28, .20, abs(p.x)) * (fall(.045, .0, abs(p.y - (gy + gh * .88))) + fall(.045, .0, abs(p.y - (gy - gh * .88))));
    h += teeth * (.5 + .5 * cos(p.x * 88.)) * .12;
    h -= grin * .48;
    mouthM = grin * smoothstep(.02, .08, gh);
    ao *= 1. - mouthM * .94;
    h += bump(p, vec2(0., -.58 - stretch * .55), vec2(.16, .10), .18);
  } else if (id == 2) {
    // Form 2: The Beast — swept curved horns, sleek predator ears, wide slanted eyes, muzzle, fanged roar.
    float stretch = jaw * .15;
    vec2 sq = (p - vec2(0., .08)) / vec2(.68, .54);
    h = dot(sq, sq) < 1. ? .52 * sqrt(max(0., 1. - dot(sq, sq))) : 0.;
    vec2 nq = (p - vec2(0., -.24 - stretch * .25)) / vec2(.35, .44 + stretch * .3);
    h = smax0(h, dot(nq, nq) < 1. ? .50 * sqrt(max(0., 1. - dot(nq, nq))) : 0., .15);
    float horn = ridge(m, vec2(.26, .40), vec2(.52, .68), .105, .30, .20) + ridge(m, vec2(.52, .68), vec2(.64, .92), .062, .18, .08);
    h = smax0(h, horn, .12);
    // Sleek angled lynx/demon ears sweeping up and back (no round bear ears!).
    h = smax0(h, ridge(m, vec2(.44, .22), vec2(.72, .56), .088, .22, .055), .12);
    if (h < .004) return vec4(0., 1., 0., 0.);
    h += sin(length(m - vec2(.26, .40)) * 30.) * .022 * smoothstep(.08, .24, horn);
    h += ridge(m, vec2(.04, .14), vec2(.48, .34), .078, .19, .16);
    vec2 ep = turn(-.28) * (m - vec2(.28, .14));
    float openA = clamp(eyeOpen * (1. - blink * .92), .03, 1.15);
    float lidH = .022 + openA * .076;
    float eR = length(ep / vec2(.15, lidH));
    h -= bump(ep, vec2(0.), vec2(.18, .115), .30);
    h += rim(ep, vec2(0.), vec2(.155, lidH * 1.15), .26, .10);
    eyeM = fall(1.04, .56, eR) * smoothstep(.03, .16, openA);
    h += eyeM * .14;
    ao *= 1. - smoothstep(.08, .26, bump(ep, vec2(0.), vec2(.17, .11), .30)) * .74;
    h += ridge(p, vec2(0., .24), vec2(0., -.24), .075, .14, .26);
    h += bump(m, vec2(.12, -.28), vec2(.095, .068), .14);
    float np = bump(p, vec2(0., -.22), vec2(.075, .048), .22);
    h -= np * .85; ao *= 1. - smoothstep(.04, .18, np) * .88;
    float my = -.42 - jaw * .08, mh = .034 + jaw * .155;
    float hole = fall(1.02, .35, length((p - vec2(0., my)) / vec2(.22, mh)));
    h -= hole * (.34 + jaw * .32);
    mouthM = hole * smoothstep(.015, .08, mh);
    ao *= 1. - mouthM * .94;
    h += bump(m, vec2(.11, my + mh * .65), vec2(.022, .055), .16) * smoothstep(.04, .18, jaw);
    h += ridge(p, vec2(0., -.58 - stretch), vec2(0., -.78 - stretch), .12, .18, .08);
  } else if (id == 3) {
    // Form 3: Two unmistakably sculpted HUMAN FACES IN PROFILE with rounded craniums facing across a black chalice chasm!
    float side = p.x < 0. ? -1. : 1.;
    float my = -.20 - jaw * .04;
    float y = p.y + side * .025;
    // Facing silhouette x(y): forehead -> bridge notch -> bold nose -> philtrum -> parted lips -> chin -> neck.
    float xProf = .15;
    xProf += .06 * smoothstep(.18, .62, y);
    xProf += .08 * exp(-pow((y - .18) / .085, 2.));
    xProf -= .155 * exp(-pow((y + .01) / .095, 2.));
    xProf += .055 * exp(-pow((y + .11) / .042, 2.));
    xProf -= (.065 + jaw * .018) * exp(-pow((y - (my + .055 + jaw * .04)) / .038, 2.));
    xProf += (.065 + jaw * .065) * exp(-pow((y - my) / (.032 + jaw * .038), 2.));
    xProf -= (.060 + jaw * .012) * exp(-pow((y - (my - .065 - jaw * .045)) / .040, 2.));
    xProf += .045 * exp(-pow((y + .34) / .055, 2.));
    xProf -= .055 * exp(-pow((y + .45 + jaw * .05) / .085, 2.));
    xProf += .18 * smoothstep(-.48, -.78, y);

    float distIn = abs(p.x) - xProf;
    // Rounded skull envelope for each profile head (graceful human cranium curving into darkness).
    vec2 crC = (vec2(abs(p.x), y) - vec2(.50, .18)) / vec2(.44, .56);
    float crEnv = 1. - dot(crC, crC);
    vec2 jawC = (vec2(abs(p.x), y) - vec2(.46, -.26)) / vec2(.36, .46);
    float jawEnv = 1. - dot(jawC, jawC);
    float env = max(crEnv, jawEnv);
    if (distIn < -.012 || env < -.02) return vec4(0., 1., 0., 0.);
    // Rounded 3D profile mass curving up steeply from both the facing silhouette and rounded cranium.
    float edgeDist = min(max(0., distIn) * 2.3, max(0., env) * 1.1);
    h = .60 * sqrt(clamp(edgeDist, 0., 1.)) * smoothstep(-.008, .055, distIn);
    // Cheekbone & jawline relief on each twin.
    h += ridge(vec2(abs(p.x), y), vec2(xProf + .16, -.10), vec2(.66, .02), .10, .16, .10) * smoothstep(0., .12, distIn);
    h += ridge(vec2(abs(p.x), y), vec2(xProf + .14, -.42 - jaw * .04), vec2(.66, -.16), .11, .14, .08) * smoothstep(0., .12, distIn);
    // Crisp dark profile eye looking directly across the black void into its twin.
    float eyeX = .30, eyeY = .15;
    float openA = clamp(eyeOpen * (1. - blink * .92), .03, 1.15);
    float lidH = .018 + openA * .065;
    vec2 ep = (vec2(abs(p.x), y) - vec2(eyeX, eyeY)) / vec2(.10, lidH);
    float eR = length(ep);
    float sock = bump(vec2(abs(p.x), y), vec2(eyeX, eyeY), vec2(.135, .095), .30);
    h -= sock;
    ao *= 1. - smoothstep(.04, .24, sock) * .78;
    eyeM = fall(1.04, .56, eR) * smoothstep(.04, .16, openA);
    h += rim(vec2(abs(p.x), y), vec2(eyeX, eyeY), vec2(.108, lidH * 1.15), .28, .085) + eyeM * .12;
    ao *= .72 + .28 * smoothstep(0., .16, distIn);
  } else {
    // Form 4: The Legion — giant face whose forehead, cheeks, temples, and chin hold nested singing faces.
    vec4 base = formMaskBase(p, jaw * .85, eyeOpen, blink);
    if (base.r < .004) return base;
    h = base.r * .72; ao = base.g; eyeM = base.b; mouthM = base.a;
    vec4 slots[6] = vec4[6](
      vec4(0., .44, .23, .05),
      vec4(-.32, -.14, .21, -.28),
      vec4(.32, -.14, .21, .28),
      vec4(-.34, .34, .16, -.42),
      vec4(.34, .34, .16, .42),
      vec4(0., -.58 - jaw * .12, .18, 0.)
    );
    float sub = 0., eSum = 0., mSum = 0.;
    for (int i = ZERO; i < 6; i++) {
      vec4 sl = slots[i];
      vec2 q = turn(sl.w) * (p - sl.xy) / sl.z;
      float r2 = dot(q / vec2(.74, 1.0), q / vec2(.74, 1.0));
      if (r2 < 1.05) {
        vec2 mq = vec2(abs(q.x), q.y);
        float sh = r2 < 1. ? .52 * sqrt(max(0., 1. - r2)) : 0.;
        sh -= bump(mq, vec2(.24, .16), vec2(.16, .13), .34);
        float e = fall(.18, .05, length((mq - vec2(.24, .16)) / vec2(1., .82)));
        sh += ridge(q, vec2(0., .24), vec2(0., -.10), .08, .10, .18);
        float mOpen = .08 + jaw * .18;
        float mm = fall(1.0, .4, length((q - vec2(0., -.38)) / vec2(.24, mOpen)));
        sh -= mm * .42;
        float rimFade = fall(1.04, .62, r2);
        sub += max(0., sh) * rimFade * sl.z * 1.45;
        eSum = max(eSum, e * rimFade);
        mSum = max(mSum, mm * rimFade);
      }
    }
    h = max(0., h + sub * .85);
    ao *= 1. - eSum * .68 - mSum * .64;
    eyeM = max(eyeM, eSum * .52 * (1. - blink * .8));
    mouthM = max(mouthM, mSum * .65);
  }
  return vec4(max(0., h), clamp(ao, 0., 1.), clamp(eyeM, 0., 1.), clamp(mouthM, 0., 1.));
}

vec4 sculptWorld(vec2 p, int fromId, int toId, float morph, float jaw, float eyeOpen, float blink, float flowT, float wobble, float dripExtra) {
  // Fast bounding check keeps >50% of background pixels pure black at zero cost.
  if (length(p * vec2(.80, .56)) > 1.32) return vec4(0., 1., 0., 0.);
  float rH = length(p);
  float wWave = sin(rH * 6.8 - wobble * 1.4) * exp(-rH * 1.05);
  vec2 wp = p;
  wp.x += wobble * .095 * sin(p.y * 5.2 + wobble * .7) * smoothstep(.05, .5, abs(p.y) + .2) + .022 * sin(p.y * 3.1 + flowT * .55);
  wp.y += wobble * .072 * wWave + .016 * cos(p.x * 3.7 - flowT * .42);

  bool melting = morph < .999 && fromId != toId;
  float m = 1., seam = 0.;
  if (melting) {
    // Melt curtain sweeps downward in jagged molten tongues (NOT a flat crossfade).
    float nM = fbm2(vec2(wp.x * 4.2, wp.y * 1.6 + flowT * .35));
    float front = morph * 1.75 - .35;
    float coord = (.55 - wp.y * .55) + (nM - .5) * .62;
    m = smoothstep(front - .18, front + .14, coord);
    seam = exp(-pow((coord - front) / .16, 2.));
  }
  vec4 a = vec4(0.), b = vec4(0.);
  for (int k = ZERO; k < (melting ? 2 : 1); k++) {
    vec4 one = evalForm(k == 0 ? fromId : toId, k == 0 ? wp : wp + vec2(0., seam * .14), jaw, eyeOpen, blink);
    if (k == 0) a = one; else b = one;
  }
  vec4 f = a;
  if (melting) {
    f = mix(b, a, m);
    f.r += seam * .12 * smoothstep(.04, .2, max(a.r, b.r));
    f.g *= 1. - seam * .22;
  }

  // Multi-tendril molten wax curtain dripping unevenly off the chin AND both sides of the jaw (never a single stick!).
  float twinsGap = (fromId == 3 && morph < .5 || toId == 3 && morph >= .5) ? smoothstep(.10, .28, abs(p.x)) : 1.0;
  float dripFadeY = fall(-.28, -.46, p.y);
  float jawLimit = mix(.46, .42, fall(-.32, -.88, p.y));
  float widthEnv = fall(jawLimit, .24, abs(p.x)) * twinsGap;
  if (dripFadeY > .001 && widthEnv > .001) {
    // 5 uneven vertical drip columns across the jaw/chin with slow organic sway.
    float sway = sin(p.y * 5.5 + flowT * .35) * .018;
    float px = p.x + sway;
    float colPhase = px * 28.0 + sin(px * 9.0 + flowT * .20) * 1.1;
    float colId = floor(colPhase / TAU + .5);
    float colFrac = abs(fract(colPhase / TAU + .5) - .5) * 2.0; // 0 at column center, 1 at gap
    float hCol = hash1(colId * 3.7 + 1.3);
    float hCol2 = hash1(colId * 7.1 + 5.9);
    // Varied lengths per tendril: some short, some long reaching deep into black.
    float pulseLen = .15 * sin(flowT * (.35 + hCol * .3) + colId * 2.1);
    float reach = (.16 + .62 * pow(hCol, 1.15) + pulseLen + dripExtra * .40) * (.55 + .45 * widthEnv);
    float dTop = -.36 - jaw * .10;
    float distDown = dTop - p.y;
    float bodyEnv = smoothstep(-.02, .06, distDown) * fall(reach + .06, reach - .04, distDown);
    // Taper gently then swell into a glossy teardrop bead at each tendril's tip.
    float tipT = clamp(distDown / max(reach, .05), 0., 1.2);
    float width = mix(.62, .32, smoothstep(0., .75, tipT)) + .24 * exp(-pow((tipT - .92) / .14, 2.));
    float rib = fall(width, width * .32, colFrac);
    float dripH = bodyEnv * rib * (.24 + .14 * hCol2) * widthEnv * dripFadeY;
    if (dripH > .012) {
      f.r = smax0(f.r, dripH, .06);
    }
  }
  return f;
}

void main() {
  vec2 minDimVec = vec2(min(size.x, size.y));
  vec2 screenP = ((uv * 2. - 1.) * size / minDimVec) * aspectFit;
  vec2 p = (screenP - cam.xy) / cam.z;
  vec2 first = p, second = p;
  float share = 0.;
  bool two = false;

  if (plunge.x > .002) {
    // Drop: zoom massively past the old face straight into an eye while the next form emerges inside!
    float tP = plunge.x;
    vec2 eyeC = vec2(plunge.y * .24, .115);
    float outerZ = exp(tP * 3.1);
    vec2 pOld = (p - eyeC) / outerZ + eyeC;
    float rEye = length((p - eyeC) / vec2(.12, .095));
    float hole = fall(outerZ * .84, outerZ * .24, rEye);

    float innerZ = mix(.20, 1.0, smoothstep(.08, .92, tP));
    vec2 pNew = turn((1. - smoothstep(.0, .88, tP)) * plunge.y * 1.45) * ((p - eyeC * (1. - tP)) / innerZ);
    first = pOld; second = pNew; share = hole; two = true;
  }
  // The face as it is, or, while falling through an eye, the old one and then the new one.
  for (int k = ZERO; k < (two ? 2 : 1); k++) {
    bool old = two && k == 0;
    int from = int((two ? (old ? plunge.z : plunge.w) : forms.x) + .5), to = two ? from : int(forms.y + .5);
    vec4 one = sculptWorld(k == 0 ? first : second, from, to, two ? 1. : forms.z, old ? min(1., motion.z + .45) : motion.z, old ? 1.15 : motion.w,
      two ? 0. : state.x, motion.x * (old ? 1.4 : two ? 1.1 : 1.), motion.y * (two && !old ? .7 : 1.), old ? cam.w + .5 : cam.w);
    color = k == 0 ? one : mix(color, one, share);
  }
}`;

// Pass 2: Viscous melting feedback buffer. No sculpt math — instant texture lookup from surf!
const ADVECT_FRAG = `#version 300 es
precision highp float;
in vec2 uv; out vec4 color;
${COMMON}
${BANDS}
uniform sampler2D prev, surfTex;
uniform vec4 forms;      // fromId, toId, morph, rest
uniform vec4 motion;     // flowT, wobble, jaw, eyeOpen
uniform vec4 state;      // blink, bandFreq, pull, burst
uniform vec4 cam;        // offX, offY, zoom, dripExtra
uniform vec2 aspectFit, eyeCenter;
uniform float dtStep, isTwins;

void main() {
  vec2 minDimVec = vec2(min(size.x, size.y));
  vec2 p = (((uv * 2. - 1.) * size / minDimVec) * aspectFit - cam.xy) / cam.z;
  float flowT = motion.x, pull = state.z, burst = state.w;

  vec2 curl = vec2(
    fbm2(p * 2.4 + vec2(0., flowT * .28)) - .5,
    fbm2(p * 2.4 + vec2(5.2, -flowT * .24)) - .5
  );
  vec2 vel = vec2(curl.x * .14, -.24 - .26 * fall(.2, -.6, p.y) + curl.y * .08);
  vel.y -= .28 * fall(-.1, -.65, p.y) * fall(.58, .05, abs(p.x));

  if (pull > .02) {
    vec2 toL = vec2(-eyeCenter.x, eyeCenter.y) - p;
    vec2 toR = vec2(eyeCenter.x, eyeCenter.y) - p;
    vec2 nearest = dot(toL, toL) < dot(toR, toR) ? toL : toR;
    vec2 dir = normalize(nearest + 1e-4);
    vel = mix(vel, dir * .46 + vec2(-dir.y, dir.x) * .20, pull * .82);
  }
  if (burst > .02) vel += normalize(p + vec2(0., .01)) * burst * 1.1;

  float stepK = clamp(dtStep, 0., .05) * (.55 + .45 * (1. - forms.w));
  vec2 uvVel = (vel * stepK * cam.z / aspectFit) * (minDimVec / size) * .5;
  vec2 sUV = clamp(uv - uvVel, vec2(.001), vec2(.999));

  vec2 px = 1. / vec2(textureSize(prev, 0));
  vec3 old = texture(prev, sUV).rgb * .56
           + texture(prev, clamp(sUV + vec2(0., -px.y * 1.6), 0., 1.)).rgb * .24
           + texture(prev, clamp(sUV + vec2(curl.x * px.x * 1.6, px.y * .9), 0., 1.)).rgb * .20;

  // Drips linger cleanly under the chin so "the drips stay" after a drop, while background decays fast to pure black!
  float dripHold = fall(-.18, -.70, p.y) * fall(.58, .08, abs(p.x)) * (.045 + cam.w * .055);
  float decay = mix(.87, .945, dripHold) * mix(1., .90, forms.w);
  old = max(vec3(0.), old * pow(max(decay, .5), max(dtStep * 60., .001)) - .005);

  vec4 s = texture(surfTex, uv);
  float rMask = 0.;
  vec3 fresh = evalBands(p, s, eyeCenter, flowT, state.y, pull, burst, state.x, forms.w, cam.w, isTwins, rMask);

  vec3 res = max(old, fresh * .68 + old * .22);
  float lum = max(res.r, max(res.g, res.b));
  if (lum > 1.35) res *= 1.35 / lum;
  color = vec4(res, 1.);
}`;

// Pass 3: Full-resolution 3D lit display pass using 3 instant texture reads from surfTex.
const DISPLAY_FRAG = `#version 300 es
precision highp float;
in vec2 uv; out vec4 color;
${COMMON}
${BANDS}
uniform sampler2D surfTex, melted;
uniform vec4 forms;      // fromId, toId, morph, rest
uniform vec4 motion;     // flowT, wobble, jaw, eyeOpen
uniform vec4 state;      // blink, bandFreq, pull, burst
uniform vec4 cam;        // offX, offY, zoom, dripExtra
uniform vec4 plunge;     // active(0..1), eyeSide(-1/+1), oldForm, newForm
uniform vec2 aspectFit, eyeCenter;
uniform float isTwins;
uniform float ripple;

// The outline of the face goes on outward for ever, each one larger: the whole room is its echo.
// Every ring is the baked face again, read nearer to its middle, so this costs seven reads.
vec3 echoes(vec2 p, vec2 minDim, float mask) {
  vec3 sum = vec3(0.);
  vec2 middle = vec2(0., .04);
  for (int i = 0; i < 7; i++) {
    float turnBy = floor(ripple), at = float(i) + fract(ripple);
    float k = exp2(.1 + at * .44);
    float id = float(i) - turnBy;
    vec2 q = middle + (p - middle) * turn(.035 * at * sin(travel * .11 + at * .5)) / k;
    q.x += .012 * at * sin(q.y * 7. + travel * .6 + at);
    vec2 there = ((q * cam.z + cam.xy) / aspectFit * minDim / size + 1.) * .5;
    float h = texture(surfTex, there).r;
    float line = smoothstep(.004, .03, h) * (1. - smoothstep(.05, .2, h));
    float loud = heard(fract(id * .23 + .08), .04 * at).x;
    float here = smoothstep(0., .9, at) * (1. - smoothstep(5., 6.9, at));
    sum += hue(fract(id * .19 + .1)) * line * here * (.1 + .5 * loud) * mix(1., .62, at / 7.);
  }
  return sum * (1. - mask);
}

void main() {
  vec2 minDimVec = vec2(min(size.x, size.y));
  vec2 screenP = ((uv * 2. - 1.) * size / minDimVec) * aspectFit;
  vec2 p = (screenP - cam.xy) / cam.z;

  float flowT = motion.x;
  float restVal = forms.w;
  float blink = state.x;
  float pull = state.z;
  float burst = state.w;

  vec3 dripTrail = texture(melted, uv).rgb;
  vec3 dripGlow = dripTrail * .42 + texture(melted, clamp(uv + vec2(0., .006), 0., 1.)).rgb * .14;

  vec4 s = texture(surfTex, uv);
  float h = s.r, ao = s.g, eyeMask = s.b;
  float mask = smoothstep(.018, .085, h);
  vec3 col = vec3(0.);

  if (h > .016 || eyeMask > .02) {
    // 3D normal from just 2 neighboring texel fetches — ultra crisp & nearly free at 1080p!
    vec2 tx = 1. / vec2(textureSize(surfTex, 0));
    float hx = texture(surfTex, clamp(uv + vec2(tx.x * 1.4, 0.), 0., 1.)).r;
    float hy = texture(surfTex, clamp(uv + vec2(0., tx.y * 1.4), 0., 1.)).r;
    float normScale = 38. * cam.z;
    vec3 n = normalize(vec3((h - hx) * normScale, (h - hy) * normScale, 1.));
    vec3 view = normalize(vec3(-p * .28, 1.));

    // Two slowly moving lights: warm key + cool rim carving wet relief from pure black.
    float kAng = travel * .21 + sin(travel * .083) * .5;
    vec3 keyDir = normalize(vec3(.82 * sin(kAng), -.28 + .48 * cos(kAng * .7), .60));
    vec3 rimDir = normalize(vec3(-.85 * cos(travel * .15), .60 * sin(travel * .11 + 1.4), .22));

    float diffKey = max(0., dot(n, keyDir));
    float diffRim = max(0., dot(n, rimDir));
    float fresnel = pow(1. - max(0., dot(n, view)), 3.4);
    vec3 halfK = normalize(keyDir + view);
    vec3 halfR = normalize(rimDir + view);
    float specKey = pow(max(0., dot(n, halfK)), 44.) * .68 + pow(max(0., dot(n, halfK)), 12.) * .14;
    float specRim = pow(max(0., dot(n, halfR)), 24.) * .32;

    float ridgeMask = 0.;
    vec3 bands = evalBands(p, s, eyeCenter, flowT, state.y, pull, burst, blink, restVal, cam.w, isTwins, ridgeMask);

    vec3 keyCol = mix(hue(.16 + .08 * sin(travel * .17)), vec3(1.), .18);
    vec3 rimCol = hue(.78 + .1 * cos(travel * .13));
    vec3 bodyShade = (keyCol * diffKey * .055 + rimCol * (diffRim * .04 + fresnel * .12)) * mask * ao;
    vec3 litBands = bands * (.34 + .82 * diffKey + .28 * diffRim);
    vec3 wet = keyCol * specKey * (.22 + 1.05 * ridgeMask + .85 * eyeMask) * ao
             + rimCol * specRim * (.18 + .65 * fresnel) * ao;

    // Small sharp cornea glint (delicate so the spiral iris stays crisp and hypnotic!).
    if (eyeMask > .05) {
      float eyeSide = p.x < 0. ? -1. : 1.;
      vec2 gPos = (p - vec2(eyeSide * eyeCenter.x, eyeCenter.y)) / (isTwins > .5 ? .105 : .118) - vec2(.30 * sin(kAng), .32);
      wet += mix(keyCol, vec3(1.), .55) * exp(-dot(gPos, gPos) * 72.) * eyeMask * (1. - blink * .92) * 1.15;
    }
    col = (bodyShade + litBands + wet) * (1. - restVal * .32);
  }

  // Swirling dark vortex tunnel filaments during the drop plunge.
  if (plunge.x > .002) {
    float tP = plunge.x;
    vec2 eyeC = vec2(plunge.y * .24, .115);
    float ang = atan(p.y - eyeC.y, p.x - eyeC.x);
    float rad = max(length(p - eyeC), .02);
    float tunnel = sin(log(rad) * 11. - tP * 11. + sin(ang * 5.) * .55) * .5 + .5;
    float tunnelRing = smoothstep(.62, .95, tunnel) * smoothstep(.08, .32, tP) * fall(.98, .58, tP);
    col += hue(fract(ang / TAU + .3 + tP * .4)) * tunnelRing * .38 * smoothstep(.08, .32, rad);
    col *= .42 + .58 * fall(1.45, .35, rad);
  }

  col += echoes(p, minDimVec, max(mask, eyeMask)) * (1. - rest) * (1. - .6 * plunge.x * fall(1., .6, plunge.x));

  // Composite melted feedback drips underneath and lingering below the chin.
  col += dripGlow * mix(.48, .16, mask * .82);

  // Outer darkness vignette + clean black crush so >= 55% stays pure black.
  col *= .3 + .7 * fall(2.2, .7, length(screenP * vec2(.82, .92)));
  col = max(vec3(0.), col - .005);
  color = vec4(col, 1.);
}`;

// Which of the sculpted faces are used, in this order.
const SHAPES = [0, 1, 2, 4], FORMS = SHAPES.length;
const EYE_CENTERS: [number, number][] = [
  [0.24, 0.115],  // Mask
  [0.225, 0.07],  // Skull
  [0.28, 0.14],   // Beast
  [0.24, 0.115],  // Legion
];

export default function create({ gl, make, full, solid, target, pair, canvas, frame }: Kit): Scene {
  const sculpt = make(null, SCULPT_FRAG);
  const advect = make(null, ADVECT_FRAG);
  const display = make(null, DISPLAY_FRAG);

  let surf: ReturnType<typeof target> | null = null;
  let fb: ReturnType<typeof pair> | null = null;
  let surfW = 0, surfH = 0, fbW = 0, fbH = 0;

  // Unbind texture units 0..7 before attaching render targets to guarantee zero WebGL feedback-loop errors.
  const clearUnits = () => {
    for (let u = 0; u < 8; u++) {
      gl.activeTexture(gl.TEXTURE0 + u);
      gl.bindTexture(gl.TEXTURE_2D, null);
    }
    gl.activeTexture(gl.TEXTURE0);
  };

  const ensureTargets = (w: number, h: number) => {
    if (w < 32 || h < 32) return;
    gl.activeTexture(gl.TEXTURE0);
    const sScale = Math.min(1.0, MAX_SURF / Math.max(w, h));
    const sw = Math.max(128, Math.round(w * sScale));
    const sh = Math.max(128, Math.round(h * sScale));
    if (!surf || sw !== surfW || sh !== surfH) {
      surf?.dispose();
      surf = target(sw, sh);
      surfW = sw; surfH = sh;
    }
    const fScale = Math.min(0.5, MAX_FB / Math.max(w, h));
    const fw = Math.max(96, Math.round(w * fScale));
    const fh = Math.max(96, Math.round(h * fScale));
    if (!fb || fw !== fbW || fh !== fbH) {
      fb?.dispose();
      fb = pair(fw, fh);
      fbW = fw; fbH = fh;
    }
  };

  let fromForm = 0, toForm = 0, lastChapter = -1, morph = 1;
  // How far the bands and the eyes have run.
  let gone: [number, number] = [0, 0];
  let flowT = 0, wobble = 0, wobbleVel = 0;
  let jaw = 0.08, eyeOpen = 0.62, blink = 0, lastBlinkTime = -10;
  let wasDrop = 0, plungeT = 99, plungeEye = 1, plungeOld = 0, plungeNew = 1, dropCount = 0;
  let dripStay = 0, burst = 0, ripple = 0;

  return {
    draw() {
      const { dt, width, height, energy, tension, drop, kick, hits, rest, chapters, time, mid, bass } = frame;
      ensureTargets(width, height);

      const aspect = width / Math.max(1, height);
      const tall = aspect < 0.9;
      const aspectFit: [number, number] = tall ? [1.05, 1.05] : [0.95, 0.95];

      if (lastChapter < 0) {
        lastChapter = chapters; fromForm = toForm = chapters % FORMS; morph = 1;
      } else if (chapters !== lastChapter && plungeT > 1.8) {
        lastChapter = chapters; fromForm = toForm; toForm = chapters % FORMS; morph = 0;
      }
      if (morph < 1) morph = Math.min(1, morph + dt / 3.8);

      const dropHit = drop > wasDrop + 0.25 && plungeT > 2.4;
      wasDrop = drop;
      if (dropHit) {
        plungeT = 0;
        plungeEye = dropCount % 2 === 0 ? 1 : -1;
        dropCount++;
        plungeOld = toForm;
        plungeNew = (toForm + 1) % FORMS;
        fromForm = toForm = plungeNew;
        morph = 1;
        burst = 1.0;
        dripStay = 1.0;
        wobbleVel += 6.5;
      }
      plungeT += dt;
      const plungeActive = plungeT < 2.2 ? Math.min(1, plungeT / 2.2) : 0;
      burst = Math.max(0, burst - dt * 0.42);
      dripStay = Math.max(0, dripStay - dt * 0.045);

      const spring = (-18.0 * wobble - 5.2 * wobbleVel + (kick * kick * 14.0 + hits.low * 6.5));
      wobbleVel += spring * Math.min(dt, 0.04);
      wobble = Math.max(-1.6, Math.min(1.6, wobble + wobbleVel * Math.min(dt, 0.04)));

      const flowSpeed = rest > 0.6 ? 0.08 : 0.34 + energy * 0.92 + tension * 0.72 + drop * 0.85 + bass * 0.28;
      const pull = Math.max(0, Math.min(1, tension * (1 - plungeActive * 0.85)));
      flowT += dt * flowSpeed;
      gone = [gone[0] + dt * flowSpeed * (.30 + pull * .55), gone[1] + dt * flowSpeed * (2.4 + pull * 3.4)];
      // Outward with the beat; in a build-up they are sucked back in.
      ripple += dt * (0.12 + energy * 0.3 + kick * 0.5 + burst * 1.6 - tension * 1.1);

      const wantJaw = rest > 0.6 ? 0.02 : Math.min(1.0, 0.04 + mid * 0.62 + hits.mid * 0.48 + bass * 0.16 + tension * 0.32 + plungeActive * 0.45);
      jaw += (wantJaw - jaw) * (1 - Math.exp(-dt / (wantJaw > jaw ? 0.065 : 0.24)));

      const hitMax = Math.max(hits.high, hits.mid * 0.75, kick * 0.65);
      const wantEye = Math.min(1.15, 0.48 + hitMax * 0.62 + tension * 0.48 + drop * 0.35);
      eyeOpen += (wantEye - eyeOpen) * (1 - Math.exp(-dt / (wantEye > eyeOpen ? 0.05 : 0.32)));

      let wantBlink = rest > 0.5 ? 1.0 : 0.0;
      if (rest < 0.5 && tension < 0.25 && energy < 0.55 && plungeActive === 0) {
        if (time - lastBlinkTime > 6.5) lastBlinkTime = time;
        const bAge = time - lastBlinkTime;
        if (bAge < 0.28) wantBlink = Math.sin((bAge / 0.28) * Math.PI);
      }
      blink += (wantBlink - blink) * (1 - Math.exp(-dt / (rest > 0.5 ? 0.85 : 0.09)));

      const bandFreq = 11.5 + tension * 12.0 + burst * 4.5 - rest * 3.8 + 1.2 * Math.sin(flowT * 0.19);
      const offX = rest * 0.30 + 0.08 * Math.sin(flowT * 0.17) + wobble * 0.028;
      const offY = rest * 0.12 + (tall ? 0.10 : 0.06) + 0.028 * Math.sin(flowT * 0.13 + 1.1) - kick * 0.036;
      const zoom = (tall ? 1.04 : 0.98) + tension * 0.22 + kick * 0.035 - rest * 0.10;
      const dripExtra = dripStay * 0.75 + energy * 0.22 + tension * 0.18;
      const eyeCenter = EYE_CENTERS[toForm];
      const isTwins = SHAPES[toForm] === 3 ? 1 : 0;

      solid();

      // Pass 1: Bake sculpted relief field.
      if (surf) {
        clearUnits();
        surf.bind();
        const sSet = sculpt.use();
        sSet.forms([SHAPES[fromForm], SHAPES[toForm], morph, rest]);
        sSet.motion([flowT, wobble, jaw, eyeOpen]);
        sSet.state([blink, bandFreq, pull, burst]);
        sSet.cam([offX, offY, zoom, dripExtra]);
        sSet.plunge([plungeActive, plungeEye, SHAPES[plungeOld], SHAPES[plungeNew]]);
        sSet.aspectFit(aspectFit);
        full();
      }

      // Pass 2: Advect melting feedback buffer from baked surf + previous drips (isolated units 2 & 3).
      if (fb && surf) {
        clearUnits();
        fb.write.bind();
        const aSet = advect.use();
        aSet.prev(fb.read.texture, 2);
        aSet.surfTex(surf.texture, 3);
        aSet.forms([SHAPES[fromForm], SHAPES[toForm], morph, rest]);
        aSet.gone(gone);
        aSet.motion([flowT, wobble, jaw, eyeOpen]);
        aSet.state([blink, bandFreq, pull, burst]);
        aSet.cam([offX, offY, zoom, dripExtra]);
        aSet.aspectFit(aspectFit);
        aSet.eyeCenter(eyeCenter);
        aSet.isTwins(isTwins);
        aSet.dtStep(dt);
        full();
        if (dt > 0) fb.swap();
      }

      // Pass 3: Full-resolution wet lit display pass (isolated units 2 & 3).
      clearUnits();
      canvas();
      const dSet = display.use();
      if (surf) dSet.surfTex(surf.texture, 2);
      if (fb) dSet.melted(fb.read.texture, 3);
      dSet.forms([SHAPES[fromForm], SHAPES[toForm], morph, rest]);
      dSet.gone(gone);
      dSet.motion([flowT, wobble, jaw, eyeOpen]);
      dSet.state([blink, bandFreq, pull, burst]);
      dSet.cam([offX, offY, zoom, dripExtra]);
      dSet.plunge([plungeActive, plungeEye, SHAPES[plungeOld], SHAPES[plungeNew]]);
      dSet.aspectFit(aspectFit);
      dSet.eyeCenter(eyeCenter);
      dSet.isTwins(isTwins);
      dSet.ripple(ripple);
      full();
      clearUnits();
    },
    dispose() {
      sculpt.dispose();
      advect.dispose();
      display.dispose();
      surf?.dispose();
      fb?.dispose();
    },
  };
}
