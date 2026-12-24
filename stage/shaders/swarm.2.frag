#version 300 es
precision highp float;
in vec4 val;
out vec4 color;
void main() {
  color = val;
}
