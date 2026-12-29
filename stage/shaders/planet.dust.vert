#version 300 es
precision highp float;

//: common
//: planet

uniform vec3 clouds[10]; uniform float grains, angle;
out vec3 tone; out float soft;
void main() {
  float each = grains / 10.;
  int c = int(float(gl_VertexID) / each);
  vec4 chance = dice(gl_VertexID, 3u);
  float a = chance.x, b = chance.y, d = chance.z, e = chance.w;
  float ago = clouds[c].x, hard = clouds[c].y, seed = clouds[c].z;
  // Thrown up from the crown in a fan, on the side that seed says. Gravity takes it back.
  float side = seed * 6.28318 + (a - .5) * 1.5;
  float lat = .50 + .42 * b;
  float belt = sqrt(1. - lat * lat);
  vec3 n = vec3(cos(side) * belt, lat, sin(side) * belt);
  float fast = (.5 + .75 * d * d) * (.55 + .6 * hard), pull = 1.15;
  float up = fast * ago - .5 * pull * ago * ago;
  float over = 2. * fast / pull;
  // It keeps the turning of the ground it came from, and lags behind the higher it is.
  vec3 along = vec3(-sin(side), 0., cos(side));
  float r = SIZE * GROUND * 1.02 + max(up, 0.);
  vec3 p = (n * r + along * ago * (.10 + .18 * (a - .5)) + n.zxy * (e - .5) * ago * .10);
  p = mat3(lies[0], lies[1], lies[2]) * p;
  float near;
  vec4 at = seen(p, near);
  float grain = 1.15 * max(unit, .6) * near * 1.75;
  soft = abs(p.z + hangs.z - hangs.w - .40) * 6. * unit;
  dot_(at, grain, soft);
  float life = ago / over;
  float lit = hard * (1. - hidden(p) * .98) * smoothstep(0., .04, ago) * (1. - smoothstep(.32, .88, life)) * .39;
  float area = grain / (grain + soft);
  tone = hue(.70 + .28 * b) * lit * area * area * 2.6 * (.3 + 1.4 * e * e);
  if (life > 1. || ago > 9.) gl_Position = vec4(2., 2., 2., 1.);
}
