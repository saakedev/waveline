// One hundred thirty thousand lights that flock like starlings in the dark: real position-and-velocity
// simulation with a live 3D density and alignment grid so waves of turning roll through a single body
// with a sharp skin. Now and then the flock almost becomes a shape — an eye, a hand, a spider
// that walks at you — then lets go. Tension winds it into a trembling ball; the drop bursts
// it past the lens and reforms it as the next shape.
import type { Kit, Scene } from '../engine';
import { COMMON } from '../glsl';

const SIM_W = 512;
const SIM_H = 256;
const BIRDS = SIM_W * SIM_H; // 131,072

// Live 3D voxel atlas: 32 x 32 x 16 packed as 4 x 4 slices inside 128 x 128.
const GRID_X = 32;
const GRID_Y = 32;
const GRID_Z = 16;
const TILES = 4;
const ATLAS = GRID_X * TILES; // 128
const SPLAT_STRIDE = 4; // 32,768 birds splatted per frame into the live 3D flock grid
const SPLAT_COUNT = BIRDS / SPLAT_STRIDE;

const SHARED_GLSL = `
const vec3 WORLD_B = vec3(1.85, 1.35, 1.55);
const vec3 GRID_DIM = vec3(${GRID_X}., ${GRID_Y}., ${GRID_Z}.);

vec2 voxelToUV(vec3 g) {
  g = clamp(g, vec3(0.), GRID_DIM - 1.);
  float z = floor(g.z);
  float tx = mod(z, ${TILES}.);
  float ty = floor(z / ${TILES}.);
  return vec2(tx * ${GRID_X}. + g.x + .5, ty * ${GRID_Y}. + g.y + .5) / ${ATLAS}.;
}

vec4 fetchVoxel(sampler2D grid, ivec3 c) {
  c = clamp(c, ivec3(0), ivec3(${GRID_X - 1}, ${GRID_Y - 1}, ${GRID_Z - 1}));
  int tx = c.z % ${TILES};
  int ty = c.z / ${TILES};
  return texelFetch(grid, ivec2(tx * ${GRID_X} + c.x, ty * ${GRID_Y} + c.y), 0);
}

// Smooth trilinear sample of live 3D flock grid: rgb = weighted velocity sum, a = density count.
vec4 sampleGrid(sampler2D grid, vec3 p) {
  vec3 u = (p / WORLD_B * .5 + .5) * (GRID_DIM - 1.);
  u = clamp(u, vec3(0.), GRID_DIM - 1.001);
  ivec3 i0 = ivec3(floor(u));
  vec3 f = fract(u);
  ivec3 i1 = min(i0 + 1, ivec3(${GRID_X - 1}, ${GRID_Y - 1}, ${GRID_Z - 1}));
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
`;

// ---------------- PASS 1: Initialize positions and velocities ----------------
const INIT_POS_FRAG = `#version 300 es
precision highp float;
in vec2 uv;
out vec4 color;
${COMMON}
${SHARED_GLSL}
void main() {
  ivec2 px = ivec2(gl_FragCoord.xy);
  uint id = uint(px.y * ${SIM_W} + px.x);
  vec3 r = birdRand(id, 1u);
  vec3 r2 = birdRand(id, 2u);
  // Start immediately as a sweeping wide folded starling murmuration mantle.
  float s = (r.x - .5) * 2.45;
  float lobe = .18 + .32 * pow(abs(sin(s * 1.35 + .4)), .7);
  float y = sin(s * 1.65) * .30 + (r.y - .5) * lobe * 1.45;
  float z = cos(s * 1.4) * .38 + (r.z - .5) * .28 + (r2.x - .5) * .12;
  vec3 p = vec3(s, y, z);
  color = vec4(p, .5);
}`;

const INIT_VEL_FRAG = `#version 300 es
precision highp float;
in vec2 uv;
out vec4 color;
${COMMON}
${SHARED_GLSL}
void main() {
  ivec2 px = ivec2(gl_FragCoord.xy);
  uint id = uint(px.y * ${SIM_W} + px.x);
  vec3 r = birdRand(id, 1u);
  float s = (r.x - .5) * 2.45;
  vec3 dir = normalize(vec3(1.0, cos(s * 1.65) * .55, -sin(s * 1.4) * .45));
  color = vec4(dir * (.95 + r.y * .45), .25);
}`;

