#version 300 es
precision highp float;
in vec2 uv; out vec4 color; uniform sampler2D source; uniform vec2 texel; uniform float carry;
void main() {
  vec3 sum = vec3(0.);
  for (int y = -1; y <= 1; y++) for (int x = -1; x <= 1; x++)
    sum += texture(source, uv + texel * vec2(x, y)).rgb * float((2 - abs(x)) * (2 - abs(y)));
  color = vec4(sum / 16. * carry, 1.);
}
