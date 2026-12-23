// Trails: what the stage does with light that has already been. The last picture is moved a little, dimmed a
// little and laid under the new one, over and over, the way a camera pointed at its own screen would.
// Old light only ever sits under new light, never adds to it, so a trail cannot grow brighter than its scene.
export interface Trail {
  id: string; name: string;
  keep: number;    // how much is left after a second
  zoom: number;    // outward (+) or inward (-), per second
  turn: number;    // turns the picture, radians per second
  rise: number;    // up (+) or down (-), in screen heights per second
  melt: number;    // how much slow currents pull it about
  hue: number;     // how far its colour turns, radians per second
  folds: number;   // mirrors it around the middle this many times, 0 for not at all
}
const still = { keep: 0, zoom: 0, turn: 0, rise: 0, melt: 0, hue: 0, folds: 0 };
export const TRAILS: Trail[] = [
  { ...still, id: 'none', name: 'None' },
  { ...still, id: 'ghosts', name: 'Ghosts', keep: .22, zoom: .09, melt: .03 },
  { ...still, id: 'smoke', name: 'Smoke', keep: .26, zoom: .03, rise: .19, melt: .24 },
  { ...still, id: 'tunnel', name: 'Tunnel', keep: .16, zoom: .8, turn: .12, hue: -.7 },
  { ...still, id: 'whirl', name: 'Whirlpool', keep: .2, zoom: -.4, turn: 1.1, hue: -.8 },
  { ...still, id: 'melt', name: 'Melt', keep: .34, rise: -.17, melt: .3, hue: -.45 },
  { ...still, id: 'rainbow', name: 'Rainbow', keep: .24, zoom: .42, turn: -.22, hue: 3.2 },
  { ...still, id: 'mandala', name: 'Mandala', keep: .2, zoom: .5, turn: .25, hue: -1.2, folds: 8 },
];

export const TRAIL = `#version 300 es
precision highp float;
in vec2 uv; out vec4 color;
uniform sampler2D source, last; uniform vec2 size; uniform float dt, time, keep, zoom, turn, rise, melt, hue, folds;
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
  vec3 old = was.rgb * pow(keep, dt) * mix(1., .5, was.a);
  vec2 edge = smoothstep(vec2(0.), vec2(.02), from) * smoothstep(vec2(0.), vec2(.02), 1. - from);
  old *= edge.x * edge.y;
  if (hue != 0.) {
    float c = cos(hue * dt), s = sin(hue * dt) * .57735, k = (1. - c) / 3.;
    old = max(vec3(0.), mat3(c + k, k + s, k - s, k - s, c + k, k + s, k + s, k - s, c + k) * old);
  }
  old = max(vec3(0.), old - .02 * dt);
  color = vec4(min(max(now, old), vec3(60.)), dot(now, vec3(1.)) >= dot(old, vec3(1.)) ? 1. : 0.);
}`;
