#version 300 es
precision highp float;
in vec3 tone;
in float soft;
out vec4 color;
void main() {
  float d = length(gl_PointCoord - .5) * 2.;
  if (d > 1.) discard;
  float shape = mix(exp(-d * d * 3.2), smoothstep(1., .80, d) * .72, clamp(soft / 6., 0., 1.));
  color = vec4(tone * shape, 1.);
}
