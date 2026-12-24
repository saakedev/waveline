#version 300 es
precision highp float;
in vec2 uv; out vec4 color;

//: common

//: walk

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

// Which way the head and the jaw are turned, and the plane the stalk lies in: the same for every step of every ray.
mat3 headTurn, jawTurn, jawBack;
vec3 stalkSide;
void prepare() {
  headTurn = rotY(-headRot.y) * rotX(-headRot.x) * rotZ(-headRot.z);
  jawTurn = rotX(-jawOpen * .78);
  jawBack = rotX(jawOpen * .78);
  vec3 across = cross(bulbPos - stalkBase, vec3(0., stalkArc, .24));
  stalkSide = across / max(length(across), 1e-5);
}

vec3 toHead(vec3 p) { return headTurn * ((p - headPos) / headScale); }

// No tooth of a row and no gum is nearer than this. It costs next to nothing, and most of the time it is enough.
float rowAway(vec3 p, float rx, float rz, float yBase, float reach, float thick) {
  return max(abs(length(vec2(p.x / rx, p.z / rz)) - 1.) * min(rx, rz) - thick, abs(p.y - yBase) - reach);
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

  // Warty, deeply folded, scarred real anglerfish skin relief! From far away it makes no difference.
  float sc = 0.;
  if (head < .8) {
    vec3 w = h * 3.1 + .65 * sin(h.yzx * 2.8 + .7);
    float folds = (sin(w.y * 4.8 + w.z * 2.4) * sin(w.x * 3.6 - w.y * 2.0)) * .042 * smoothstep(-1.1, .75, h.z);
    sc = scars(h);
    head += folds + warts3(h) * 1.35 * smoothstep(-1.2, .7, h.z) - sc * .036;
  }

  // Massive hinged angular lower mandible swinging WIDE downward
  vec3 hinge = vec3(0., -.18, -.62);
  vec3 jp = h - hinge;
  jp = jawTurn * jp;
  jp += hinge;
  vec3 jm = vec3(abs(jp.x), jp.yz);

  float lowerRim = coneSeg(jm, vec3(0., -.52, 1.08), vec3(.95, -.42, .16), .155, .205);
  float lowerSide = coneSeg(jm, vec3(.95, -.42, .16), vec3(1.36, -.18, -1.22), .22, .38);
  float chin = coneSeg(jp, vec3(0., -.56, 1.12), vec3(0., -.78, .66), .14, .20);
  float jaw = smin(smin(lowerRim, lowerSide, .15), chin, .17);
  float lowerCav = ellip(jp - vec3(0., -.14, .22), vec3(.89, .46, 1.18));
  jaw = smax(jaw, -lowerCav, .12);
  if (jaw < .8) {
    vec3 jw = jp * 4.0 + .6 * sin(jp.zxy * 3.2 + .5);
    jaw += (sin(jw.y * 4.6 + jw.z * 2.9) * sin(jw.x * 3.7)) * .022 * smoothstep(-.5, .98, jp.z) + warts3(jp) * 1.15;
  }

  vec3 res = vec3(smin(head, jaw, .08), 0., sc);

  // Smooth taut torn fleshy ligaments stretching across the gaping jaw corner (ZERO flat-plane artifacts!)
  vec3 upCorner1 = vec3(.84, .02, -.04);
  vec3 loCorner1 = hinge + jawBack * (vec3(.88, -.36, -.02) - hinge);
  float lig1 = coneSeg(m, upCorner1, loCorner1, .028, .018);
  vec3 upCorner2 = vec3(.94, -.04, -.26);
  vec3 loCorner2 = hinge + jawBack * (vec3(.98, -.30, -.28) - hinge);
  float lig2 = coneSeg(m, upCorner2, loCorner2, .036, .024);
  float lig = min(lig1, lig2);
  if (lig < res.x) res = vec3(lig, 5., .75);

  // Swollen scalloped wet gum mounds smoothly fused under the tooth sockets (matId = 4)
  if (rowAway(h, .82, .82, .13, .1, .13) < res.x) {
    float ug = gumRidge(h, .82, .82, .13, 1.3);
    if (ug < res.x) res = vec3(ug, 4., 1.);
  }
  if (rowAway(jp, .90, 1.04, -.41, .1, .13) < res.x) {
    float lg = gumRidge(jp, .90, 1.04, -.41, 7.1);
    if (lg < res.x) res = vec3(lg, 4., 0.);
  }

  // Deep wet cloudy blind eyeball with moving pupil (matId = 2)
  vec3 eyePos = eyeC + vec3(.028, -.004, .016);
  float eye = length(m - eyePos) - .132;
  if (eye < res.x) res = vec3(eye, 2., h.x >= 0. ? 1. : -1.);

  // Glassy, crooked, uneven, partly-broken viperfish fangs (matId = 1)
  if (rowAway(h, .82, .82, .14, .90, .55) < res.x) {
    vec2 ut = toothRow(h, .82, .82, .14, -1., 14., .60, .023, 2.3, .08, .38);
    if (ut.x < res.x) res = vec3(ut.x, 1., ut.y);
  }
  if (rowAway(jp, .90, 1.04, -.42, 1.20, .60) < res.x) {
    vec2 lt = toothRow(jp, .90, 1.04, -.42, 1., 12., .80, .027, 13.7, .16, .44);
    if (lt.x < res.x) res = vec3(lt.x, 1., lt.y);
  }
  if (rowAway(h, .60, .60, .20, .60, .40) < res.x) {
    vec2 ut2 = toothRow(h, .60, .60, .20, -1., 9., .40, .017, 29.1, -.04, .28);
    if (ut2.x < res.x) res = vec3(ut2.x, 1., ut2.y);
  }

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
  // It is bent, but it lies flat.
  if (abs(dot(p - stalkBase, stalkSide)) - .017 > d.x) return d;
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
  prepare();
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
}
