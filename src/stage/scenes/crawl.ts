// Crawl: a giant centipede of dark glossy armoured plates crawls over the inside of the TV glass
// and through the dark behind it. Each segment owns one pitch: its legs clench and its plate lifts
// when that pitch plays. During a build-up it coils tight around the middle and goes still but for
// the feelers. On the drop it slams onto the lens belly-first — mouthparts and legs huge and close,
// scrabbling to the beat — then lets go into three, then a swarm of smaller ones until the next part.
// Rest: one slow feeler searching at the right-hand edge.
import type { Kit, Scene } from '../engine';
import { COMMON } from '../glsl';

const MAX_PEDS = 16;
const MAX_SEGS = 40;
const TEX_W = 64;
const TEX_H = MAX_PEDS * 2; // row 2*i: (x, y, z, angle), row 2*i+1: (width, segBand, legPhase, bend)

// Part types inside each centipede segment instance:
//  0 = soft cast shadow under segment + leg reach
//  1 = intersegmental pleated membrane (connects segment to previous)
//  2 = left leg femur (coxa -> knee)
//  3 = left leg tibia (knee -> ankle)
//  4 = left leg tarsus + claw (ankle -> tip)
//  5 = right leg femur
//  6 = right leg tibia
//  7 = right leg tarsus + claw
//  8 = dorsal armoured tergite plate
const PARTS_PER_SEG = 9;
const MAX_SEG_INSTANCES = MAX_PEDS * MAX_SEGS * PARTS_PER_SEG;

// Extra head / fangs / antennae / tail legs + rest feeler:
//  0: cephalic head shield, 1..4: forcipules (L/R x 2), 5..10: tail legs (L/R x 3), 11..42: antennae (L/R x 16)
const EXTRA_PER_PED = 46;
const REST_FEELER_SEGS = 26;
const MAX_EXTRA_INSTANCES = MAX_PEDS * EXTRA_PER_PED + REST_FEELER_SEGS;

const VERT_CRAWL = `#version 300 es
precision highp float;
${COMMON}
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
  return texelFetch(spine, ivec2(clamp(s, 0, ${MAX_SEGS - 1}), p * 2), 0);
}
vec4 getAttr(int p, int s) {
  return texelFetch(spine, ivec2(clamp(s, 0, ${MAX_SEGS - 1}), p * 2 + 1), 0);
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
    int pedIdx = inst / (${MAX_SEGS * PARTS_PER_SEG});
    int rem = inst - pedIdx * (${MAX_SEGS * PARTS_PER_SEG});
    int drawSeg = rem / ${PARTS_PER_SEG};
    int part = rem - drawSeg * ${PARTS_PER_SEG};
    int nSegs = int(segCount[pedIdx]);
    int segIdx = (nSegs - 1) - drawSeg;

    if (pedIdx >= ${MAX_PEDS} || segIdx < 0 || pedAlive[pedIdx] < .01 || hideForBelly < .01) {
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
  if (inst >= ${MAX_PEDS * EXTRA_PER_PED}) {
    int ri = inst - ${MAX_PEDS * EXTRA_PER_PED};
    if (restMode < .01) { gl_Position = vec4(3., 3., 0., 1.); return; }
    float u = float(ri) / ${REST_FEELER_SEGS - 1}.;
    vec2 base = vec2(viewSize.x + .06, viewSize.y * .16);
    float reach = viewSize.x * .92 * smoothstep(.0, .85, restMode);
    float segStep = reach / ${REST_FEELER_SEGS}.;
    float w0 = sin(time * .29) * .32 + sin(time * .17 + 1.4) * .20;
    float w1 = sin(time * .43 + .8) * .50 + cos(time * .21) * .28;

    vec2 p = base;
    float ang = 3.14159 + .18 + w0 * .38;
    for (int k = 0; k < ${REST_FEELER_SEGS}; k++) {
      if (k == ri) break;
      float ku = float(k) / ${REST_FEELER_SEGS - 1}.;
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

  int pedIdx = inst / ${EXTRA_PER_PED};
  int sub = inst - pedIdx * ${EXTRA_PER_PED};
  if (pedIdx >= ${MAX_PEDS} || pedAlive[pedIdx] < .01 || hideForBelly < .01) {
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
}`;

