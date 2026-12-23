// One living deep-sea jellyfish swimming in true black water, built from grains and silk-thin ribbons of light.
// TypeScript drives its stroke physics (snap-shut propulsion, slow overshoot flare, drifting turns, tremble, drop burst)
// and records a motion history texture so tentacles, ruffled oral arms, and pitch sparks genuinely trail behind the bell.
import type { Kit, Scene } from '../engine';
import { COMMON } from '../glsl';

const HIST_LEN = 128;
const HIST_SAMPLE_DT = 1 / 30; // 4.27 s of real swimming history

const BELL_OUTER = 34000;
const BELL_INNER = 10000;
const ORGANS = 11000;
const LACE_RIM = 14000;
const BEADS = 26000;
const SPORES = 6000;
const OTHERS = 12000;
const TOTAL_POINTS = BELL_OUTER + BELL_INNER + ORGANS + LACE_RIM + BEADS + SPORES + OTHERS;

const TENTACLES = 128;
const ORAL_ARMS = 40; // 4 crisp ruffled silk ribbons (10 layers each)
const RIBS = 24;
const TOTAL_RIBBONS = TENTACLES + ORAL_ARMS + RIBS;
const RIBBON_SEGS = 84;

const SHARED = `
uniform sampler2D uHistTex;
uniform float uHistHead, uHistFrac;
uniform vec3 uPos, uVel, uRot;
uniform float uScale, uSqueeze, uCurl, uStrokePhase, uTremble, uDropBurst, uDropAge, uKickSnap;
uniform vec4 uChapW;
uniform float uFocusZ, uAspect, uPortrait;

// Precision-safe integer hash (PCG-style) so 110k vertices never lose float sin() precision.
float uhash(uint x) {
  x = x * 747796405u + 2891336453u;
  uint w = ((x >> ((x >> 28u) + 4u)) ^ x) * 277803737u;
  return float((w >> 22u) ^ w) * (1. / 4294967296.);
}

struct BodyState {
  vec3 pos;
  vec3 vel;
  vec3 rot; // x: tiltX, y: tiltZ, z: yaw
  float scale;
  float squeeze;
  float curl;
};

BodyState fetchHistSlot(int idx) {
  vec4 r0 = texelFetch(uHistTex, ivec2(idx, 0), 0);
  vec4 r1 = texelFetch(uHistTex, ivec2(idx, 1), 0);
  vec4 r2 = texelFetch(uHistTex, ivec2(idx, 2), 0);
  BodyState s;
  s.pos = r0.xyz;
  s.squeeze = r0.w;
  s.rot = r1.xyz;
  s.scale = r1.w;
  s.vel = r2.xyz;
  s.curl = r2.w;
  return s;
}

BodyState mixState(BodyState a, BodyState b, float t) {
  BodyState s;
  s.pos = mix(a.pos, b.pos, t);
  s.vel = mix(a.vel, b.vel, t);
  s.rot = mix(a.rot, b.rot, t);
  s.scale = mix(a.scale, b.scale, t);
  s.squeeze = mix(a.squeeze, b.squeeze, t);
  s.curl = mix(a.curl, b.curl, t);
  return s;
}

// Smoothly sample where the jellyfish actually was (and how shut its rim was) \`age\` seconds ago.
BodyState sampleHist(float age) {
  BodyState live;
  live.pos = uPos;
  live.vel = uVel;
  live.rot = uRot;
  live.scale = uScale;
  live.squeeze = uSqueeze;
  live.curl = uCurl;

  float headAge = uHistFrac * ${HIST_SAMPLE_DT.toFixed(6)};
  if (age <= headAge) {
    BodyState h = fetchHistSlot(int(uHistHead));
    float t = headAge > 1e-5 ? clamp(age / headAge, 0., 1.) : 0.;
    return mixState(live, h, t);
  }
  float samplesAgo = clamp((age - headAge) / ${HIST_SAMPLE_DT.toFixed(6)}, 0., ${(HIST_LEN - 2).toFixed(1)});
  float f = floor(samplesAgo);
  float frac = samplesAgo - f;
  int i0 = int(mod(uHistHead - f + ${(HIST_LEN * 4).toFixed(1)}, ${HIST_LEN.toFixed(1)}));
  int i1 = int(mod(uHistHead - f - 1. + ${(HIST_LEN * 4).toFixed(1)}, ${HIST_LEN.toFixed(1)}));
  return mixState(fetchHistSlot(i0), fetchHistSlot(i1), frac);
}

vec3 orient(vec3 local, vec3 pos, vec3 rot, float sc) {
  vec3 p = local * sc;
  p.xz = turn(rot.z) * p.xz; // yaw
  p.yz = turn(rot.x) * p.yz; // tiltX (negative tilts underside toward camera)
  p.xy = turn(rot.y) * p.xy; // tiltZ (roll/lean)
  return p + pos;
}

// Bell surface in creature-local space. u: 0 apex .. 1 rim.
// Volume-conserving swimming stroke: hard rim contraction (35-45% narrower), velum curl-under,
// crown stretches tall on kick, then flares wide with overshoot on recovery.
vec3 bellLocal(float u, float phi, float shellOffset, float squeeze, float curl, float phaseWave, float shiver, out float ribVal, out float lappet) {
  vec4 sp = uChapW;
  float ribs = mix(16., 8., sp.z);
  ribVal = pow(max(0., cos(phi * ribs) * .5 + .5), mix(8.5, 11., sp.z));

  // Signature deep-sea Atolla coronal furrow separating crown cap from lappet skirt.
  float groove = exp(-pow((u - .50) / .075, 2.)) * (.12 * sp.x + .035 * sp.w);

  // Scalloped lacy lappet margin.
  float lobe = pow(max(0., sin(phi * 16.) * .5 + .5), 1.9);
  float fine = sin(phi * 48. + time * .7) * .5 + .5;
  float rimZone = smoothstep(.58, 1., u);
  lappet = smoothstep(.76, 1., u) * (lobe * .78 + fine * .22);

  // 4 distinct iconic species silhouettes.
  float rCrown = sin(pow(u, .78) * 1.56) * .66 + u * .02;
  float yCrown = cos(pow(u, .86) * 1.54) * .50;

  float rFlat = sin(pow(u, .72) * 1.52) * .90;
  float yFlat = cos(pow(u, 1.06) * 1.46) * .27;

  float rTall = sin(pow(u, .86) * 1.55) * .52;
  float yTall = cos(pow(u, .86) * 1.56) * .66;

  float rWatch = sin(pow(u, .76) * 1.55) * .72;
  float yWatch = cos(pow(u, .92) * 1.54) * .50;

  float r = rCrown * sp.x + rFlat * sp.y + rTall * sp.z + rWatch * sp.w;
  float y = yCrown * sp.x + yFlat * sp.y + yTall * sp.z + yWatch * sp.w;
  float rNorm = r / .66;

  // Peristaltic wave travels from apex down to rim during each stroke.
  float peristalsis = sin(u * 3.8 - phaseWave) * smoothstep(.18, .65, u) * (.055 * abs(squeeze) + .018);

  // Positive squeeze = hard snap shut (rim pulls in 36-44% narrower into a strong sculptural dome, NEVER a pinched peanut!).
  // Negative squeeze = slow elastic overshoot flare (bell opens ~18-24% wider than rest!).
  float sqC = clamp(squeeze, -.42, .95);
  float cuC = clamp(curl, -.52, .92);
  float lowerMask = pow(smoothstep(.26, 1., u), 1.12);
  float crownTaper = smoothstep(.05, .48, u) * .04 * max(0., sqC);
  float radialFactor = 1. - groove - lowerMask * sqC * .44 - crownTaper + peristalsis;
  // Wide flare on negative squeeze (recovery overshoot) opens gracefully at the margin.
  radialFactor += rimZone * max(0., -sqC) * .22;

  // Real jellyfish velum curl: rim rolls inward & slightly down when shutting, flips outward when flaring wide!
  float velum = pow(smoothstep(.68, 1., u), 1.65);
  radialFactor -= velum * cuC * .18;
  y -= velum * max(0., cuC) * .12;
  y += velum * max(0., -cuC) * .07;

  // Volume conservation: dome stretches taller smoothly when shutting, flattens gently when wide open!
  float stretch = 1. + sqC * .24 - max(0., -sqC) * .15;
  y = y * stretch + sqC * .10 * (1. - u * .80);

  r *= max(.48, radialFactor);
  r += (ribVal - .20) * (.022 + .018 * sp.z) * rNorm * smoothstep(.08, .48, u) * smoothstep(1.0, .84, u);
  r += lappet * .026 * rNorm * (1. - max(0., squeeze) * .35);
  y -= lappet * .030;

  // Fine nervous tremble during tension build-up (holding its breath, drawn shut).
  if (shiver > .001) {
    float q1 = sin(time * 41. + phi * 5. + u * 7.);
    float q2 = cos(time * 53. - phi * 3. + u * 11.);
    r += q1 * .014 * shiver * rNorm * smoothstep(.15, 1., u);
    y += q2 * .012 * shiver;
  }

  // Subtle melodic breathing across bell latitude.
  float band = clamp(1. - u, 0., 1.);
  vec2 hb = heard(band, u * .28);
  r += hb.y * .014 * rNorm * smoothstep(.20, .90, u);
  r += sin(phi * 3. + travel * .6 + u * 2.3) * .010 * rNorm * smoothstep(.25, 1., u);

  float thick = shellOffset * (.072 + .048 * smoothstep(.1, .75, u));
  r = max(.012, r + thick * (1.06 - u * .22));
  y += thick * (.76 - u * .34);

  return vec3(cos(phi) * r, y, sin(phi) * r);
}

// Compute a tentacle point in WORLD space using real delayed body history, curling coils,
// wake drag, stroke contraction waves, and fast travelling pitch sparks.
vec3 tentacleWorld(uint tUint, float s, out float band, out vec2 h, out float spark, out float strokeWave, out float camFade) {
  float seedA = uhash(tUint * 747796405u + 11u);
  float seedB = uhash(tUint * 2891336453u + 37u);
  float seedC = uhash(tUint * 1013904223u + 97u);
  float seedD = uhash(tUint * 1664525u + 211u);

  // Cluster around 12 scalloped notches so wide channels of true black water separate distinct curls!
  float cluster = floor(seedA * 12.);
  float within = (seedD - .5) * .20;
  float phi = (cluster + .5) / 12. * 6.283185 + within;
  float biasPhi = phi + .16 * sin(phi);

  float layer = seedB; // 0 = inner thicker mid-ring, 1 = outer long hair-thin wisps
  float azGrad = .5 + .5 * sin(biasPhi + uRot.z + .5);
  float rawBand = mix(layer * .86, azGrad, .30);
  band = clamp(mix(rawBand, smoothstep(.10, .90, rawBand), .55), 0., 1.);

  // Fast, crisp note impulses: root-to-tip transit in ~0.70..1.30 s so sparks visibly race down single strands!
  float impulseTime = mix(.70, 1.28, seedC * .7 + layer * .3);
  float age = s * impulseTime;
  h = heard(band, age);
  // Crisp sharp threshold so quiet background stays DARK and played notes launch unmistakable racing sparks!
  spark = smoothstep(.52, .94, h.y) * pow(max(0., h.y), 2.1);

  // Physical delay along tentacle length: thin outer whips lag longer than inner thick strands.
  float physLag = s * mix(.80, 2.25, layer * .65 + seedC * .35);
  BodyState live = sampleHist(0.);
  BodyState past = sampleHist(physLag);

  // Root right NOW on the live rim vs where this rim point was \`physLag\` seconds ago.
  float ribV, lap;
  vec3 rootLocalLive = bellLocal(mix(.90, .99, layer), biasPhi, mix(-.58, -.05, layer), live.squeeze, live.curl, uStrokePhase, uTremble, ribV, lap);
  vec3 rootLive = orient(rootLocalLive, live.pos, live.rot, live.scale);

  vec3 rootLocalPast = bellLocal(mix(.90, .99, layer), biasPhi, mix(-.58, -.05, layer), past.squeeze, past.curl, uStrokePhase - physLag * 6., uTremble * .5, ribV, lap);
  vec3 rootPast = orient(rootLocalPast, past.pos, past.rot, past.scale);

  // Smoothly blend from live rim (s = 0) into the real delayed wake trail (s > 0).
  float trailMix = smoothstep(0., .24, s);
  vec3 basePos = mix(rootLive, rootPast, trailMix);

  // Stroke wave travels down the tentacle using the actual historical rim squeeze + fast snap impulse!
  float waveLag = s * mix(.38, .78, layer);
  BodyState waveState = sampleHist(waveLag);
  float prevSqueeze = sampleHist(waveLag + .11).squeeze;
  float snapCrest = uKickSnap * exp(-pow((s - .16) / .20, 2.));
  strokeWave = smoothstep(.20, .92, waveState.squeeze) * smoothstep(.0, .12, s) * smoothstep(1., .36, s);
  float strokeEdge = max(0., waveState.squeeze - prevSqueeze * .6);
  strokeWave = clamp(strokeWave * (.50 + strokeEdge * 1.1) + snapCrest * .85, 0., 1.5);

  // Wildly varied tentacle lengths: short stubby fringes, mid arcs, long sweeping whips curving sideways!
  float tier = seedC;
  float lenBase = mix(.44, 1.82, pow(tier, 1.42));
  lenBase *= mix(.92, 1.12, uChapW.y * .15 + uChapW.z * .20);
  lenBase *= mix(1., .46, tension); // tension draws tentacles tucked tight beneath the bell!
  lenBase *= (1. + uDropBurst * .26);

  // Scale lengths gracefully with bell scale so proportions stay majestic yet framed.
  float len = lenBase * (.68 + .24 * live.scale);

  // Local radial outward direction based on historical orientation.
  vec2 radLocal = vec2(cos(biasPhi), sin(biasPhi));
  vec3 radVec = vec3(radLocal.x, 0., radLocal.y);
  radVec.xz = turn(past.rot.z) * radVec.xz;
  radVec.yz = turn(past.rot.x) * radVec.yz;
  radVec.xy = turn(past.rot.y) * radVec.xy;
  vec3 upVec = vec3(0., 1., 0.);
  upVec.xz = turn(past.rot.z) * upVec.xz;
  upVec.yz = turn(past.rot.x) * upVec.yz;
  upVec.xy = turn(past.rot.y) * upVec.xy;

  // During contraction the rim pulls inward into a sleek jet; during wide flare & drop it billows wide open!
  float flareOpen = mix(.26, .72, layer * .58 + seedA * .42);
  flareOpen *= (1. - clamp(waveState.squeeze, -.4, 1.) * .52) * mix(1., .26, tension) * (1. + uDropBurst * .65);
  // Wide open radial bloom in Ch 1 (view from below)!
  flareOpen *= (1. + uChapW.y * .65);

  // Drift down in world water, strongly pulled along -upVec so tilted swimming sweeps tentacles in gorgeous arcs!
  vec3 hangDir = normalize(mix(vec3(0., -1., 0.), -upVec, mix(.68, .42, layer)));
  vec3 pos = basePos + hangDir * (s * len * mix(.90, .72, layer)) + radVec * (flareOpen * pow(s, .62));

  // Wake pull uses SMOOTHED velocity (dragVel) stored in history so curves stay 100% buttery silk with ZERO L-bends!
  float velLen = length(past.vel);
  vec3 wakeDrag = -past.vel * (s * s * mix(.18, .44, layer) / (1. + velLen * .55));
  pos += wakeDrag;

  // Smooth, silky deep-sea cross-current & generous organic curls (NO stair-step kinks!).
  float curAng = .25 + sin(time * .068) * .70 + sin(travel * .08 + 1.8) * .36;
  vec2 curDir = vec2(cos(curAng), sin(curAng) * .45);
  float sCurve = sin(s * 2.1 - travel * .24) * .14 + s * s * .30;
  pos.xz += curDir * sCurve * mix(1., .18, tension) * mix(.75, 1.45, layer);

  // Graceful independent curling, sweeping, and coiling tips — buttery viscous liquid curves!
  float curlSign = seedD > .5 ? 1. : -1.;
  float coilStart = mix(.18, .44, seedA);
  float coilEnv = pow(smoothstep(coilStart, 1., s), 1.25) * mix(1., .20, tension);
  float curlRate = mix(2.0, 4.2, seedB) * curlSign;
  float curlPhase = s * curlRate - travel * mix(.22, .48, seedA) + seedA * 6.283;
  vec3 tangA = normalize(cross(hangDir, vec3(0., 0., 1.) + vec3(.05, 0., 0.)));
  vec3 tangB = normalize(cross(hangDir, tangA));
  float sweepAmp = mix(.14, .42, seedC * .62 + layer * .38) * pow(s, 1.15) * mix(1., .20, tension);
  float coilRad = mix(.06, .24, seedB * seedD) * coilEnv;
  pos += (tangA * sin(curlPhase * .55) + tangB * cos(curlPhase * .45)) * sweepAmp;
  pos += (radVec * cos(curlPhase * 1.45) + tangA * sin(curlPhase * 1.45) + vec3(0., .45, 0.) * sin(curlPhase * 1.15)) * coilRad;

  // On kick jet, streamline tentacles inward toward the spine (never inverting!) AND sweep them back with the jet!
  float jetMask = uKickSnap * smoothstep(.02, .22, s) * (1. - s * .28);
  vec3 spinePt = basePos + hangDir * (s * len * mix(.90, .72, layer));
  vec3 radialOff = pos - spinePt;
  pos = spinePt + radialOff * (1. - jetMask * .78) - upVec * (jetMask * .62 * s) + radVec * (strokeWave * mix(.08, .18, layer) * smoothstep(.02, .16, s));

  // Smooth viscous liquid whip wave (no jagged zig-zag kinks!).
  float whipPhase = s * mix(2.8, 4.8, band) - travel * mix(2.4, 3.8, band) + seedA * 6.283;
  vec3 perp = normalize(vec3(-radVec.z, .12, radVec.x));
  pos += perp * sin(whipPhase) * spark * mix(.048, .028, band) * smoothstep(0., .22, s) * (1. - s * .2);

  // Fine nervous shiver under high tension (holding breath!).
  if (uTremble > .001) {
    pos.x += sin(time * 37. + float(tUint) * 1.7 + s * 14.) * .014 * uTremble * s;
    pos.z += cos(time * 43. - float(tUint) * 2.3 + s * 12.) * .012 * uTremble * s;
  }

  // Keep bottom softly lifted at rest so lyrics/UI fit cleanly bottom-left.
  pos.y += rest * .10 * s;

  camFade = smoothstep(3.05, 1.95, pos.z);
  return pos;
}

vec2 projectPoint(vec3 p, out float depthDist) {
  float camZ = 3.25;
  depthDist = max(.30, camZ - p.z);
  // Fit wide AND tall screens cleanly with dark water framing the whole creature.
  float fov = mix(2.12, 1.50, uPortrait);
  vec2 at = p.xy * (fov / depthDist);
  at.x *= size.y / size.x;
  return at;
}
`;

