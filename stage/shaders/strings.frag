#version 300 es
precision highp float;
in float across; in vec3 tone; in float thick; out vec4 color;
void main() {
  float x = abs(across);
  // A string that sounds is seen as the shape it moves in, brightest at the edges where it turns.
  float still_ = exp(-x * x * 3.2), moving = min(2.6, .34 / sqrt(max(1e-3, 1. - x * x * .985))) * smoothstep(1., .93, x);
  color = vec4(tone * mix(still_, moving, smoothstep(.25, .8, thick)), 1.);
}
