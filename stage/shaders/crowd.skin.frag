#version 300 es
precision highp float;
in vec3 at, facing_, peer; in vec4 own, its; out vec4 color;

//: common

uniform vec3 eye, stage_; uniform float zoom;

void main() {
  vec3 from = at - eye; float t = length(from);
  vec3 v = -from / t, n = normalize(facing_);
  // Whose it is, how loud their note is, which part it is (0 cloth, 1 skin, 2 hair) and how the beat is where they
  // stand; how much of it is a hand, how far they have come round to you, how much of it is an arm, and how high
  // on them it is.
  float watches = step(1.5, its.y);
  float id = own.x, loud = own.y, kind = own.z, ring_ = own.w, hand = its.x, mine = its.y - 2. * watches, limb = its.z, high = its.w;
  // Nobody has a face, and nothing about them asks to be looked at: they are dark shapes, and only their edges take
  // the light. The inside of a sleeve or a hem takes none: it showed as a broken line along every edge of cloth.
  // Where a joint folds, a patch of them can face the wrong way: it is no edge either, or it shone like an eye.
  bool inside = dot(n, v) < 0. && !gl_FrontFacing;
  if (inside) n = -n;
  float edge = inside ? 0. : pow(1. - abs(dot(n, v)), 5.);
  // An arm is thin: lit like a body it is all edge, a tube of light. Hair is all tips, and each would light up by
  // itself. And far away an edge is as wide as a head, so there it is fainter. The lights hang high, so it is the
  // top of a head and of a shoulder that they catch: lit all the way round, the heads at the back of the room were
  // a field of pale balls.
  edge *= (1. - .4 * limb) * (kind > 1.5 ? .6 : 1.) * mix(1., .5, smoothstep(5., 15., t)) * (.45 + .55 * smoothstep(-.3, .7, n.y));
  vec3 col = vec3(0.), glow = vec3(0.);
  // The stage is behind them and draws their edges, in the colours of its lights.
  for (int i = 0; i < 3; i++) {
    float f = float(i) - 1.;
    vec3 to = stage_ + vec3(f * 7., 1.5 - abs(f), 0.) - at; float gone = length(to); to /= gone;
    vec3 c = hue(.5 + .42 * f) * 3.2 / (1. + gone * .12);
    col += c * (edge * .75 + .006) * max(0., dot(n, to) * .7 + .3) * smoothstep(-.35, .75, -dot(v, to) * .6 + dot(n, to) * .5);
    glow += c;
  }
  // Dark shapes against the light. The nearest are almost lost; further in, the haze of the room takes them.
  float near = .12 + .88 * smoothstep(1., 6., t);
  col *= near * (1.3 + 2. * ring_);
  col += glow * .007 * smoothstep(1.5, 10., t);
  // Whoever's note is playing glows at the edge in its colour.
  col += hue(fract(id * 3.)) * loud * edge * 3.2 * near;
  // The light comes over their heads. Between them, below the hips, it is dark: a floor full of lit legs and shoes
  // looked like a shop window.
  col *= smoothstep(.55, 1.2, high);
  // A hand held up in the quiet is a small light.
  col += vec3(1., .9, .7) * hand * smoothstep(.35, .8, rest) * step(.72, fract(id * 91.)) * .9;
  // Whoever has turned round has two faint points of light to look out of, and no mouth.
  vec3 look_ = vec3(.39, .08, .917);
  // How large a pixel is on their face. The eyes of the one who watches are never smaller than one, or they would come
  // and go in a small picture.
  float dot_ = t * 20. / (zoom * min(size.x, size.y)), wide = mix(.055, clamp(dot_ * .85, .062, .19), watches);
  float off_ = min(distance(peer, look_), distance(peer, look_ * vec3(-1., 1., 1.)));
  float eyes = (1. - smoothstep(wide * .55, wide * 1.36, off_)) * mine;
  col *= 1. - .72 * mine;
  vec3 gaze = vec3(1., .48, .27) * (.86 - .30 * smoothstep(1., 4., t));
  // The one who watches is cold and does not change with the music, which everything round them does. No light of the
  // stage gets to them: there is one thin line round their head and shoulders, and the eyes.
  float line = inside ? 0. : pow(1. - abs(dot(n, v)), 2.6) * (.35 + .65 * smoothstep(-.2, .8, n.y)) * smoothstep(.5, 1.35, high);
  gaze = mix(gaze, vec3(.60, .85, 1.) * 1.35, watches);
  col *= 1. - .85 * mine * watches;
  col += vec3(.16, .27, .36) * line * mine * watches;
  col += gaze * eyes;
  col *= exp(-t * .09) * smoothstep(21., 15., t) * smoothstep(.06, .4, t);
  // How far away it is goes along, for the smoke that is drawn over it.
  color = vec4(max(col, 0.), t);
}
