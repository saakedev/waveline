#version 300 es
precision highp float;
in vec3 at, facing_, peer, palm, floor_; in vec4 own, its; flat in vec2 across_, cell_; out vec4 color;

//: common

const float ROW = .66, APART = .6, ROUND = 24.;
uniform vec3 eye; uniform float zoom, tender, still, roll;
// The lamps: where they hang and which way they point, and for each its colour, how bright it is, how much wider it
// gets with every step, and how far it is to where it points.
uniform vec3 lampAt[7], lampTo[7]; uniform vec4 lamp[7];
// The light that the empty floor throws back at them: where it is, and how much.
uniform vec4 pool;

// How much of a lamp's light gets past whoever stands between it and this place. `p` is where that is on the floor if
// it were flat, and `l` the way to the lamp there. Everybody is a post with a head on it.
float past(vec3 p, vec3 l) {
  float flat_ = length(l.xz);
  if (flat_ < .05) return 1.;
  vec2 d = l.xz / flat_; float rise = l.y / flat_, light_ = 1.;
  for (int k = 0; k < 3; k++) {
    float s = .5 + .6 * float(k);
    if (p.y + rise * (s - .3) > 1.95) break;
    vec2 q = p.xz + d * s; float row = floor(q.y / ROW + .5), odd = .5 * mod(row, 2.), col = floor(q.x / APART - odd + .5);
    if (abs(row - cell_.y) + abs(col - cell_.x) < .5) continue;
    float id = hash(vec2(mod(col, ROUND) + 3.1, mod(row, 389.) + 7.7));
    vec2 c = vec2((col + odd) * APART, row * ROW) + vec2(id - .5, fract(id * 17.) - .5) * vec2(.3, .34) - p.xz;
    float along = dot(c, d), off = abs(c.x * d.y - c.y * d.x), high = p.y + rise * along, top = 1.72 - .58 * still;
    float wide = mix(.24, .10, smoothstep(top - .36, top - .24, high));
    light_ *= 1. - .94 * smoothstep(.1, .25, along) * smoothstep(wide + .05, wide - .05, off) * smoothstep(top + .05, top - .05, high);
  }
  return light_;
}

void main() {
  vec3 from = at - eye; float t = length(from);
  vec3 v = -from / t, n = normalize(facing_);
  // Whose it is, how loud their note is, which part it is (0 cloth, 1 skin, 2 hair) and how the beat is where they
  // stand; how much they hold a light up, how far they have come round to you,
  // how much of it is an arm, and how high on them it is.
  float id = own.x, loud = own.y, kind = own.z, beat = own.w, holds = its.x, mine = its.y, limb = its.z, high = its.w;
  // The inside of a sleeve or a hem takes no light: it showed as a broken line along every edge of cloth. Where a
  // joint folds, a patch of them can face the wrong way: it is no edge either, or it shone like an eye.
  bool inside = dot(n, v) < 0. && !gl_FrontFacing;
  if (inside) n = -n;
  float edge = 1. - min(1., abs(dot(n, v)));
  edge = inside ? 0. : edge * edge * edge * edge;
  // An arm is thin: lit like a body it is all edge, a tube of light. Hair is all tips, and each would light up by
  // itself. And far away an edge is as wide as a head, so there it is fainter.
  edge *= (1. - .4 * limb) * (kind > 1.5 ? .6 : 1.) * mix(1., .5, smoothstep(5., 15., t)) * (.45 + .55 * smoothstep(-.3, .7, n.y));
  // What they wear: some of it takes the light and some of it hardly.
  float takes = kind > 1.5 ? .13 : kind > .5 ? .42 : .10 + .36 * fract(id * 71.);
  vec3 col = vec3(0.);
  vec2 upward = vec2(-across_.y, across_.x);
  for (int i = ZERO; i < 7; i++) {
    if (lamp[i].y < .004) continue;
    vec3 w = at - lampAt[i]; float a = dot(w, lampTo[i]);
    if (a < .1) continue;
    float off = length(w - lampTo[i] * a) / (.06 + a * lamp[i].z);
    vec3 l = -w / length(w);
    // The lamp itself is seen from everywhere, a little: that is the line round everybody who stands against it.
    float spill = edge * (.020 + .035 * roll) * max(0., .2 - dot(l, v)) * smoothstep(-.1, .8, n.y);
    float cone = smoothstep(1.15, .45, off);
    float lit = spill;
    if (cone > .003) {
      float gets = past(floor_, vec3(dot(l.xy, across_), dot(l.xy, upward), l.z));
      float falls = max(0., dot(n, l)), behind = smoothstep(-.3, .8, -dot(l, v));
      lit += cone * gets * (falls * (takes + edge * .6) + edge * behind * 1.1);
    }
    col += hue(lamp[i].x) * lit * lamp[i].y * 6.5;
  }
  if (pool.w > .004) {
    vec3 l = pool.xyz - at; float far = length(l); l /= far;
    col += hue(lamp[3].x) * pool.w * (max(0., dot(n, l)) * takes * .16 + edge * .22) / (1. + far * far * .12);
  }
  // The smoke between you and them takes some of it, and right in front of the lens they are shapes.
  col *= .22 + .78 * smoothstep(.9, 3.2, t);
  // Whoever's note is playing glows at the edge in its colour.
  col += hue(fract(id * 3.)) * loud * edge * (.4 + beat) * (1. - .6 * tender) * (1. - .7 * roll) * smoothstep(1., 6., t);
  // Between them, below the hips, it is dark: a floor full of lit legs and shoes looked like a shop window.
  col *= smoothstep(mix(.45, .95, still), mix(1.15, 1.42, still), high);
  // The light somebody holds up is as small as a phone's, and never smaller than a pixel.
  float dot_ = t / (zoom * min(size.x, size.y)), bulb = max(.030, dot_ * 2.6);
  col += mix(vec3(1., .94, .82), hue(.5), .15) * holds * (1. - smoothstep(bulb * .6, bulb, length(palm - vec3(0., -.075, 0.)))) * (2.6 + .8 * sin(id * 90. + time * .7)) * min(1., .05 / bulb);
  // Whoever looks at you has two faint points of light to look out of, and no mouth.
  float wide = clamp(dot_ * 17., .055, .15);
  float off_ = min(distance(peer, vec3(.39, .08, .917)), distance(peer, vec3(-.39, .08, .917)));
  col += vec3(1., .62, .36) * .8 * (1. - smoothstep(wide * .55, wide * 1.36, off_)) * mine;
  col *= exp(-t * .06) * smoothstep(22., 15., t) * smoothstep(.06, .4, t);
  // How far away it is goes along, for the smoke that is drawn over it.
  color = vec4(max(col, 0.), t);
}
