#version 300 es
precision highp float;
in float across; in vec3 tone; out vec4 color;
void main() {
  float fall = exp(-across * across * 2.9) * 1.40;
  color = vec4(tone * fall, 1.);
}
