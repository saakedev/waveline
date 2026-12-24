#version 300 es
precision highp float;
in vec2 uv;
out vec4 color;

//: common

const vec3 WORLD_B = vec3(1.85, 1.35, 1.55);
const vec3 GRID_DIM = vec3(32., 32., 16.);

vec2 voxelToUV(vec3 g) {
  g = clamp(g, vec3(0.), GRID_DIM - 1.);
  float z = floor(g.z);
  float tx = mod(z, 4.);
  float ty = floor(z / 4.);
  return vec2(tx * 32. + g.x + .5, ty * 32. + g.y + .5) / 128.;
}

vec4 fetchVoxel(sampler2D grid, ivec3 c) {
  c = clamp(c, ivec3(0), ivec3(31, 31, 15));
  int tx = c.z % 4;
  int ty = c.z / 4;
  return texelFetch(grid, ivec2(tx * 32 + c.x, ty * 32 + c.y), 0);
}

// Smooth trilinear sample of live 3D flock grid: rgb = weighted velocity sum, a = density count.
vec4 sampleGrid(sampler2D grid, vec3 p) {
  vec3 u = (p / WORLD_B * .5 + .5) * (GRID_DIM - 1.);
  u = clamp(u, vec3(0.), GRID_DIM - 1.001);
  ivec3 i0 = ivec3(floor(u));
  vec3 f = fract(u);
  ivec3 i1 = min(i0 + 1, ivec3(31, 31, 15));
  vec4 c000 = fetchVoxel(grid, ivec3(i0.x, i0.y, i0.z));
  vec4 c100 = fetchVoxel(grid, ivec3(i1.x, i0.y, i0.z));
  vec4 c010 = fetchVoxel(grid, ivec3(i0.x, i1.y, i0.z));
  vec4 c110 = fetchVoxel(grid, ivec3(i1.x, i1.y, i0.z));
  vec4 c001 = fetchVoxel(grid, ivec3(i0.x, i0.y, i1.z));
  vec4 c101 = fetchVoxel(grid, ivec3(i1.x, i0.y, i1.z));
  vec4 c011 = fetchVoxel(grid, ivec3(i0.x, i1.y, i1.z));
  vec4 c111 = fetchVoxel(grid, ivec3(i1.x, i1.y, i1.z));
  vec4 x00 = mix(c000, c100, f.x);
  vec4 x10 = mix(c010, c110, f.x);
  vec4 x01 = mix(c001, c101, f.x);
  vec4 x11 = mix(c011, c111, f.x);
  return mix(mix(x00, x10, f.y), mix(x01, x11, f.y), f.z);
}

vec3 sampleGrad(sampler2D grid, vec3 p) {
  float e = .16;
  float dx = sampleGrid(grid, p + vec3(e, 0., 0.)).a - sampleGrid(grid, p - vec3(e, 0., 0.)).a;
  float dy = sampleGrid(grid, p + vec3(0., e, 0.)).a - sampleGrid(grid, p - vec3(0., e, 0.)).a;
  float dz = sampleGrid(grid, p + vec3(0., 0., e)).a - sampleGrid(grid, p - vec3(0., 0., e)).a;
  return vec3(dx, dy, dz);
}

// Exact integer hash (uniform across all 131,072 birds — never loses precision like sin(id)).
uint uhash(uint x) {
  x ^= x >> 16u;
  x *= 0x7feb352du;
  x ^= x >> 15u;
  x *= 0x846ca68bu;
  x ^= x >> 16u;
  return x;
}

vec3 birdRand(uint id, uint salt) {
  uint s = id ^ (salt * 1664525u + 1013904223u);
  return vec3(
    float(uhash(s)) / 4294967296.,
    float(uhash(s * 3u + 17u)) / 4294967296.,
    float(uhash(s * 7u + 31u)) / 4294967296.
  );
}

// Fast 3D hash for smooth value noise.
float hash31(vec3 p) {
  p = fract(p * vec3(.1031, .1030, .0973));
  p += dot(p, p.yxz + 33.33);
  return fract((p.x + p.y) * p.z);
}