// ---------------------------------------------------------------------------
// POINTS: Translucent sculptural bell, clover organs, curling lace rim, racing sparks, swarm
// ---------------------------------------------------------------------------
const POINT_VERT = `#version 300 es
precision highp float;
${COMMON}
${SHARED}
out vec3 tone; out float soft;

void main() {
  int id = gl_VertexID;
  uint uid = uint(id);
  float seed1 = uhash(uid * 747796405u + 13u);
  float seed2 = uhash(uid * 2891336453u + 41u);
  float seed3 = uhash(uid * 1013904223u + 97u);

  vec3 worldPos = vec3(0.);
  vec3 col = vec3(0.);
  float lit = 0.;
  float grainBase = 1.15 * max(unit, .64);
  float extraSoft = 0.;
  float camFade = 1.;

  float outerDim = mix(1., .32, tension);
  float organBoost = mix(1., 2.05, tension);
  vec4 sp = uChapW;

  if (id < ${BELL_OUTER}) {
    // --- OUTER EXUMBRELLA: crisp translucent jelly dome with sculptural ribs & species patterns ---
    float fi = float(id);
    float v = (fi + .5) / ${BELL_OUTER}.;
    float u = pow(v, .66);
    float phi = fi * 2.3999632;

    float ribVal, lappet;
    vec3 lp = bellLocal(u, phi, 0., uSqueeze, uCurl, uStrokePhase, uTremble, ribVal, lappet);
    worldPos = orient(lp, uPos, uRot, uScale);

    vec3 nApprox = normalize(vec3(lp.x, max(.06, lp.y + .18), lp.z));
    vec3 nW = nApprox;
    nW.xz = turn(uRot.z) * nW.xz;
    nW.yz = turn(uRot.x) * nW.yz;
    nW.xy = turn(uRot.y) * nW.xy;
    float fresnel = pow(1. - abs(nW.z), 2.05);
    float facing = .14 + .86 * smoothstep(-.58, .56, lp.z);

    // Subtle concentric latitude striations that glide downward with each contraction wave.
    float striation = pow(sin(u * 26. - uStrokePhase * .9) * .5 + .5, 3.0) * .065;

    float band = clamp(u * .74 + ribVal * .14, 0., 1.);
    vec2 h = heard(band, u * .30);

    // Comb jelly species (ch 2): luminous rippling cilia combs racing down the 8 ribs.
    float rowIdx = floor((phi + .392699) * 8. / 6.283185);
    float combWave = pow(max(0., sin(u * 48. - time * 11. + rowIdx * .8) * .5 + .5), 6.);
    float combGlow = sp.z * ribVal * combWave * (1.05 + treble * 1.15);
    float combBand = fract(u * 1.75 - time * .34 + rowIdx * .125);

    // Watcher species (ch 3): eerie dark sockets & luminous iris arcs peering inside the dome.
    vec2 fuv = vec2(lp.x, lp.y - .18) / .62;
    float frontMask = smoothstep(.04, .50, lp.z);
    float dL = length((fuv - vec2(-.23, .13)) * vec2(1., 1.25));
    float dR = length((fuv - vec2(.23, .13)) * vec2(1., 1.25));
    float iris = exp(-pow((dL - .095) / .020, 2.)) + exp(-pow((dR - .095) / .020, 2.));
    float pupil = exp(-pow(dL / .052, 2.)) + exp(-pow(dR / .052, 2.));
    float brow = exp(-pow((fuv.y - (.28 - abs(fuv.x) * .24)) / .019, 2.)) * smoothstep(.42, .1, abs(fuv.x));
    float mouth = exp(-pow((fuv.y - (-.18 + fuv.x * fuv.x * 1.5)) / .020, 2.)) * smoothstep(.24, .04, abs(fuv.x));
    float faceDark = clamp(pupil * 1.3, 0., 1.) * frontMask * sp.w;
    float faceGlow = (iris * 1.35 + brow * .48 + mouth * .46) * frontMask * sp.w;

    // Crisp localized contraction pulse along bell ribs, lappets & rim on kick snap (NO full-screen flash!).
    float strokeBand = exp(-pow((u - clamp(fract(uStrokePhase * .16), .12, .95)) / .12, 2.)) * max(0., uSqueeze) * .48;
    float laceEdge = smoothstep(.78, 1., u) * lappet;
    float kickRim = uKickSnap * .2 * (smoothstep(.16, 1., u) * (ribVal * 11.5 + laceEdge * 9.5) + fresnel * 7.2 + .52);
    float base = .021 + striation + fresnel * .38 + ribVal * (.15 + h.x * .04) + laceEdge * .18 + strokeBand * ribVal + kickRim;
    lit = base + pow(smoothstep(.50, .94, h.y), 2.2) * 0.90 * (.20 + ribVal * 1.0 + fresnel * .75);
    // Keep upper bell crown translucent in bright lights (silver/deep) even on peak kick!
    lit = mix(min(lit, 1.45), lit, smoothstep(.22, .78, u));
    lit *= mix(1., .03, faceDark);
    lit += faceGlow * (.62 + bass * .26);
    lit += combGlow * .58;
    lit *= outerDim * facing * smoothstep(0., .08, u);
    lit += rest * .030 * (fresnel + ribVal);

    float colBand = mix(mix(.60, .99, clamp(u * .72 + fresnel * .42, 0., 1.)), combBand, sp.z * ribVal * .90);
    colBand = mix(colBand, .04, faceGlow * .72);
    col = hue(colBand);
    grainBase = (.94 + .86 * seed2 * seed2) * max(unit, .64);

  } else if (id < ${BELL_OUTER + BELL_INNER}) {
    // --- INNER SUBUMBRELLA: ghostly concave radial canals (shines gloriously from below in Ch 1!) ---
    float fi = float(id - ${BELL_OUTER});
    float v = (fi + .5) / ${BELL_INNER}.;
    float u = pow(v, .74);
    float phi = fi * 2.3999632 * 1.09 + .35;
    float ribVal, lappet;
    vec3 lp = bellLocal(u, phi, -.88, uSqueeze, uCurl, uStrokePhase, uTremble, ribVal, lappet);
    worldPos = orient(lp, uPos, uRot, uScale);

    vec2 h = heard(.16 + .54 * u, u * .24);
    float canal = pow(max(0., cos(phi * 8.) * .5 + .5), 16.);
    // Extra visibility when looking straight into the underside + crisp radial canal pulse on kick!
    float underBoost = 1. + sp.y * .65 + uDropBurst * .40 + uKickSnap * 3.4;
    lit = (.008 + canal * .20 * underBoost + smoothstep(.72, 1., u) * (.08 + uKickSnap * .68)) * (1. + h.y * .65 + bass * .12);
    lit *= smoothstep(0., .16, u) * (.28 + .72 * smoothstep(-.55, .52, lp.z));
    col = hue(.10 + u * .46);
    grainBase = .96 * max(unit, .62);

  } else if (id < ${BELL_OUTER + BELL_INNER + ORGANS}) {
    // --- INNER ORGANS: beating clover gonads + delicate billowing stomach veil ---
    float fi = float(id - ${BELL_OUTER + BELL_INNER});
    float fNorm = fi / ${ORGANS}.;
    float orgR = (sp.x * 1.0 + sp.y * 1.24 + sp.z * .60 + sp.w * 1.02) * (1. - max(0., uSqueeze) * .22 + max(0., -uSqueeze) * .12);
    float orgY = (sp.x * 1.0 + sp.y * .60 + sp.z * 1.18 + sp.w * .98) * (1. + max(0., uSqueeze) * .18);
    vec3 lp;
    float band = .08;
    if (fNorm < .68) {
      float k = fNorm / .68;
      float lobeIdx = floor(k * 4.);
      float t = fract(k * 4.);
      float baseAngle = lobeIdx * 1.570796 + .7854;
      float arc = (t - .5) * 4.7;
      float ringR = .24 + .042 * sin(arc * 3. + time * .62);
      float ribbon = (seed1 - .5) * .055;
      float fold = sin(arc * 9. + time * .9) * .018;
      float gx = cos(arc) * (ringR + fold) + ribbon * .6;
      float gz = sin(arc) * (ringR * .72 + fold) + (seed2 - .5) * .045;
      float gy = .225 + sin(arc * 2.) * .048 + (seed3 - .5) * .036 + uSqueeze * .065;
      float ca = cos(baseAngle), sa = sin(baseAngle);
      lp = vec3((ca * gx - sa * gz) * orgR, gy * orgY, (sa * gx + ca * gz) * orgR);
      band = .02 + .13 * seed3;
      float pleat = .32 + .68 * pow(sin(arc * 8.) * .5 + .5, 1.8);
      float depthShade = .26 + .74 * smoothstep(-.25, .25, lp.z);
      lit = (.026 + .085 * pleat + bass * .08) * depthShade;
      lit *= mix(1., 1.22, sp.y * .4 + sp.w * .3);
    } else {
      float k = (fNorm - .68) / .32;
      float hgt = mix(.29, -.16, pow(k, .85)) * orgY;
      float a = fi * 2.399963 + k * 2.6 + travel * .35;
      float petal = pow(abs(sin(a * 2. + k * 1.5)), 1.4);
      float r = (mix(.03, .165, pow(k, 1.1)) * (.55 + .55 * petal) + (seed2 - .5) * .022) * orgR;
      lp = vec3(cos(a) * r, hgt + uSqueeze * .055, sin(a) * r);
      band = .02 + k * .18;
      float fadeEnd = smoothstep(0., .16, k) * smoothstep(1., .72, k);
      lit = (.026 + .048 * petal) * fadeEnd * (1. + bass * .24);
    }
    if (uTremble > .001) {
      lp.x += sin(time * 47. + fi * .1) * .010 * uTremble;
      lp.y += cos(time * 51. - fi * .07) * .008 * uTremble;
    }
    vec2 h = heard(band, (1. - fNorm) * .20);
    lit += h.y * h.y * .38 + uKickSnap * .58;
    lit *= organBoost;
    worldPos = orient(lp, uPos, uRot, uScale);
    col = hue(band + h.y * .10);
    grainBase = (.94 + .64 * seed2) * max(unit, .64);

  } else if (id < ${BELL_OUTER + BELL_INNER + ORGANS + LACE_RIM}) {
    // --- CURLING LACY VELUM MARGIN: folds inward sharply on kick & flares wide on recovery ---
    float fi = float(id - ${BELL_OUTER + BELL_INNER + ORGANS});
    float phi = fi * 2.3999632 * .67;
    float dFrac = seed1 * seed1;
    float scallop = pow(max(0., sin(phi * 16.) * .5 + .5), 2.0);
    float ruffle = (sin(phi * 36. + time * 1.2 + dFrac * 3.8) * .018 + sin(phi * 72. - time * 1.8) * .006) * mix(1., .7, sp.z);
    float ribV, lap;
    vec3 lp = bellLocal(.94 + dFrac * .06, phi, -.04 - dFrac * .15, uSqueeze, uCurl, uStrokePhase, uTremble, ribV, lap);
    lp.x += cos(phi) * (ruffle - uCurl * dFrac * .06);
    lp.z += sin(phi) * (ruffle - uCurl * dFrac * .06);
    lp.y -= dFrac * (.075 + .070 * scallop) * (1. + uDropBurst * .45);
    worldPos = orient(lp, uPos, uRot, uScale);

    float band = fract(phi / 6.283185 + .35);
    vec2 h = heard(band, dFrac * .22);
    float edge = smoothstep(.66, 1., sin(phi * 36. + time * 1.2) * .5 + .5);
    lit = (.012 + edge * .105 + h.y * h.y * .78) * outerDim * (1. - dFrac * .58);
    col = hue(mix(.62, 1.0, band * .5 + edge * .5));
    grainBase = (.88 + .66 * seed2 * seed2) * max(unit, .60);

  } else if (id < ${BELL_OUTER + BELL_INNER + ORGANS + LACE_RIM + BEADS}) {
    // --- PEARL NEMATOCYST BEADS & FAST RACING PITCH SPARKS along individual curling tentacles ---
    uint tPick = uint(floor(seed1 * ${TENTACLES}.));
    float s = pow(seed2, .88);
    float band, spark, strokeWave;
    vec2 h;
    worldPos = tentacleWorld(tPick, s, band, h, spark, strokeWave, camFade);

    float node = smoothstep(.84, .99, sin(s * 76. + float(tPick) * 19.7) * .5 + .5);
    // Vivid luminous sparks race down single dark silk strands on played notes.
    float sparkPulse = spark * (3.0 + 2.2 * step(.55, seed3)) * smoothstep(0., .03, s);
    float tipFade = smoothstep(1., .76, s);
    float nearBeadFade = 1. - smoothstep(1.35, 2.35, worldPos.z) * .60;
    lit = (.004 + node * .018 + h.x * h.x * .010 + sparkPulse * 1.15 + strokeWave * .32 + uKickSnap * smoothstep(0., .72, s) * (1. - s * .62) * 4.2) * tipFade * nearBeadFade * outerDim * camFade;
    col = hue(clamp(band + spark * .18, 0., 1.));
    grainBase = (.84 + 1.55 * spark * seed3) * max(unit, .62);

  } else if (id < ${BELL_OUTER + BELL_INNER + ORGANS + LACE_RIM + BEADS + SPORES}) {
    // --- ABYSSAL MARINE SNOW + ORGANIC VORTEX DROP BURST blown off the flaring rim! ---
    float isBurst = step(.45, seed1);
    if (isBurst > .5 && uDropAge < 4.8 && uDropBurst > .01) {
      // Irregular swirling vortex cloud of bioluminescent spores (NOT a stiff uniform circle!).
      float rSeed = uhash(uid * 1664525u + 313u);
      float phi = seed2 * 6.283185 + sin(seed3 * 12. + uDropAge * .8) * .28;
      float delay = seed3 * .55 + rSeed * .22;
      float age = max(0., uDropAge - delay);
      float life = clamp(age / 3.6, 0., 1.);
      float ribV, lap;
      vec3 rimLp = bellLocal(.92 + .07 * rSeed, phi, -.06 - rSeed * .14, -.35, -.35, uStrokePhase, 0., ribV, lap);
      // Varied burst speed & upward/outward vortex curl breaks the ring into organic billowing plumes!
      float speedVar = (.28 + pow(rSeed, 1.35) * 1.35) * (.72 + .42 * sin(phi * 5. + seed3 * 6.));
      vec3 outDir = normalize(vec3(cos(phi) * (.85 + .35 * seed3), -.28 + (rSeed - .48) * 1.15, sin(phi) * (.85 + .35 * seed2)));
      float swirl = age * .55 * (seed2 > .5 ? 1. : -1.);
      outDir.xz = turn(swirl * .35) * outDir.xz;
      float dist = pow(age, .74) * speedVar;
      worldPos = orient(rimLp + outDir * dist, uPos, uRot, uScale);
      worldPos.y += age * age * (.06 + .12 * rSeed);
      float fade = smoothstep(0., .06, life) * pow(1. - life, 2.2) * uDropBurst;
      lit = (.38 + 1.45 * pow(seed3, 1.4)) * fade * smoothstep(0., .08, age);
      col = hue(fract(phi / 6.283185 + life * .24 + rSeed * .15));
      grainBase = (.82 + 1.25 * seed2 * seed2) * max(unit, .58);
      extraSoft = life * 1.8;
    } else {
      float life = fract(seed1 + time * (.016 + .026 * seed2));
      float x = (seed2 - .5) * 5.2 + sin(time * .11 + seed3 * 6.28) * .18;
      float y = mix(-1.8, 1.8, life);
      float z = mix(-2.8, 1.6, seed3);
      worldPos = vec3(x, y, z);
      float twinkle = .28 + .72 * sin(time * (1.0 + seed1 * 2.2) + seed2 * 62.8);
      lit = (.012 + rest * .012) * twinkle * sin(life * 3.14159);
      col = hue(.52 + .42 * seed3);
      grainBase = (.78 + .65 * seed2) * max(unit, .56);
      extraSoft = abs(z - uFocusZ) * .45;
    }

  } else {
    // --- DISTANT & SWARM COMPANION JELLIES (vast scattered abyss normally; lush luminous swarm in Ch 2!) ---
    float fi = float(id - ${BELL_OUTER + BELL_INNER + ORGANS + LACE_RIM + BEADS + SPORES});
    float count = 8.;
    float groupSize = ${OTHERS}. / count;
    float jIdx = floor(fi / groupSize);
    float local = fract(fi / groupSize);
    float js1 = uhash(uint(jIdx) * 747796405u + 91u);
    float js2 = uhash(uint(jIdx) * 2891336453u + 17u);
    float js3 = uhash(uint(jIdx) * 1013904223u + 53u);

    float swarmOn = smoothstep(.05, .92, sp.z);
    float ang = jIdx / count * 6.283185 + travel * (.10 + js1 * .07);
    // Wide asymmetric scattering so they never clump into a distracting stack on one edge!
    float side = mod(jIdx, 2.) < .5 ? -1. : 1.;
    vec3 deepPos = vec3(
      side * (1.85 + js1 * 2.15) + sin(time * .051 + jIdx * 1.9) * .35,
      (js2 - .5) * 2.8 + cos(time * .067 + jIdx * 2.4) * .25,
      -3.4 - js3 * 3.2
    );
    vec3 swarmPos = vec3(
      cos(ang) * (1.20 + .68 * js2) * mix(1., .58, uPortrait),
      sin(ang * 1.2 + js3 * 2.4) * .78 + .18,
      -1.1 - js3 * 2.4
    );
    vec3 center = mix(deepPos, swarmPos, swarmOn * .85);

    // Out-of-phase swimming pulse synced loosely to the beat!
    float jPhase = fract(uStrokePhase * .159 + js1);
    float jSq = sin(jPhase * 6.283185) * .38;
    float sc = mix(.10 + js2 * .06, .18 + js2 * .13, swarmOn);
    float tiltJ = sin(travel * .12 + jIdx * 2.1) * .52;
    // Nearly invisible lone silhouettes outside Ch 2; blossoms into a rich living swarm in Ch 2!
    float alphaJ = mix(jIdx < 2.5 ? .11 : .02, .80, swarmOn) * outerDim;

    center.y += -jSq * .16 * sc * 3.;

    vec3 lp;
    if (local < .54) {
      float k = local / .54;
      float u = pow(k, .65);
      float phi = fi * 2.399963;
      float r = sin(u * 1.62) * sc * (1. - smoothstep(.18, 1., u) * jSq * .45);
      float y = cos(u * 1.52) * sc * .76 * (1. + jSq * .30);
      lp = vec3(cos(phi) * r, y, sin(phi) * r);
      lit = (.04 + .09 * pow(u, 2.0)) * smoothstep(0., .15, u) * alphaJ;
    } else {
      float k = (local - .54) / .46;
      float strand = floor(k * 8.);
      float s = fract(k * 8.);
      float phi = strand * .7854 + jIdx * 1.3;
      float curl = sin(s * 5.2 - travel * 1.1 + strand + jIdx) * sc * .46 * s;
      lp = vec3(cos(phi) * sc * .55 + curl, -sc * .05 - s * sc * 2.9, sin(phi) * sc * .55 + cos(s * 4. - travel * .8 + strand) * sc * .28 * s);
      lit = .042 * (1. - s * .85) * alphaJ;
    }
    lp.xy = turn(tiltJ) * lp.xy;
    if (uPortrait > .5) center.x *= .62;
    worldPos = center + lp;
    col = hue(.24 + .11 * jIdx + swarmOn * .24);
    grainBase = .96 * max(unit, .58);
    extraSoft = mix(3.2, 1.0, swarmOn);
  }

  float depthDist;
  vec2 screen = projectPoint(worldPos, depthDist);
  gl_Position = vec4(screen, 0., 1.);

  float dof = abs(worldPos.z - uFocusZ);
  float nearBoost = smoothstep(1.55, 2.65, worldPos.z) * 9.;
  soft = min(22., (dof * 3.0 + nearBoost + extraSoft) * unit);
  gl_PointSize = grainBase * 2. + soft * 2.;

  float area = grainBase / (grainBase + soft);
  float shortComp = pow(min(1., unit / .85), .78);
  tone = col * lit * area * area * 2.65 * shortComp * camFade;
}
`;

