// Lure: a living bioluminescent membrane hanging in the deep sea, and something colossal waiting behind it.
// Pass 1 (solid): raymarched anglerfish (warty scarred skin, torn membranes, gums, broken glassy teeth,
//                 deep cloudy blind eye with a moving pupil, and the full inside-the-mouth swallow cavern).
// Pass 2 (additive): uneven veined breathing lamp sac with unidentifiable living shapes inside,
//                    and smooth hair-like trailing threads carrying notes outward.
// Pass 3 (additive): multi-depth plankton & marine snow with near-field lens bokeh.
import type { Kit, Scene } from '../engine';
import { COMMON, WALK } from '../glsl';

const SHELL_GRAINS = 11500;
const INNER_GRAINS = 13500; // larval tendrils, drifting cellular spores, pulsing organ-knot
const BULB_TOTAL = SHELL_GRAINS + INNER_GRAINS; // 25000
const THREAD_COUNT = 36;
const THREAD_PTS = 900;
const THREAD_GRAINS = THREAD_COUNT * THREAD_PTS; // 32400
const STALK_GRAINS = 1300;
const LURE_TOTAL = BULB_TOTAL + THREAD_GRAINS + STALK_GRAINS;
const PLANKTON_GRAINS = 10000;

const FRAG_ABYSS = `#version 300 es
precision highp float;
in vec2 uv; out vec4 color;
${COMMON}${WALK}
uniform vec3 bulbPos, bulbPos2, stalkBase, headPos, headRot, eyeTarget;
uniform float jawOpen, reveal, bulbPulse, stalkArc, headScale, aspect, fov, twinMix;
uniform float insideMix, darkFade, lampScale, lampSeed;
uniform vec2 shake;

float smin(float a, float b, float k) {
  float h = clamp(.5 + .5 * (b - a) / k, 0., 1.);
  return mix(b, a, h) - k * h * (1. - h);
}
float smax(float a, float b, float k) { return -smin(-a, -b, k); }
float ellip(vec3 p, vec3 r) {
  float k0 = length(p / r);
  float k1 = length(p / (r * r));
  return k0 * (k0 - 1.) / max(k1, 1e-4);
}
float coneSeg(vec3 p, vec3 a, vec3 b, float ra, float rb) {
  vec3 pa = p - a, ba = b - a;
  float h = clamp(dot(pa, ba) / max(dot(ba, ba), 1e-5), 0., 1.);
  return length(pa - ba * h) - mix(ra, rb, h);
}
// Cheap 3D warty cellular bump for real anglerfish skin silhouette & relief
float warts3(vec3 p) {
  vec3 q = p * 5.2 + .55 * sin(p.yzx * 4.1);
  float a = sin(q.x) * sin(q.y) * sin(q.z);
  vec3 q2 = p * 11.4 + .6 * cos(p.zxy * 6.7);
  float b = sin(q2.x) * sin(q2.y) * sin(q2.z);
  return smoothstep(.28, .92, abs(a)) * .022 + smoothstep(.35, .95, abs(b)) * .009;
}
// Silky analytical quadratic-curved viperfish fang with optional jagged broken fracture!
vec2 curvedFang(vec3 p, vec3 root, vec3 axis, vec3 curl, float len, float baseRad, float breakAt, float crook) {
  vec3 up = axis;
  vec3 bendDir = curl - up * dot(curl, up);
  float bendLen = length(bendDir);
  vec3 fwd = bendLen > 1e-4 ? bendDir / bendLen : vec3(0., 0., -1.);
  vec3 side = normalize(cross(up, fwd));

  vec3 d = p - root;
  float y = dot(d, up);
  float z = dot(d, fwd);
  float x = dot(d, side);

  float t = clamp(y / max(len, 1e-4), 0., 1.);
  float b = bendLen * len;
  for (int i = 0; i < 2; i++) {
    float zc = b * t * t;
    float num = (y - len * t) * len + (z - zc) * (2. * b * t);
    float den = len * len + (2. * b * t) * (2. * b * t) - 2. * b * (z - zc);
    t = clamp(t + num / max(den, 1e-4), 0., 1.);
  }
  // Subtle organic lateral crookedness along the fang blade
  float xc = crook * len * sin(t * 3.14159);
  vec3 q = vec3(xc, len * t, b * t * t);
  float distToAxis = length(vec3(x - q.x, y - q.y, z - q.z));
  float r = baseRad * pow(max(0., 1. - t), 1.38) + .0008 * (1. - t);
  float dd = distToAxis - r;
  // Jagged chipped break plane for broken teeth
  if (breakAt < .99) {
    float chipPlane = (y - len * breakAt) + (x * .42 + z * .35) * sign(crook + .001);
    dd = max(dd, chipPlane);
  }
  return vec2(dd, t);
}
mat3 rotY(float a) { float c = cos(a), s = sin(a); return mat3(c, 0., -s, 0., 1., 0., s, 0., c); }
mat3 rotX(float a) { float c = cos(a), s = sin(a); return mat3(1., 0., 0., 0., c, -s, 0., s, c); }
mat3 rotZ(float a) { float c = cos(a), s = sin(a); return mat3(c, s, 0., -s, c, 0., 0., 0., 1.); }

// Returns vec2(dist, toothT) — crooked, glassy, uneven, some shattered/broken!
vec2 toothRow(vec3 p, float rx, float rz, float yBase, float dirY, float count, float baseLen, float baseRad, float seed, float outward, float inwardCurl) {
  vec2 q = vec2(p.x / rx, p.z / rz);
  float qr = length(q);
  if (qr > 1.72 || qr < .32) return vec2(max(abs(qr - 1.) * min(rx, rz) - .26, abs(p.y - yBase) - baseLen * 1.3), 0.);
  if (abs(p.y - yBase) > baseLen * 1.5) return vec2(abs(p.y - yBase) - baseLen * 1.25, 0.);
  float ang = atan(q.x, q.y);
  float span = 1.44;
  float step_ = (span * 2.) / count;
  float idx0 = floor(ang / step_ + .5);
  vec2 best = vec2(1e4, 0.);
  for (int j = 0; j < 3; j++) {
    float idx = idx0 + float(j - 1);
    if (abs(idx) > count * .5) continue;
    float h0 = hash1(idx * 17.31 + seed);
    float h1 = hash1(idx * 43.7 + seed + 9.2);
    float h2 = hash1(idx * 79.1 + seed + 3.7);
    float h3 = hash1(idx * 131.3 + seed + 5.9);
    // Natural missing gaps
    if (h0 < .14) continue;
    float ta = idx * step_ + (h0 - .54) * step_ * .52;
    float edgeTaper = smoothstep(span + .05, .30, abs(ta));
    // Wildly uneven lengths: giant saber fangs, tiny stunted needles, broken snags
    float saber = .52 + .98 * pow(sin(abs(ta) * 1.38 + .20), 1.55) + .55 * h1 * h1;
    float alt = mod(abs(idx), 2.) < .5 ? 1.18 : .58;
    float len = baseLen * saber * alt * (.44 + .62 * edgeTaper);
    float rad = baseRad * (.58 + .48 * h2) * (.60 + .40 * edgeTaper);
    // ~24% of teeth are broken/chipped diagonally mid-blade!
    float breakAt = h3 < .24 ? (.36 + h1 * .30) : 1.0;

    vec3 outDir = normalize(vec3(sin(ta), 0., cos(ta)));
    vec3 root = vec3(sin(ta) * rx * .97, yBase - dirY * .045, cos(ta) * rz * .97);
    vec3 sideLean = vec3(cos(ta), 0., -sin(ta)) * ((h2 - .5) * .38);
    vec3 axis = normalize(vec3(0., dirY, 0.) + outDir * (outward + (h1 - .5) * .22) + sideLean);
    vec3 curl = -outDir * (inwardCurl * (.7 + .6 * h3)) + vec3((h2 - .5) * .12, 0., -.14);
    float crook = (h3 - .5) * .16;
    vec2 f = curvedFang(p, root, axis, curl, len, rad, breakAt, crook);
    if (f.x < best.x) best = f;
  }
  return best;
}

// Rounded fleshy scalloped gum mounds hugging tooth sockets (blended organically, never a flat ribbon!)
float gumRidge(vec3 p, float rx, float rz, float yBase, float seed) {
  vec2 q = vec2(p.x / rx, p.z / rz);
  float ang = atan(q.x, q.y);
  float span = 1.48;
  float ta = clamp(ang, -span, span);
  vec2 rimPt = vec2(sin(ta) * rx * .97, cos(ta) * rz * .97);
  float dRing = length(p - vec3(rimPt.x, yBase, rimPt.y));
  float lump = .024 * sin(ang * 13. + seed) + .016 * sin(ang * 25. + seed * 1.9);
  float edgeFade = smoothstep(span + .08, span - .22, abs(ang));
  return dRing - (.058 + lump) * (.35 + .65 * edgeFade);
}

// Deep-cut healed/fresh battle scars across brow & cheek
float scars(vec3 hp) {
  float s1 = exp(-pow(abs(dot(hp, normalize(vec3(.65, .72, .22))) - .62) * 32., 2.)) * smoothstep(.18, .65, hp.x) * smoothstep(.0, .55, hp.z);
  float s2 = exp(-pow(abs(dot(hp, normalize(vec3(-.52, .80, -.18))) - .48) * 34., 2.)) * smoothstep(-.1, .55, hp.x) * smoothstep(.1, .6, hp.z);
  float s3 = exp(-pow(abs(dot(hp, normalize(vec3(.30, -.92, .24))) - .32) * 28., 2.)) * smoothstep(.32, .85, abs(hp.x)) * smoothstep(-.2, .5, hp.z);
  return s1 + s2 + s3;
}

vec3 toHead(vec3 p) {
  vec3 q = (p - headPos) / headScale;
  q = rotZ(-headRot.z) * q;
  q = rotX(-headRot.x) * q;
  q = rotY(-headRot.y) * q;
  return q;
}

// Returns vec3(dist, matId, aux): 0 skin, 1 tooth, 2 eye, 3 stalk, 4 gum, 5 torn membrane
vec3 mapPredator(vec3 p) {
  vec3 h = toHead(p);
  vec3 m = vec3(abs(h.x), h.yz);

  // Vast craggy abyssal cranium fading continuously back into pure blackness
  float head = ellip(h - vec3(0., .44, -1.48), vec3(1.58, 1.02, 2.30));
  // Heavy angular knotted brow ridge jutting over the socket
  float brow = coneSeg(m, vec3(.08, .52, .74), vec3(.98, .44, -.12), .19, .33);
  head = smin(head, brow, .20);
  // Knobby dermal brow horns / spines typical of deep-sea melanocetus/anglerfish
  head = smin(head, coneSeg(m, vec3(.44, .64, .34), vec3(.58, .88, .12), .075, .016), .08);
  head = smin(head, coneSeg(m, vec3(.78, .56, -.02), vec3(.96, .74, -.28), .07, .014), .08);

  // Gnarled notched upper jaw lip
  float snout = coneSeg(m, vec3(.09, .22, .90), vec3(.86, .11, .22), .155, .21);
  head = smin(head, snout, .16);
  head = smax(head, -ellip(h - vec3(0., .16, 1.02), vec3(.13, .19, .22)), .055);
  float cheek = coneSeg(m, vec3(.86, .11, .22), vec3(1.58, -.28, -1.42), .25, .56);
  head = smin(head, cheek, .24);
  head = smax(head, -ellip(m - vec3(.26, .27, .85), vec3(.08, .055, .10)), .04);

  // Deep cavernous mouth interior carved straight out
  float cavity = ellip(h - vec3(0., -.22, .22), vec3(.94, .62 + jawOpen * .52, 1.38));
  head = smax(head, -cavity, .14);

  // Prominent gnarled deep orbital socket so the moving-pupil blind eye is UNFORGETTABLE!
  vec3 eyeC = vec3(.63, .26, .43);
  float socket = ellip(m - eyeC, vec3(.245, .165, .27));
  head = smax(head, -socket, .05);
  // Thick crinkled upper & lower eyelid collars wrapping the deep wet eyeball
  float upLid = coneSeg(m, vec3(.38, .41, .59), vec3(.92, .37, .12), .068, .086);
  float lowLid = coneSeg(m, vec3(.42, .12, .54), vec3(.89, .15, .14), .058, .072);
  head = smin(head, upLid, .048);
  head = smin(head, lowLid, .048);

  // Warty, deeply folded, scarred real anglerfish skin relief!
  vec3 w = h * 3.1 + .65 * sin(h.yzx * 2.8 + .7);
  float folds = (sin(w.y * 4.8 + w.z * 2.4) * sin(w.x * 3.6 - w.y * 2.0)) * .042 * smoothstep(-1.1, .75, h.z);
  float sc = scars(h);
  head += folds + warts3(h) * 1.35 * smoothstep(-1.2, .7, h.z) - sc * .036;

  // Massive hinged angular lower mandible swinging WIDE downward
  vec3 hinge = vec3(0., -.18, -.62);
  vec3 jp = h - hinge;
  jp = rotX(-jawOpen * .78) * jp;
  jp += hinge;
  vec3 jm = vec3(abs(jp.x), jp.yz);

  float lowerRim = coneSeg(jm, vec3(0., -.52, 1.08), vec3(.95, -.42, .16), .155, .205);
  float lowerSide = coneSeg(jm, vec3(.95, -.42, .16), vec3(1.36, -.18, -1.22), .22, .38);
  float chin = coneSeg(jp, vec3(0., -.56, 1.12), vec3(0., -.78, .66), .14, .20);
  float jaw = smin(smin(lowerRim, lowerSide, .15), chin, .17);
  float lowerCav = ellip(jp - vec3(0., -.14, .22), vec3(.89, .46, 1.18));
  jaw = smax(jaw, -lowerCav, .12);
  vec3 jw = jp * 4.0 + .6 * sin(jp.zxy * 3.2 + .5);
  jaw += (sin(jw.y * 4.6 + jw.z * 2.9) * sin(jw.x * 3.7)) * .022 * smoothstep(-.5, .98, jp.z) + warts3(jp) * 1.15;

  vec3 res = vec3(smin(head, jaw, .08), 0., sc);

  // Smooth taut torn fleshy ligaments stretching across the gaping jaw corner (ZERO flat-plane artifacts!)
  vec3 upCorner1 = vec3(.84, .02, -.04);
  vec3 loCorner1 = hinge + rotX(jawOpen * .78) * (vec3(.88, -.36, -.02) - hinge);
  float lig1 = coneSeg(m, upCorner1, loCorner1, .028, .018);
  vec3 upCorner2 = vec3(.94, -.04, -.26);
  vec3 loCorner2 = hinge + rotX(jawOpen * .78) * (vec3(.98, -.30, -.28) - hinge);
  float lig2 = coneSeg(m, upCorner2, loCorner2, .036, .024);
  float lig = min(lig1, lig2);
  if (lig < res.x) res = vec3(lig, 5., .75);

  // Swollen scalloped wet gum mounds smoothly fused under the tooth sockets (matId = 4)
  float ug = gumRidge(h, .82, .82, .13, 1.3);
  if (ug < res.x) res = vec3(ug, 4., 1.);
  float lg = gumRidge(jp, .90, 1.04, -.41, 7.1);
  if (lg < res.x) res = vec3(lg, 4., 0.);

  // Deep wet cloudy blind eyeball with moving pupil (matId = 2)
  vec3 eyePos = eyeC + vec3(.028, -.004, .016);
  float eye = length(m - eyePos) - .132;
  if (eye < res.x) res = vec3(eye, 2., h.x >= 0. ? 1. : -1.);

  // Glassy, crooked, uneven, partly-broken viperfish fangs (matId = 1)
  vec2 ut = toothRow(h, .82, .82, .14, -1., 14., .60, .023, 2.3, .08, .38);
  if (ut.x < res.x) res = vec3(ut.x, 1., ut.y);
  vec2 lt = toothRow(jp, .90, 1.04, -.42, 1., 12., .80, .027, 13.7, .16, .44);
  if (lt.x < res.x) res = vec3(lt.x, 1., lt.y);
  vec2 ut2 = toothRow(h, .60, .60, .20, -1., 9., .40, .017, 29.1, -.04, .28);
  if (ut2.x < res.x) res = vec3(ut2.x, 1., ut2.y);

  return vec3(res.x * headScale, res.y, res.z);
}

// Delicate curved stalk (illicium) receding from the primary bulb back to the brow
float mapStalk(vec3 p) {
  float d = 1e4;
  vec3 a = stalkBase;
  vec3 c = mix(stalkBase, bulbPos, .46) + vec3(0., stalkArc, .24);
  vec3 prev = a;
  for (int i = 1 + ZERO; i <= 7; i++) {
    float t = float(i) / 7.;
    vec3 next = mix(mix(a, c, t), mix(c, bulbPos, t), t);
    float r = mix(.016, .0048, t);
    d = min(d, coneSeg(p, prev, next, r, r * .9));
    prev = next;
  }
  return d;
}

vec3 mapAll(vec3 p) {
  vec3 d = mapPredator(p);
  float s = mapStalk(p);
  if (s < d.x) d = vec3(s, 3., 0.);
  return d;
}

// Inside-the-mouth swallow cavern SDF: wet ribbed gullet with palatine fangs around the OUTER perimeter!
vec2 mapThroat(vec3 p) {
  float z = p.z;
  float ang = atan(p.y, p.x);
  float pulse = 1. + .05 * sin(z * 1.9 + time * 1.3);
  float rad = (1.28 + .13 * sin(ang * 3. + z * .6) + .07 * cos(ang * 5. - z * 1.0)) * pulse;
  rad *= smoothstep(-5.2, 2.4, z) * .52 + .48;
  float ribs = sin(z * 6.0 + sin(ang * 4.) * .6) * .058 + sin(ang * 12. + z * 2.5) * .016;
  float wall = rad - length(p.xy) + ribs;
  float mat = 0.;
  // Backward-curving glassy palatine needle fangs framing the edges (never blocking dead-center!)
  if (z < 1.35 && z > -2.8) {
    float tRing = floor(z * 1.05);
    float aStep = 6.28318 / 10.;
    float aIdx = floor(ang / aStep + .5);
    float h0 = hash1(aIdx * 19.3 + tRing * 41.7);
    if (h0 > .28) {
      float ta = aIdx * aStep + (h0 - .5) * .24;
      vec3 root = vec3(cos(ta) * (rad + .02), sin(ta) * (rad + .02), (tRing + .5) / 1.05);
      vec3 inward = normalize(vec3(-cos(ta), -sin(ta), -.72));
      float tooth = coneSeg(p, root, root + inward * (.30 + .22 * h0), .036 * (.65 + .45 * h0), .002);
      if (tooth < wall) { wall = tooth; mat = 1.; }
    }
  }
  return vec2(wall, mat);
}

vec3 calcNormal(vec3 p) {
  float e = .0055 * max(.6, headScale * .52);
  vec3 n = vec3(0.);
  for (int i = ZERO; i < 4; i++) n += corner(i) * mapAll(p + corner(i) * e).x;
  return normalize(n);
}

vec3 calcThroatNormal(vec3 p) {
  vec3 n = vec3(0.);
  for (int i = ZERO; i < 4; i++) n += corner(i) * mapThroat(p + corner(i) * .009).x;
  return normalize(n);
}

void main() {
  vec2 sp = pixel() / size * 2. - 1.;
  sp.x *= aspect;
  sp += shake * .018;
  vec3 ro = vec3(0., 0., 3.15);
  vec3 rd = normalize(vec3(sp, -fov));

  // How far this pixel can walk unharmed: towards the predator, and down the throat.
  vec2 safe = ahead().xy;
  float wide = beam(2. / size.y / fov);

  // Subtle uneven mottled organic sac aura (NOT a crisp circular glass halo!)
  vec3 col = vec3(0.);
  vec3 toB1 = bulbPos - ro;
  float tb1 = max(0., dot(toB1, rd));
  vec3 cp1 = ro + rd * tb1 - bulbPos;
  float mottle = .82 + .24 * sin(cp1.y * 14. + cp1.x * 11. + time * .7 + lampSeed);
  float bd1 = length(cp1) / max(.28, lampScale);
  col += hue(.40 + centre * .22) * exp(-bd1 * bd1 * 32.) * (.085 + bulbPulse * .10) * mottle * mix(1., .68, twinMix);
  col += hue(.16) * exp(-bd1 * 7.4) * (.020 + level * .022) * mix(1., .68, twinMix);
  if (twinMix > .02 && insideMix < .5) {
    vec3 toB2 = bulbPos2 - ro;
    float tb2 = max(0., dot(toB2, rd));
    float bd2 = length(ro + rd * tb2 - bulbPos2) / max(.28, lampScale);
    col += hue(.54 + centre * .2) * exp(-bd2 * bd2 * 36.) * (.072 + bulbPulse * .08) * twinMix;
    col += hue(.22) * exp(-bd2 * 8.0) * (.016 + level * .018) * twinMix;
  }
  col *= (1. - rest * .3);

  // Branch A: Inside the cavernous wet mouth/throat during the drop swallow!
  if (insideMix > .02) {
    vec3 tCol = vec3(0.);
    vec3 tro = vec3(sin(time * .9) * .08, cos(time * .7) * .06, 2.35);
    float tt = max(.12, safe.y);
    float tHit = -1.;
    float tMat = 0.;
    vec3 tp = vec3(0.);
    for (int i = ZERO; i < 42 && tt < 5.8; i++) {
      tp = tro + rd * tt;
      vec2 res = mapThroat(tp);
      if (res.x < max(.008, wide * tt)) { tHit = 1.; tMat = res.y; break; }
      tt += (res.x - wide * tt) * .82;
    }
    if (scout > .5) safe.y = tt * .995;
    else if (tHit > 0.) {
      vec3 tn = calcThroatNormal(tp);
      vec3 tv = -rd;
      float tndv = max(0., dot(tn, tv));
      float tfres = pow(1. - tndv, 3.2);
      // Lit strictly by the swinging lamp inside the mouth!
      vec3 lPos = vec3(bulbPos.x * .7, bulbPos.y * .6, .95);
      vec3 lv = lPos - tp;
      float ld = length(lv);
      vec3 lDir = lv / max(ld, 1e-4);
      vec3 hv = normalize(lDir + tv);
      float ndh = max(0., dot(tn, hv));
      float att = 1. / (.28 + ld * ld * .32);
      float bump = fbm(tp.xy * 6.5 + tp.z * 4.5);
      vec3 nb = normalize(tn + vec3(bump - .5, sin(tp.z * 11.) * .2, bump - .5) * .42);
      float wet = pow(max(0., dot(nb, hv)), 68.) * 1.65 + pow(max(0., dot(nb, hv)), 20.) * .20;
      float fog = exp(-max(0., tt - .5) * .42);
      if (tMat < .5) {
        // Dark ribbed wet palate tissue, torn folds catching the swinging lamp's warm edge glow
        tCol += hue(.06) * (wet * .42 + tfres * .36) * att * fog;
        tCol += hue(.78) * pow(max(0., dot(nb, hv)), 130.) * 1.15 * att * fog;
      } else {
        // Backward-curving glassy palatine teeth inside the throat!
        tCol += mix(hue(.55), hue(.96), .58) * (pow(1. - tndv, 2.2) * .72 + pow(ndh, 130.) * 1.85) * att * fog;
      }
    }
    col = mix(col, tCol + col * .46, insideMix);
  }

  // Branch B: Colossal predator outside in the dark abyss
  if (insideMix < .98) {
    vec3 bCenter = headPos + vec3(0., .06 * headScale, -.45 * headScale);
    float bRad = 2.9 * headScale + wide * 9.;
    vec3 oc = ro - bCenter;
    float b = dot(oc, rd);
    float c = dot(oc, oc) - bRad * bRad;
    float disc = b * b - c;

    if (disc > 0.) {
      float tStart = max(.08, -b - sqrt(disc));
      float tEnd = max(tStart, -b + sqrt(disc));
      float t = max(tStart, safe.x);
      float hitMat = -1.;
      float hitAux = 0.;
      vec3 hitP = vec3(0.);

      for (int i = ZERO; i < 50 && t < tEnd; i++) {
        vec3 p = ro + rd * t;
        vec3 res = mapAll(p);
        if (res.x < max(.0042, wide * t)) {
          if (i == 0 && t > tStart) { t = tStart; continue; } // the ray ahead went too far
          hitMat = res.y;
          hitAux = res.z;
          hitP = p;
          break;
        }
        t += (res.x - wide * t) * .80;
      }

      if (scout > .5) safe.x = t * .995;
      else if (hitMat >= 0.) {
        vec3 n = calcNormal(hitP);
        vec3 v = -rd;
        float ndv = max(0., dot(n, v));
        float fresnel = pow(1. - ndv, 4.1);

        vec3 lightPos = (twinMix > .2 && length(bulbPos2 - hitP) < length(bulbPos - hitP)) ? bulbPos2 : bulbPos;
        vec3 lVec = lightPos - hitP;
        float lDist = length(lVec);
        vec3 lDir = lVec / max(lDist, 1e-4);
        vec3 hVec = normalize(lDir + v);
        float ndl = max(0., dot(n, lDir));
        float ndh = max(0., dot(n, hVec));
        float atten = 1. / (.42 + lDist * lDist * .36);

        vec3 hp = toHead(hitP);
        float frontOnly = smoothstep(-.45, .58, hp.z);
        vec3 rimDir = normalize(vec3(-.25, .94, -.48));
        float rimSpec = pow(max(0., dot(n, normalize(rimDir + v))), 22.) * pow(1. - ndv, 3.0) * frontOnly;

        // Multi-scale warty, pitted, scarred wet leather micro-bump!
        float bump1 = fbm(hp.xy * 11.5 + hp.z * 6.2);
        float bump2 = noise(hp.xz * 34. + hp.y * 27.);
        float wartB = smoothstep(.52, .88, bump2) * .65;
        vec3 nb = hitMat < .5 ? normalize(n + vec3(bump1 - .5 + wartB * .3, bump2 - .5, bump1 - .5 - wartB * .25) * .68) : n;
        float ndhB = max(0., dot(nb, hVec));

        float wetFlash = .018 + reveal * 1.85 + drop * .92 + tension * .44;
        float nearFade = smoothstep(.24, 1.05, t);

        vec3 surf = vec3(0.);
        if (hitMat < .5) {
          // Real anglerfish skin: wet black, warty, scarred, ONLY razor wet edge highlights!
          float scarEdge = hitAux * 1.4;
          float crest = smoothstep(.46, .84, bump1) + wartB * .5 + scarEdge;
          float specSharp = pow(ndhB, 105.) * (.55 + reveal * 1.25) * min(1.8, crest);
          float edge = fresnel * (.24 + .76 * ndl) * (.35 + .65 * min(1.5, crest));
          surf += hue(.76) * (specSharp + edge * .95) * atten * wetFlash * frontOnly;
          surf += hue(.06) * scarEdge * pow(ndhB, 34.) * .38 * atten * wetFlash;
          surf += hue(.92) * rimSpec * (.05 + reveal * .24 + tension * .16 + drop * .18);
        } else if (hitMat < 1.5) {
          // Glassy broken/crooked razor needle fangs emerging cleanly from wet gums!
          float gumMask = smoothstep(.0, .18, hitAux);
          float rim = pow(1. - ndv, 3.2);
          float specSharp = pow(ndh, 150.) * 2.7;
          float backGlow = pow(max(0., dot(-lDir, v)), 2.5) * .38;
          vec3 tTone = mix(hue(.56), hue(.96), .58);
          surf += tTone * (rim * .8 + specSharp + backGlow * (.03 + .5 * rim)) * atten * (.10 + wetFlash * 1.48) * gumMask;
          surf += hue(.96) * rimSpec * (.16 + reveal * .44 + drop * .48) * gumMask;
        } else if (hitMat < 2.5) {
          // UNFORGETTABLE blind eye: mostly dark unlit; on kick/build-up reveals a deep cloudy wet eyeball
          // with a MOVING PUPIL that stares straight at us as tension peaks!
          float sideSign = hitAux;
          vec3 eyeC = vec3(.63 * sideSign, .26, .43);
          vec3 eyePos = eyeC + vec3(.028 * sideSign, -.004, .016);
          vec3 eLocal = normalize(hp - eyePos);
          // Compute gaze target in head-local coordinates (camera eye-contact at end of build-up!)
          vec3 lookDir = normalize(eyeTarget - eyePos);
          float gazeDot = dot(eLocal, lookDir);
          // Cloudy deep iris ring & soft dark organic pupil submerged behind wet cornea!
          float pupil = smoothstep(.928, .966, gazeDot);
          float irisRing = smoothstep(.82, .915, gazeDot) * (1. - pupil);
          float vein = fbm(eLocal.yz * 11. + eLocal.x * 7.);
          float scleraCloud = smoothstep(.22, .80, vein) * (.38 + .62 * pow(1. - ndv, 1.3));
          // Deep refractive glint on the outer wet lens
          float wetGlint = pow(ndh, 240.) * 4.8;
          float rimEye = pow(1. - ndv, 2.5) * .62;
          // Mostly unlit in calm; unmistakably haunting on kick & end of build-up!
          float eyeVis = .02 + reveal * 1.85 + pow(tension, 1.2) * 1.45 + drop * .82;
          vec3 cloudyCol = mix(hue(.60), hue(.95), .62) * (scleraCloud * .46 + irisRing * .44 * (.6 + .4 * vein) + rimEye * .42);
          // Dark glassy pupil punches deep hole right in the cloudy eye so the stare hits your spine!
          cloudyCol *= mix(1., .04, pupil);
          cloudyCol += mix(hue(.72), hue(.98), .7) * wetGlint * 1.45;
          surf += cloudyCol * atten * eyeVis;
        } else if (hitMat < 3.5) {
          // Delicate glistening stalk leading back into the brow
          float spec = pow(ndh, 64.) * .95;
          surf += mix(hue(.38), hue(.82), .48) * (fresnel * .68 + spec) * atten * (.14 + wetFlash * .55);
        } else if (hitMat < 4.5) {
          // Dark obsidian-crimson wet gum tissue — strictly subtle glistening crests, NEVER a bright orange ribbon!
          float gumWet = pow(ndhB, 56.) * .42 + fresnel * .48;
          surf += hue(.04) * gumWet * atten * (.04 + wetFlash * .42);
          surf += hue(.85) * pow(ndh, 130.) * .55 * atten * wetFlash;
        } else {
          // Thin taut torn wet ligaments catching backlit grazing shimmer!
          float mRim = pow(1. - ndv, 2.0) * .72;
          float backT = pow(max(0., dot(-lDir, v)), 2.0) * .55;
          surf += mix(hue(.08), hue(.72), .38) * (mRim * .48 + backT * .28) * atten * (.06 + wetFlash * .85);
        }

        float fog = exp(-max(0., t - 1.3) * .42);
        float occ = smoothstep(tb1 - .08, tb1 + .26, t);
        vec3 predCol = mix(col * .04, col, occ) + surf * fog * nearFade * (1. - rest * .65);
        col = mix(predCol, col, insideMix);
      }
    }
  }

  if (scout > .5) { color = vec4(safe, 0., 1.); return; }
  // Smooth darkness beat during swallow before the next distant lamp emerges!
  col *= (1. - darkFade);
  color = vec4(max(vec3(0.), col), 1.);
}`;

