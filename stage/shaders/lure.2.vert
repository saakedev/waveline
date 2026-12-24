#version 300 es
precision highp float;

//: common

uniform vec3 bulbPos, bulbPos2;
uniform float aspect, fov, diveVel, twinMix, darkFade;
out vec3 tone; out float soft;

void main() {
  float i = float(gl_VertexID);
  float s1 = hash1(i * 1.37 + 19.3);
  float s2 = hash1(i * 4.91 + 73.1);
  float s3 = hash1(i * 9.23 + 3.7);
  float s4 = hash1(i * 15.7 + 41.9);

  float isBokeh = step(.952, s3);
  float zLayer = isBokeh > .5 ? mix(.42, 1.4, s1) : mix(.85, 5.4, pow(s3, .85));
  float z = 3.15 - mod(zLayer + travel * (.06 + s4 * .14) + diveVel * .42, 5.0);
  if (z > 2.75) z -= 5.0;

  float spreadX = isBokeh > .5 ? 2.6 : 5.4;
  float spreadY = isBokeh > .5 ? 1.7 : 3.3;
  float x = (s1 - .5) * spreadX + sin(travel * (.10 + s4 * .13) + s2 * 6.28) * .35;
  float y = (s2 - .5) * spreadY + cos(travel * (.08 + s1 * .11) + s3 * 6.28) * .25 + mod(travel * .025 * (.4 + s4) + s1, spreadY) - spreadY * .5;
  vec3 p = vec3(x, y, z);
  p.xy *= 1. + drop * .28 * smoothstep(.2, 2.5, p.z);

  float dB1 = length(p - bulbPos);
  float dBulb = twinMix > .1 ? min(dB1, length(p - bulbPos2)) : dB1;
  float bulbLight = 1. / (.42 + dBulb * dBulb * .76);
  float band = clamp(s4 * .80 + smoothstep(2.4, .2, dBulb) * .16, 0., 1.);
  vec2 h = heard(band, clamp(dBulb * .35, 0., 2.5));

  vec3 rel = p - vec3(0., 0., 3.15);
  float zDist = max(.22, -rel.z);
  float near = fov / zDist;
  vec2 at = rel.xy * near;
  at.x /= aspect;
  gl_Position = vec4(at, 0., 1.);

  float focusDist = max(.3, 3.15 - bulbPos.z);
  float focus = abs(zDist - focusDist);
  float grain = mix(.92, isBokeh > .5 ? 4.2 : 1.55, s1 * s1) * max(unit, .55);
  soft = clamp(focus * (isBokeh > .5 ? 19. : 4.6) * unit, 0., (isBokeh > .5 ? 56. : 20.) * unit);
  gl_PointSize = grain * 2. + soft * 2.;

  float area = grain / (grain + soft);
  float lit = (.056 + bulbLight * .38 + h.y * h.y * .85 + kick * .14 * bulbLight) * (.32 + .68 * s2);
  if (isBokeh > .5) lit *= 1.65;
  lit *= smoothstep(.24, .75, zDist) * smoothstep(5.6, 2.2, zDist);
  tone = hue(band) * lit * area * area * mix(1.3, 2.7, isBokeh) * (1. - rest * .25) * (1. - darkFade * .78);
}