// ---------------- PASS 2: Splat birds into live 3D density/velocity atlas ----------------
const SPLAT_VERT = `#version 300 es
precision highp float;
${COMMON}
${SHARED_GLSL}
uniform sampler2D posTex, velTex;
out vec4 val;
void main() {
  int bi = gl_VertexID * ${SPLAT_STRIDE};
  ivec2 tc = ivec2(bi % ${SIM_W}, bi / ${SIM_W});
  vec3 p = texelFetch(posTex, tc, 0).rgb;
  vec3 v = texelFetch(velTex, tc, 0).rgb;
  vec3 g = (p / WORLD_B * .5 + .5) * GRID_DIM;
  if (g.x < 0. || g.x >= GRID_DIM.x || g.y < 0. || g.y >= GRID_DIM.y || g.z < 0. || g.z >= GRID_DIM.z) {
    gl_Position = vec4(2., 2., 0., 1.);
    gl_PointSize = 0.;
    val = vec4(0.);
    return;
  }
  vec2 cellUV = voxelToUV(g);
  gl_Position = vec4(cellUV * 2. - 1., 0., 1.);
  gl_PointSize = 1.;
  // Scaled so average flock interior sits around rho ~ 0.4..1.4, well within HALF_FLOAT range.
  val = vec4(v * .014, .014);
}`;

const SPLAT_FRAG = `#version 300 es
precision highp float;
in vec4 val;
out vec4 color;
void main() {
  color = val;
}`;

// ---------------- PASS 3: Velocity simulation (flocking + chapters + shapes + audio) ----------------
const VEL_FRAG = `#version 300 es
precision highp float;
in vec2 uv;
out vec4 color;
${COMMON}
${SHARED_GLSL}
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
  uint id = uint(px.y * ${SIM_W} + px.x);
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
}`;

// ---------------- PASS 4: Position integration ----------------
const POS_FRAG = `#version 300 es
precision highp float;
in vec2 uv;
out vec4 color;
${COMMON}
${SHARED_GLSL}
uniform sampler2D posTex, velTex, gridTex;
uniform float dt, riverWrap;
void main() {
  ivec2 px = ivec2(gl_FragCoord.xy);
  vec3 pos = texelFetch(posTex, px, 0).rgb;
  vec3 vel = texelFetch(velTex, px, 0).rgb;
  float stepDt = min(dt, .04);
  pos += vel * stepDt;
  // In river chapter, wrap birds flying off far right smoothly back into far left deep dark.
  if (riverWrap > .4 && pos.x > 1.82) pos.x -= 3.64;
  // Guard against any NaN/ runaway escaping float bounds.
  if (!(dot(pos, pos) >= 0. && dot(pos, pos) < 40.)) {
    vec3 r = birdRand(uint(px.y * ${SIM_W} + px.x), 7u);
    pos = (r - .5) * .8;
  }
  // Cache local density into alpha for rendering self-shadowing dark folds!
  float rho = sampleGrid(gridTex, pos).a;
  color = vec4(pos, clamp(rho, 0., 6.));
}`;