const FRAG_CRAWL = `#version 300 es
precision highp float;
${COMMON}
uniform vec4 lamps;
in vec2 qUv;
in vec2 segMeta;
flat in int partId;
in vec4 state;
in vec2 worldPos;
in vec2 dirVec;
in float alive;
in float scaleOut;
in float pedSeed;
in float altPlate;
in float restT;
out vec4 color;

// Dark oiled obsidian chitin with razor wet clearcoat specular — NO glowing white stripes!
vec3 shadeChitin(vec3 n, float band, float hit, float depthZ, float rough, float seamGlow) {
  vec3 viewDir = vec3(0., 0., 1.);
  vec3 l0 = normalize(vec3(lamps.xy - worldPos, .76));
  vec3 l1 = normalize(vec3(lamps.zw - worldPos, .62));
  vec3 h0 = normalize(l0 + viewDir);
  vec3 h1 = normalize(l1 + viewDir);

  float ndl0 = max(0., dot(n, l0));
  float ndl1 = max(0., dot(n, l1));
  float ndv = max(0., dot(n, viewDir));
  float fres = pow(1. - ndv, 3.8);

  // Tight razor clearcoat specular that catches curved bevels and glides dynamically as plates move!
  float specPow = mix(138., 42., rough);
  float sp0 = min(2.4, pow(max(0., dot(n, h0)), specPow) * 2.8);
  float sp1 = min(.62, pow(max(0., dot(n, h1)), specPow * .95) * .60);
  float broad = pow(max(0., dot(n, h0)), 14.) * .18 + pow(max(0., dot(n, h1)), 12.) * .04;

  // Slip smoothly into pure black behind the TV glass
  float depthFade = exp(-max(0., depthZ) * 1.85) * smoothstep(1.32, .12, depthZ);
  float lensWet = smoothstep(.16, -.10, depthZ);

  // Deep obsidian chitin — almost black in the body core!
  vec3 baseHue = mix(hue(.04), hue(.22), clamp(band * .45 + pedSeed * .35, 0., 1.));
  vec3 col = baseHue * (.011 + .085 * ndl0 + .018 * ndl1 + broad * .44);

  // Oily wet highlight ribbon — calm smoked rim instead of loud magenta
  vec3 specCol0 = mix(hue(.18 + band * .26), vec3(1.), .52);
  vec3 specCol1 = mix(hue(.68), vec3(1.), .40);
  col += specCol0 * (sp0 * .72 + fres * .24 * (.28 + ndl0));
  col += specCol1 * (sp1 * .42 + fres * .11 * (.2 + ndl1));

  // Pitch reaction lives ONLY in the rolled armour seams, bevel lip & joint rings!
  col += hue(band) * seamGlow * (.10 + hit * .76 + lensWet * .08);
  // Subtle specular shift when segment physically lifts
  col += specCol0 * hit * pow(max(0., dot(n, h0)), 68.) * .38;

  return col * depthFade;
}

void main() {
  float z = state.x;
  float hit = state.y;
  float band = segMeta.y;
  float blur = clamp(abs(z) * .38, .025, .42);

  // 0: Soft dark contact shadow under body & legs
  if (partId == 0) {
    float r = length(qUv * vec2(.88, 1.0));
    float a = smoothstep(1., .15, r) * .62 * alive * smoothstep(1.1, .02, z);
    color = vec4(0., 0., 0., a);
    return;
  }

  // 1: Dark pleated wet intersegmental membrane
  if (partId == 1) {
    float edge = smoothstep(1., .82 - blur, abs(qUv.y)) * smoothstep(1., .62, abs(qUv.x));
    float pleat = sin(qUv.x * 18. + pedSeed * 9.);
    vec3 n = normalize(vec3(qUv.x * .30, qUv.y * .92, sqrt(max(.06, 1. - qUv.y * qUv.y * .86))) + vec3(pleat * .26, 0., 0.));
    vec3 c = shadeChitin(n, band, hit, z + .10, .62, (.28 + .28 * pleat) * smoothstep(.08, .85, hit));
    c *= .45 + .55 * smoothstep(-.2, .9, pleat);
    float a = edge * alive;
    color = vec4(c * a * 1.5, a);
    return;
  }

  // 2..7: Smooth 3D cylindrical chitinous legs with rounded knuckles and razor dark claw
  if (partId >= 2 && partId <= 7) {
    int bone = partId <= 4 ? (partId - 2) : (partId - 5);
    float u = qUv.x * .5 + .5;
    float arch = (bone == 2 ? .22 : .09) * sin(u * 3.14159);
    float cy = qUv.y - arch;
    float taper = bone == 0 ? mix(.62, .42, u)
                : bone == 1 ? mix(.48, .32, u)
                : mix(.40, .06, pow(u, .86));
    float knuckle = .08 * exp(-u * u * 30.);
    float halfR = taper + knuckle;

    float endDist = max(0., abs(qUv.x) - .78) * 1.45;
    float d = length(vec2(endDist, cy)) - halfR;
    float a = smoothstep(blur * .46 + .055, -.05, d) * alive;
    if (a < .002) discard;

    float ny = clamp(cy / max(halfR, .02), -1., 1.);
    float nz = sqrt(max(.03, 1. - ny * ny));
    float nx = (qUv.x > .75 ? (qUv.x - .75) * 2. : qUv.x < -.75 ? (qUv.x + .75) * 2. : 0.) * .42;
    vec3 n = normalize(vec3(dirVec.x * nx - dirVec.y * ny, dirVec.y * nx + dirVec.x * ny, nz));

    float tipHook = bone == 2 ? smoothstep(.70, 1., u) : 0.;
    float jointRing = exp(-u * u * 22.) * .65 + exp(-pow((1. - u) * 7., 2.)) * .45;
    float legBand = clamp(band + (bone == 2 ? .14 : .0), 0., 1.);
    vec3 c = shadeChitin(n, legBand, hit, z + (bone == 0 ? .04 : 0.), .24, jointRing * .42 * smoothstep(.05, .8, hit));
    // Dim inner legs tucked inside tight bends so coils stay ominous
    c *= 1. - state.w * .75;
    c *= mix(1., .28, tipHook);
    if (bone == 2 && z < .18) {
      float tipGlint = exp(-dot(vec2(u - .92, cy) * vec2(14., 20.), vec2(u - .92, cy) * vec2(14., 20.)));
      c += mix(hue(.48), vec3(1.), .48) * tipGlint * (.18 + hit * .55) * smoothstep(.18, -.05, z);
    }
    color = vec4(c * a * 1.5, a);
    return;
  }

  // 8: Heavy wide rounded obsidian dorsal tergite armour shield!
  if (partId == 8) {
    vec2 p = qUv;
    float sx = p.x * (1. - .06 * p.y * p.y);
    float sy = p.y / max(.74, sqrt(max(.12, 1. - .22 * p.x * p.x * p.x * p.x)));
    float notch = smoothstep(.72, 1., p.x) * .05 * (1. - smoothstep(0., .55, abs(p.y)));
    float boxD = max(abs(sx) - (.90 - notch), abs(sy) - .86);
    float cornerR = .26;
    vec2 q = max(abs(vec2(sx, sy)) - vec2(.90 - cornerR, .86 - cornerR), 0.);
    float d = length(q) - cornerR + min(boxD, 0.) * .08;
    float a = smoothstep(blur * .42 + .045, -.045, d) * alive;
    if (a < .002) discard;

    // Rounded convex dome with twin lateral grooves, subtle median ridge (NO bright white center bar!) & thick rolled rim
    float ay = abs(sy);
    float dome = sqrt(max(.02, 1. - ay * ay * .72));
    float keel = .055 * exp(-ay * ay * 28.);
    float groove = -.10 * exp(-pow((ay - .42) * 9.5, 2.)) - .06 * exp(-pow((ay - .70) * 13., 2.));
    float rim = .14 * exp(-pow((ay - .81) * 10., 2.)) * smoothstep(1., .62, abs(sx));
    float lip = .13 * exp(-pow((p.x - .74) * 7.5, 2.)) - .18 * smoothstep(.54, 1., -p.x);
    float micro = (noise(vec2(worldPos * 24. + pedSeed * 17.)) - .5) * .06
                + (noise(vec2(p.x * 9., p.y * 26. + pedSeed * 5.)) - .5) * .05;

    float dHdY = -sy * .72 / max(.14, dome)
               - .055 * 56. * sy * exp(-ay * ay * 28.)
               + .20 * 9.5 * sign(sy) * (ay - .42) * exp(-pow((ay - .42) * 9.5, 2.))
               + .22 * 10. * sign(sy) * (ay - .81) * -1. * exp(-pow((ay - .81) * 10., 2.))
               + micro * 2.1;
    float dHdX = -p.x * .42 + .13 * 7.5 * (p.x - .74) * -1. * exp(-pow((p.x - .74) * 7.5, 2.)) + micro * 1.5;
    vec3 nLoc = normalize(vec3(-dHdX * .62, -dHdY * .78, 1.0));
    vec3 n = normalize(vec3(dirVec.x * nLoc.x - dirVec.y * nLoc.y, dirVec.y * nLoc.x + dirVec.x * nLoc.y, nLoc.z));

    // Deep under-lip occlusion shadow where this plate overlaps the next segment behind it
    float underShadow = smoothstep(-1., -.38, p.x) * .78 + .22;
    float seam = smoothstep(.64, .85, ay) * smoothstep(.98, .80, ay) * .92
               + exp(-pow((p.x - .75) * 7.5, 2.)) * .62
               + exp(-pow((ay - .42) * 12., 2.)) * .28;
    vec3 c = shadeChitin(n, band, hit, z, mix(.18, .28, altPlate), seam) * underShadow;

    // Tiny wet droplet catch-lights on dark carapace
    float dropN = noise(vec2(p.x * 16. + segMeta.x * 41., p.y * 12. + pedSeed * 31.));
    float wetBead = smoothstep(.89, .97, dropN) * dome * max(0., dot(n, normalize(vec3(lamps.xy - worldPos, .8))));
    c += mix(hue(.55), vec3(1.), .68) * wetBead * 1.15 * exp(-max(0., z) * 1.7);

    // Dark sculpted margin between overlapping armour tiles
    float borderDark = smoothstep(.05, -.15, d);
    c *= .38 + .62 * borderDark;
    color = vec4(c * a * 1.5, a);
    return;
  }

  // 9: Broad dark sculpted cephalic head shield with glossy ocelli eye clusters (NO forehead glow!)
  if (partId == 9) {
    vec2 p = qUv;
    float widen = mix(1.06, .76, smoothstep(-.2, .95, p.x));
    float d = length(vec2(p.x * .95, p.y / widen)) - .84;
    float a = smoothstep(blur * .4 + .04, -.04, d) * alive;
    if (a < .002) discard;

    float dome = sqrt(max(.05, 1. - dot(p, p) * .75));
    float brow = .14 * exp(-pow((abs(p.y) - .58) * 8., 2.)) * smoothstep(-.1, .6, p.x);
    float cleft = -.08 * exp(-p.y * p.y * 24.) * smoothstep(-.2, .8, p.x);
    vec3 nLoc = normalize(vec3(-p.x * .82, -p.y * .98 - sign(p.y) * brow * 2.2 - cleft * 2., dome));
    vec3 n = normalize(vec3(dirVec.x * nLoc.x - dirVec.y * nLoc.y, dirVec.y * nLoc.x + dirVec.x * nLoc.y, nLoc.z));
    // Slightly higher roughness on head dome to avoid a round white forehead sticker
    vec3 c = shadeChitin(n, band, hit, z, .34, smoothstep(.62, .86, length(p)) * .52);
    // Darker sinister skull tone
    c *= .68;

    // 4 tiny dark glossy ocelli per side
    float ey = abs(p.y) - .58;
    float ex = p.x - .22;
    float eyeD = min(
      min(length(vec2(ex - .07, ey - .05)), length(vec2(ex + .05, ey - .07))),
      min(length(vec2(ex - .06, ey + .06)), length(vec2(ex + .06, ey + .05)))
    );
    float eyeSpec = smoothstep(.048, .010, eyeD);
    c = mix(c, hue(.04) * .03 + mix(hue(.35), vec3(1.), .76) * (1.1 + hit * 1.1), eyeSpec * exp(-max(0., z) * 1.5));
    color = vec4(c * a * 1.5, a);
    return;
  }

  // 10: Curved glossy obsidian venomous forcipules (scythe fangs)
  if (partId == 10) {
    float u = qUv.x * .5 + .5;
    float bone = state.w;
    float arch = (bone > .5 ? .28 : .12) * sin(u * 3.14159);
    float cy = qUv.y - arch;
    float halfR = bone > .5 ? mix(.58, .05, pow(u, .8)) : mix(.70, .48, u);
    float endDist = max(0., abs(qUv.x) - .78) * 1.4;
    float d = length(vec2(endDist, cy)) - halfR;
    float a = smoothstep(blur * .35 + .04, -.04, d) * alive;
    if (a < .002) discard;

    float ny = clamp(cy / max(halfR, .02), -1., 1.);
    vec3 n = normalize(vec3(-dirVec.y * ny, dirVec.x * ny, sqrt(max(.04, 1. - ny * ny))));
    vec3 c = shadeChitin(n, .04, hit, z, .16, smoothstep(.2, .85, u) * bone * .38);
    if (bone > .5) c *= mix(1., .24, smoothstep(.55, .96, u));
    color = vec4(c * a * 1.5, a);
    return;
  }

  // 11, 12, 13: Beaded Antennae, Terminal Legs, and Dedicated Rest Feeler
  if (partId == 11 || partId == 12 || partId == 13) {
    float u = qUv.x * .5 + .5;
    bool isAntenna = partId == 11 || partId == 13;
    float bead = isAntenna ? (1. + .22 * sin(u * 3.14159) - .14 * exp(-pow((u - .02) * 10., 2.))) : 1.;
    float halfR = (isAntenna ? mix(.46, .34, u) : mix(.56, .12, pow(u, .9))) * bead;
    float endDist = max(0., abs(qUv.x) - .76) * 1.4;
    float d = length(vec2(endDist, qUv.y)) - halfR;
    float restBlur = partId == 13 ? .04 : blur * .42;
    float a = smoothstep(restBlur + .05, -.04, d) * alive;
    if (a < .002) discard;

    float ny = clamp(qUv.y / max(halfR, .02), -1., 1.);
    vec3 n = normalize(vec3(-dirVec.y * ny, dirVec.x * ny, sqrt(max(.05, 1. - ny * ny))));
    float rim = pow(1. - n.z, 2.6);
    float segBand = partId == 13 ? (.14 + restT * .65) : band;
    float fade = partId == 13 ? smoothstep(1.0, .06, restT) * .78 + .22 : 1.;
    vec3 c = shadeChitin(n, segBand, hit, z, partId == 13 ? .22 : .24, (isAntenna ? .32 : .24) * rim * (partId == 13 ? 1.35 : 1.));
    if (partId == 13) {
      float pulse = .45 + .55 * sin(time * .85 - restT * 5.2);
      c += mix(hue(.2 + restT * .5), vec3(1.), .30) * rim * (.18 + .16 * pulse) * fade;
      c *= .85 + .3 * fade;
    }
    color = vec4(c * a * 1.5, a);
    return;
  }

  discard;
}`;

