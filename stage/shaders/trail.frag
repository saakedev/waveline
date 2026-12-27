#version 300 es
precision highp float;
in vec2 uv; out vec4 color;
uniform sampler2D source, last; uniform vec2 size; uniform float dt, time, keep, zoom, turn, rise, melt, hue, folds, away, stays;
vec2 current(vec2 p, float t) {
  // Pulls sideways along slow waves of three sizes; never piles up in one place.
  vec2 v = vec2(cos(p.y * 5.1 + t * .7) + .6 * cos(p.y * 11.3 - t * .9 + p.x * 3.), sin(p.x * 4.7 - t * .6) + .6 * sin(p.x * 12.1 + t * .8 + p.y * 2.));
  return v + .35 * vec2(cos(p.y * 27. + t * 1.3), sin(p.x * 25. - t * 1.1));
}
void main() {
  vec3 now = texture(source, uv).rgb;
  if (!(now.r + now.g + now.b >= 0. && now.r + now.g + now.b < 1e6)) now = vec3(0.);
  vec2 wide = vec2(size.x / size.y, 1.);
  vec2 p = (uv - .5) * wide;
  p *= exp(-zoom * dt);
  float a = -turn * dt;
  p = mat2(cos(a), sin(a), -sin(a), cos(a)) * p;
  p.y -= rise * dt;
  if (folds > 0.) {
    // The old picture is looked at through mirrors set around the middle, so every arm repeats all the way round.
    float slice = 6.28318 / folds, at = atan(p.y, p.x + 1e-6);
    at = abs(mod(at + slice * .5, slice) - slice * .5);
    p = vec2(cos(at), sin(at)) * length(p);
  }
  p += current(p, time) * melt * dt * .5;
  vec2 from = p / wide + .5;
  // The last channel remembers which light was new a moment ago. New light loses much of its strength at once
  // and the rest slowly, so what is there now stays the sharpest and brightest thing in the picture.
  vec4 was = texture(last, from);
  vec3 old = was.rgb * stays * pow(keep, dt) * mix(1., .5, was.a);
  vec2 edge = smoothstep(vec2(0.), vec2(.02), from) * smoothstep(vec2(0.), vec2(.02), 1. - from);
  // Where the camera went off and left the scene at the rim, light that ended there would show the rim as a line. There
  // it goes out over a wider way, and by the time, not by the picture.
  vec2 rim = smoothstep(vec2(0.), vec2(.14), from) * smoothstep(vec2(0.), vec2(.14), 1. - from);
  float out_there = rim.x * rim.y > 0. ? pow(rim.x * rim.y, dt * 7.) : 0.;
  old *= mix(edge.x * edge.y, out_there, away);
  if (hue != 0.) {
    float c = cos(hue * dt), s = sin(hue * dt) * .57735, k = (1. - c) / 3.;
    old = max(vec3(0.), mat3(c + k, k + s, k - s, k - s, c + k, k + s, k + s, k - s, c + k) * old);
  }
  old = max(vec3(0.), old - .02 * dt);
  color = vec4(min(max(now, old), vec3(60.)), dot(now, vec3(1.)) >= dot(old, vec3(1.)) ? 1. : 0.);
}
