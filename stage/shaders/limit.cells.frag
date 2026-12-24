#version 300 es
precision highp float; precision highp int;
const float UP = 1., DOWN = .5;
bool is(float way, float which) { return abs(way - which) < .1; }
vec3 linear(vec3 c) { return mix(c / 12.92, pow((c + .055) / 1.055, vec3(2.4)), step(.04045, c)); }
const vec2 STEP = vec2(75., 42.) / 8.;

uniform sampler2D picture, bright, red, marks, brights, reds; uniform float dt; uniform bool first;
layout(location = 0) out vec4 bright_; layout(location = 1) out vec4 red_; layout(location = 2) out vec4 marks_;
bool spent(vec4 view) {
  // x, y and z are how long ago it brightened, w how long ago it darkened. Three times is enough, but the
  // third may finish, unless they came so fast that the next one would slip in with it.
  return view.z * 2. < 1.25 && !(view.x < view.w && view.x * 2. < .1 && (view.y - view.x) * 2. > .12);
}
void follow(float now, float by, inout vec4 cell, inout vec2 since) {
  if (!is(cell.z, UP) && now - cell.x >= by && cell.x < .8) { cell = vec4(now, now, UP, cell.w); since.x = 0.; }
  else if (!is(cell.z, DOWN) && cell.y - now >= by && now < .8) { cell = vec4(now, now, DOWN, cell.w); since.y = 0.; }
  else { cell.x = min(cell.x, now); cell.y = max(cell.y, now); }
}
void main() {
  ivec2 at = ivec2(gl_FragCoord.xy);
  vec3 c = vec3(0.);
  for (int y = 0; y < 6; y++) for (int x = 0; x < 6; x++)
    c += linear(textureLod(picture, (vec2(at) + (vec2(x, y) + .5) / 6.) / vec2(112., 63.), 0.).rgb);
  c /= 36.;
  float now = dot(c, vec3(.2126, .7152, .0722));
  // Only pure red counts. It counts gradually, or grains that hover around that line would look like flashes.
  float hot = max(0., c.r - c.g - c.b) * smoothstep(.7, .8, c.r / max(c.r + c.g + c.b, 1e-4));
  if (first) { bright_ = vec4(now, now, 0., 1.); red_ = vec4(hot, hot, 0., 0.); marks_ = vec4(1.); return; }
  bright_ = texelFetch(bright, at, 0); red_ = texelFetch(red, at, 0);
  marks_ = min(texelFetch(marks, at, 0) + dt / 2., vec4(1.));
  // Every stretch this spot lies in has a say. When many are held they are held as one: let go one by one, they would
  // flicker between them. Red is always held everywhere at once, so that no edge shows.
  float hold = 0.;
  vec2 many = vec2(0.);
  for (int y = 0; y < 9; y++) for (int x = 0; x < 9; x++) {
    vec2 low = vec2(x, y) * STEP - 1.;
    bvec2 over = bvec2(spent(texelFetch(brights, ivec2(x, y), 0)), texelFetch(reds, ivec2(x, y), 0).z * 2. < 1.25);
    many += vec2(over);
    // Inside a stretch it holds fully. Around it, it fades away, or its edge would show as a box.
    vec2 beyond = max(max(low - vec2(at), vec2(at) - low - vec2(38., 22.)), 0.);
    if (over.x) hold = max(hold, 1. - smoothstep(0., 12., length(beyond)));
  }
  if (many.x > 24.3) hold = 1.;
  float gain = 1.;
  if (hold > 0. && !is(bright_.z, UP)) gain = mix(1., min(1., (bright_.x + .02) / max(now, 1e-4)), hold);
  // Let go softly, not with a jump.
  gain = clamp(min(gain, bright_.w + dt * 6.), 0., 1.);
  follow(now * gain, .08, bright_, marks_.xy);
  // Red is not darkened, only kept from being pure, for only pure red counts.
  float mute = clamp(many.y > .5 ? red_.w + dt * 10. : red_.w - dt * 3., 0., 1.);
  // What counts is the red as it came, or letting go of it would look like the next flash.
  follow(hot * gain, .055, red_, marks_.zw);
  bright_.w = gain; red_.w = mute;
}
