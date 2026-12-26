// How the planet lies and where its middle is, worked out in body.rs.
uniform vec3 stand[3], lies[3]; uniform vec4 hangs, form; uniform vec2 shaken[2];
#define FLAT form.x
#define SIZE form.y
#define REACH form.z
const float GROUND = .54;
// Light falls on it from the upper right, so the lower left is night.
const vec3 SUN = vec3(.77, .50, .397);

// Four numbers from 0 to 1 for a grain, after Jarzynski and Olano, Hash Functions for GPU Rendering, 2020. `hash1` gives
// the same ones again after a few thousand.
vec4 dice(int grain, uint more) {
  uvec3 v = uvec3(uint(grain), more, 7u) * 1664525u + 1013904223u;
  v.x += v.y * v.z; v.y += v.z * v.x; v.z += v.x * v.y;
  v ^= v >> 16u;
  v.x += v.y * v.z; v.y += v.z * v.x; v.z += v.x * v.y;
  return vec4(v >> 8u, (v.x ^ v.y << 5u) >> 8u) / 16777216.;
}
vec4 seen(vec3 p, out float near) {
  p += hangs.xyz;
  near = 1. / max(2.1 - p.z, .2);
  // A drop throws some of it past whoever looks. What is behind them is not in the picture.
  if (2.1 - p.z < .2) return vec4(2., 2., 2., 1.);
  vec2 at = p.xy * near * 2.05;
  at.x *= size.y / size.x;
  if (size.x < size.y) at *= size.x / size.y * 1.25;
  at += vec2(rest * .12, .05 + rest * .22);
  return vec4(at, 0., 1.);
}
// How much of a place is hidden by the ground in front of it.
float hidden(vec3 p) {
  vec3 eye = vec3(0., 0., 2.1) - hangs.xyz, way = p - eye;
  float along = clamp(dot(-eye, way) / dot(way, way), 0., 1.);
  float past = length(eye + way * along);
  return along < .995 ? smoothstep(GROUND * SIZE * 1.02, GROUND * SIZE * .93, past) : 0.;
}
// The shadow the planet throws over what is behind it.
float shadow(vec3 p) {
  float along = dot(p, SUN);
  float past = length(p - SUN * along);
  return along < 0. ? smoothstep(GROUND * SIZE * .9, GROUND * SIZE * 1.06, past) : 1.;
}
void dot_(vec4 at, float grain, float blur) { gl_Position = at; gl_PointSize = grain * 2. + blur * 2.; }
