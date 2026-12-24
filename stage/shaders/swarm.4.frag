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
    vec3 r = birdRand(uint(px.y * 512 + px.x), 7u);
    pos = (r - .5) * .8;
  }
  // Cache local density into alpha for rendering self-shadowing dark folds!
  float rho = sampleGrid(gridTex, pos).a;
  color = vec4(pos, clamp(rho, 0., 6.));
}
