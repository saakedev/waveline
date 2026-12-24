#version 300 es
precision highp float;

//: common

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

// Smoothly sample where the jellyfish actually was (and how shut its rim was) `age` seconds ago.
BodyState sampleHist(float age) {
  BodyState live;
  live.pos = uPos;
  live.vel = uVel;
  live.rot = uRot;
  live.scale = uScale;
  live.squeeze = uSqueeze;
  live.curl = uCurl;

  float headAge = uHistFrac * 0.033333;
  if (age <= headAge) {
    BodyState h = fetchHistSlot(int(uHistHead));
    float t = headAge > 1e-5 ? clamp(age / headAge, 0., 1.) : 0.;
    return mixState(live, h, t);
  }
  float samplesAgo = clamp((age - headAge) / 0.033333, 0., 126.0);
  float f = floor(samplesAgo);
  float frac = samplesAgo - f;
  int i0 = int(mod(uHistHead - f + 512.0, 128.0));
  int i1 = int(mod(uHistHead - f - 1. + 512.0, 128.0));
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

  // Root right NOW on the live rim vs where this rim point was `physLag` seconds ago.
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

  if (id < 34000) {
    // --- OUTER EXUMBRELLA: crisp translucent jelly dome with sculptural ribs & species patterns ---
    float fi = float(id);
    float v = (fi + .5) / 34000.;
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

  } else if (id < 44000) {
    // --- INNER SUBUMBRELLA: ghostly concave radial canals (shines gloriously from below in Ch 1!) ---
    float fi = float(id - 34000);
    float v = (fi + .5) / 10000.;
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

  } else if (id < 55000) {
    // --- INNER ORGANS: beating clover gonads + delicate billowing stomach veil ---
    float fi = float(id - 44000);
    float fNorm = fi / 11000.;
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

  } else if (id < 69000) {
    // --- CURLING LACY VELUM MARGIN: folds inward sharply on kick & flares wide on recovery ---
    float fi = float(id - 55000);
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

  } else if (id < 95000) {
    // --- PEARL NEMATOCYST BEADS & FAST RACING PITCH SPARKS along individual curling tentacles ---
    uint tPick = uint(floor(seed1 * 128.));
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

  } else if (id < 101000) {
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
    float fi = float(id - 101000);
    float count = 8.;
    float groupSize = 12000. / count;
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
