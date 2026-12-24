#version 300 es
precision highp float; precision highp int;
const float UP = 1., DOWN = .5;
bool is(float way, float which) { return abs(way - which) < .1; }
vec3 linear(vec3 c) { return mix(c / 12.92, pow((c + .055) / 1.055, vec3(2.4)), step(.04045, c)); }
const vec2 STEP = vec2(75., 42.) / 8.;

uniform sampler2D marks, brights, reds; uniform float dt; uniform bool first;
layout(location = 0) out vec4 bright_; layout(location = 1) out vec4 red_;
void count(vec2 soon, vec2 near, float least, inout vec4 view) {
  // A quarter at the very same moment always counts, even when as much goes dark: that is a pattern turning over.
  // Over a sixth of a second, half the time of the slowest flash that is too fast, it counts when most of it goes one way.
  // Fast movement in many directions hovers around those lines, so it counts sooner than the rule asks.
  bool up = soon.x >= least || (near.x >= least && near.x > near.y * 1.3), down = soon.y >= least || (near.y >= least && near.y > near.x * 1.3);
  bool bright = view.x < view.w, dim = view.w < view.x;
  // When a pattern turns over, half of it brightens every time. It ends neither bright nor dark, so whatever comes next
  // counts: taken for bright, it would let one flash too many through.
  bool turned = soon.x >= least && soon.y >= least;
  if (turned) view = vec4(0., view.xy, 0.);
  else if (up && !bright) view = vec4(0., view.xy, view.w);
  else if (down && !dim) view.w = 0.;
}
void main() {
  ivec2 at = ivec2(gl_FragCoord.xy), corner = ivec2(round(vec2(at) * STEP));
  if (first) { bright_ = red_ = vec4(1.); return; }
  bright_ = min(texelFetch(brights, at, 0) + dt / 2., vec4(1.)); red_ = min(texelFetch(reds, at, 0) + dt / 2., vec4(1.));
  // What was part of the last change is not part of the next one.
  float slack = .002;
  vec4 since = vec4(vec2(min(bright_.x, bright_.w)), vec2(min(red_.x, red_.w))) - slack;
  vec4 soon = vec4(0.), near = vec4(0.);
  float moment = max(.045, dt * 1.5) / 2., sixth = max(.14, dt * 1.5) / 2.;
  for (int y = 0; y < 21; y++) for (int x = 0; x < 37; x++) {
    vec4 age = texelFetch(marks, corner + ivec2(x, y), 0);
    soon += vec4(lessThan(age, min(since, vec4(moment))));
    near += vec4(lessThan(age, min(since, vec4(sixth))));
  }
  soon /= 777.0; near /= 777.0;
  // Around a stretch that is held, some of what blinks is half held as well, and what is left of it may be too little for
  // any one stretch to count, yet enough together. So beside a held one, less is enough.
  float least = .17;
  for (int y = -2; y <= 2; y++) for (int x = -2; x <= 2; x++) {
    ivec2 beside = at + ivec2(x, y);
    if (beside != at && beside == clamp(beside, ivec2(0), ivec2(8)) && texelFetch(brights, beside, 0).z * 2. < 1.25) least = .1;
  }
  count(soon.xy, near.xy, least, bright_);
  count(soon.zw, near.zw, .17, red_);
}
