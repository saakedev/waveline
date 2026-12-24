#version 300 es
out vec2 uv;
void main() { vec2 c = vec2(gl_VertexID == 1 ? 3. : -1., gl_VertexID == 2 ? 3. : -1.); uv = c * .5 + .5; gl_Position = vec4(c, 0., 1.); }
