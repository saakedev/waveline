#version 300 es
precision highp float;
in vec3 at, facing_, peer, palm, floor_; in vec4 own, its, worn; flat in vec2 across_, cell_; out vec4 color;

//: common

const float ROW = .66, APART = .6, ROUND = 24.;
uniform vec3 eye; uniform float zoom, tender, still, roll, touch;
// The lamps: where they hang, which way they point and what light they give. And how much wider each gets with every
// step, and how far it is to where it points.
uniform vec3 lampAt[8], lampTo[8], tint[8]; uniform vec2 lamp[8];
// The light that the empty floor throws back at them: where it is, and how much.
uniform vec4 pool;

// How much of a lamp's light gets past whoever stands between it and this place. `p` is where that is on the floor if
// it were flat, and `l` the way to the lamp there. Everybody is a post with a head on it.
float past(vec3 p, vec3 l) {
  float flat_ = length(l.xz);
  if (flat_ < .05) return 1.;
  vec2 d = l.xz / flat_; float rise = l.y / flat_, light_ = 1.;
  for (int k = ZERO; k < 3; k++) {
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

// What somebody wears, by who they are. Most shirts are dark, some are light, a few have a colour or stripes.
vec3 shirt(float id, float high) {
  float one = fract(id * 71.), tone = one < .55 ? .035 + .09 * one : one < .78 ? .20 + .3 * (one - .55) : .52 + .6 * (one - .78);
  vec3 dyed = mix(vec3(1.), .55 + .45 * cos(6.28 * (fract(id * 13.) + vec3(0., .33, .67))), step(.5, fract(id * 29.)) * .7);
  float stripes = step(.86, fract(id * 43.)) * step(.5, fract(high * 13.));
  return dyed * mix(tone, .62 - tone, stripes);
}
vec3 skin(float id) {
  float one = fract(id * 97.) * 4.;
  return one < 1. ? mix(vec3(.15, .075, .042), vec3(.27, .145, .085), one) : one < 2. ? mix(vec3(.27, .145, .085), vec3(.44, .26, .165), one - 1.)
    : one < 3. ? mix(vec3(.44, .26, .165), vec3(.60, .39, .27), one - 2.) : mix(vec3(.60, .39, .27), vec3(.74, .52, .40), one - 3.);
}

void main() {
  vec3 from = at - eye; float t = length(from);
  // Whoever is so near that they would cover everything comes apart into dots.
  if (t < 1.05 && hash(floor(gl_FragCoord.xy) + 7.) > smoothstep(.55, 1.05, t)) discard;
  vec3 v = -from / t, n = normalize(facing_);
  // Whose it is, how loud their note is, which part it is (0 cloth, 1 skin, 2 hair) and how the beat is where they
  // stand; how much they hold a light up, how far they have come round to you, how much of it is an arm, and how high
  // on them it is.
  float id = own.x, loud = own.y, kind = own.z, beat = own.w, holds = its.x, mine = its.y, limb = its.z, high = its.w;
  // The inside of a sleeve or a hem takes no light: it showed as a broken line along every edge of cloth. Where a
  // joint folds, a patch of them can face the wrong way: it is no edge either, or it shone like an eye.
  bool inside = dot(n, v) < 0. && !gl_FrontFacing;
  if (inside) n = -n;

  // Cloth, skin or hair. A sleeve is short or long or not there at all. Whatever is under a shirt is a shirt.
  float cut = fract(id * 37.), sleeve = cut < .24 ? 1.93 : cut < .88 ? .42 + .5 * fract(id * 59.) : .10, arm = worn.w, tall = worn.y;
  bool hair = kind > 1.5, covered = !hair && arm < sleeve, legs = covered && arm < 0. && tall < .93;
  vec3 takes; float shine = 0., soft = 0.;
  if (hair) {
    takes = mix(vec3(.022, .017, .014), vec3(.20, .12, .05), step(.9, fract(id * 83.)));
  } else if (covered) {
    takes = legs ? mix(vec3(.03), vec3(.035, .05, .10), step(.5, fract(id * 19.))) * (.7 + fract(id * 61.)) : shirt(id, tall);
    // Folds, and the shadow under a hem.
    vec3 w = worn.xyz * vec3(15., 9., 15.) + id * 40.;
    vec3 fold = vec3(noise(w.xy + w.z * .6), noise(w.zy * 1.1 + 9.), noise(w.xz + w.y * .5 + 17.)) - .5;
    n = normalize(n + fold * (legs ? .7 : .55) * smoothstep(9., 4., t));
    takes *= 1. - .6 * smoothstep(.05, .0, abs(arm - sleeve)) - .7 * step(arm, 0.) * smoothstep(.02, .0, abs(tall - .93));
    soft = 1.;
  } else {
    takes = skin(id);
    shine = 1.;
  }
  float edge = 1. - min(1., abs(dot(n, v)));
  edge = inside ? 0. : edge * edge * edge * edge;
  // An arm is thin: lit like a body it is all edge, a tube of light. And far away an edge is as wide as a head, so
  // there it is fainter.
  edge *= (1. - .4 * limb) * mix(1., .5, smoothstep(5., 15., t)) * (.45 + .55 * smoothstep(-.3, .7, n.y));
  // How much an edge takes: light shines through hair, cloth has fluff on it, skin is smooth.
  vec3 rim = hair ? vec3(.34) + takes : soft > .5 ? .16 + takes * .8 : .12 + takes * .7;

  vec3 col = vec3(0.);
  vec2 upward = vec2(-across_.y, across_.x);
  for (int i = ZERO; i < 8; i++) {
    float bright = max(tint[i].x, max(tint[i].y, tint[i].z));
    if (bright < .004) continue;
    vec3 w = at - lampAt[i], lit = vec3(0.), l = -w / length(w); float a = dot(w, lampTo[i]);
    // Where the lamp falls everybody throws some of it on, and whoever stands close by gets a little of its colour.
    vec3 patch_ = lampAt[i] + lampTo[i] * (lamp[i].y - .3) - at; float far = dot(patch_, patch_);
    lit += (takes * (.55 + .45 * dot(n, patch_) / sqrt(far + .01)) * .5 + rim * edge * 1.3) * (.09 + .10 * roll) / (1. + far * .12 + far * far * mix(.05, .014, roll));
    // And the lamp itself is seen from everywhere: that is the line round everybody who stands against it.
    lit += rim * edge * .06 * max(0., .2 - dot(l, v));
    float cone = a < .1 ? 0. : smoothstep(1.15, .45, length(w - lampTo[i] * a) / (.06 + a * lamp[i].x));
    if (cone > .003) {
      float gets = past(floor_, vec3(dot(l.xy, across_), dot(l.xy, upward), l.z)), falls = dot(n, l), behind = smoothstep(-.3, .8, -dot(l, v));
      // Cloth is matt and light goes a little round it, skin is not and has a small shine.
      float round_ = soft > .5 ? max(0., falls * .8 + .2) : max(0., falls);
      vec3 half_ = normalize(l + v); float gloss = shine * pow(max(0., dot(n, half_)), 22.) * .22;
      lit += cone * gets * (takes * round_ * 1.25 + gloss * max(0., falls) + rim * edge * (behind * 1.9 + max(0., falls) * .7));
    }
    // A lamp of one colour shows nothing but that colour. A little of it is white, or nobody wears anything.
    col += mix(tint[i], vec3(bright), .10) * lit * 6.;
  }
  if (pool.w > .004) {
    vec3 l = pool.xyz - at; float far = length(l); l /= far;
    col += tint[3] * pool.w * (max(0., dot(n, l)) * takes * .5 + rim * edge * .5) / (1. + far * far * (.12 + far * .10));
  }
  // The smoke between you and them takes some of it, and right in front of the lens they are shapes.
  col *= .34 + .66 * smoothstep(1.2, 3.2, t);
  // Whoever's note is playing glows at the edge in its colour.
  col += hue(fract(id * 3.)) * loud * edge * (.3 + .7 * beat) * (1. - .6 * tender) * (1. - .7 * roll) * smoothstep(1., 6., t) * .7;
  // Between them, below the hips, it is dark: a floor full of lit legs and shoes looked like a shop window.
  col *= smoothstep(mix(.62, .75, still), mix(1.25, 1.30, still), high);
  // The light somebody holds up is as small as a phone's, and never smaller than a pixel.
  float dot_ = t / (zoom * min(size.x, size.y)), bulb = max(.042, dot_ * 2.8);
  col += mix(vec3(1., .94, .82), hue(.5), .15) * holds * (1. - smoothstep(bulb * .6, bulb, length((palm - vec3(0., -.075, 0.)) * vec3(.55, 1., 1.)))) * (2.4 + .8 * sin(id * 90. + time * .7) + 1.6 * touch * fract(id * 41.)) * min(1., .07 / bulb);
  // Whoever looks at you has two faint points of light to look out of, and no mouth.
  float wide = clamp(dot_ * 17., .055, .15);
  float off_ = min(distance(peer, vec3(.39, .08, .917)), distance(peer, vec3(-.39, .08, .917)));
  col += vec3(1., .62, .36) * .8 * (1. - smoothstep(wide * .55, wide * 1.36, off_)) * mine;
  col *= exp(-t * .05) * smoothstep(21., 10., t);
  // How far away it is goes along, for the smoke that is drawn over it.
  color = vec4(max(col, 0.), t);
}