const POINT_FRAG = `#version 300 es
precision highp float;
in vec3 tone; in float soft; out vec4 color;
void main() {
  float d = length(gl_PointCoord - .5) * 2.;
  float shape = mix(exp(-d * d * 3.5), smoothstep(1., .76, d) * .64, clamp(soft / 6., 0., 1.));
  color = vec4(tone * shape, 1.);
}`;

// ---------------------------------------------------------------------------
// RIBBONS: curling independent tentacles + wide frilly silk oral arms + meridional bell ribs
// ---------------------------------------------------------------------------
const RIBBON_VERT = `#version 300 es
precision highp float;
${COMMON}
${SHARED}
out float across; out vec3 tone;

vec3 ribbonPos(int inst, float s, out float band, out vec2 h, out float spark, out float strokeWave, out float camFade, out float baseWidth, out float brightness) {
  if (inst < ${TENTACLES}) {
    vec3 p = tentacleWorld(uint(inst), s, band, h, spark, strokeWave, camFade);
    float seedW = uhash(uint(inst) * 1664525u + 71u);
    // Distinct thickness hierarchy: inner mid-ring tentacles thicker, outer long wisps razor-fine!
    baseWidth = mix(1.58, .48, band) * (.66 + .64 * seedW) * (1. - s * .46);
    // Crisp dark water contrast: delicate silky translucent body + blazing sparks + bold stroke flare!
    float ends = smoothstep(0., .045, s) * smoothstep(1., .64, s);
    brightness = (.0065 + h.x * h.x * .012 + spark * .82 + strokeWave * .16 + uKickSnap * smoothstep(0., .85, s) * (1. - s * .60) * 6.5 + rest * .014) * ends * mix(1., .26, tension);
    return p;

  } else if (inst < ${TENTACLES + ORAL_ARMS}) {
    // 4 unmistakable, wide, frilly, spiralling silk oral-arm curtains lagging behind the bell's real history!
    int k = inst - ${TENTACLES};
    float arm = floor(float(k) / 10.);
    float strand = float(k % 10) / 10.;
    float sSeed = uhash(uint(k) * 747796405u + 19u);
    float baseA = arm * 1.570796 + .7854 + (strand - .5) * .30;
    band = .02 + strand * .18;
    h = heard(band, s * mix(.58, .92, sSeed));
    spark = smoothstep(.44, .90, h.y) * pow(max(0., h.y), 1.9);

    float physLag = s * mix(.42, 1.05, strand * .4 + sSeed * .6);
    BodyState live = sampleHist(0.);
    BodyState past = sampleHist(physLag);

    float len = mix(.66, 1.30, .32 + .68 * sSeed) * mix(1., .42, tension) * (1. + uDropBurst * .26) * (.70 + .22 * live.scale);
    float spiral = baseA + s * (3.1 + arm * .26) - travel * .40;
    // Broad sculpted double-ruffled silk curtain wave (clearly 4 distinct undulating ribbons, not fuzzy brush!)
    float ruffle = sin(s * 10.5 - time * 1.5 + arm * 1.57) * (.065 + .135 * s) * (1. + spark * .32);
    float subRuffle = sin(s * 22. - time * 2.1 + strand * 6.28) * (.014 + .032 * s);
    float rad = mix(.055, .24, pow(s, .62)) + ruffle + subRuffle + (strand - .5) * .022;
    rad *= (1. - max(0., past.squeeze) * .34 + max(0., -past.squeeze) * .22) * (1. - uKickSnap * .42 * smoothstep(.05, .5, s));

    vec3 anchorLocal = vec3(cos(spiral) * rad, .06, sin(spiral) * rad);
    vec3 liveRoot = orient(anchorLocal, live.pos, live.rot, live.scale);
    vec3 pastRoot = orient(anchorLocal, past.pos, past.rot, past.scale);
    vec3 p = mix(liveRoot, pastRoot, smoothstep(0., .24, s));

    vec3 upPast = vec3(0., 1., 0.);
    upPast.xz = turn(past.rot.z) * upPast.xz;
    upPast.yz = turn(past.rot.x) * upPast.yz;
    upPast.xy = turn(past.rot.y) * upPast.xy;
    vec3 hangDir = normalize(mix(vec3(0., -1., 0.), -upPast, .60));
    p += hangDir * (s * len) - past.vel * (s * s * .24) - upPast * (uKickSnap * .38 * s);

    strokeWave = smoothstep(.20, .92, past.squeeze) * smoothstep(0., .16, s) * smoothstep(1., .4, s);
    camFade = smoothstep(3.05, 1.95, p.z);
    baseWidth = mix(3.8, .90, pow(s, .80)) * (.48 + .62 * sin(s * 18. + strand * 6.28));
    float ends = smoothstep(0., .06, s) * smoothstep(1., .64, s);
    brightness = (.018 + h.x * h.x * .032 + spark * .60 + strokeWave * .22 + uKickSnap * 1.35 * (1. - s * .62)) * ends * mix(1., 1.25, tension * .5);
    return p;

  } else {
    // Slender meridional structural ribs curving smoothly along the swimming bell.
    int r = inst - (${TENTACLES + ORAL_ARMS});
    float phi = float(r) / ${RIBS}. * 6.283185;
    float u = mix(.05, .99, s);
    float ribVal, lap;
    vec3 lp = bellLocal(u, phi, -.03, uSqueeze, uCurl, uStrokePhase, uTremble, ribVal, lap);
    vec3 p = orient(lp, uPos, uRot, uScale);
    band = fract(u * .75 + float(r % 4) * .08);
    h = heard(band, u * .28);
    spark = smoothstep(.10, .70, h.y) * h.y;
    float cilia = uChapW.z * pow(max(0., sin(u * 44. - time * 11. + float(r) * .8)), 5.);
    strokeWave = max(0., uSqueeze) * smoothstep(.42, 1., u) * .30;
    camFade = smoothstep(3.05, 1.95, p.z);
    baseWidth = (.72 + uChapW.z * .92 + cilia * 1.15) * (1. - .20 * (1. - u));
    float ends = smoothstep(0., .08, s) * smoothstep(1., .93, s);
    float backFade = .18 + .82 * smoothstep(-.5, .5, lp.z);
    brightness = (.018 + spark * .28 + cilia * .46 + strokeWave * .14) * ends * backFade * mix(1., .22, tension);
    if (uChapW.z > .05) band = mix(band, fract(u * 1.75 - time * .34 + float(r) * .12), uChapW.z);
    return p;
  }
}

void main() {
  int inst = gl_InstanceID;
  float s = float(gl_VertexID / 2) / ${(RIBBON_SEGS - 1).toFixed(1)};
  float side = float(gl_VertexID % 2) * 2. - 1.;

  float band, spark, strokeWave, camFade, baseWidth, brightness;
  vec2 h;
  vec3 p = ribbonPos(inst, s, band, h, spark, strokeWave, camFade, baseWidth, brightness);

  float uA, uB, uC, uD, uE, uF;
  vec2 uH;
  vec3 q = ribbonPos(inst, min(1., s + 1. / ${(RIBBON_SEGS - 1).toFixed(1)}), uA, uH, uB, uC, uD, uE, uF);

  float distA, distB;
  vec2 a = projectPoint(p, distA);
  vec2 b = projectPoint(q, distB);
  vec2 dir = (b - a) * size;
  float dirLen = length(dir);
  vec2 along = dirLen > 1e-4 ? dir / dirLen : vec2(0., 1.);
  vec2 perp = vec2(-along.y, along.x);

  float dof = abs(p.z - uFocusZ);
  float nearBlur = smoothstep(1.25, 2.55, p.z) * 28.;
  float blur = min(36., (dof * 3.0 + nearBlur) * unit);
  float sharpW = baseWidth * max(unit, .64);
  float width = sharpW + blur;

  gl_Position = vec4(a + perp * side * width * 2. / size, 0., 1.);
  across = side;

  float thin = sharpW / width;
  float bokehLift = 1. + smoothstep(1.35, 2.45, p.z) * .85;
  float shortComp = pow(min(1., unit / .9), 1.0);
  vec3 col = hue(clamp(band + spark * .14 + strokeWave * .05, 0., 1.));
  tone = col * brightness * thin * bokehLift * camFade * shortComp * (1. + .35 * strokeWave);
}`;