float snoise3(vec3 p) {
  vec3 i = floor(p);
  vec3 f = fract(p);
  f = f * f * (3. - 2. * f);
  return mix(
    mix(mix(hash31(i + vec3(0,0,0)), hash31(i + vec3(1,0,0)), f.x),
        mix(hash31(i + vec3(0,1,0)), hash31(i + vec3(1,1,0)), f.x), f.y),
    mix(mix(hash31(i + vec3(0,0,1)), hash31(i + vec3(1,0,1)), f.x),
        mix(hash31(i + vec3(0,1,1)), hash31(i + vec3(1,1,1)), f.x), f.y),
    f.z
  );
}

// Divergence-free swirling curl-like flow field for starling ribbons.
vec3 curlField(vec3 p, float t) {
  float e = .20;
  vec3 q = p * 1.1 + vec3(t * .16, -t * .10, t * .08);
  float n1 = snoise3(q + vec3(0., e, 0.)) - snoise3(q - vec3(0., e, 0.));
  float n2 = snoise3(q + vec3(0., 0., e)) - snoise3(q - vec3(0., 0., e));
  float n3 = snoise3(q + vec3(e, 0., 0.)) - snoise3(q - vec3(e, 0., 0.));
  float m1 = snoise3(q.yzx + 17.3 + vec3(0., e, 0.)) - snoise3(q.yzx + 17.3 - vec3(0., e, 0.));
  float m2 = snoise3(q.zxy + 31.7 + vec3(e, 0., 0.)) - snoise3(q.zxy + 31.7 - vec3(e, 0., 0.));
  return vec3(n1 - n2, n2 - n3 + m1 * .6, n3 - n1 + m2 * .6) / (2. * e);
}

uniform sampler2D posTex, velTex, gridTex;
uniform float dt, formAmt, formIdx, jaw, burstPulse, dropKick, kickPulse;
uniform vec2 kickDir;

// Smooth cyclic weights for the 4 flight chapters.
vec4 chapWeights(float ch) {
  float c = mod(ch, 4.);
  vec4 w = vec4(
    max(0., 1. - min(c, 4. - c)),
    max(0., 1. - abs(c - 1.)),
    max(0., 1. - abs(c - 2.)),
    max(0., 1. - abs(c - 3.))
  );
  w = w * w * (3. - 2. * w);
  return w / max(.001, w.x + w.y + w.z + w.w);
}

// ---------- The haunting shapes the flock almost becomes ----------
// Returns target position on surface and a desired tangent flow vector.
void shapeEye(vec3 r, float t, out vec3 target, out vec3 flow) {
  vec2 gaze = vec2(sin(t * .41) * .12 + (centre - .35) * .16, cos(t * .29) * .06);
  float open = clamp(.68 + level * .28 + kick * .18, .48, 1.05);
  float role = r.x;
  vec3 p = vec3(0.);
  vec3 f = vec3(0.);

  if (role < .40) {
    // Almond upper & lower eyelids + outer corner wisps.
    float side = r.y < .5 ? 1. : -1.; // upper / lower lid
    float u = fract(r.y * 2.) * 2. - 1.; // -1..1 corner to corner
    float arch = pow(max(0., 1. - u * u), .72) * .46 * open;
    float thick = (.035 + .075 * (1. - u * u)) * (side > 0. ? 1.25 : .85);
    float x = u * 1.12;
    float y = side * arch + (r.z - .5) * thick + (side > 0. ? .03 * (1. - u * u) : 0.);
    // Upper brow ridge hovering slightly above for instant recognition.
    if (r.z > .86 && side > 0.) {
      y += .22 + .06 * (1. - u * u);
      x *= 1.06;
    }
    float z = .18 * (1. - u * u) - .28 * u * u;
    p = vec3(x, y, z);
    f = vec3(side * .8, -side * u * .5, .1);
  } else if (role < .78) {
    // Dense swirling fibrous iris surrounding a pitch-black staring pupil.
    float a = r.y * 6.2831853 + t * .32;
    float pupilR = .15 + .05 * (1. - level) - .025 * kick;
    float irisR = .40;
    float rad = mix(pupilR, irisR, pow(r.z, .72));
    // Subtle radial striations so iris catches light like muscle fibres.
    float spoke = sin(a * 28. + t * .4) * .014;
    rad += spoke;
    vec2 xy = vec2(cos(a) * rad, sin(a) * rad) + gaze;
    // Slight concave curve around the eyeball sphere.
    float z = .16 + sqrt(max(0., .25 - dot(xy - gaze, xy - gaze))) * .35;
    p = vec3(xy, z);
    f = vec3(-sin(a), cos(a), 0.) * 1.15;
  } else if (role < .84) {
    // Wet upper-left specular glint perched near pupil rim.
    float a = r.y * 6.2831853;
    float rad = sqrt(r.z) * .065;
    p = vec3(gaze + vec2(-.13, .13) + vec2(cos(a), sin(a)) * rad, .38);
    f = vec3(-sin(a), cos(a), 0.) * .5;
  } else {
    // Sweeping dark lashes / outer sclera arc dissolving into murmuration.
    float u = r.y * 2. - 1.;
    float a = u * 2.7;
    float rad = .54 + r.z * .52;
    p = vec3(cos(a) * rad * 1.65, sin(a) * rad * .58, -r.z * .55);
    f = vec3(-sin(a) * 1.2, cos(a) * .5, -.2);
  }
  target = p * .92;
  flow = normalize(f + vec3(.001));
}

