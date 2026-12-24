#version 300 es
precision highp float;
in vec2 uv; out vec4 color; uniform sampler2D old, flow; uniform float dt, push;
void main() {
  vec2 went = texture(flow, uv).xy, far = uv - .5;
  // Dragged further than it went, and slowly sagging, so nothing of it stands still.
  color = vec4(texture(old, uv - went * 1.7 - (far * .12 * push + vec2(0., -.018)) * dt).rgb, 1.);
}