// DROP: Photoreal macro belly-first slam onto the TV glass!
// Head-down perspective: dark flat overlapping ventral sternite belly plates march DOWN from the top edge
// toward the massive coxosternum head plate at center, where twin colossal curved obsidian scythe forcipules,
// serrated mandibles, and twitching palps frame a PITCH-BLACK gullet void — while giant curved feelers
// sweep below and two layers of dense curved articulated legs scrabble wildly across the entire lens!
const FRAG_BELLY = `#version 300 es
precision highp float;
in vec2 uv;
out vec4 color;
${COMMON}
uniform vec2 viewSize;
uniform vec4 lamps;
uniform float bellyMix;
uniform float dropSlam;
uniform float scrabble;
uniform vec2 bellyJolt;

// Exact smooth tapered capsule (vec3: dist, h01, radiusAtH)
vec3 capsule(vec2 p, vec2 a, vec2 b, float ra, float rb) {
  vec2 pa = p - a, ba = b - a;
  float h = clamp(dot(pa, ba) / max(dot(ba, ba), 1e-5), 0., 1.);
  float r = mix(ra, rb, h);
  return vec3(length(pa - ba * h) - r, h, r);
}

// Fast 2-segment quadratic bone returning vec3(dist, t, radius) — zero out-params for instant shader compile!
vec3 curvedBone(vec2 p, vec2 a, vec2 c, vec2 b, float ra, float rb) {
  vec2 m = (a + c + c + b) * .25;
  float rm = (ra + rb) * .5;
  vec3 s0 = capsule(p, a, m, ra, rm);
  vec3 s1 = capsule(p, m, b, rm, rb);
  return s0.x <= s1.x ? vec3(s0.x, s0.y * .5, s0.z) : vec3(s1.x, .5 + s1.y * .5, s1.z);
}

// The big jaws are close enough to show corners, so they are followed in six steps.
vec3 smoothBone(vec2 p, vec2 a, vec2 c, vec2 b, float ra, float rb) {
  vec3 best = vec3(9.);
  vec2 last = a;
  for (int i = 1; i <= 6; i++) {
    float u = float(i) / 6., v = u - 1. / 6.;
    vec2 next = mix(mix(a, c, u), mix(c, b, u), u);
    vec3 s = capsule(p, last, next, mix(ra, rb, v), mix(ra, rb, u));
    if (s.x < best.x) best = vec3(s.x, v + s.y / 6., s.z);
    last = next;
  }
  return best;
}

vec3 shadeChitinMacro(vec2 p, vec2 nxy, float nz, float band, float depthZ, float hit, float rough, float seamGlow) {
  vec3 n = normalize(vec3(nxy, max(.05, nz)));
  vec3 l0 = normalize(vec3(lamps.xy - p, .54));
  vec3 l1 = normalize(vec3(lamps.zw - p, .46));
  vec3 v = vec3(0., 0., 1.);
  float ndl0 = max(0., dot(n, l0));
  float ndl1 = max(0., dot(n, l1));
  float fres = pow(1. - max(0., n.z), 3.4);
  float spPow = mix(128., 38., rough);
  float sp0 = min(2.4, pow(max(0., dot(n, normalize(l0 + v))), spPow) * 2.5);
  float sp1 = min(.68, pow(max(0., dot(n, normalize(l1 + v))), spPow * .9) * .66);

  vec3 dark = mix(hue(.03), hue(.20), band * .45);
  vec3 col = dark * (.007 + .062 * ndl0 + .018 * ndl1);
  col += mix(hue(.18 + band * .30), vec3(1.), .52) * (sp0 * .74 + fres * .22 * (.3 + ndl0));
  col += mix(hue(.68), vec3(1.), .36) * (sp1 * .40 + fres * .12);
  col += hue(band) * seamGlow * (.08 + hit * .48);
  return col * exp(-max(0., depthZ) * 1.35);
}

vec3 shadeBone(vec2 p, vec2 a, vec2 c, vec2 b, float ra, float rb, vec3 hitRes, float band, float depthZ, float hit, float rough) {
  float u = hitRes.y;
  float r = hitRes.z;
  vec2 tan_ = normalize(mix(c - a, b - c, u) + vec2(1e-5));
  vec2 perp = vec2(-tan_.y, tan_.x);
  vec2 pt = mix(mix(a, c, u), mix(c, b, u), u);
  float ny = clamp(dot(p - pt, perp) / max(r, 1e-4), -1., 1.);
  float nz = sqrt(max(.04, 1. - ny * ny));
  float knuckle = exp(-u * u * 24.) * .5 + exp(-pow((1. - u) * 7., 2.)) * .35;
  vec3 col = shadeChitinMacro(p, perp * ny, nz, band, depthZ, hit, rough, knuckle * .48);
  col *= .44 + .56 * smoothstep(-.05, .85, sin(u * 3.14159));
  return col;
}

void main() {
  if (bellyMix < .01) discard;
  vec2 sp = (uv * 2. - 1.) * viewSize;
  float fit = min(1., viewSize.x / .95);
  vec2 p = (sp - bellyJolt) / mix(.74, 1.0, fit);
  // Slam zoom into the face!
  p *= mix(1.30, .92, smoothstep(0., 1., bellyMix)) * (1. - dropSlam * .10);
  // Subtle eerie diagonal tilt so it never looks like a symmetrical diagram!
  float tilt = -.08 + sin(time * .7) * .04 + sin(scrabble * .18) * .03;
  float ct = cos(tilt), st = sin(tilt);
  p = mat2(ct, -st, st, ct) * p;

  vec3 outCol = vec3(0.);
  float outA = 0.;

  // --- LAYER 1: Ventral body sternite plates marching DOWN from top edge (stops cleanly behind the head!) ---
  float sway = sin(p.y * 1.45 + time * .85) * .06 + sin(scrabble * .26) * .025;
  float bx = p.x + sway;
  float breath = 1. + .035 * sin(time * 2.2 + p.y * 2.5) + dropSlam * .05;
  float headStop = smoothstep(-.36, -.02, p.y); // Body terminates at the broad head / mouthparts!
  float bodyW = mix(.54, .44, smoothstep(-.05, .95, p.y)) * breath;
  float xN = abs(bx) / bodyW;

  if (xN < 1.32 && p.y > -.38) {
    float segF = 3.5;
    float sy = p.y * segF + scrabble * .20;
    float segId = floor(sy);
    float sf = fract(sy) - .5;
    float sBand = clamp(.05 + fract(segId * .19) * .85, 0., 1.);
    float sHit = heard(sBand, 0.).y;

    float bodyMask = smoothstep(1.24, .82, xN) * headStop;
    // Wide, flatter armoured ventral sternite plates (NOT round sausage pillows!)
    float plateEdge = abs(sf);
    float plateMask = smoothstep(.49, .36, plateEdge) * smoothstep(.98, .70, xN);
    // Curved rear lip
    float archY = sf + .08 * (bx * bx) / (bodyW * bodyW);
    float nx = clamp(bx / bodyW, -1., 1.);
    // Subtle flattened bevel normal across each plate
    float nFlatX = nx * (0.28 + 0.68 * smoothstep(.45, .98, abs(nx)));
    float nFlatY = archY * 1.15 * smoothstep(.24, .48, abs(archY)) - .28 * smoothstep(.2, .48, -archY);
    float micro = (noise(vec2(bx * 18., p.y * 14.)) - .5) * .08;
    // Pleural dark creases & oval breathing spiracles
    float crease = sin(sf * 34.) * .10 * (1. - plateMask);
    float spiracle = exp(-pow((abs(bx) - bodyW * .80) * 14., 2.)) * exp(-pow(sf * 5.8, 2.));
    float nz = sqrt(max(.08, 1. - nFlatX * nFlatX * .72 - nFlatY * nFlatY * .45));

    vec3 bCol = shadeChitinMacro(p, vec2(nFlatX + micro, nFlatY + crease), nz, sBand, .08, sHit, .28, (1. - plateMask) * .35 + smoothstep(.62, .92, abs(nx)) * .22);
    // Fine wet micro-grain breaks up flat shiny bands on the belly sternites!
    float plateGrain = (noise(vec2(bx * 26., p.y * 22.)) - .5) * .26;
    bCol *= .84 + plateGrain;
    // Deep recessed intersegmental gap & black spiracle vents
    bCol *= .28 + .72 * plateMask;
    bCol *= 1. - spiracle * .94;
    // Shadow cast upward across the neck right behind the mouthparts
    bCol *= .58 + .42 * smoothstep(-.16, .28, p.y);
    bCol *= .70 + .30 * smoothstep(.0, .6, abs(nx));

    outCol = bCol * bodyMask;
    outA = bodyMask;
  }

  // --- LAYER 2: Dense overlapping curved articulated legs scrabbling wildly across BOTH flanks! ---
  if (abs(p.x) > bodyW * .56) {
    for (int layer = 0; layer < 2; layer++) {
      float rowStep = layer == 0 ? .20 : .26;
      float offY = layer == 0 ? .09 : .0;
      float rowBase = floor((p.y + offY) / rowStep);
      for (int ro = -2; ro <= 4; ro++) {
        float row = rowBase + float(ro);
        float rowY = (row + .5) * rowStep - offY;
        if (rowY >= -.18) {
          float side = p.x < 0. ? -1. : 1.;
          float seed = hash1(row * 19.7 + float(layer) * 43. + side * 13.7);
          float seed2 = hash1(row * 7.3 + float(layer) * 29. - side * 5.1);
          float lBand = clamp(fract(row * .17 + seed * .35), 0., 1.);
          float lHit = heard(lBand, 0.).y;
          // Asymmetric left/right stride phase & angle so the flanks never look mirrored!
          float ph = scrabble * (layer == 0 ? 4.2 : 5.8) + row * 1.24 + side * 2.15 + seed2 * 2.4 + float(layer) * 2.1;

          float swing = sin(ph) * (.21 + kick * .16 + lHit * .12);
          float curl = cos(ph) * (.14 + lHit * .11);
          float sweep = mix(-.42, .36, clamp((rowY + .2) / 1.1, 0., 1.)) + (seed - .5) * .38;
          float reach = (layer == 0 ? .94 : 1.20) * (.80 + .38 * seed2);

          vec2 root = vec2(side * (bodyW * .78), rowY + (seed2 - .5) * .04);
          vec2 knee = root + vec2(side * (.36 * reach), sweep * .25 + swing * .68 + .15);
          vec2 mid1 = mix(root, knee, .5) + vec2(0., .09 + curl * .05);
          vec2 ankle = knee + vec2(side * (.38 * reach), sweep * .48 + swing * 1.08 - .09);
          vec2 mid2 = mix(knee, ankle, .5) + vec2(side * .06, .07 - curl * .06);
          vec2 tip = ankle + vec2(side * (.32 * reach), sweep * .55 + swing * 1.38 - .24);
          vec2 mid3 = mix(ankle, tip, .5) + vec2(side * .05, -.05);

          float thick = layer == 0 ? .038 : .050;
          float blur = layer == 0 ? .028 : .013;
          vec3 d0 = curvedBone(p, root, mid1, knee, thick, thick * .70);
          vec3 d1 = curvedBone(p, knee, mid2, ankle, thick * .70, thick * .48);
          vec3 d2 = curvedBone(p, ankle, mid3, tip, thick * .48, .011);
          float ld = min(min(d0.x, d1.x), d2.x);
          float la = smoothstep(blur, -blur * .4 - .004, ld);
          if (la > .005) {
            float depthZ = layer == 0 ? .38 : .02;
            vec3 lc;
            if (d0.x <= d1.x && d0.x <= d2.x) lc = shadeBone(p, root, mid1, knee, thick, thick * .70, d0, lBand, depthZ, lHit, .24);
            else if (d1.x <= d2.x) lc = shadeBone(p, knee, mid2, ankle, thick * .70, thick * .48, d1, lBand, depthZ, lHit, .22);
            else {
              lc = shadeBone(p, ankle, mid3, tip, thick * .48, .011, d2, lBand, depthZ, lHit, .20);
              lc *= mix(1., .26, smoothstep(.58, .98, d2.y));
              if (layer == 1) {
                float press = exp(-pow(length(p - tip) * 18., 2.));
                lc += mix(hue(.52), vec3(1.), .52) * press * (.18 + lHit * .45);
              }
            }
            float sh = smoothstep(.07, -.005, ld) * .48;
            outCol = outCol * (1. - sh) * (1. - la) + lc * la;
            outA = max(outA, la);
          }
        }
      }
    }
  }

  // --- LAYER 3: Broad dark ventral head plate (coxosternum) + huge curved beaded antennae sweeping DOWN ---
  if (p.y < -.12) {
    for (int s = 0; s < 2; s++) {
      float side = s == 0 ? -1. : 1.;
      float aSwing = sin(scrabble * 2.1 + side * 1.4) * .09 + sin(time * 2.8 + side) * .07;
      vec2 a0 = vec2(side * .28, -.26);
      vec2 a1 = vec2(side * (.74 + aSwing), -.52);
      vec2 a2 = vec2(side * (.96 - aSwing * .9), -1.04);
      vec3 ad = smoothBone(p, a0, a1, a2, .054, .014);
      float aa = smoothstep(.026, -.005, ad.x);
      if (aa > .005) {
        vec3 ac = shadeBone(p, a0, a1, a2, .054, .014, ad, .18 + ad.y * .5, .10, kick * .5, .18);
        // Crisp chitin bead joints along the giant sweeping antennae!
        float bead = .42 + .58 * smoothstep(-.15, .65, sin(ad.y * 68.));
        ac *= bead;
        outCol = outCol * (1. - aa) + ac * aa;
        outA = max(outA, aa);
      }
    }
  }

  // Sculpted coxosternum plate with central suture crease, pitted chitin micro-relief & paired dental tooth-plates!
  vec2 headPt = (p - vec2(0., .02)) / vec2(.52, .30);
  float hd = length(headPt) - 1.0;
  float ha = smoothstep(.06, -.03, hd);
  if (ha > .005) {
    float suture = exp(-p.x * p.x * 240.);
    float coxPlate = exp(-pow((abs(p.x) - .19) * 14., 2.)) * exp(-pow((p.y + .10) * 18., 2.));
    float micro = (noise(p * 18.) * .6 + noise(p * 39.) * .4 - .5) * .22;
    float ridge = sin(p.x * 46.) * exp(-pow((p.y + .16) * 26., 2.)) * smoothstep(.24, .06, abs(p.x));
    float nz = sqrt(max(.08, 1. - min(1., dot(headPt, headPt) * .82)));
    vec2 hNorm = headPt * .76 + vec2(sign(p.x) * suture * -.55 + micro, coxPlate * -.4 + ridge * .3 + micro);
    vec3 hc = shadeChitinMacro(p, hNorm, nz, .06, -.02, kick * .4, .34, smoothstep(.65, .95, length(headPt)) * .30 + abs(ridge) * .35);
    hc *= .62 * (1. - suture * .68);
    hc *= 1. - smoothstep(.02, -.02, p.y + .15) * smoothstep(.18, .02, abs(p.x)) * (.35 + .45 * max(0., -ridge));
    float sh = smoothstep(.18, -.02, hd) * .55;
    outCol = outCol * (1. - sh) * (1. - ha) + hc * ha;
    outA = max(outA, ha);
  }

  // --- LAYER 4: Cavernous pitch-black gullet mouth at the FRONT of the head! ---
  vec2 mouthC = vec2(0., -.24);
  vec2 mp = p - mouthC;
  float mouthR = length(mp / vec2(.28 + kick * .05, .20 + dropSlam * .06));
  if (mouthR < 1.25) {
    float rim = smoothstep(.98, .62, mouthR);
    outCol = mix(outCol, vec3(0.), rim * .98);
    outA = max(outA, rim * .98);
    float wetRim = exp(-pow((mouthR - .90) * 12., 2.)) * (.22 + kick * .25);
    outCol += hue(.06) * wetRim * .20;
    // Tiny wet saliva specular beads catching the light at the dark mouth rim
    float bead = smoothstep(.86, .97, noise(vec2(atan(mp.y, mp.x) * 9. + scrabble * .3, mouthR * 12.))) * exp(-pow((mouthR - .88) * 16., 2.));
    outCol += mix(hue(.42), vec3(1.), .65) * bead * .55;
  }

  // Massive curved obsidian venom forcipules sweeping DOWN & IN like deadly scythes across the black throat!
  float gape = .14 + kick * .44 + dropSlam * .24 + heard(.08, 0.).y * .18;
  if (abs(p.x) < .82 && p.y < .25 && p.y > -.66) {
    for (int s = 0; s < 2; s++) {
      float side = s == 0 ? -1. : 1.;
      vec2 r0 = vec2(side * .34, .06);
      vec2 c0 = vec2(side * (.52 + gape * .22), -.18);
      vec2 r1 = vec2(side * (.36 + gape * .28), -.36);
      vec2 c1 = vec2(side * (.20 + gape * .24), -.44 - gape * .05);
      vec2 r2 = vec2(side * (.06 + gape * .18), -.32 + gape * .03);

      vec3 b0 = smoothBone(p, r0, c0, r1, .112, .076);
      vec3 b1 = smoothBone(p, r1, c1, r2, .076, .013);
      float fd = min(b0.x, b1.x);
      float fa = smoothstep(.016, -.004, fd);
      if (fa > .005) {
        vec3 fc = b0.x <= b1.x
          ? shadeBone(p, r0, c0, r1, .112, .076, b0, .05, -.05, kick, .16)
          : shadeBone(p, r1, c1, r2, .076, .013, b1, .02, -.07, kick, .14) * mix(1., .24, smoothstep(.42, .95, b1.y));
        float sh = smoothstep(.09, -.01, fd) * .72;
        outCol = outCol * (1. - sh) * (1. - fa) + fc * fa;
        outA = max(outA, fa);
      }

      float pt = sin(time * 24. + side * 2.1 + scrabble * 3.8) * .06;
      vec2 pA = vec2(side * .18, -.06);
      vec2 pC = vec2(side * (.14 + gape * .14), -.22 + pt);
      vec2 pB = vec2(side * (.05 + gape * .16), -.34 - pt);
      vec3 pd = curvedBone(p, pA, pC, pB, .034, .010);
      float pa = smoothstep(.014, -.003, pd.x);
      if (pa > .005) {
        vec3 pc = shadeBone(p, pA, pC, pB, .034, .010, pd, .14, -.06, heard(.25, 0.).y, .22);
        outCol = outCol * (1. - pa) + pc * pa;
        outA = max(outA, pa);
      }
    }
  }

  // --- LAYER 5: Giant out-of-focus dark foreground legs sweeping past the lens corners! ---
  if (p.y < .1) {
    float side = p.x < 0. ? -1. : 1.;
    float ph = scrabble * 3.0 + side * 1.9;
    vec2 a = vec2(side * 1.44, -.86 + sin(ph) * .16);
    vec2 m = vec2(side * .96, -.48 + cos(ph) * .12);
    vec2 b = vec2(side * (.58 + cos(ph) * .10), -.74 + sin(ph * 1.2) * .14);
    vec3 d = smoothBone(p, a, m, b, .15, .08);
    float fa = smoothstep(.1, -.09, d.x) * .82;
    if (fa > .01) {
      vec3 fg = shadeBone(p, a, m, b, .15, .08, d, .05, .42, kick * .3, .36);
      outCol = outCol * (1. - fa) + fg * .32 * fa;
      outA = max(outA, fa);
    }
  }

  float vig = smoothstep(1.42, .45, length(uv * 2. - 1.));
  float a = outA * bellyMix * vig;
  color = vec4(outCol * bellyMix * vig * 1.5, a);
}`;

