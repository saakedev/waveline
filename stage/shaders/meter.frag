#version 300 es
precision highp float;
in vec2 uv; out vec4 color; uniform sampler2D source, last; uniform float dt, rise;
void main() {
  float sum = 0.;
  for (int y = 0; y < 6; y++) for (int x = 0; x < 10; x++) {
    vec3 c = 1. - exp(-texture(source, (vec2(x, y) + .5) / vec2(10., 6.)).rgb * 1.25);
    sum += dot(c, vec3(.2126, .7152, .0722));
  }
  float now = sum / 60., before = texelFetch(last, ivec2(0), 0).r;
  float allowed = min(now, before + rise * dt);
  color = vec4(allowed, now > .001 ? pow(allowed / now, 1.15) : 1., 0., 1.);
}
