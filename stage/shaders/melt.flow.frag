#version 300 es
precision highp float;
in vec2 uv; out vec4 color; uniform sampler2D now, then, last; uniform vec2 cell; uniform float dt;
float at(sampler2D from, vec2 p) { return textureLod(from, p, 0.).r; }
void main() {
  float xx = 0., yy = 0., xy = 0., xt = 0., yt = 0.;
  for (int y = -3; y <= 3; y++) for (int x = -3; x <= 3; x++) {
    vec2 p = uv + vec2(x, y) * cell * 1.5;
    float w = exp(-float(x * x + y * y) * .16);
    float a = (at(now, p + vec2(cell.x, 0.)) - at(now, p - vec2(cell.x, 0.))) * .5, b = (at(now, p + vec2(0., cell.y)) - at(now, p - vec2(0., cell.y))) * .5;
    float t = at(now, p) - at(then, p);
    xx += a * a * w; yy += b * b * w; xy += a * b * w; xt += a * t * w; yt += b * t * w;
  }
  xx += 2e-4; yy += 2e-4;
  vec2 went = -vec2(yy * xt - xy * yt, xx * yt - xy * xt) / (xx * yy - xy * xy);
  went = went * cell;
  went *= min(1., .02 / max(length(went), 1e-6));
  vec4 before = textureLod(last, uv - went, 0.);
  color = vec4(mix(before.xy, went, .45), min(2., before.z + length(went) * 26.), 1.);
}