void shapeHand(vec3 r, float t, out vec3 target, out vec3 flow) {
  float reach = .12 * sin(t * .5) + drop * .18;
  float splay = .92 + kick * .28 + level * .12 - tension * .32;
  float curl = .22 + tension * .45 - kick * .16;
  float role = r.x;
  vec3 p = vec3(0.);
  vec3 f = vec3(0., 1., 0.);

  if (role < .34) {
    // Wrist & forearm sweeping out of the lower darkness.
    float v = r.y; // 0 bottom .. 1 wrist
    float a = r.z * 6.2831853;
    float w = mix(.22, .165, v);
    p = vec3(cos(a) * w * 1.15 - .08 * (1. - v), -1.02 + v * .58, sin(a) * w * .72 - .38 * (1. - v));
    f = vec3(.08, 1.0, .25);
  } else if (role < .58) {
    // Broad sculpted palm tilting forward toward viewer.
    float u = (r.y - .5) * 2.; // width
    float v = r.z; // 0 heel .. 1 knuckles
    float w = mix(.22, .30, v);
    float arch = .08 * (1. - u * u) - .05 * v;
    p = vec3(u * w, -.44 + v * .44, arch + (hash1(r.x * 91.) - .5) * .06 + v * .12);
    f = vec3(u * .2, .9, .3);
  } else {
    // 5 articulated fingers: thumb (0), index (1), middle (2), ring (3), pinky (4).
    float fi = floor(r.y * 5.);
    float s = fract(r.y * 5.); // 0 knuckle .. 1 fingertip
    float a = r.z * 6.2831853;
    float baseX = -.30;
    float baseY = -.28;
    float angle = -.72 * splay;
    float len = .42;
    float rad = .052;
    float band = .08;
    if (fi < .5) { // Thumb
      baseX = -.27; baseY = -.26; angle = -.82 * splay; len = .36; rad = .056; band = .08;
    } else if (fi < 1.5) { // Index
      baseX = -.20; baseY = -.02; angle = -.24 * splay; len = .58; rad = .046; band = .28;
    } else if (fi < 2.5) { // Middle
      baseX = -.04; baseY = .02; angle = -.03 * splay; len = .66; rad = .048; band = .48;
    } else if (fi < 3.5) { // Ring
      baseX = .11; baseY = -.01; angle = .17 * splay; len = .60; rad = .045; band = .68;
    } else { // Pinky
      baseX = .24; baseY = -.08; angle = .38 * splay; len = .46; rad = .038; band = .88;
    }
    float waveF = heard(band, .06).y * .16;
    float bend = s * s * (curl + .25 * sin(t * .7 + fi) - waveF);
    float rTube = rad * mix(1.05, .52, s);
    float d = s * len;
    vec3 spine = vec3(
      baseX + sin(angle) * d,
      baseY + cos(angle) * d - bend * .18,
      .12 + d * .42 + bend * .36 + reach
    );
    p = spine + vec3(cos(a) * rTube, sin(a) * rTube * .35, sin(a) * rTube);
    f = vec3(sin(angle), cos(angle), .55);
  }
  // Slight organic wrist tilt so the reaching hand feels uncanny and alive.
  p.xz = turn(.26 * sin(t * .23) - .18) * p.xz;
  p.xy = turn(-.12 + .08 * sin(t * .17)) * p.xy;
  p.y -= .06;
  target = p;
  flow = normalize(f);
}

