#version 300 es
precision highp float;
in vec2 uv; out vec4 color; uniform sampler2D source; uniform vec2 cell;
void main() {
  vec3 sum = vec3(0.);
  for (int y = 0; y < 5; y++) for (int x = 0; x < 5; x++) sum += min(textureLod(source, uv + (vec2(x, y) - 2.) * cell / 4., 0.).rgb, vec3(8.));
  sum = 1. - exp(-sum / 25. * 2.2);
  color = vec4(dot(sum, vec3(.3, .55, .15)), 0., 0., 1.);
}
