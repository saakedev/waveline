#version 300 es
precision highp float;

//: common

uniform float sporeTime;
uniform float burst;
uniform float mutated;
uniform float chapId;
out vec2 qUv;
out float alpha;
out float band;
out float blurAmt;

void main() {
  int vid = gl_VertexID;
  vec2 corner = vec2(vid == 1 || vid == 3 ? 1. : -1., vid >= 2 ? 1. : -1.);
  qUv = corner;

  float id = float(gl_InstanceID);
  float s0 = hash1(id * 17.3 + 1.1);
  float s1 = hash1(id * 31.7 + 4.3);
  float s2 = hash1(id * 53.1 + 9.7);
  float s3 = hash1(id * 11.9 + 7.2);

  // Mostly tiny shimmering distant spores; only a sparse handful close to lens!
  float z = mix(0.22, 1.0, pow(s2, 2.2));
  float near = 1.0 - z;

  float fallSpeed = (0.042 + s1 * 0.082) * (1.0 + burst * 5.0 + energy * 0.7) * (1.0 - tension * 0.72);
  float y = fract(s0 - sporeTime * fallSpeed * (0.45 + near * 0.9)) * 2.5 - 1.25;
  float driftX = sin(sporeTime * (0.35 + s3 * 0.45) + id * 3.1) * (0.14 + 0.16 * near);
  float x = (s1 * 2.4 - 1.2) + driftX;
  if (chapId > 1.5 && chapId < 2.5) {
    float r = fract(s0 + sporeTime * (0.05 + burst * 0.35));
    float a = s1 * 6.28318 + mutated * r * 1.4;
    x = cos(a) * r * 1.45;
    y = sin(a) * r * 1.45;
  }

  y -= kick * 0.035 * (0.4 + near);
  vec2 aspect = vec2(size.y / size.x, 1.0);
  float rad = mix(0.0055, 0.085, pow(near, 2.6)) * (0.65 + s3 * 0.65);
  vec2 pos = vec2(x, y) + corner * rad * aspect;
  gl_Position = vec4(pos, 0., 1.);

  band = fract(s3 + y * 0.25 + travel * 0.04);
  blurAmt = near;
  float snd = heard(band, s2 * 0.8).y;
  float baseVis = mix(0.16, 0.028, near) * (0.4 + 0.6 * sin(sporeTime * 1.8 + id * 5.7));
  alpha = (baseVis + snd * 0.16 * (1.0 - near * 0.6) + burst * 0.16 * near) * (1.0 - rest * 0.65);
}
