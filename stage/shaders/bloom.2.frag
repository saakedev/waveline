#version 300 es
precision highp float;
in float vAcross;
in float vS;
in vec3 vTone;
out vec4 color;
void main() {
  float fall = exp(-vAcross * vAcross * 3.3) * 1.35;
  color = vec4(vTone * fall * 2.6, 1.);
}