// ---------------- PASS 5: Instanced streak & optical-bokeh bird renderer ----------------
const BIRD_VERT = `#version 300 es
precision highp float;
${COMMON}
${SHARED_GLSL}
uniform sampler2D posTex, velTex, gridTex;
uniform float formAmt, burstPulse;
out vec2 quadUV;
out vec3 tone;
out float blurAmt;

void main() {
  int id = gl_InstanceID;
  ivec2 tc = ivec2(id % ${SIM_W}, id / ${SIM_W});
  vec4 pData = texelFetch(posTex, tc, 0);
  vec4 vData = texelFetch(velTex, tc, 0);
  vec3 pos = pData.rgb;
  float rho = pData.a;
  vec3 vel = vData.rgb;
  float turnRate = vData.a;

  vec3 rid = birdRand(uint(id), 1u);
  vec3 rid2 = birdRand(uint(id), 2u);
  float band = fract(rid.x * .84 + rid2.y * .16);
  // As a shape it wears the light in order, from the middle outwards, or it would be one muddy colour.
  band = mix(band, clamp(length(pos.xy * vec2(.75, 1.)) * .82 + (rid2.y - .5) * .12, 0., 1.), smoothstep(.15, .6, formAmt));
  vec2 h = heard(band, clamp(length(pos.xy) * .16, 0., 1.2));
  float played = h.y * h.y;

  // Compute flock surface gradient for sculptural dark-fold self-shadowing & bright edge-on skin rim!
  vec3 grad = sampleGrad(gridTex, pos);
  float gradMag = length(grad);
  vec3 nrm = gradMag > .001 ? grad / gradMag : vec3(0., 0., 1.);

  // Camera slightly pulled back so birds bursting forward sweep right past the lens!
  float camZ = 2.65;
  float dz = camZ - pos.z;
  if (dz < .12) {
    gl_Position = vec4(2., 2., 0., 1.);
    quadUV = vec2(0.);
    tone = vec3(0.);
    blurAmt = 1.;
    return;
  }

  float fov = 1.92;
  float aspect = size.x / size.y;
  float invZ = 1. / dz;
  vec2 proj = pos.xy * invZ * fov;
  // Project a tiny step behind along velocity for true screen-space flight streaks.
  vec3 tailPos = pos - vel * mix(.048, .092, clamp(burstPulse + energy * .35, 0., 1.));
  float dzTail = max(.12, camZ - tailPos.z);
  vec2 projTail = tailPos.xy / dzTail * fov;

  // Adapt cleanly for tall phone viewports (9:16).
  vec2 scaleXY = aspect >= 1. ? vec2(1. / aspect, 1.) : vec2(1., aspect) * .96;
  vec2 c0 = proj * scaleXY;
  vec2 c1 = projTail * scaleXY;
  // Slight rest shift up-right so bottom-left stays open for lyrics.
  vec2 restOff = vec2(rest * .08, rest * .14);
  c0 += restOff;
  c1 += restOff;

  vec2 delta = c0 - c1;
  vec2 deltaPx = delta * size * .5;
  float lenPx = length(deltaPx);
  vec2 dir = lenPx > .001 ? deltaPx / lenPx : vec2(1., 0.);
  vec2 perp = vec2(-dir.y, dir.x);

  // Optical depth of field: focal plane around z = 0.25. Close lens-flyers go large and soft!
  float focusDist = abs(pos.z - .22);
  float nearBokeh = smoothstep(.78, 2.35, pos.z);
  float soft = (focusDist * 2.1 + nearBokeh * 19.0) * unit;
  soft = min(soft, 28. * unit);
  blurAmt = clamp(soft / (8. * max(unit, .5)), 0., 1.);

  float baseThick = max(.85, 1.15 * unit);
  float thickPx = baseThick + soft * .72;
  float streakLen = clamp(lenPx, 3.2 * max(unit, .65), 36. * unit) + soft * 1.15;

  // Triangle strip quad corners: (-1..1 across width, 0..1 head to tail).
  float side = (gl_VertexID & 1) == 0 ? -1. : 1.;
  float along = (gl_VertexID & 2) == 0 ? 0. : 1.;
  quadUV = vec2(side, along);

  vec2 pxOffset = dir * ((.5 - along) * streakLen) + perp * (side * thickPx);
  vec2 ndc = (c0 + c1) * .5 + pxOffset / (size * .5);
  gl_Position = vec4(ndc, 0., 1.);

  // --- Chiaroscuro lighting: dense dark folds, razor-bright turning waves & skin rim ---
  vec3 viewDir = normalize(vec3(0., 0., camZ) - pos);
  float rim = pow(1. - abs(dot(nrm, viewDir)), 1.75);
  float skin = smoothstep(.04, .42, gradMag) * (1. - smoothstep(1.2, 3.6, rho) * .45);
  // Core self-shadowing: thickest interior folds drop into rich moody shadow (never vanishes to black!).
  float coreShadow = mix(1.0, .30, smoothstep(.55, 2.6, rho) * (1. - rim * .65));
  float key = .48 + .52 * smoothstep(-.6, .8, dot(nrm, normalize(vec3(-.3, .85, .45))));
  // Waves of turning catch light edge-on!
  float flash = smoothstep(.10, .85, turnRate) * 1.85;
  float depthFade = smoothstep(-2.1, .55, pos.z) * (.40 + .60 * smoothstep(2.55, 1.35, pos.z));

  // Keep per-bird base light calibrated for 131,072 additive streaks (~0.04..0.11 mean screen brightness).
  float lum = (.014 + skin * .038 + rim * .058 + flash * .052) * coreShadow * key;
  lum += h.x * h.x * .028 * coreShadow;
  lum += played * .42 * (.45 + .55 * skin + .45 * rim);
  lum += formAmt * .022;
  lum += kick * .026 * (1. + rim * 1.4);
  lum += rest * .012;
  float area = baseThick / (thickPx + .35);
  lum *= area * area * mix(1.0, .65, nearBokeh) * depthFade;
  lum *= (.42 + 1.18 * rid2.z * rid2.z);

  tone = hue(band) * lum * 1.15;
}`;

