#version 300 es
precision highp float;

//: common

uniform sampler2D spine;
uniform vec2 viewSize;
uniform vec4 lamps;
uniform float segCount[16];
uniform float pedAlive[16];
uniform float pedScale[16];
uniform float pedStriding[16];
uniform float tensionCoil;
uniform float bellyMix;
uniform float restMode;
uniform float drawMode;

out vec2 qUv;
out vec2 segMeta;    // x = segFrac (0 head..1 tail), y = segBand
flat out int partId;
out vec4 state;      // x = depth z, y = pitchHit, z = plateWidth, w = extra (phase/bone/u)
out vec2 worldPos;
out vec2 dirVec;
out float alive;
out float scaleOut;
out float pedSeed;
out float altPlate;
out float restT;

vec4 getSpine(int p, int s) {
  return texelFetch(spine, ivec2(clamp(s, 0, 39), p * 2), 0);
}
vec4 getAttr(int p, int s) {
  return texelFetch(spine, ivec2(clamp(s, 0, 39), p * 2 + 1), 0);
}

void emitQuad(vec2 center, vec2 fwd, vec2 rgt, float halfL, float halfW, vec2 corner) {
  vec2 wp = center + fwd * (corner.x * halfL) + rgt * (corner.y * halfW);
  worldPos = wp;
  qUv = corner;
  dirVec = fwd;
  gl_Position = vec4(wp / viewSize, 0., 1.);
}