const RIBBON_FRAG = `#version 300 es
precision highp float;
in float across; in vec3 tone; out vec4 color;
void main() {
  float fall = exp(-across * across * 2.9) * 1.40;
  color = vec4(tone * fall, 1.);
}`;

const smoothstep = (a: number, b: number, x: number) => {
  const t = Math.max(0, Math.min(1, (x - a) / (b - a)));
  return t * t * (3 - 2 * t);
};

export default function create({ gl, make, add, frame }: Kit): Scene {
  const points = make(POINT_VERT, POINT_FRAG);
  const ribbons = make(RIBBON_VERT, RIBBON_FRAG);
  const empty = gl.createVertexArray();

  // Motion history ring buffer (RGBA32F, HIST_LEN x 3 rows).
  // Row 0: pos.xyz, squeeze
  // Row 1: rot.xyz (tiltX, tiltZ, yaw), scale
  // Row 2: vel.xyz, curl
  const histBuf = new Float32Array(HIST_LEN * 3 * 4);
  const histTex = gl.createTexture()!;
  gl.bindTexture(gl.TEXTURE_2D, histTex);
  gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA32F, HIST_LEN, 3, 0, gl.RGBA, gl.FLOAT, histBuf);
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.NEAREST);
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.NEAREST);
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);

  let histInit = false;
  let histHead = 0;
  let histAcc = 0;

  // Jellyfish swimming state
  let px = -0.06, py = 0.24, pz = -0.22;
  let vx = 0, vy = 0, vz = 0;
  // Smoothed state recorded in history texture so tentacles flow in pure silky curves (zero L-bends/kinks!).
  let histVx = 0, histVy = 0, histVz = 0;
  let histSq = 0, histCu = 0;
  let tiltX = -0.34, tiltZ = -0.08, yaw = 0.2;
  let scale = 1.04;
  let squeeze = 0;
  let curl = 0;
  let strokePhase = 0;
  let kickSnap = 0;

  // Stroke trigger & envelope (adapts smoothly to song tempo so bell always opens fully between kicks!)
  let kickPrev = 0;
  let hitLowPrev = 0;
  let strokeAge = 2.0;
  let strokeAmp = 0.0;
  let strokeCooldown = 0;
  let lastBeatTime = -1;
  let beatPeriod = 0.50;
  let ambientTimer = 0;

  // Song story state
  let builtTension = 0;
  let dropPrev = 0;
  let dropBurst = 0;
  let dropAge = 99;
  let chapSmooth = 0;
  let kickDir = 1;

  const writeSlot = (slot: number) => {
    const r0 = slot * 4;
    const r1 = (HIST_LEN + slot) * 4;
    const r2 = (HIST_LEN * 2 + slot) * 4;
    histBuf[r0] = px; histBuf[r0 + 1] = py; histBuf[r0 + 2] = pz; histBuf[r0 + 3] = histSq;
    histBuf[r1] = tiltX; histBuf[r1 + 1] = tiltZ; histBuf[r1 + 2] = yaw; histBuf[r1 + 3] = scale;
    histBuf[r2] = histVx; histBuf[r2 + 1] = histVy; histBuf[r2 + 2] = histVz; histBuf[r2 + 3] = histCu;
  };

  const speciesW = (ch: number): [number, number, number, number] => {
    const m = ((ch % 4) + 4) % 4;
    const w = [0, 1, 2, 3].map(k => {
      const d = Math.min(Math.abs(m - k), 4 - Math.abs(m - k));
      const v = Math.max(0, 1 - d);
      return v * v * (3 - 2 * v);
    });
    const sum = Math.max(1e-4, w[0] + w[1] + w[2] + w[3]);
    return [w[0] / sum, w[1] / sum, w[2] / sum, w[3] / sum];
  };

  return {
    draw() {
      const dt = Math.min(0.05, Math.max(0, frame.dt));
      const { time, travel, kick, bass, tension, drop, rest, width, height } = frame;
      const hitLow = frame.hits.low;
      const hitHigh = frame.hits.high;
      const portrait = width < height ? 1 : 0;
      const aspect = width / Math.max(1, height);

      if (dt > 0) {
        // Smooth chapter blending (wraps 0..4)
        const chTarget = ((frame.chapters % 4) + 4) % 4;
        let chDiff = chTarget - chapSmooth;
        if (chDiff > 2) chDiff -= 4;
        if (chDiff < -2) chDiff += 4;
        chapSmooth = (chapSmooth + chDiff * (1 - Math.exp(-dt / 1.4)) + 4) % 4;

        // Track sustained build-up tension so the drop reliably breaks open.
        builtTension = Math.max(builtTension * Math.exp(-dt / 4.2), tension);
        const dropEdge = Math.max(0, drop - dropPrev);
        dropPrev = drop;
        if (dropEdge > 0.35 && builtTension > 0.12) {
          dropBurst = 1.0;
          dropAge = 0;
          builtTension = 0;
          // Explosive opening stroke!
          strokeAge = 0.24; // jump straight into huge opening flare
          strokeAmp = 1.15;
          // Propel upward & slightly closer toward the viewer as it opens.
          vy += 1.05;
          vz += 1.15;
        }
        dropBurst *= Math.exp(-dt / 2.2);
        dropAge += dt;

        // Detect strong kick / low-hit triggers for unmistakable swimming strokes.
        strokeCooldown = Math.max(0, strokeCooldown - dt);
        const kickRise = Math.max(0, kick - kickPrev);
        const hitRise = Math.max(0, hitLow - hitLowPrev);
        kickPrev = kick;
        hitLowPrev = hitLow;

        const strongBeat = (kick > 0.32 && kickRise > 0.08) || (hitLow > 0.72 && hitRise > 0.24 && bass > 0.36);
        const allowBeat = tension < 0.72 || drop > 0.25;
        if (strongBeat && strokeCooldown <= 0 && allowBeat) {
          if (lastBeatTime > 0) {
            const gap = time - lastBeatTime;
            if (gap > 0.28 && gap < 1.35) {
              beatPeriod += (gap - beatPeriod) * 0.35;
            }
          }
          lastBeatTime = time;
          strokeAge = 0;
          strokeAmp = Math.min(1.0, 0.84 + kick * 0.18);
          strokeCooldown = 0.26;
          kickSnap = 1.0;
          kickDir = Math.sin(time * 2.13 + frame.beats * 1.618) >= 0 ? 1 : -1;

          // Strong continuous velocity thrust calibrated for a bold upward leap on every kick!
          const cx = Math.cos(tiltX), sx = Math.sin(tiltX);
          const cz = Math.cos(tiltZ), sz = Math.sin(tiltZ);
          const upX = -sz * cx;
          const upY = cz * cx;
          const upZ = sx;
          const thrust = 11.4 * strokeAmp * (1 - tension * 0.65);
          vx += upX * thrust * 0.85 + kickDir * 2.1 * strokeAmp;
          vy += upY * thrust + 0.78 * strokeAmp;
          vz += upZ * thrust * 0.55 + (drop > 0.2 ? 0.80 : 0);
        } else {
          // Calm, slow ambient swimming stroke during quiet/opening bars (no kicks!).
          ambientTimer += dt * (0.26 + bass * 0.42 + rest * 0.18);
          if (ambientTimer > 3.8 && strokeCooldown <= 0 && tension < 0.35) {
            ambientTimer = 0;
            strokeAge = 0;
            strokeAmp = 0.34 + bass * 0.18;
            strokeCooldown = 1.6;
            const cx = Math.cos(tiltX), sx = Math.sin(tiltX);
            const cz = Math.cos(tiltZ), sz = Math.sin(tiltZ);
            const thrust = 0.95 * strokeAmp;
            vx += -sz * cx * thrust;
            vy += cz * cx * thrust + 0.15;
            vz += sx * thrust * 0.3;
          }
        }

        // Sharp snappy contraction pulse that peaks ON the beat and clears BEFORE the quiet recovery window!
        kickSnap *= Math.exp(-dt / 0.042);
        strokeAge += dt;

        // Tempo-aware jellyfish stroke cycle:
        //   0.00..0.050 s: EXPLOSIVE snap shut (+0.95 -> 40-44% narrower rim, tall dome, inward curl!)
        //   0.050..0.14 s: tight streamlined jet hold while rocketing upward
        //   0.14..0.52 s: calm, dreamy, unhurried opening back down to -0.32 wide overshoot flare!
        const snapEnd = 0.050;
        const holdEnd = 0.14;
        const openEnd = Math.min(1.02, Math.max(0.46, beatPeriod * 1.06));
        const settleEnd = openEnd + 0.55;
        let targetSqueeze = 0;
        let targetCurl = 0;
        if (strokeAge < snapEnd) {
          const p = strokeAge / snapEnd;
          const fast = Math.pow(p, 0.45);
          targetSqueeze = (-0.30 + fast * 1.25) * strokeAmp;
          targetCurl = (-0.34 + fast * 1.24) * strokeAmp;
        } else if (strokeAge < holdEnd) {
          targetSqueeze = 0.94 * strokeAmp;
          targetCurl = 0.88 * strokeAmp;
        } else if (strokeAge < openEnd) {
          const p = (strokeAge - holdEnd) / (openEnd - holdEnd);
          targetSqueeze = (0.94 - p * 1.24) * strokeAmp;
          targetCurl = (0.88 - p * 1.24) * strokeAmp;
        } else if (strokeAge < settleEnd) {
          const p = (strokeAge - openEnd) / (settleEnd - openEnd);
          const e = p * p * (3 - 2 * p);
          targetSqueeze = -0.30 * (1 - e) * strokeAmp;
          targetCurl = -0.36 * (1 - e) * strokeAmp;
        }

        // During tension build-up: bell clamps shut early & trembles, holding its breath!
        const tenseClamp = 0.84 + 0.05 * Math.sin(time * 2.9);
        const tenseMix = smoothstep(0.06, 0.50, tension) * (1 - smoothstep(0.05, 0.35, drop));
        targetSqueeze = targetSqueeze * (1 - tenseMix) + tenseClamp * tenseMix;
        targetCurl = targetCurl * (1 - tenseMix) + 0.84 * tenseMix;

        // Explosive wide flare on the drop!
        if (dropBurst > 0.05) {
          const flare = Math.sin(Math.min(1, dropAge / 0.14) * Math.PI * 0.5) * dropBurst;
          targetSqueeze -= flare * 0.52;
          targetCurl -= flare * 0.58;
        }

        // Explosive contraction attack right ON the kick, calmer smooth recovery between kicks!
        const sqRate = targetSqueeze > squeeze ? 80 : 7.8;
        squeeze = Math.max(-0.42, Math.min(0.95, squeeze + (targetSqueeze - squeeze) * (1 - Math.exp(-dt * sqRate))));
        curl = Math.max(-0.52, Math.min(0.92, curl + (targetCurl - curl) * (1 - Math.exp(-dt * (targetCurl > curl ? 58 : 8.0)))));
        strokePhase += dt * (1.0 + Math.max(0, squeeze) * 3.8 + kickSnap * 9.5 + dropBurst * 2.0) * (1 - tension * 0.65);

        const sp = speciesW(chapSmooth);

        // Non-repeating 3D wandering drift across the frame (centered cleanly with dark margins all around!).
        const safeX = portrait ? 0.40 : Math.min(1.25, aspect * 0.70);
        const aimX = (Math.sin(travel * 0.28 + 0.6) * 0.64 + Math.sin(time * 0.097 + 2.1) * 0.34) * safeX + rest * 0.20;
        const aimY = 0.20 + Math.cos(travel * 0.20 + 0.9) * 0.20 + sp[1] * -0.14 + rest * 0.12 - tension * 0.14;
        const aimZ = -0.16 + Math.sin(travel * 0.15 + 1.4) * 0.46 + sp[1] * 0.26 + dropBurst * 0.72 - tension * 0.34;

        // Balanced sink + spring + viscous drag: big snappy leap with ZERO ceiling clamping!
        const drag = 10.2 + tension * 2.0;
        const gravity = 18.0 + tension * 0.35;
        vx += ((aimX - px) * 2.8 - vx * drag) * dt;
        vy += ((aimY - py) * 5.8 - gravity - vy * drag) * dt;
        vz += ((aimZ - pz) * 2.4 - vz * drag) * dt;
        px += vx * dt;
        py += vy * dt;
        pz += vz * dt;

        // Soft containment so the whole jellyfish stays framed in wide AND tall screens.
        const limX = portrait ? 0.46 : 1.35;
        if (Math.abs(px) > limX) { px = Math.sign(px) * limX; vx *= -0.3; }
        py = Math.max(-0.34, Math.min(0.76, py));
        pz = Math.max(-1.15, Math.min(0.95, pz));

        // Low-pass filter velocity & squeeze going INTO the history texture so tentacles flow like smooth silk!
        const hSmooth = 1 - Math.exp(-dt * 4.8);
        histVx += (vx - histVx) * hSmooth;
        histVy += (vy - histVy) * hSmooth;
        histVz += (vz - histVz) * hSmooth;
        const hsSmooth = 1 - Math.exp(-dt * 8.5);
        histSq += (squeeze - histSq) * hsSmooth;
        histCu += (curl - histCu) * hsSmooth;

        // Dramatic lean & tilt driven by velocity, wandering turn, chapter angle, and drop dive!
        const chTiltX = sp[0] * -0.32 + sp[1] * -1.14 + sp[2] * -0.18 + sp[3] * -0.44;
        const aimTiltX = chTiltX + Math.sin(travel * 0.18 + 0.5) * 0.18 - dropBurst * 0.58 + tension * 0.18 - vy * 0.08;
        const aimTiltZ = -vx * 0.24 + Math.sin(travel * 0.23 + 2.0) * 0.32 + tension * Math.sin(time * 23.) * 0.035;
        const aimYaw = travel * 0.20 + Math.sin(time * 0.083) * 0.58 + Math.sin(time * 0.161 + 1.1) * 0.28;

        tiltX += (aimTiltX - tiltX) * (1 - Math.exp(-dt * 2.8));
        tiltZ += (aimTiltZ - tiltZ) * (1 - Math.exp(-dt * 3.6));
        yaw += (aimYaw - yaw) * (1 - Math.exp(-dt * 2.0));

        // Heroic Planet-scale presence while keeping rich dark space all around wide AND tall screens!
        const baseScale = (portrait ? 0.75 : 1.06) * (1.0 + sp[1] * 0.08 - sp[2] * 0.04);
        const aimScale = baseScale * (1.0 - tension * 0.12 + dropBurst * 0.16);
        scale += (aimScale - scale) * (1 - Math.exp(-dt * 2.4));

        // Update motion history ring buffer at steady 30 Hz.
        if (!histInit) {
          for (let k = 0; k < HIST_LEN; k++) writeSlot(k);
          gl.bindTexture(gl.TEXTURE_2D, histTex);
          gl.texSubImage2D(gl.TEXTURE_2D, 0, 0, 0, HIST_LEN, 3, gl.RGBA, gl.FLOAT, histBuf);
          histInit = true;
        } else {
          histAcc += dt;
          while (histAcc >= HIST_SAMPLE_DT) {
            histAcc -= HIST_SAMPLE_DT;
            histHead = (histHead + 1) % HIST_LEN;
            writeSlot(histHead);
          }
          gl.bindTexture(gl.TEXTURE_2D, histTex);
          gl.texSubImage2D(gl.TEXTURE_2D, 0, 0, 0, HIST_LEN, 3, gl.RGBA, gl.FLOAT, histBuf);
        }
      } else if (!histInit) {
        for (let k = 0; k < HIST_LEN; k++) writeSlot(k);
        gl.bindTexture(gl.TEXTURE_2D, histTex);
        gl.texSubImage2D(gl.TEXTURE_2D, 0, 0, 0, HIST_LEN, 3, gl.RGBA, gl.FLOAT, histBuf);
        histInit = true;
      }

      const tremble = Math.min(1, tension * (0.45 + 0.55 * hitHigh));
      const sp = speciesW(chapSmooth);
      const focusZ = pz + 0.35 + dropBurst * 0.45;
      const histFrac = histAcc / HIST_SAMPLE_DT;

      const applyUniforms = (s: ReturnType<ReturnType<Kit['make']>['use']>) => {
        s.uHistTex(histTex, 0);
        s.uHistHead(histHead);
        s.uHistFrac(histFrac);
        s.uPos([px, py, pz]);
        s.uVel([vx, vy, vz]);
        s.uRot([tiltX, tiltZ, yaw]);
        s.uScale(scale);
        s.uSqueeze(squeeze);
        s.uCurl(curl);
        s.uStrokePhase(strokePhase);
        s.uTremble(tremble);
        s.uDropBurst(dropBurst);
        s.uDropAge(dropAge);
        s.uKickSnap(kickSnap);
        s.uChapW(sp);
        s.uFocusZ(focusZ);
        s.uAspect(aspect);
        s.uPortrait(portrait);
      };

      add();
      gl.bindVertexArray(empty);
      applyUniforms(ribbons.use());
      gl.drawArraysInstanced(gl.TRIANGLE_STRIP, 0, RIBBON_SEGS * 2, TOTAL_RIBBONS);
      applyUniforms(points.use());
      gl.drawArrays(gl.POINTS, 0, TOTAL_POINTS);
    },
    dispose() {
      points.dispose();
      ribbons.dispose();
      gl.deleteTexture(histTex);
      gl.deleteVertexArray(empty);
    },
  };
}