const VERT_LURE = `#version 300 es
precision highp float;
${COMMON}
uniform vec3 bulbPos, bulbPos2, stalkBase, swingLag;
uniform float bulbPulse, stalkArc, chap0, chap1, chap2, chap3, chap4, twinMix, aspect, fov;
uniform float lampScale, lampSeed, insideMix, darkFade;
out vec3 tone; out float soft;

void main() {
  int id = gl_VertexID;
  vec3 p = vec3(0.);
  float lit = 0.;
  float band = .5;
  float grain = 1.05 * max(unit, .56);
  float hide = (1. - darkFade) * (1. - insideMix * .55);

  if (id < ${BULB_TOTAL}) {
    vec3 center = bulbPos;
    float scale = mix(1., .74, twinMix) * lampScale;

    if (id < ${SHELL_GRAINS}) {
      // Uneven, breathing, veined biological membrane sac (NOT a Christmas bulb!)
      float fi = float(id);
      float other = hash1(fi * 2.83 + 31. + lampSeed);
      float useB2 = step(.5, fract(fi * .6180339)) * step(.05, twinMix);
      center = mix(bulbPos, bulbPos2, useB2);

      float v = (fi + .5) / ${SHELL_GRAINS}.;
      float lat = acos(1. - 2. * v);
      float lon = fi * 2.399963;
      float sy = cos(lat);
      float sr = sin(lat);

      // Asymmetric organic sac: lop-sided lobe + breathing peristaltic pulse waves!
      float breath = sin(travel * 1.1 + lampSeed) * .055 + sin(travel * 2.3 + sy * 4.5) * .038;
      float lopsided = 1. + .16 * sin(lon + lampSeed * 2.1 + sy * 1.4) + .09 * sin(lon * 2. - sy * 2.6 + lampSeed);
      float pinch = .86 + .24 * sin(sy * 2.2 - .4 + lampSeed * .5) - .14 * smoothstep(.55, 1., sy);
      // Slight dimple & crease across membrane
      float crease = 1. - .09 * pow(max(0., sin(lon * 3. + sy * 3.8 + travel * .45 + lampSeed)), 4.);
      float syScale = mix(1.16, 1.54, chap3) * mix(1., .90, chap1);
      float srScale = mix(1., .78, chap3) * mix(1., 1.15, chap1);
      float rBulb = .255 * lopsided * pinch * crease * (1. + breath + kick * .06);
      vec3 local = vec3(cos(lon) * sr * srScale, sy * syScale, sin(lon) * sr * srScale) * rBulb;

      // Branching organic veins coursing across the translucent membrane skin!
      float vWarp = sin(lon * 2.5 + sy * 4.2 + lampSeed) * .8 + sin(sy * 6. - lon * 1.7) * .45;
      float veinA = exp(-pow(abs(sin(lon * 3. + vWarp * 1.2)) * 9.5, 2.));
      float veinB = exp(-pow(abs(sin(sy * 4.2 + lon * 2. + vWarp)) * 11., 2.));
      float veins = clamp(veinA + veinB * .85, 0., 1.);

      band = clamp(.14 + (.5 - sy * .42) * .72 + veins * .18, 0., 1.);
      vec2 h = heard(band, abs(sy * .45));
      vec3 n = normalize(local + vec3(0., .001, 0.));
      float rim = pow(1. - abs(n.z), 2.1);
      float veinLit = veins * (.32 + h.y * 1.65 + h.x * .42);
      lit = (.012 + rim * .30 + veinLit + h.y * h.y * .32 * rim) * (.55 + .65 * other);
      p = center + local * scale;
      grain *= mix(.88, 1.22, other);
    } else {
      // Unidentifiable living things moving inside the sac fluid!
      int iid = id - ${SHELL_GRAINS};
      float useB2 = step(.5, float(iid % 2)) * step(.05, twinMix);
      center = mix(bulbPos, bulbPos2, useB2);

      if (iid < 7800) {
        // 5 coiling, segmented, worm-like larval shapes writhing unpredictably inside!
        float kCount = 5.;
        float kId = float(iid % 5);
        float t = float(iid / 5) / (7800. / 5.);
        float ks = hash1(kId * 37.3 + lampSeed * 3.1 + 7.);
        float ks2 = hash1(kId * 71.1 + lampSeed + 19.);
        // Organic non-repeating coiling spine
        float ph = travel * (.52 + ks * .42) + kId * 2.1 + lampSeed;
        vec3 spine = vec3(
          sin(ph + t * 4.6) * (.08 + .06 * sin(t * 6. + ph * .7)),
          cos(ph * .71 + t * 3.8 + ks2 * 6.) * .135,
          sin(ph * .89 - t * 5.1 + ks * 5.) * .085
        );
        // Uneven segmented body thickness (fatter near head/middle, tapering unevenly!)
        float seg = .65 + .35 * sin(t * 28. - travel * 4. + kId * 3.);
        float thick = .018 * sin(t * 3.14159) * seg;
        float ca = float(iid) * 2.39996;
        vec3 off = vec3(cos(ca), sin(ca * .7), sin(ca)) * thick * hash1(float(iid) * 1.9);
        vec3 local = spine + off;
        band = clamp(.05 + kId / kCount * .85 + t * .1, 0., 1.);
        vec2 h = heard(band, t * .8);
        // Some larvae burn bright, some stay dim shadowy silhouettes!
        float pulse = .4 + .6 * sin(t * 10. - travel * 2.6 + kId * 2.);
        lit = (.06 + h.y * h.y * 1.25 * pulse + h.x * .16) * sin(t * 3.14159) * (.45 + .65 * ks);
        p = center + local * scale;
        grain = (.85 + .45 * h.y) * max(unit, .52);
      } else if (iid < 11600) {
        // Swarming cellular spores drifting slowly inside the dark fluid
        float fi = float(iid);
        float s1 = hash1(fi * 1.91 + lampSeed);
        float s2 = hash1(fi * 3.77 + 11.);
        float s3 = hash1(fi * 7.13 + 29.);
        float orbit = travel * (.18 + s1 * .35) + s2 * 6.28;
        float rad = (.03 + .135 * pow(s3, .7)) * (1. + sin(travel * 1.3 + s1 * 9.) * .15);
        vec3 local = vec3(cos(orbit) * rad, (fract(s2 + travel * .04 * (.4 + s1)) - .5) * .36, sin(orbit) * rad);
        band = clamp(.08 + s3 * .86, 0., 1.);
        vec2 h = heard(band, s1 * .9);
        lit = (.045 + h.y * h.y * 1.1 + h.x * .12) * (.4 + .6 * sin(orbit * 2.));
        p = center + local * scale;
        grain = (.78 + .6 * s1) * max(unit, .52);
      } else {
        // Off-center beating uneven organ-knot pulsing like a living heart inside the sac!
        float fi = float(iid);
        float s1 = hash1(fi * 1.71 + 3.);
        float s2 = hash1(fi * 3.17 + 19.);
        float s3 = hash1(fi * 5.91 + 47.);
        vec3 knotPos = vec3(sin(travel * .34 + lampSeed) * .045, cos(travel * .27 + lampSeed) * .055 - .02, 0.);
        float beat = 1. + kick * .28 + sin(travel * 3.2) * .08;
        float r = pow(s2, 1.8) * .068 * beat;
        float a1 = s1 * 6.28318 + travel * .25;
        float a2 = acos(1. - 2. * s3);
        vec3 local = knotPos + vec3(sin(a2) * cos(a1), cos(a2) * 1.15, sin(a2) * sin(a1)) * r;
        band = .12 + centre * .38;
        lit = (.09 + level * .18 + kick * .28) * (.45 + .9 * s1);
        p = center + local * scale;
        grain = 1.0 * max(unit, .52);
      }
    }
  } else if (id < ${BULB_TOTAL + THREAD_GRAINS}) {
    // Smooth silky hair-like threads drifting in slow deep water — ZERO sharp corners!
    int tid = id - ${BULB_TOTAL};
    float tIdx = float(tid / ${THREAD_PTS});
    float ptIdx = float(tid % ${THREAD_PTS});
    float u = ptIdx / ${THREAD_PTS - 1}.;
    float seed = hash1(tIdx * 31.7 + 4.2 + lampSeed);
    float seed2 = hash1(tIdx * 89.3 + 13.7 + lampSeed);
    float seed3 = hash1(tIdx * 17.9 + 51.1);

    float bandIdx = fract(tIdx / ${THREAD_COUNT}.);
    float age = u * 2.5;
    // Wide 5-tap temporal smoothing so snare rolls become silky hair swells — ZERO kinks or corners!
    vec2 h = heard(bandIdx, max(0., age - .32)) * .12
           + heard(bandIdx, max(0., age - .16)) * .22
           + heard(bandIdx, age) * .32
           + heard(bandIdx, min(3.8, age + .16)) * .22
           + heard(bandIdx, min(3.8, age + .32)) * .12;

    float ang = (tIdx / ${THREAD_COUNT}. - .5) * 6.28318;
    vec3 dirRad = normalize(vec3(cos(ang) * 1.32, sin(ang) * .90 - .22, (seed3 - .48) * 1.0));
    vec3 dirSide = normalize(vec3(-.95 - .25 * seed, (seed2 - .5) * 1.18, (seed3 - .5) * .68));
    vec3 dirWill = normalize(vec3((seed - .5) * 1.46, -.95 - .16 * seed2, (seed3 - .5) * .72));
    vec3 dir = normalize(mix(mix(dirRad, dirSide, chap1), dirWill, chap3));

    float len = mix(1.45, 2.95, seed2) * lampScale * (1. + .18 * (1. - insideMix) - tension * .12);
    float reach = pow(u, .92) * len;

    // Smoothstep drag lag prevents sharp bends behind the swinging sac
    float lagCurve = u * u * (3. - 2. * u);
    vec3 drag = -swingLag * (lagCurve * 1.45);
    // Lush sweeping hair-curves right from the sac collar (no rigid spoke lines!)
    float phase = travel * (.24 + seed * .14) - u * (2.2 + seed3 * 1.1);
    float bend = sin(u * 2.5 + seed * 6.28) * (.22 * u + .46 * u * u);
    float swayX = sin(phase + seed * 6.28) * (.08 + u * .52) + bend * (seed2 > .5 ? 1. : -1.);
    float swayY = cos(phase * .61 + seed2 * 6.28) * (.06 + u * .30) - u * u * .32 + sin(u * 2.9 + seed3 * 6.28) * (.14 * u);
    float swayZ = sin(phase * .49 + seed3 * 6.28) * (.08 + u * .38);

    if (chap4 > .05) {
      float sw = u * 2.4 * chap4;
      vec2 rotXZ = turn(sw) * vec2(dir.x, dir.z);
      dir.x = rotXZ.x; dir.z = rotXZ.y;
    }

    vec3 perp = normalize(cross(dir, vec3(0., 0., 1.) + vec3(.01, .02, 0.)));
    float smoothSwell = h.y * .09 * smoothstep(0., .28, u) * smoothstep(1., .32, u);

    float useB2 = step(.5, mod(tIdx, 2.)) * step(.05, twinMix);
    vec3 origin = mix(bulbPos, bulbPos2, useB2);
    vec3 anchor = origin + vec3(cos(ang) * .12, -.11 + sin(ang) * .04, sin(ang) * .12) * lampScale;
    p = anchor + dir * reach + vec3(swayX, swayY, swayZ) + drag + perp * (smoothSwell * sin(u * 3.1 - travel * 1.2 + seed * 4.));

    float primary = step(.66, seed2);
    float pearl = pow(max(0., sin(u * 12. - travel * 2.4 + seed * 10.)), 8.) * .55;
    float fade = smoothstep(0., .045, u) * smoothstep(1., .08, u);
    band = clamp(bandIdx * .80 + u * .20, 0., 1.);
    lit = fade * (.038 + h.x * h.x * .22 + h.y * h.y * 1.9 + pearl * (h.x * .6 + h.y * 1.7)) * mix(.58, 1.38, primary) * (.55 + .55 * seed3);
    grain = (mix(.74, 1.06, primary) + .42 * h.y * smoothstep(.04, .35, u)) * max(unit, .52);
  } else {
    int sid = id - ${BULB_TOTAL + THREAD_GRAINS};
    float t = (float(sid) + .5) / ${STALK_GRAINS}.;
    float seed = hash1(float(sid) * 3.71 + 11.);
    vec3 a = stalkBase;
    vec3 c = mix(stalkBase, bulbPos, .46) + vec3(0., stalkArc, .24);
    p = mix(mix(a, c, t), mix(c, bulbPos, t), t);
    vec2 h = heard(clamp(1. - t, 0., 1.), (1. - t) * .9);
    band = clamp(.2 + t * .6, 0., 1.);
    lit = (.016 + h.y * h.y * .85 + kick * .18 * t) * (.18 + .82 * t) * (.45 + .55 * seed);
    grain = .72 * max(unit, .52);
    hide *= (1. - smoothstep(.02, .22, insideMix));
  }

  vec3 rel = p - vec3(0., 0., 3.15);
  float zDist = max(.22, -rel.z);
  float near = fov / zDist;
  vec2 at = rel.xy * near;
  at.x /= aspect;
  gl_Position = vec4(at, 0., 1.);

  float focusDist = max(.3, 3.15 - bulbPos.z);
  float focus = abs(zDist - focusDist);
  soft = clamp(focus * 5.0 * unit, 0., 22. * unit);
  gl_PointSize = grain * 2. + soft * 2.;

  float area = grain / (grain + soft);
  tone = hue(band) * lit * area * area * 2.0 * (1. - rest * .35) * hide;
}`;

