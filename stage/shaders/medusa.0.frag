#version 300 es
precision highp float;
in vec3 tone; in float soft; out vec4 color;
void main() {
  float d = length(gl_PointCoord - .5) * 2.;
  float shape = mix(exp(-d * d * 3.5), smoothstep(1., .76, d) * .64, clamp(soft / 6., 0., 1.));
  color = vec4(tone * shape, 1.);
}
