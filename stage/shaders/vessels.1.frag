#version 300 es
precision highp float;
in vec2 uv;
out vec4 color;
uniform sampler2D src;
void main() {
  color = vec4(texture(src, uv).rgb, 1.0);
}