const VERT_PLANKTON = `#version 300 es
precision highp float;
${COMMON}
uniform vec3 bulbPos, bulbPos2;
uniform float aspect, fov, diveVel, twinMix, darkFade;
out vec3 tone; out float soft;

void main() {
  float i = float(gl_VertexID);
  float s1 = hash1(i * 1.37 + 19.3);
  float s2 = hash1(i * 4.91 + 73.1);
  float s3 = hash1(i * 9.23 + 3.7);
  float s4 = hash1(i * 15.7 + 41.9);

  float isBokeh = step(.952, s3);
  float zLayer = isBokeh > .5 ? mix(.42, 1.4, s1) : mix(.85, 5.4, pow(s3, .85));
  float z = 3.15 - mod(zLayer + travel * (.06 + s4 * .14) + diveVel * .42, 5.0);
  if (z > 2.75) z -= 5.0;

  float spreadX = isBokeh > .5 ? 2.6 : 5.4;
  float spreadY = isBokeh > .5 ? 1.7 : 3.3;
  float x = (s1 - .5) * spreadX + sin(travel * (.10 + s4 * .13) + s2 * 6.28) * .35;
  float y = (s2 - .5) * spreadY + cos(travel * (.08 + s1 * .11) + s3 * 6.28) * .25 + mod(travel * .025 * (.4 + s4) + s1, spreadY) - spreadY * .5;
  vec3 p = vec3(x, y, z);
  p.xy *= 1. + drop * .28 * smoothstep(.2, 2.5, p.z);

  float dB1 = length(p - bulbPos);
  float dBulb = twinMix > .1 ? min(dB1, length(p - bulbPos2)) : dB1;
  float bulbLight = 1. / (.42 + dBulb * dBulb * .76);
  float band = clamp(s4 * .80 + smoothstep(2.4, .2, dBulb) * .16, 0., 1.);
  vec2 h = heard(band, clamp(dBulb * .35, 0., 2.5));

  vec3 rel = p - vec3(0., 0., 3.15);
  float zDist = max(.22, -rel.z);
  float near = fov / zDist;
  vec2 at = rel.xy * near;
  at.x /= aspect;
  gl_Position = vec4(at, 0., 1.);

  float focusDist = max(.3, 3.15 - bulbPos.z);
  float focus = abs(zDist - focusDist);
  float grain = mix(.92, isBokeh > .5 ? 4.2 : 1.55, s1 * s1) * max(unit, .55);
  soft = clamp(focus * (isBokeh > .5 ? 19. : 4.6) * unit, 0., (isBokeh > .5 ? 56. : 20.) * unit);
  gl_PointSize = grain * 2. + soft * 2.;

  float area = grain / (grain + soft);
  float lit = (.056 + bulbLight * .38 + h.y * h.y * .85 + kick * .14 * bulbLight) * (.32 + .68 * s2);
  if (isBokeh > .5) lit *= 1.65;
  lit *= smoothstep(.24, .75, zDist) * smoothstep(5.6, 2.2, zDist);
  tone = hue(band) * lit * area * area * mix(1.3, 2.7, isBokeh) * (1. - rest * .25) * (1. - darkFade * .78);
}`;

