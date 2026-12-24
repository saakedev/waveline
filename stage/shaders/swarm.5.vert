#version 300 es
precision highp float;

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
uniform float formAmt, burstPulse;
out vec2 quadUV;
out vec3 tone;
out float blurAmt;

void main() {
  int id = gl_InstanceID;
  ivec2 tc = ivec2(id % 512, id / 512);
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
}
