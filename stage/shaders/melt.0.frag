#version 300 es
precision highp float;
in vec2 uv; out vec4 color;

//: common

const float PI = 3.14159265;
const float TAU = 6.28318530;
// `pow` of a number below zero is nothing at all on some graphics cards.
float sq(float x) { return x * x; }

// Spec-compliant falling step (avoids undefined behavior of smoothstep(hi, lo, x) in GLSL ES 3.00).
float fall(float hi, float lo, float x) {
  return 1. - smoothstep(lo, hi, x);
}
float fbm2(vec2 p) {
  return .62 * noise(p) + .38 * noise(mat2(1.65, 1.15, -1.15, 1.65) * p + 7.3);
}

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
  float teeth = smoothstep(.03, .14, jaw) * smoothstep(.13, .0, abs(p.x)) * exp(-sq((p.y - (my + mh * .68)) / .018));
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
  float lash = exp(-sq((m.y - .112 + .022 * sq((m.x - .24) / .12)) / .012)) * fall(.14, .08, abs(m.x - .24));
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
    xProf += .08 * exp(-sq((y - .18) / .085));
    xProf -= .155 * exp(-sq((y + .01) / .095));
    xProf += .055 * exp(-sq((y + .11) / .042));
    xProf -= (.065 + jaw * .018) * exp(-sq((y - (my + .055 + jaw * .04)) / .038));
    xProf += (.065 + jaw * .065) * exp(-sq((y - my) / (.032 + jaw * .038)));
    xProf -= (.060 + jaw * .012) * exp(-sq((y - (my - .065 - jaw * .045)) / .040));
    xProf += .045 * exp(-sq((y + .34) / .055));
    xProf -= .055 * exp(-sq((y + .45 + jaw * .05) / .085));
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
    seam = exp(-sq((coord - front) / .16));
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
    float width = mix(.62, .32, smoothstep(0., .75, tipT)) + .24 * exp(-sq((tipT - .92) / .14));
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
}
