#version 300 es
precision highp float;
in vec3 tone; in float soft; out vec4 color;
void main() {
  float d = length(gl_PointCoord - .5) * 2.;
  float s = mix(exp(-d * d * 3.2), smoothstep(1., .72, d) * .76, clamp(soft / 6.5, 0., 1.));
  color = vec4(tone * s, 1.);
}