// A spider, walking at whoever is watching. Its legs reach past the edges of the picture.
void shapeSpider(vec3 r, float t, out vec3 target, out vec3 flow) {
  float role = r.x, a = r.z * 6.2831853, walk = time * 3.4 + t * .8;
  vec3 p, f = vec3(0., 1., 0.);
  float heave = .025 * sin(walk * 2.);
  if (role < .66) {
    // Eight legs, two bones each. Every other one is in the air.
    float leg = floor(r.y * 8.), s = fract(r.y * 8.), side = leg < 4. ? -1. : 1., i = mod(leg, 4.);
    float step_ = walk + mod(i + (side > 0. ? 1. : 0.), 2.) * 3.14159;
    float lift = max(0., sin(step_)), swing = cos(step_) * .2;
    vec3 hip = vec3(side * .13, .02 + heave, .2 - .11 * i);
    vec3 knee = vec3(side * (.34 + .19 * i), .5 + .1 * i - .07 * i * i + lift * .12, .6 - .42 * i + swing * .5);
    vec3 foot = vec3(side * (.62 + .36 * i), -.74 + .2 * i + lift * .34, 1.0 - .62 * i + swing);
    float bend = .46, u = s < bend ? s / bend : (s - bend) / (1. - bend);
    vec3 from = s < bend ? hip : knee, to = s < bend ? knee : foot;
    p = mix(from, to, u);
    vec3 along = normalize(to - from), out_ = normalize(cross(along, vec3(0., .3, 1.))), up = cross(out_, along);
    float thick = s < bend ? mix(.058, .042, u) : mix(.042, .007, u);
    // Bristles.
    if (fract(r.x * 531.) > .84) thick += .06 * fract(r.x * 97.);
    p += (out_ * cos(a) + up * sin(a)) * thick;
    f = along;
  } else if (role < .8) {
    // The abdomen, high behind it.
    float v = r.y * 2. - 1., w = sqrt(max(0., 1. - v * v));
    p = vec3(cos(a) * w * .36, .3 + v * .3 + heave, -.5 + sin(a) * w * .4);
    f = vec3(-sin(a), 0., cos(a));
  } else if (role < .91) {
    float v = r.y * 2. - 1., w = sqrt(max(0., 1. - v * v));
    p = vec3(cos(a) * w * .19, .05 + v * .14 + heave, .16 + sin(a) * w * .22);
    f = vec3(-sin(a), 0., cos(a));
  } else if (role < .95) {
    // Fangs that work against each other.
    float side = r.y < .5 ? -1. : 1., s = fract(r.y * 2.), part = .3 + .3 * sin(time * 7.) * (.3 + kick) + drop * .4;
    p = vec3(side * (.06 + s * .05 * part - s * s * .05), -.05 - s * .25 + heave, .37 + s * .06) + vec3(cos(a), 0., sin(a)) * mix(.034, .004, s);
  } else {
    // And eight eyes, where the birds crowd together until they burn.
    float eye_ = floor(r.y * 8.), side = eye_ < 4. ? -1. : 1., i = mod(eye_, 4.);
    vec2 at = i < 1. ? vec2(.045, .09) : i < 2. ? vec2(.115, .11) : i < 3. ? vec2(.075, .155) : vec2(.15, .15);
    float big = i < 1. ? .03 : .019;
    p = vec3(side * at.x, at.y + heave, .385 - at.x * .5) + (vec3(fract(r.y * 8.), r.z, fract(r.z * 37.)) - .5) * big;
  }
  // Seen a little from above, so that every leg can be counted.
  p.yz = turn(.2) * p.yz;
  p.xz = turn(.2 * sin(t * .23)) * p.xz;
  target = p + vec3(0., -.05, .1 + .3 * sin(time * .24));
  flow = f;
}