void main() {
  int vid = gl_VertexID;
  vec2 corner = vec2(vid == 1 || vid == 3 ? 1. : -1., vid >= 2 ? 1. : -1.);
  alive = 0.;
  partId = 0;
  qUv = corner;
  segMeta = vec2(0.);
  state = vec4(0.);
  worldPos = vec2(0.);
  dirVec = vec2(1., 0.);
  scaleOut = 1.;
  pedSeed = 0.;
  altPlate = 0.;
  restT = 0.;

  float hideForBelly = 1. - smoothstep(.08, .38, bellyMix);

  if (drawMode < .5) {
    int inst = gl_InstanceID;
    int pedIdx = inst / (360);
    int rem = inst - pedIdx * (360);
    int drawSeg = rem / 9;
    int part = rem - drawSeg * 9;
    int nSegs = int(segCount[pedIdx]);
    int segIdx = (nSegs - 1) - drawSeg;

    if (pedIdx >= 16 || segIdx < 0 || pedAlive[pedIdx] < .01 || hideForBelly < .01) {
      gl_Position = vec4(3., 3., 0., 1.);
      return;
    }

    vec4 sp = getSpine(pedIdx, segIdx);
    vec4 spPrev = getSpine(pedIdx, max(0, segIdx - 1));
    vec4 spNext = getSpine(pedIdx, min(nSegs - 1, segIdx + 1));
    vec4 at = getAttr(pedIdx, segIdx);

    float sc = pedScale[pedIdx];
    float segFrac = float(segIdx) / max(1., float(nSegs - 1));
    float segBand = at.y;
    vec2 h = heard(segBand, segFrac * .14);
    // During build-up coil, everything goes still BUT the feelers (suppress body bounce & leg clench!)
    float bodyStill = 1. - tensionCoil * .92;
    float pitchHit = clamp(h.y * h.y * 1.35 + h.x * h.x * .16, 0., 1.2) * bodyStill;
    float isAlt = mod(float(segIdx), 2.);
    float seed = hash1(float(pedIdx) * 13.7 + 3.1);

    // Real Scolopendra proportions: wide, heavy overlapping armour shields alternating narrow/wide
    float bodyTaper = smoothstep(-.10, .11, segFrac) * (1. - .24 * smoothstep(.80, 1., segFrac));
    float altWidth = mix(.90, 1.09, isAlt);
    float plateW = at.x * 1.32 * bodyTaper * altWidth * (1. + pitchHit * .11 + kick * .045 * bodyStill);
    float segLen = at.x * 1.56;
    float liftZ = pitchHit * .15 + kick * .035 * bodyStill;
    float z = sp.z - liftZ;

    vec2 fwd = normalize(vec2(cos(sp.w), sin(sp.w)));
    vec2 rgt = vec2(-fwd.y, fwd.x);
    vec2 pos = sp.xy;

    // Physical kick impact: ripples perpendicularly through the armoured body instead of flashing light!
    float bodyJolt = kick * .052 * sc * sin(float(segIdx) * 1.15 - travel * 5. + float(pedIdx) * 3.7) * bodyStill;
    pos += rgt * bodyJolt;

    vec2 toLamp = normalize(lamps.xy - pos + vec2(.001));
    float shOff = (.055 + max(0., z) * .07 + liftZ * .28) * sc;

    alive = pedAlive[pedIdx] * hideForBelly;
    partId = part;
    segMeta = vec2(segFrac, segBand);
    state = vec4(z, pitchHit, plateW, at.z);
    scaleOut = sc;
    pedSeed = seed;
    altPlate = isAlt;

    if (part == 0) {
      vec2 scPos = pos - toLamp * shOff;
      emitQuad(scPos, fwd, rgt, segLen * 1.15, plateW * 1.95, corner);
      return;
    }

    if (part == 1) {
      if (segIdx == 0) { gl_Position = vec4(3., 3., 0., 1.); alive = 0.; return; }
      vec2 midP = mix(pos, spPrev.xy, .5);
      vec2 d = normalize(spPrev.xy - pos + vec2(1e-5));
      vec2 r = vec2(-d.y, d.x);
      emitQuad(midP, d, r, max(segLen * .52, length(spPrev.xy - pos) * .58), plateW * .82, corner);
      return;
    }

    if (part >= 2 && part <= 7) {
      if (segIdx == 0) { gl_Position = vec4(3., 3., 0., 1.); alive = 0.; return; }
      float side = part <= 4 ? -1. : 1.;
      int bone = part <= 4 ? (part - 2) : (part - 5);

      // Smooth metachronal wave — long hypnotic rowing ripples down the body!
      float phase = at.z + (side > 0. ? .62 : 0.) + seed * 6.283;
      float legActive = pedStriding[pedIdx] * (1. - tensionCoil * .93);
      float swing = sin(phase) * legActive;
      float stepLift = max(0., cos(phase)) * legActive;

      // Tuck legs gently on inner side of sharp bends so coils stay ominous, not spiky haystacks!
      float innerTuck = clamp(-at.w * side * 1.35, 0., .42);

      // Pitch clench: legs violently curl & pull in when this segment's pitch plays or on kick!
      float clench = clamp(pitchHit * .85 + kick * .32 * (1. - tensionCoil * .7), 0., 1.);
      float legBase = mix(.74, 1.32, pow(segFrac, .95)) * (1. - innerTuck * .58) * (pedIdx >= 5 ? .82 : 1.0);
      float legScale = legBase * (at.x / .075);
      // Graceful backward sweep toward the tail
      float baseSweep = mix(.14, -.86, segFrac);
      float tremor = sin(time * 32. + float(segIdx) * 5.7 + side * 3.1) * clench * .04;

      vec2 root = pos + rgt * (side * plateW * .60) - fwd * (segLen * .04);
      // Femur: sweeping muscular base
      float a0 = baseSweep + swing * .44 + clench * .46 + tremor;
      float l0 = (.108 * (1. - clench * .26)) * legScale;
      vec2 knee = root + (rgt * side * cos(a0) + fwd * sin(a0)) * l0;

      // Tibia: arched fluid knee joint
      float a1 = a0 - .42 - swing * .28 - clench * .66 - stepLift * .14;
      float l1 = (.126 * (1. - clench * .22)) * legScale;
      vec2 ankle = knee + (rgt * side * cos(a1) + fwd * sin(a1)) * l1;

      // Tarsus + claw: slender curved scythe tip
      float a2 = a1 - .48 - clench * .72 + stepLift * .18;
      float l2 = (.134 * (1. - clench * .18)) * legScale;
      vec2 tip = ankle + (rgt * side * cos(a2) + fwd * sin(a2)) * l2;

      vec2 pA = bone == 0 ? root : bone == 1 ? knee : ankle;
      vec2 pB = bone == 0 ? knee : bone == 1 ? ankle : tip;
      float wBase = (bone == 0 ? .025 : bone == 1 ? .018 : .012) * legScale;
      vec2 bDir = pB - pA;
      float bLen = max(length(bDir), 1e-4);
      vec2 bFwd = bDir / bLen;
      vec2 bRgt = vec2(-bFwd.y, bFwd.x);
      float blurPad = clamp(abs(z) * .045, 0., .06) * sc;
      emitQuad((pA + pB) * .5, bFwd, bRgt, bLen * .5 + wBase * 1.3 + blurPad, wBase * 1.85 + blurPad, corner);
      // Pass inner occlusion slightly via w
      state.w = innerTuck;
      return;
    }

    // part == 8: Wide overlapping dorsal armoured tergite shield plate
    vec2 spMixDir = normalize(spPrev.xy - spNext.xy + fwd * .001);
    vec2 pRgt = vec2(-spMixDir.y, spMixDir.x);
    float blurPad = clamp(abs(z) * .05, 0., .08) * sc;
    emitQuad(pos, spMixDir, pRgt, segLen * .86 + blurPad, plateW * 1.15 + blurPad, corner);
    return;
  }

  // drawMode == 1: Head shields, curved forcipules, beaded antennae, tail legs, and rest feeler
  int inst = gl_InstanceID;
  if (inst >= 736) {
    int ri = inst - 736;
    if (restMode < .01) { gl_Position = vec4(3., 3., 0., 1.); return; }
    float u = float(ri) / 25.;
    vec2 base = vec2(viewSize.x + .06, viewSize.y * .16);
    float reach = viewSize.x * .92 * smoothstep(.0, .85, restMode);
    float segStep = reach / 26.;
    float w0 = sin(time * .29) * .32 + sin(time * .17 + 1.4) * .20;
    float w1 = sin(time * .43 + .8) * .50 + cos(time * .21) * .28;

    vec2 p = base;
    float ang = 3.14159 + .18 + w0 * .38;
    for (int k = 0; k < 26; k++) {
      if (k == ri) break;
      float ku = float(k) / 25.;
      float curl = w1 * (.05 + ku * .20) + sin(time * .58 - ku * 4.2) * (.07 + ku * .18);
      ang += curl * .42;
      p += vec2(cos(ang), sin(ang)) * segStep * mix(1.24, .64, ku);
    }
    float nextAng = ang + (w1 * (.05 + u * .20) + sin(time * .58 - u * 4.2) * (.07 + u * .18)) * .42;
    float curLen = segStep * mix(1.24, .64, u);
    vec2 pNext = p + vec2(cos(nextAng), sin(nextAng)) * curLen;
    vec2 fDir = normalize(pNext - p + vec2(-1e-4, 0.));
    vec2 fRgt = vec2(-fDir.y, fDir.x);
    float rad = mix(.040, .008, pow(u, .76)) * min(viewSize.x, viewSize.y);
    emitQuad((p + pNext) * .5, fDir, fRgt, curLen * .74 + rad * .9, rad * 2.2, corner);
    partId = 13;
    alive = restMode;
    restT = u;
    state = vec4(mix(.12, -.05, sin(u * 2.4)), .08 + .08 * sin(time * .6 - u * 4.), rad, time);
    segMeta = vec2(u, .18 + u * .6);
    scaleOut = min(viewSize.x, viewSize.y);
    return;
  }

  int pedIdx = inst / 46;
  int sub = inst - pedIdx * 46;
  if (pedIdx >= 16 || pedAlive[pedIdx] < .01 || hideForBelly < .01) {
    gl_Position = vec4(3., 3., 0., 1.);
    return;
  }

  int nSegs = int(segCount[pedIdx]);
  vec4 head = getSpine(pedIdx, 0);
  vec4 hAt = getAttr(pedIdx, 0);
  vec4 tail = getSpine(pedIdx, nSegs - 1);
  vec4 tAt = getAttr(pedIdx, nSegs - 1);
  float sc = pedScale[pedIdx];
  float seed = hash1(float(pedIdx) * 13.7 + 3.1);
  vec2 hFwd = normalize(vec2(cos(head.w), sin(head.w)));
  vec2 hRgt = vec2(-hFwd.y, hFwd.x);
  vec2 tFwd = normalize(vec2(cos(tail.w), sin(tail.w)));
  vec2 tRgt = vec2(-tFwd.y, tFwd.x);

  float hitLow = heard(.08, 0.).y;
  float hitHigh = heard(.78, 0.).y;
  alive = pedAlive[pedIdx] * hideForBelly;
  scaleOut = sc;
  pedSeed = seed;

  if (sub == 0) {
    // Broad flat glossy cephalic head shield
    float blurPad = clamp(abs(head.z) * .05, 0., .08) * sc;
    float hw = hAt.x * 1.48;
    emitQuad(head.xy + hFwd * (hAt.x * .44), hFwd, hRgt, hw * .98 + blurPad, hw * 1.12 + blurPad, corner);
    partId = 9;
    state = vec4(head.z - hitLow * .06, hitLow, hw, hAt.z);
    segMeta = vec2(0., .08);
    return;
  }

  if (sub >= 1 && sub <= 4) {
    // Curved obsidian scythe forcipules (venom fangs) snapping on kicks!
    float side = sub <= 2 ? -1. : 1.;
    int bone = (sub == 1 || sub == 3) ? 0 : 1;
    float snap = kick * .52 + tensionCoil * .38 + hitLow * .28 + sin(time * 8. + seed * 12.) * .08 * tensionCoil;
    vec2 fRoot = head.xy + hFwd * (hAt.x * .56) + hRgt * (side * hAt.x * .72);
    float a0 = .24 + snap * .65;
    vec2 fElbow = fRoot + (hFwd * cos(a0) + hRgt * side * sin(a0)) * (hAt.x * 1.48);
    float a1 = -snap * .35 - .78;
    vec2 fTip = fElbow + (hFwd * cos(a1) + hRgt * side * sin(a1)) * (hAt.x * 1.38);

    vec2 pA = bone == 0 ? fRoot : fElbow;
    vec2 pB = bone == 0 ? fElbow : fTip;
    vec2 bd = pB - pA;
    float bl = max(length(bd), 1e-4);
    vec2 bf = bd / bl;
    vec2 br = vec2(-bf.y, bf.x);
    float fw = (bone == 0 ? .044 : .026) * (hAt.x / .075);
    emitQuad((pA + pB) * .5, bf, br, bl * .56 + fw * .85, fw * 1.75, corner);
    partId = 10;
    state = vec4(head.z - .02, kick + hitLow * .5, fw, float(bone));
    segMeta = vec2(float(bone), .04);
    return;
  }

  if (sub >= 5 && sub <= 10) {
    // Long thick curved posterior terminal legs (anal legs)
    int tSub = sub - 5;
    float side = tSub < 3 ? -1. : 1.;
    int bone = tSub < 3 ? tSub : (tSub - 3);
    float sway = sin(travel * 1.35 + seed * 11. + side * .9) * .16 * (1. - tensionCoil * .85);
    float spread = .44 + hitHigh * .22 + sway;
    vec2 root = tail.xy - tFwd * (tAt.x * .44) + tRgt * (side * tAt.x * .62);
    float l0 = tAt.x * 1.95;
    float l1 = tAt.x * 2.25;
    float l2 = tAt.x * 2.15;
    float a0 = spread;
    vec2 p1 = root + (-tFwd * cos(a0) + tRgt * side * sin(a0)) * l0;
    float a1 = a0 - .22 - hitHigh * .16;
    vec2 p2 = p1 + (-tFwd * cos(a1) + tRgt * side * sin(a1)) * l1;
    float a2 = a1 - .38 - hitHigh * .18;
    vec2 p3 = p2 + (-tFwd * cos(a2) + tRgt * side * sin(a2)) * l2;

    vec2 pA = bone == 0 ? root : bone == 1 ? p1 : p2;
    vec2 pB = bone == 0 ? p1 : bone == 1 ? p2 : p3;
    vec2 bd = pB - pA;
    float bl = max(length(bd), 1e-4);
    vec2 bf = bd / bl;
    vec2 br = vec2(-bf.y, bf.x);
    float w = (bone == 0 ? .034 : bone == 1 ? .024 : .014) * (tAt.x / .075);
    emitQuad((pA + pB) * .5, bf, br, bl * .56 + w * 1.1, w * 1.8, corner);
    partId = 12;
    state = vec4(tail.z, hitHigh, w, float(bone));
    segMeta = vec2(1., .92);
    return;
  }

  // 11..42: Long sweeping beaded antennae — ALIVE and nervous during the still build-up coil!
  int aSub = sub - 11;
  if (aSub >= 32) { gl_Position = vec4(3., 3., 0., 1.); alive = 0.; return; }
  float side = aSub < 16 ? -1. : 1.;
  int k = aSub < 16 ? aSub : (aSub - 16);
  float u = float(k) / 15.;

  float probeSpeed = mix(.85, 2.45, tensionCoil);
  float searchA = sin(time * probeSpeed * (.82 + seed * .35) + side * 1.6 + seed * 9.) * (.28 + tensionCoil * .36);
  float searchB = cos(time * probeSpeed * 1.37 - side * 1.2 + seed * 5.) * (.24 + hitHigh * .28);
  float segL = hAt.x * mix(1.06, .66, u);
  vec2 p = head.xy + hFwd * (hAt.x * 1.18) + hRgt * (side * hAt.x * .54);
  float ang = head.w + side * (.52 + searchA * .62);
  for (int i = 0; i < 16; i++) {
    if (i == k) break;
    float iu = float(i) / 15.;
    float bend = side * (.085 + iu * .14) + sin(time * (probeSpeed * 1.62) - iu * 4.2 + side * 2.0 + seed * 7.) * (.11 + iu * .28) + searchB * iu * .22;
    ang += bend * .56;
    p += vec2(cos(ang), sin(ang)) * hAt.x * mix(1.06, .66, iu);
  }
  float nAng = ang + (side * (.085 + u * .14) + sin(time * (probeSpeed * 1.62) - u * 4.2 + side * 2.0 + seed * 7.) * (.11 + u * .28) + searchB * u * .22) * .56;
  vec2 pNext = p + vec2(cos(nAng), sin(nAng)) * segL;
  vec2 af = normalize(pNext - p + vec2(1e-5));
  vec2 ar = vec2(-af.y, af.x);
  float aw = hAt.x * mix(.32, .064, pow(u, .70));
  emitQuad((p + pNext) * .5, af, ar, segL * .64 + aw * 1.2, aw * 2.1, corner);
  partId = 11;
  state = vec4(head.z - .01, hitHigh, aw, u);
  segMeta = vec2(u, clamp(.7 + u * .28, 0., 1.));
}