interface Ped {
  alive: number;
  targetAlive: number;
  nSegs: number;
  x: Float32Array;
  y: Float32Array;
  z: Float32Array;
  ang: Float32Array;
  segLen: number;
  scale: number;
  heading: number;
  speed: number;
  legPhase: number;
  seed: number;
  role: 'hero' | 'twin' | 'post3' | 'swarm';
  targetX: number;
  targetY: number;
  targetZ: number;
  retargetAt: number;
  edgeSide: number;
  striding: number;
}

const rng = (s: number) => {
  const x = Math.sin(s * 127.1 + 311.7) * 43758.5453;
  return x - Math.floor(x);
};

export default function create({ gl, make, full, frame }: Kit): Scene {
  const prog = make(VERT_CRAWL, FRAG_CRAWL);
  const bellyProg = make(null, FRAG_BELLY);
  const empty = gl.createVertexArray();

  const spineTex = gl.createTexture()!;
  gl.bindTexture(gl.TEXTURE_2D, spineTex);
  const spineData = new Float32Array(TEX_W * TEX_H * 4);
  gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA32F, TEX_W, TEX_H, 0, gl.RGBA, gl.FLOAT, spineData);
  for (const [k, v] of [
    [gl.TEXTURE_MIN_FILTER, gl.NEAREST],
    [gl.TEXTURE_MAG_FILTER, gl.NEAREST],
    [gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE],
    [gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE],
  ] as const) {
    gl.texParameteri(gl.TEXTURE_2D, k, v);
  }

  let seedCounter = 1;
  const nextRand = () => rng(seedCounter++);

  const makePed = (i: number, role: Ped['role'], nSegs: number, scale: number): Ped => {
    const segLen = 0.082 * scale;
    const x = new Float32Array(MAX_SEGS);
    const y = new Float32Array(MAX_SEGS);
    const z = new Float32Array(MAX_SEGS);
    const ang = new Float32Array(MAX_SEGS);
    // Start hero partway into the upper-left glass so the opening reads immediately!
    const startX = role === 'hero' ? -0.44 : (nextRand() - .5) * 3.4;
    const startY = role === 'hero' ? 0.24 : (nextRand() - .5) * 2.1;
    const heading = role === 'hero' ? -0.14 : nextRand() * Math.PI * 2;
    for (let s = 0; s < MAX_SEGS; s++) {
      x[s] = startX - Math.cos(heading) * segLen * s;
      y[s] = startY - Math.sin(heading) * segLen * s;
      z[s] = role === 'hero' ? 0.04 : 0.12 + nextRand() * 0.55;
      ang[s] = heading;
    }
    return {
      alive: role === 'hero' ? 1 : 0,
      targetAlive: role === 'hero' ? 1 : 0,
      nSegs, x, y, z, ang, segLen, scale, heading,
      speed: 0.45,
      legPhase: nextRand() * Math.PI * 2,
      seed: i * 1.618 + nextRand(),
      role,
      targetX: 0.35,
      targetY: -0.05,
      targetZ: 0.03,
      retargetAt: 2.2,
      edgeSide: Math.floor(nextRand() * 4),
      striding: 1,
    };
  };

  const peds: Ped[] = [
    makePed(0, 'hero', 34, 1.38),
    makePed(1, 'twin', 28, 1.05),
    makePed(2, 'post3', 24, 0.84),
    makePed(3, 'post3', 22, 0.78),
    makePed(4, 'post3', 20, 0.74),
    ...Array.from({ length: MAX_PEDS - 5 }, (_, k) =>
      makePed(5 + k, 'swarm', 14 + (k % 5), 0.30 + (k % 4) * 0.075),
    ),
  ];

  // Drop aftermath: 0 = normal, 1 = on lens belly-first, 2 = three, 3 = many swarm
  let dropPhase: 0 | 1 | 2 | 3 = 0;
  let dropTimer = 99;
  let wasDrop = 0;
  let lastChapter = 0;
  let bellyMix = 0;
  let restMode = 0;
  let tensionCoil = 0;
  let prevTravel = 0;
  let scrabble = 0;

  const pickTarget = (ped: Ped, vw: number, vh: number, chapterMode: number) => {
    const r0 = nextRand(), r1 = nextRand(), r2 = nextRand();
    if (chapterMode === 1 && ped.role === 'hero') {
      const side = (ped.edgeSide + (r0 > 0.35 ? 1 : 2)) % 4;
      ped.edgeSide = side;
      if (r2 > 0.74) {
        ped.targetX = (r0 - 0.5) * vw * 1.4;
        ped.targetY = (r1 - 0.5) * vh * 1.4;
        ped.targetZ = 0.0;
      } else if (side === 0) {
        ped.targetX = -vw * 0.96; ped.targetY = (r1 - 0.5) * vh * 1.65; ped.targetZ = -0.06;
      } else if (side === 1) {
        ped.targetX = vw * 0.96; ped.targetY = (r1 - 0.5) * vh * 1.65; ped.targetZ = -0.05;
      } else if (side === 2) {
        ped.targetX = (r0 - 0.5) * vw * 1.6; ped.targetY = vh * 0.94; ped.targetZ = -0.04;
      } else {
        ped.targetX = (r0 - 0.5) * vw * 1.6; ped.targetY = -vh * 0.94; ped.targetZ = -0.05;
      }
      ped.retargetAt = frame.time + 3.0 + r1 * 2.8;
      return;
    }

    if (ped.role === 'hero' && r2 > 0.86 && tensionCoil < 0.15) {
      const edge = Math.floor(r0 * 4);
      const out = 1.06;
      ped.targetX = edge === 0 ? -vw * out : edge === 1 ? vw * out : (r1 - 0.5) * vw * 1.8;
      ped.targetY = edge === 2 ? vh * out : edge === 3 ? -vh * out : (r1 - 0.5) * vh * 1.8;
      ped.targetZ = 0.45 + r0 * 0.42;
      ped.retargetAt = frame.time + 1.4 + r1 * 0.8;
      return;
    }

    // Spread swarmers wide across the whole screen; guide hero cleanly across opposite halves!
    if (ped.role === 'hero') {
      const wantSide = ped.x[0] < 0 ? 1 : -1;
      ped.targetX = wantSide * (0.35 + r0 * 0.65) * vw;
      ped.targetY = (r1 - 0.5) * vh * 1.1;
      ped.targetZ = r2 < 0.25 ? 0.52 + r0 * 0.48 : (r2 < 0.42 ? -0.09 : 0.03 + r1 * 0.14);
      ped.retargetAt = frame.time + 2.4 + r0 * 2.2;
      return;
    }
    const spread = ped.role === 'swarm' ? 1.55 : ped.role === 'post3' ? 1.25 : 0.92;
    ped.targetX = (r0 - 0.5) * vw * 2.0 * spread;
    ped.targetY = (r1 - 0.5) * vh * 1.9 * spread;
    ped.targetZ = ped.role === 'swarm'
      ? (r2 < 0.4 ? 0.35 + r0 * 0.5 : 0.04 + r1 * 0.16)
      : (r2 < 0.25 ? 0.52 + r0 * 0.48 : (r2 < 0.42 ? -0.09 : 0.03 + r1 * 0.14));
    ped.retargetAt = frame.time + (ped.role === 'swarm' ? 1.6 + r1 * 2.2 : 2.1 + r0 * 2.6);
  };

  const resetPedAtEdge = (ped: Ped, vw: number, vh: number, varyScale = false, closer = false) => {
    const edge = Math.floor(nextRand() * 4);
    const out = closer ? 1.18 : 1.52;
    if (varyScale && ped.role === 'hero') {
      ped.scale = 0.98 + nextRand() * 0.92;
      ped.segLen = 0.082 * ped.scale;
    }
    const sx = edge === 0 ? -vw * out : edge === 1 ? vw * out : (nextRand() - 0.5) * vw * 1.75;
    const sy = edge === 2 ? vh * out : edge === 3 ? -vh * out : (nextRand() - 0.5) * vh * 1.75;
    const aimX = (nextRand() - 0.5) * vw * 1.3;
    const aimY = (nextRand() - 0.5) * vh * 1.3;
    const ang = Math.atan2(aimY - sy, aimX - sx);
    ped.heading = ang;
    ped.targetX = aimX;
    ped.targetY = aimY;
    ped.targetZ = ped.role === 'swarm' ? (nextRand() < 0.42 ? 0.38 + nextRand() * 0.45 : 0.05 + nextRand() * 0.12)
      : ped.role === 'hero' ? (nextRand() < 0.32 ? -0.06 : 0.05) : 0.04 + nextRand() * 0.22;
    ped.retargetAt = frame.time + 2.2 + nextRand() * 2.2;
    for (let s = 0; s < MAX_SEGS; s++) {
      ped.x[s] = sx - Math.cos(ang) * ped.segLen * s;
      ped.y[s] = sy - Math.sin(ang) * ped.segLen * s;
      ped.z[s] = ped.targetZ;
      ped.ang[s] = ang;
    }
  };

  const segCounts = new Float32Array(MAX_PEDS);
  const pedAlive = new Float32Array(MAX_PEDS);
  const pedScaleArr = new Float32Array(MAX_PEDS);
  const pedStridingArr = new Float32Array(MAX_PEDS);

  return {
    draw() {
      const { dt, time, travel, tension, drop, kick, energy, rest, chapters, width, height } = frame;
      const tall = width < height;
      const viewHalfH = tall ? 1.18 : 1.0;
      const viewHalfW = viewHalfH * (width / Math.max(1, height));
      const dTravel = Math.max(0, Math.min(0.4, travel - prevTravel));
      prevTravel = travel;

      if (chapters !== lastChapter) {
        lastChapter = chapters;
        if (drop < 0.3) dropPhase = 0;
      }
      const chapterMode = ((chapters % 4) + 4) % 4;

      if (drop > wasDrop + 0.25) {
        dropPhase = 1;
        dropTimer = 0;
        // Stage the post-drop THREE across three distinct intersecting screen lanes!
        const lanes: [number, number, number, number, number][] = [
          [-viewHalfW * 1.08, viewHalfH * 0.42, viewHalfW * 0.55, -viewHalfH * 0.25, 0.03],
          [viewHalfW * 1.08, -viewHalfH * 0.28, -viewHalfW * 0.48, viewHalfH * 0.32, 0.08],
          [-viewHalfW * 0.22, viewHalfH * 1.12, viewHalfW * 0.32, -viewHalfH * 0.48, 0.16],
        ];
        for (let k = 0; k < 3; k++) {
          const p = peds[2 + k];
          const [sx, sy, ax, ay, zz] = lanes[k];
          const ang = Math.atan2(ay - sy, ax - sx);
          p.heading = ang;
          p.targetX = ax;
          p.targetY = ay;
          p.targetZ = zz;
          p.retargetAt = time + 2.8 + k * 0.5;
          for (let s = 0; s < MAX_SEGS; s++) {
            p.x[s] = sx - Math.cos(ang) * p.segLen * s;
            p.y[s] = sy - Math.sin(ang) * p.segLen * s;
            p.z[s] = zz;
            p.ang[s] = ang;
          }
        }
        for (let i = 5; i < MAX_PEDS; i++) resetPedAtEdge(peds[i], viewHalfW, viewHalfH, false, false);
      }
      wasDrop = drop;
      dropTimer += dt;

      if (dropPhase === 1 && dropTimer > 2.4) {
        dropPhase = 2; // Let go -> THREE!
        peds[0].alive = 0; // Ensure zero ghostly faded coil remains!
      } else if (dropPhase === 2 && dropTimer > 5.4) {
        dropPhase = 3; // Then MANY small ones across the whole screen until the next part!
      }

      const targetBelly = dropPhase === 1 && rest < 0.5 ? 1 : 0;
      bellyMix += (targetBelly - bellyMix) * (1 - Math.exp(-dt / (targetBelly > bellyMix ? 0.06 : 0.36)));

      const targetRest = rest > 0.5 ? 1 : 0;
      restMode += (targetRest - restMode) * (1 - Math.exp(-dt / 1.0));

      // Coil begins earlier in the build-up so it tightens steadily and freezes almost dead still!
      const targetCoil = dropPhase === 0 && rest < 0.5 ? Math.max(0, (tension - 0.04) / 0.72) : 0;
      tensionCoil += (targetCoil - tensionCoil) * (1 - Math.exp(-dt / (targetCoil > tensionCoil ? 0.55 : 0.85)));

      for (const p of peds) {
        if (restMode > 0.45) {
          p.targetAlive = 0;
        } else if (dropPhase === 1) {
          p.targetAlive = 0; // Belly covers screen; old coil disappears cleanly!
        } else if (dropPhase === 2) {
          p.targetAlive = p.role === 'post3' ? 1 : 0;
        } else if (dropPhase === 3) {
          p.targetAlive = p.role === 'swarm' || p.role === 'post3' ? 1 : 0;
        } else {
          p.targetAlive = (chapterMode === 2 && p.role === 'twin') || p.role === 'hero' ? 1 : 0;
        }
        const rate = p.targetAlive > p.alive ? 0.22 : (dropPhase === 1 ? 0.08 : 0.65);
        p.alive += (p.targetAlive - p.alive) * (1 - Math.exp(-dt / rate));
      }

      scrabble += dt * (2.8 + energy * 5.0 + kick * 8.0);

      for (let i = 0; i < MAX_PEDS; i++) {
        const p = peds[i];
        segCounts[i] = p.nSegs;
        pedAlive[i] = p.alive;
        pedScaleArr[i] = p.scale;

        if (p.alive < 0.01 || dt <= 0) {
          pedStridingArr[i] = 0;
          continue;
        }

        const coiling = p.role === 'hero' && tensionCoil > 0.04 && dropPhase === 0;
        const speedBase = p.role === 'swarm' ? 0.96 : p.role === 'post3' ? 0.72 : 0.50;
        // During build-up coil, body motion goes ALMOST COMPLETELY STILL (only feelers twitch!)
        const motionScale = Math.pow(1 - Math.min(1, tensionCoil), 1.8) * (1 - restMode * 0.95);
        const speed = (speedBase + energy * 0.76 + kick * 0.55) * motionScale;
        p.striding = Math.max(0.03, motionScale);
        pedStridingArr[i] = p.striding;

        const distToOrigin = Math.hypot(p.x[0], p.y[0]);
        if (p.role === 'hero' && distToOrigin > Math.max(viewHalfW, viewHalfH) * 2.15 && !coiling) {
          resetPedAtEdge(p, viewHalfW, viewHalfH, true, false);
        } else if (time > p.retargetAt || Math.hypot(p.targetX - p.x[0], p.targetY - p.y[0]) < 0.18) {
          pickTarget(p, viewHalfW, viewHalfH, chapterMode);
        }

        if (coiling && tensionCoil > 0.08) {
          const coilTight = Math.min(1, (tensionCoil - 0.08) / 0.72);
          // Snap fairly cleanly into the tightening coil, then hold dead still!
          const pullRate = 1 - Math.exp(-dt * (3.6 + coilTight * 4.2));
          const maxR = (tall ? 0.44 : 0.58) * (1 - coilTight * 0.34);
          const baseAng = -0.35;
          for (let s = 0; s < p.nSegs; s++) {
            const u = s / (p.nSegs - 1);
            const r = 0.16 + u * maxR;
            const theta = baseAng + u * (Math.PI * (2.6 + coilTight * 1.9));
            const tx = Math.cos(theta) * r;
            const ty = Math.sin(theta) * r;
            const tz = (u * 0.26 - 0.08) * coilTight;
            p.x[s] += (tx - p.x[s]) * pullRate;
            p.y[s] += (ty - p.y[s]) * pullRate;
            p.z[s] += (tz - p.z[s]) * pullRate;
            if (s === 0) {
              p.ang[0] = theta - 1.12;
              p.heading = p.ang[0];
            } else {
              p.ang[s] = Math.atan2(p.y[s - 1] - p.y[s], p.x[s - 1] - p.x[s]);
            }
          }
          p.legPhase += dt * 0.06 * (1 - coilTight * 0.9);
        } else {
          let dx = p.targetX - p.x[0];
          let dy = p.targetY - p.y[0];
          if (chapterMode === 3 && p.role === 'hero' && dropPhase === 0) {
            dx += Math.sin(travel * 0.55 + p.seed) * 0.35;
            dy = Math.sin(travel * 0.32 + p.seed * 2) * viewHalfH * 0.75 - p.y[0];
          }
          // Near the edge it turns back sooner, so the head is hardly ever out of sight.
          if (p.role === 'hero' && (Math.abs(p.x[0]) > viewHalfW * 0.92 || Math.abs(p.y[0]) > viewHalfH * 0.8)) { dx = -p.x[0]; dy = -p.y[0]; }
          const desired = Math.atan2(dy, dx);
          // Smooth sinister S-waves so the long rowing leg wave reads cleanly!
          const weave = (Math.sin(travel * 0.95 + p.seed * 7.1) * 0.36 + Math.sin(travel * 0.58 + p.seed * 3.3) * 0.24) * (1 - tensionCoil * 0.85);
          let diff = desired + weave - p.heading;
          while (diff > Math.PI) diff -= Math.PI * 2;
          while (diff < -Math.PI) diff += Math.PI * 2;
          const turnRate = (p.role === 'swarm' ? 3.8 : 2.5) * dt * (0.65 + energy * 0.85);
          p.heading += Math.max(-turnRate, Math.min(turnRate, diff * Math.min(1, dt * 4.2)));

          const stepDist = Math.max(dt * speed * 0.42, dTravel * speed * 1.25);
          p.x[0] += Math.cos(p.heading) * stepDist;
          p.y[0] += Math.sin(p.heading) * stepDist;
          p.z[0] += (p.targetZ - p.z[0]) * (1 - Math.exp(-dt * 1.15));
          p.ang[0] = p.heading;

          const sl = p.segLen;
          for (let s = 1; s < p.nSegs; s++) {
            const vx = p.x[s - 1] - p.x[s];
            const vy = p.y[s - 1] - p.y[s];
            const dist = Math.hypot(vx, vy) || 0.0001;
            const nx = p.x[s - 1] - (vx / dist) * sl;
            const ny = p.y[s - 1] - (vy / dist) * sl;
            const segWave = Math.sin(p.legPhase * 0.62 - s * 0.36) * 0.0042 * p.scale * p.striding;
            p.x[s] = nx - (vy / dist) * segWave;
            p.y[s] = ny + (vx / dist) * segWave;
            p.z[s] += (p.z[s - 1] - p.z[s]) * Math.min(1, dt * 5.2 + 0.16);
            p.ang[s] = Math.atan2(p.y[s - 1] - p.y[s], p.x[s - 1] - p.x[s]);
          }

          p.legPhase += stepDist * (p.role === 'swarm' ? 19. : 13.8) + dTravel * 4.8;
        }

        const base0 = (i * 2) * TEX_W * 4;
        const base1 = (i * 2 + 1) * TEX_W * 4;
        for (let s = 0; s < MAX_SEGS; s++) {
          const si = Math.min(s, p.nSegs - 1);
          const off0 = base0 + s * 4;
          const off1 = base1 + s * 4;
          spineData[off0] = p.x[si];
          spineData[off0 + 1] = p.y[si];
          spineData[off0 + 2] = p.z[si];
          spineData[off0 + 3] = p.ang[si];

          // Signed curvature so inner legs on sharp bends tuck gracefully!
          let bend = 0;
          if (si > 0) {
            let da = p.ang[si - 1] - p.ang[si];
            while (da > Math.PI) da -= Math.PI * 2;
            while (da < -Math.PI) da += Math.PI * 2;
            bend = Math.max(-1, Math.min(1, da * 3.0));
          }

          const segBand = 0.04 + (si / Math.max(1, p.nSegs - 1)) * 0.9;
          spineData[off1] = 0.075 * p.scale;
          spineData[off1 + 1] = segBand;
          spineData[off1 + 2] = p.legPhase - si * 0.52;
          spineData[off1 + 3] = bend;
        }
      }

      gl.activeTexture(gl.TEXTURE0);
      gl.bindTexture(gl.TEXTURE_2D, spineTex);
      gl.texSubImage2D(gl.TEXTURE_2D, 0, 0, 0, TEX_W, TEX_H, gl.RGBA, gl.FLOAT, spineData);

      const lx0 = Math.sin(time * 0.21) * viewHalfW * 0.92;
      const ly0 = Math.cos(time * 0.16) * viewHalfH * 0.72 + 0.18;
      const lx1 = -Math.sin(time * 0.13 + 1.9) * viewHalfW * 1.1;
      const ly1 = -Math.cos(time * 0.19 + 0.7) * viewHalfH * 0.85;

      gl.enable(gl.BLEND);
      gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
      gl.bindVertexArray(empty);

      const set = prog.use();
      set.spine(spineTex, 0);
      set.viewSize([viewHalfW, viewHalfH]);
      set.lamps([lx0, ly0, lx1, ly1]);
      set.segCount(segCounts);
      set.pedAlive(pedAlive);
      set.pedScale(pedScaleArr);
      set.pedStriding(pedStridingArr);
      set.tensionCoil(tensionCoil);
      set.bellyMix(bellyMix);
      set.restMode(restMode);

      if (bellyMix < 0.98) {
        set.drawMode(0);
        gl.drawArraysInstanced(gl.TRIANGLE_STRIP, 0, 4, MAX_SEG_INSTANCES);

        set.drawMode(1);
        gl.drawArraysInstanced(gl.TRIANGLE_STRIP, 0, 4, MAX_EXTRA_INSTANCES);
      }

      if (bellyMix > 0.01) {
        const bSet = bellyProg.use();
        bSet.viewSize([viewHalfW, viewHalfH]);
        bSet.lamps([lx0, ly0, lx1, ly1]);
        bSet.bellyMix(bellyMix);
        bSet.dropSlam(Math.max(0, 1 - dropTimer / 0.52));
        bSet.scrabble(scrabble);
        bSet.bellyJolt([
          Math.sin(time * 28.) * kick * 0.068,
          -kick * 0.085 + Math.cos(time * 21.) * kick * 0.032,
        ]);
        full();
      }

      gl.disable(gl.BLEND);
    },
    dispose() {
      prog.dispose();
      bellyProg.dispose();
      gl.deleteTexture(spineTex);
      gl.deleteVertexArray(empty);
    },
  };
}