void getShape(float idx, vec3 r, float t, out vec3 target, out vec3 flow) {
  float k = mod(idx, 3.);
  if (k < .5) { shapeEye(r, t, target, flow); target *= 1.3; }
  else if (k < 1.5) shapeSpider(r, t, target, flow);
  else { shapeHand(r, t, target, flow); target = target * 1.6 + vec3(0., .14, .1); }
}

void main() {
  ivec2 px = ivec2(gl_FragCoord.xy);
  uint id = uint(px.y * 512 + px.x);
  vec3 pos = texelFetch(posTex, px, 0).rgb;
  vec4 velData = texelFetch(velTex, px, 0);
  vec3 vel = velData.rgb;
  float prevTurn = velData.a;

  // Exact uniform per-bird identities (never collapses into sin() stripes!).
  vec3 rid = birdRand(id, 1u);
  vec3 rid2 = birdRand(id, 2u);
  float band = fract(rid.x * .84 + rid2.y * .16);
  // Slowly cycle role index so birds stream continuously across shapes instead of parking.
  uint roleSlot = id + uint(floor(travel * .12)) * 2654435761u;
  vec3 shapeR = birdRand(roleSlot, 3u);

  vec4 cw = chapWeights(chapter);
  float t = travel;
  vec2 h = heard(band, clamp(length(pos.xy) * .16, 0., 1.2));
  float played = h.y;

  // --- Real live 3D flock grid feedback: density, skin gradient, neighbor mean velocity ---
  vec4 cell = sampleGrid(gridTex, pos);
  vec3 grad = sampleGrad(gridTex, pos);
  float rho = cell.a;
  vec3 meanV = rho > .015 ? (cell.rgb / rho) : vel;
  float gradLen = length(grad);
  vec3 inward = gradLen > .001 ? grad / gradLen : -normalize(pos + vec3(.001));

  // Target cruising speed rises with song energy and settles calmly at rest.
  float speedAim = mix(.62, 1.55, clamp(energy * .85 + played * .35, 0., 1.));
  speedAim = mix(speedAim, 2.35, cw.z * .8);
  speedAim = mix(speedAim, 1.75, tension * .7);
  speedAim *= (1. - rest * .4);

  vec3 acc = vec3(0.);

  // --- Chapter-specific murmuration steering ---
  // Ch0: Real folded starling murmuration mantle — stretches into a thread, swells into sweeping wings,
  // folds over itself in Z, occasionally pinches/splits and heals back into one body.
  float ribS = (rid.x * 2. - 1.) * (1.05 + .22 * sin(t * .31));
  float split = smoothstep(.65, .95, sin(t * .37 + .8)) * .22;
  float sSign = ribS >= 0. ? 1. : -1.;
  float foldPhase = ribS * 1.85 + t * .52;
  vec3 spine0 = vec3(
    ribS * 1.18 + sin(foldPhase * .6 + t * .21) * .18,
    sin(foldPhase) * .36 + cos(t * .29 + ribS * .9) * .12 + sSign * split * sin(t * .4),
    cos(foldPhase * .85 - t * .33) * .48
  );
  float wingW = (.12 + .34 * pow(abs(sin(ribS * 1.7 + t * .27)), .72)) * (1. - .35 * smoothstep(.5, 1.0, abs(ribS)));
  float sheetAng = rid2.x * 6.2831853;
  // Slightly flatten sheet thickness along normal so it reads as a twisted folded silk ribbon!
  vec3 ribbonOff = vec3((rid2.y - .5) * wingW * .35, (rid.y - .5) * wingW * 1.65, (rid.z - .5) * wingW * .55);
  ribbonOff.yz = turn(sin(foldPhase * .7) * 1.1) * ribbonOff.yz;
  vec3 aim0 = spine0 + ribbonOff + vec3(rest * .22, rest * .16, 0.);
  vec3 tang0 = normalize(vec3(1.18, cos(foldPhase) * .68, -sin(foldPhase * .85) * .48));
  vec3 f0 = (aim0 - pos) * 2.55 + tang0 * .85 + curlField(pos * 1.15, t * .65) * .95;

  // Ch1: Hunting spiral — towering tilted 3D vortex with hollow eye.
  vec3 p1 = pos;
  p1.yz = turn(.32) * p1.yz;
  float r1 = length(p1.xz) + .001;
  float funnelR = .58 + .22 * sin(p1.y * 2.4 + t * .5) + .16 * p1.y * p1.y;
  vec3 tan1 = vec3(-p1.z / r1, .28 * sin(r1 * 4. - t * 1.1), p1.x / r1);
  vec3 f1 = tan1 * 1.95 - vec3(p1.x / r1, 0., p1.z / r1) * (r1 - funnelR) * 2.8;
  f1.y += -p1.y * 1.15;
  f1.yz = turn(-.32) * f1.yz;

  // Ch2: The River — sweeping torrent rushing diagonally past the camera lens and curling back.
  float riverPhase = sin(pos.x * 1.35 - t * .6);
  vec3 spine2 = vec3(pos.x, riverPhase * .42, cos(pos.x * 1.15 - t * .45) * .88 + .35);
  vec3 f2 = vec3(1.75, cos(pos.x * 1.35 - t * .6) * .85, -sin(pos.x * 1.15 - t * .45) * 1.05);
  f2 += (spine2 - pos) * vec3(0., 2.6, 2.0) + curlField(pos * 1.05, t * 1.05) * .85;
  if (pos.x > 1.72) f2.x -= 4.8;

  // Ch3: Twin Flocks — two rival flocks chasing, orbiting, and braiding through each other.
  float side = rid.x < .5 ? -1. : 1.;
  float orb = t * .72 + (side < 0. ? 3.14159 : 0.);
  vec3 aim3 = vec3(cos(orb) * .72, sin(orb * 1.41) * .34, sin(orb) * .56);
  vec3 d3 = aim3 - pos;
  vec3 f3 = d3 * 2.5 + normalize(vec3(-sin(orb), .4 * cos(orb * 1.41), cos(orb))) * 1.25 + curlField(pos * 1.15, t * .9) * .75;

  vec3 flowForce = f0 * cw.x + f1 * cw.y + f2 * cw.z + f3 * cw.w;

  // --- Genuine Boids neighbor coupling: alignment + skin tension + separation ---
  float alignW = mix(1.85, .35, tension * .7 + formAmt * .72);
  acc += (meanV - vel) * alignW;
  // Skin tension pulls thin edges back inside; excess core density pushes outward into sheets!
  float tooDense = smoothstep(1.1, 2.8, rho);
  float edgePull = smoothstep(.015, .55, rho) * (1. - tooDense);
  acc += inward * (edgePull * 1.15 - tooDense * 1.75);

  acc += flowForce * (1. - tension * .85) * (1. - formAmt * .86);

  // --- Unsettling shape formation (soft, breathing, flowing tangentially!) ---
  if (formAmt > .005) {
    vec3 target, shapeFlow;
    getShape(formIdx, shapeR, t, target, shapeFlow);
    // Leave ~14% of birds as loose murmuration halo peeling off the silhouette.
    float isLoose = step(.86, rid2.z);
    float pull = formAmt * (1. - isLoose * .84) * (1. - tension * .95);
    vec3 toTarget = target - pos;
    acc += toTarget * (34. * pull * pull) + (shapeFlow * .22 - vel) * (9. * pull);
  }

  // --- Build-up (tension): wind ruthlessly into a tight 3D trembling ball (NEVER a flat ring!) ---
  if (tension > .02) {
    float ballR = mix(.72, .26, tension * tension) * (.72 + .45 * pow(rid.y, .5));
    vec3 relB = pos - vec3(0., .02, .08);
    float dB = length(relB) + .001;
    vec3 nB = relB / dB;
    // Per-bird tilted axis guarantees a lush dense 3D sphere of swirling currents!
    float aAxis = rid.x * 6.2831853 + floor(t * .15);
    vec3 spinAxis = normalize(vec3(cos(aAxis) * .85, sin(aAxis * 1.7) * .65, sin(aAxis) * .85));
    vec3 swirl = cross(nB, spinAxis);
    float sLen = length(swirl);
    swirl = sLen > .01 ? swirl / sLen : vec3(0., 1., 0.);
    acc += (-nB * (dB - ballR) * 10.5 + swirl * 3.8) * tension;
    // Hard quivering tremble right before the drop!
    vec3 jitter = birdRand(id ^ uint(floor(time * 42.) * 131.), 5u) - .5;
    acc += jitter * tension * tension * 22.0;
  }

  // --- Kick shockwave: every bird violently banks/turns away from the kick origin ---
  if (kickPulse > .01) {
    vec3 epic = vec3(kickDir * .48, .12);
    vec3 away = pos - epic;
    float dK = length(away) + .1;
    vec3 nK = away / dK;
    vec3 whip = cross(nK, vec3(0., 0., 1.));
    acc += (nK * 11.5 + whip * 6.8 * (rid.x < .5 ? 1. : -1.)) * kickPulse / (dK + .35);
  }

  // Soft containment boundary so birds stay inside the live voxel grid.
  vec3 softEdge = abs(pos) / (WORLD_B * .86);
  float outAmt = max(softEdge.x, max(softEdge.y, softEdge.z));
  if (outAmt > 1.) {
    acc -= pos * (outAmt - 1.) * 6.0;
  }

  // Pitch ripple physically lifts individual birds along their pitch lane.
  acc.y += (played - .12) * 1.15 * (rid.y - .35);

  float stepDt = min(dt, .04);
  vec3 nextV = vel + acc * stepDt;

  // --- Drop burst: DIRECT velocity impulse explodes birds radially & past the camera lens! ---
  if (dropKick > .5) {
    vec3 outDir = normalize(pos + (rid2 - .5) * .65 + vec3(0., 0., .38));
    // Strong forward Z thrust guarantees huge soft bokeh streaks sweeping past z = 2.65!
    outDir = normalize(outDir + vec3(0., 0., .75 + rid.z * .85));
    nextV = outDir * (3.2 + rid.y * 4.4);
  } else if (burstPulse > .05) {
    vec3 outDir = normalize(pos + (rid2 - .5) * .55 + vec3(0., 0., .55));
    nextV += outDir * burstPulse * 4.5 * stepDt;
  }

  float spd = length(nextV);
  float maxS = mix(2.3, 7.2, clamp(burstPulse + dropKick + kickPulse * .7, 0., 1.));
  float minS = mix(.42, .95, clamp(energy, 0., 1.)) * (1. - rest * .3) * (1. - formAmt);
  if (spd > maxS) nextV *= maxS / spd;
  else if (spd < minS && spd > .001) nextV *= mix(1., minS / spd, .35);
  else if (spd <= .001) nextV = vec3(minS, 0., 0.);
  if (burstPulse < .15 && formAmt < .4) {
    nextV = mix(nextV, normalize(nextV) * speedAim, stepDt * 1.3);
  }

  // Track turning rate for bright wing-flash edges on turning waves!
  float turnNow = length(cross(normalize(vel + vec3(.001)), normalize(nextV + vec3(.001))));
  float turnAmt = mix(prevTurn, clamp(turnNow * 5.8 + kickPulse * .85, 0., 2.2), 1. - exp(-stepDt / .10));

  color = vec4(nextV, turnAmt);
}