const FRAG_GRAIN = `#version 300 es
precision highp float;
in vec3 tone; in float soft; out vec4 color;
void main() {
  float d = length(gl_PointCoord - .5) * 2.;
  float s = mix(exp(-d * d * 3.2), smoothstep(1., .72, d) * .76, clamp(soft / 6.5, 0., 1.));
  color = vec4(tone * s, 1.);
}`;

const smoothstep = (a: number, b: number, x: number) => {
  const t = Math.max(0, Math.min(1, (x - a) / (b - a)));
  return t * t * (3 - 2 * t);
};

// How long after the drop the jaws shut.
const BITE = .95;

export default function create({ gl, make, walk, add, solid, frame }: Kit): Scene {
  const abyss = make(null, FRAG_ABYSS);
  const lure = make(VERT_LURE, FRAG_GRAIN);
  const plankton = make(VERT_PLANKTON, FRAG_GRAIN);
  const empty = gl.createVertexArray();

  let bx = 0.04, by = 0.05, bz = 1.08;
  let bvx = 0, bvy = 0, bvz = 0;
  let kickPrev = 0;
  let dropPrev = 0;
  let glimpse = 0;
  let sinceGlimpse = 9;
  let swallowT = -1;
  let lampSeed = 0;
  let reveal = 0;
  let jawOpen = 0.14;
  let diveVel = 0;
  let chapSmooth = 0;
  let lastKickDir = 1;
  // Once it has tasted you it no longer hides: it circles the lamp until the song calms down.
  let bold = 0;
  let round = 0;
  let snap = 0;

  const smoothW = (c: number, k: number) => Math.max(0, 1 - Math.abs(c - k));

  return {
    draw() {
      const dt = Math.min(0.05, Math.max(0, frame.dt));
      const { time, travel, kick, tension, drop, level, energy, rest, width, height } = frame;
      const aspect = width / Math.max(1, height);
      const ch = frame.chapters % 5;

      if (dt > 0) {
        let diff = ch - chapSmooth;
        if (diff > 2.5) diff -= 5;
        if (diff < -2.5) diff += 5;
        chapSmooth = (chapSmooth + diff * (1 - Math.exp(-dt / 1.5)) + 5) % 5;

        const dropEdge = Math.max(0, drop - dropPrev);
        dropPrev = drop;
        if (dropEdge > 0.35 && (swallowT < 0 || swallowT > 5)) swallowT = 0;
        if (swallowT >= 0) {
          swallowT += dt;
          if (swallowT > BITE + 4.7) swallowT = -1;
          // Another lamp is lit while it is dark.
          if (swallowT > BITE + .95 && swallowT - dt <= BITE + .95) {
            lampSeed += 7.31;
            bold = 1;
            round = Math.PI * .5;
          }
        }

        const kickEdge = Math.max(0, kick - kickPrev);
        kickPrev = kick;
        if (kickEdge > 0.2) {
          lastKickDir = Math.sin(time * 6.7 + frame.beats * 1.618) >= 0 ? 1 : -1;
          bvx += lastKickDir * (1.75 + 1.45 * kick) * (1 - tension * 0.65);
          bvy += (0.8 + 0.65 * kick) * (Math.cos(time * 4.7) > 0 ? 1 : -0.45);
          bvz += (drop > 0.25 ? 1.05 : 0.35) * kick;
          // Now and then a hit shows what is behind the lamp, and never long enough to be sure.
          if (sinceGlimpse > 3.2 && frame.energy > .25) { sinceGlimpse = 0; glimpse = 1; }
        }
        sinceGlimpse += dt;
        glimpse *= Math.exp(-dt / .3);
        bold = Math.max(0, bold - dt * (rest > .5 ? .3 : .011));
        round += dt * (.32 + energy * .4);
        snap = Math.max(0, snap - dt);
        if (kickEdge > .3 && bold > .2 && frame.beats % 4 === 0) snap = .5;
        const near = .5 + .5 * Math.cos(round);
        const seen = Math.max(glimpse * 1.5, tension * 1.5, bold > 0 ? Math.min(1, bold * 3) * (.38 + near * .75) : 0, swallowT >= 0 && swallowT < BITE ? 1.7 : 0);
        reveal += (seen - reveal) * (1 - Math.exp(-dt / (seen > reveal ? .05 : .22)));

        const safeSpan = Math.min(0.52, aspect * 0.34);
        const w1_ = smoothW(chapSmooth, 1);
        const w3_ = smoothW(chapSmooth, 3);
        const w4_ = smoothW(chapSmooth, 4);
        const chOffX = w1_ * -0.14 + w4_ * Math.sin(travel * 0.22) * 0.22;
        const chOffY = w3_ * 0.22 + 0.05;
        const rawTx = (chOffX + Math.sin(travel * 0.29) * 0.18 + Math.sin(travel * 0.11 + 1.7) * 0.10) * (1 - tension * 0.72) + rest * 0.14;
        const targetX = Math.max(-safeSpan, Math.min(safeSpan, rawTx));
        const targetY = chOffY + Math.cos(travel * 0.21 + 0.5) * 0.09 + rest * 0.12;
        const targetZ = 1.12 + tension * 0.20 - drop * 0.24 - rest * 0.18;

        const kSpring = 6.0;
        const damp = 2.9 + tension * 1.7;
        bvx += ((targetX - bx) * kSpring - bvx * damp) * dt;
        bvy += ((targetY - by) * kSpring - bvy * damp) * dt;
        bvz += ((targetZ - bz) * kSpring - bvz * damp) * dt;
        bx += bvx * dt;
        by += bvy * dt;
        bz += bvz * dt;

        const limitX = Math.max(0.18, Math.min(0.72, aspect * 0.48) - 0.16 * smoothW(chapSmooth, 2));
        if (Math.abs(bx) > limitX) {
          bx = Math.sign(bx) * limitX;
          bvx *= -0.4;
        }

        // It opens around the lamp, waits, and shuts at once.
        const biting = swallowT > BITE - .13 && swallowT < BITE + .5;
        const jawAim = biting ? 0 : swallowT >= 0 && swallowT < BITE ? 1.12 : snap > .16 ? .95 : snap > 0 ? 0 : .2 + tension * .5 + kick * .1;
        jawOpen += (jawAim - jawOpen) * (1 - Math.exp(-dt / (biting ? .035 : jawAim > jawOpen ? .12 : .45)));

        diveVel += (drop * 1.8 + (swallowT >= 0 && swallowT < BITE ? 2.4 : 0)) * dt;
      }

      const w0 = smoothW(chapSmooth, 0) + (chapSmooth > 4 ? chapSmooth - 4 : 0);
      const w1 = smoothW(chapSmooth, 1);
      const w2 = smoothW(chapSmooth, 2);
      const w3 = smoothW(chapSmooth, 3);
      const w4 = smoothW(chapSmooth, 4);

      // Choreograph the drop swallow: lunge -> inside mouth -> darkness -> new lamp further away!
      const insideMix = 0;
      let darkFade = 0;
      let lampScale = 1.0;
      let lampDepthPush = 0;
      let lungeBoost = 0;
      const after = swallowT < 0 ? -9 : swallowT - BITE;
      // The next lamp, far away, comes up a second later.
      const next = after + 1.1;
      if (swallowT >= 0) {
        lungeBoost = smoothstep(0, .3, swallowT) * (1 - smoothstep(.5, .9, after));
        // It shuts, and that is the last thing you see for a while.
        darkFade = smoothstep(.1, .16, after) * (1 - smoothstep(1.05, 1.7, after));
        if (next >= 2.0) {
          const emerge = smoothstep(2.15, 4.9, next);
          lampScale = 0.40 + 0.60 * emerge;
          lampDepthPush = (1 - emerge) * -2.1;
        }
      }

      // Asymmetric twin separation (suppressed cleanly inside the mouth & during far new-lamp emergence)
      const sep = w2 * (1 - smoothstep(0.0, 0.35, insideMix)) * (next >= 2.2 ? smoothstep(2.6, 4.6, next) : 1);
      const sepX = sep * Math.min(1, aspect * 0.88);
      const fov = aspect < 1 ? 1.52 + 0.48 * aspect : 2.0;

      const b1x = bx - 0.27 * sepX + (next >= 2.2 ? (1 - smoothstep(2.4, 5.2, next)) * 0.26 : 0);
      const b1y = by + 0.10 * sep + Math.sin(travel * 0.62) * 0.04 * sep;
      const b1z = bz + 0.08 * sep + lampDepthPush;
      const b2x = bx + 0.30 * sepX;
      const b2y = by - 0.14 * sep + Math.cos(travel * 0.54) * 0.04 * sep;
      const b2z = bz - 0.12 * sep + lampDepthPush;

      const headScale = 1.68 + tension * 0.28 + drop * 0.42 + lungeBoost * 0.72;
      let hx = 0.42 * w0 + (-0.22 + Math.sin(travel * 0.11) * 0.34) * w1 + Math.sin(travel * 0.09) * 0.10 * w2 + 0.16 * w3 + Math.sin(travel * 0.18) * 0.52 * w4;
      let hy = -0.10 * w0 - 0.10 * w1 - 0.14 * w2 + 0.34 * w3 + Math.cos(travel * 0.13) * 0.20 * w4;
      const waits = -1.75 + tension * 1.05 + energy * .2 - rest * 1.2;
      let hz = waits + (-.3 - waits) * lungeBoost + smoothstep(.3, BITE, swallowT) * lungeBoost * .35;
      // Push predator far behind darkness when the new distant lamp first appears!
      if (next >= 2.2) hz -= (1 - smoothstep(3.2, 5.8, next)) * 2.6;
      // Around the lamp and back: near on one side, then only a shape far behind it.
      const loose = Math.min(1, bold * 3) * (1 - tension);
      hx += (Math.sin(round) * Math.min(1.5, aspect * .9) - hx) * loose * .8;
      hy += Math.sin(round * .7) * .3 * loose;
      hz += (Math.cos(round) * .55 - .15 + Math.min(1, snap * 4) * .4) * loose;

      let ry = (-0.52 + Math.sin(travel * 0.08) * 0.14) * w0
             + (0.72 + Math.sin(travel * 0.09) * 0.18) * w1
             + (Math.sin(travel * 0.07) * 0.12) * w2
             + (-0.28 + Math.sin(travel * 0.08) * 0.18) * w3
             + (-travel * 0.12) * w4;
      let rx = 0.10 * w0 + 0.06 * w1 - 0.10 * w2 + 0.36 * w3 + 0.08 * Math.sin(travel * 0.14) * w4;
      ry += (-Math.sin(round) * .75 + Math.cos(round) * .5 - ry) * loose * .8;
      let rz = Math.sin(travel * 0.07 + 1.1) * 0.08 + Math.cos(round) * .22 * loose;

      // Blind eye pupil wanders restlessly during calm/groove, then LOCKS DEAD STRAIGHT AT US at end of build-up!
      const stare = smoothstep(0.32, 0.92, tension);
      const wanderX = Math.sin(travel * 0.53) * 0.38;
      const wanderY = Math.cos(travel * 0.37 + 1.2) * 0.22;
      const eyeTarget: [number, number, number] = [
        0.63 + wanderX * (1 - stare) - 0.12 * stare,
        0.26 + wanderY * (1 - stare),
        1.55,
      ];

      const bulbPos: [number, number, number] = [b1x, b1y, b1z];
      const bulbPos2: [number, number, number] = [b2x, b2y, b2z];
      const stalkBase: [number, number, number] = [hx * 0.78 + 0.12, hy + 0.62 * headScale, hz + 0.28 * headScale];
      const shake: [number, number] = [Math.sin(time * 29.3) * (drop * 0.20 + lungeBoost * 0.15), Math.cos(time * 24.7) * (drop * 0.16 + lungeBoost * 0.12)];
      const bulbPulse = Math.min(1.25, kick * 0.75 + level * 0.35);
      const stalkArc = 0.52 + w3 * 0.22 + bvy * 0.05;

      // Pass 1: solid raymarched anglerfish / inside-mouth swallow cavern
      solid();
      const sA = abyss.use();
      sA.bulbPos(bulbPos);
      sA.bulbPos2(bulbPos2);
      sA.stalkBase(stalkBase);
      sA.headPos([hx, hy, hz]);
      sA.headRot([rx, ry, rz]);
      sA.eyeTarget(eyeTarget);
      sA.jawOpen(jawOpen);
      sA.reveal(Math.min(1.8, reveal));
      sA.bulbPulse(bulbPulse);
      sA.stalkArc(stalkArc);
      sA.headScale(headScale);
      sA.twinMix(sep);
      sA.aspect(aspect);
      sA.fov(fov);
      sA.insideMix(insideMix);
      sA.darkFade(darkFade);
      sA.lampScale(lampScale);
      sA.lampSeed(lampSeed);
      sA.shake(shake);
      walk(sA);
      gl.bindVertexArray(empty);

      // Pass 2: additive uneven veined breathing lamp sac, unidentifiable shapes inside, silky hair threads
      add();
      const sL = lure.use();
      sL.bulbPos(bulbPos);
      sL.bulbPos2(bulbPos2);
      sL.stalkBase(stalkBase);
      sL.swingLag([bvx * 0.13, bvy * 0.13, bvz * 0.09]);
      sL.bulbPulse(bulbPulse);
      sL.stalkArc(stalkArc);
      sL.chap0(w0);
      sL.chap1(w1);
      sL.chap2(w2);
      sL.chap3(w3);
      sL.chap4(w4);
      sL.twinMix(sep);
      sL.aspect(aspect);
      sL.fov(fov);
      sL.lampScale(lampScale);
      sL.lampSeed(lampSeed);
      sL.insideMix(insideMix);
      sL.darkFade(darkFade);
      gl.bindVertexArray(empty);
      gl.drawArrays(gl.POINTS, 0, LURE_TOTAL);

      // Pass 3: multi-depth plankton & dreamy out-of-focus foreground bokeh orbs
      const sP = plankton.use();
      sP.bulbPos(bulbPos);
      sP.bulbPos2(bulbPos2);
      sP.twinMix(sep);
      sP.aspect(aspect);
      sP.fov(fov);
      sP.diveVel(diveVel);
      sP.darkFade(darkFade);
      gl.bindVertexArray(empty);
      gl.drawArrays(gl.POINTS, 0, PLANKTON_GRAINS);
    },
    dispose() {
      abyss.dispose();
      lure.dispose();
      plankton.dispose();
      gl.deleteVertexArray(empty);
    },
  };
}