const BIRD_FRAG = `#version 300 es
precision highp float;
in vec2 quadUV;
in vec3 tone;
in float blurAmt;
out vec4 color;
void main() {
  // Sharp bird streak tapers crisply head-to-tail; out-of-focus lens birds become soft discs.
  float across = abs(quadUV.x);
  float headTail = quadUV.y;
  float taper = mix(smoothstep(0., .14, headTail) * smoothstep(1., .12, headTail), 1., blurAmt * .65);
  float sharp = exp(-across * across * 3.8) * taper;
  vec2 disc = vec2(quadUV.x, (headTail - .5) * 2.);
  float bokeh = smoothstep(1., .68, length(disc)) * .72;
  float alpha = mix(sharp, bokeh, blurAmt * .82);
  if (alpha < .004) discard;
  color = vec4(tone * alpha, 1.);
}`;

export default function create({ gl, make, add, solid, full, pair, target, canvas, frame }: Kit): Scene {
  const pos = pair(SIM_W, SIM_H);
  const vel = pair(SIM_W, SIM_H);
  const grid = target(ATLAS, ATLAS);

  const initPos = make(null, INIT_POS_FRAG);
  const initVel = make(null, INIT_VEL_FRAG);
  const splatProg = make(SPLAT_VERT, SPLAT_FRAG);
  const velProg = make(null, VEL_FRAG);
  const posProg = make(null, POS_FRAG);
  const birdProg = make(BIRD_VERT, BIRD_FRAG);
  const empty = gl.createVertexArray();

  let initialized = false;
  let formAmt = 0;
  let formIdx = 0;
  let lastFormSwitch = -10;
  let lastDropSeen = 0;
  let jaw = 0;
  let burstPulse = 0;
  let kickPulse = 0;
  let kickDir: [number, number] = [0.4, 0.3];

  const ensureInit = () => {
    if (initialized) return;
    initialized = true;
    solid();
    pos.write.bind();
    initPos.use();
    full();
    pos.swap();
    vel.write.bind();
    initVel.use();
    full();
    vel.swap();
    canvas();
  };

  return {
    draw() {
      ensureInit();
      const dt = Math.min(frame.dt, .05);

      if (dt > 0) {
        let dropKick = 0;
        // Track sharp drop spikes and pick a new kick shock origin on each kick.
        if (frame.drop > .85 && frame.drop > lastDropSeen + .25) {
          burstPulse = 1;
          dropKick = 1;
          formIdx = (formIdx + 1) % 3;
          lastFormSwitch = frame.travel;
        }
        lastDropSeen = frame.drop;
        burstPulse *= Math.exp(-dt / .58);

        if (frame.kick > .62 && kickPulse < .45) {
          kickPulse = Math.max(kickPulse, frame.kick);
          const a = frame.travel * 2.3 + frame.cue * 1.7;
          kickDir = [Math.cos(a), Math.sin(a) * .7];
        }
        kickPulse *= Math.exp(-dt / .22);

        // Mouth tracks vocals/mids quickly on open, slower on close.
        const sung = frame.signal ? Math.min(1, frame.hits.mid * .6 + frame.mid * .75) * (1 - frame.tension * .85) : .06;
        jaw += (sung - jaw) * (1 - Math.exp(-dt / (sung > jaw ? .05 : .14)));

        // Organic apparition schedule: shapes emerge for ~2.5-3.5s, never announced, never rigid,
        // and ALWAYS reform right after a drop burst!
        const cycle = (frame.travel % 11.5) / 11.5;
        const naturalWindow = Math.max(0, Math.min(1, (cycle - .42) / .14)) * Math.max(0, Math.min(1, (.84 - cycle) / .16));
        const postDrop = Math.max(0, Math.min(1, (.78 - frame.drop) / .3)) * Math.max(0, Math.min(1, (frame.drop - .06) / .2));
        const formAim = Math.min(.92, Math.max(naturalWindow * .86, postDrop * .92) * (1 - frame.tension) * (1 - frame.rest * .85));
        if (naturalWindow < .01 && postDrop < .01 && frame.travel - lastFormSwitch > 5.0) {
          formIdx = (formIdx + 1) % 3;
          lastFormSwitch = frame.travel;
        }
        formAmt += (formAim - formAmt) * (1 - Math.exp(-dt / (formAim > formAmt ? .65 : .95)));

        // 1. Splat birds into live 3D density/alignment voxel atlas.
        grid.bind();
        gl.clearColor(0, 0, 0, 0);
        gl.clear(gl.COLOR_BUFFER_BIT);
        add();
        const sSet = splatProg.use();
        sSet.posTex(pos.read.texture, 0);
        sSet.velTex(vel.read.texture, 1);
        gl.bindVertexArray(empty);
        gl.drawArrays(gl.POINTS, 0, SPLAT_COUNT);

        // 2. Update velocity using live 3D grid, chapter, shape attractor, tension, kick & drop.
        solid();
        vel.write.bind();
        const vSet = velProg.use();
        vSet.posTex(pos.read.texture, 0);
        vSet.velTex(vel.read.texture, 1);
        vSet.gridTex(grid.texture, 2);
        vSet.dt(dt);
        vSet.formAmt(formAmt);
        vSet.formIdx(formIdx);
        vSet.jaw(jaw);
        vSet.burstPulse(burstPulse);
        vSet.dropKick(dropKick);
        vSet.kickPulse(kickPulse);
        vSet.kickDir(kickDir);
        full();
        vel.swap();

        // 3. Integrate positions and cache local flock density.
        pos.write.bind();
        const pSet = posProg.use();
        pSet.posTex(pos.read.texture, 0);
        pSet.velTex(vel.read.texture, 1);
        pSet.gridTex(grid.texture, 2);
        pSet.dt(dt);
        const chMod = ((frame.chapters % 4) + 4) % 4;
        pSet.riverWrap(chMod === 2 ? 1 : 0);
        full();
        pos.swap();
      } else {
        // Still frame: keep grid valid if needed.
        canvas();
      }

      // 4. Render 131,072 birds as instanced velocity-aligned light streaks with depth-of-field bokeh.
      canvas();
      add();
      const bSet = birdProg.use();
      bSet.posTex(pos.read.texture, 0);
      bSet.velTex(vel.read.texture, 1);
      bSet.gridTex(grid.texture, 2);
      bSet.formAmt(formAmt);
      bSet.burstPulse(burstPulse);
      gl.bindVertexArray(empty);
      gl.drawArraysInstanced(gl.TRIANGLE_STRIP, 0, 4, BIRDS);
    },
    dispose() {
      pos.dispose();
      vel.dispose();
      grid.dispose();
      initPos.dispose();
      initVel.dispose();
      splatProg.dispose();
      velProg.dispose();
      posProg.dispose();
      birdProg.dispose();
      gl.deleteVertexArray(empty);
    },
  };
}
