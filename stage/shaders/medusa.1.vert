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

out float across; out vec3 tone;

vec3 ribbonPos(int inst, float s, out float band, out vec2 h, out float spark, out float strokeWave, out float camFade, out float baseWidth, out float brightness) {
  if (inst < 128) {
    vec3 p = tentacleWorld(uint(inst), s, band, h, spark, strokeWave, camFade);
    float seedW = uhash(uint(inst) * 1664525u + 71u);
    // Distinct thickness hierarchy: inner mid-ring tentacles thicker, outer long wisps razor-fine!
    baseWidth = mix(1.58, .48, band) * (.66 + .64 * seedW) * (1. - s * .46);
    // Crisp dark water contrast: delicate silky translucent body + blazing sparks + bold stroke flare!
    float ends = smoothstep(0., .045, s) * smoothstep(1., .64, s);
    brightness = (.0065 + h.x * h.x * .012 + spark * .82 + strokeWave * .16 + uKickSnap * smoothstep(0., .85, s) * (1. - s * .60) * 6.5 + rest * .014) * ends * mix(1., .26, tension);
    return p;

  } else if (inst < 168) {
    // 4 unmistakable, wide, frilly, spiralling silk oral-arm curtains lagging behind the bell's real history!
    int k = inst - 128;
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
    int r = inst - (168);
    float phi = float(r) / 24. * 6.283185;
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
  float s = float(gl_VertexID / 2) / 83.0;
  float side = float(gl_VertexID % 2) * 2. - 1.;

  float band, spark, strokeWave, camFade, baseWidth, brightness;
  vec2 h;
  vec3 p = ribbonPos(inst, s, band, h, spark, strokeWave, camFade, baseWidth, brightness);

  float uA, uB, uC, uD, uE, uF;
  vec2 uH;
  vec3 q = ribbonPos(inst, min(1., s + 1. / 83.0), uA, uH, uB, uC, uD, uE, uF);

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
}
