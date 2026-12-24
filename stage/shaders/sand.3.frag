#version 300 es
precision highp float;
in vec3 tone;
in float soft;
out vec4 color;
void main() {
  vec2 c = gl_PointCoord - 0.5;
  float d = length(c) * 2.0;
  // Sharp focal grains are crystalline pinpoints; out-of-focus near grains are flat soft lens discs with a real optical rim!
  float disc = smoothstep(1.0, 0.84, d) * (0.56 + 0.44 * smoothstep(0.54, 0.95, d));
  float dot_ = exp(-d * d * 3.4);
  float shape = mix(dot_, disc, clamp(soft / 5.2, 0.0, 1.0));
  if (shape < 0.004) discard;
  color = vec4(tone * shape, 1.0);
}
