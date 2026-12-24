#version 300 es
precision highp float;
in vec2 uv; out vec4 color; uniform sampler2D source;

//: common

float luma(vec3 c) { return dot(c, vec3(.2126, .7152, .0722)); }
float sq(float x) { return x * x; }
float sstep(float a, float b, float x) { return a < b ? smoothstep(a, b, x) : 1. - smoothstep(b, a, x); }
vec3 samp(vec2 p) {
  vec2 m = step(vec2(0.), p) * step(p, vec2(1.));
  return texture(source, p).rgb * (m.x * m.y);
}
