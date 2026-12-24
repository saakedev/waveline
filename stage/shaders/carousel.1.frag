#version 300 es
precision highp float;
in vec2 uv; out vec4 color;

//: common

uniform vec3 shadows; // how far they have run, how much the stripes are wound, how loose everything is
uniform float stareAll, restMix, detail;
const float TENT = 6.2;
// The colour the cloth has in a direction. The ride is lit by it as well.
// The colours of a light do not close into a circle, so they go there and back.
vec3 there(float x) { return hue(abs(fract(x) * 2. - 1.)); }
vec3 cloth(float around, float up_) { return mix(there(around + travel * .01 + up_ * .18), there(around * 2. - travel * .007 + .2), .35); }

// Smooth steady spectrum bulb response using heard(band, age) — never blinks!
float bulbSpectrum(float band, float ageOffset) {
  vec2 h0 = heard(band, clamp(ageOffset, 0., 3.2));
  vec2 h1 = heard(band, clamp(ageOffset + .32, 0., 3.2));
  return clamp(.26 + ((h0.x + h1.x) * .28 + (h0.y + h1.y) * .22) * .88, .18, 1.25);
}

float seg(vec2 p, vec2 a, vec2 b, float ra, float rb) { p -= a; b -= a; float h = clamp(dot(p, b) / dot(b, b), 0., 1.); return length(p - b * h) - mix(ra, rb, h); }
float shadowRide(vec2 p, float step_, float id) {
  float d = min(seg(p, vec2(-.34, .06), vec2(.28, .02), .19, .17), seg(p, vec2(.27, .06), vec2(.50, .44), .15, .085));
  d = min(d, seg(p, vec2(.50, .47), vec2(.76, .30), .085, .045));
  d = min(d, seg(p, vec2(.48, .50), vec2(.45, .66), .035, .006));
  d = min(d, seg(p, vec2(.62, .30), vec2(.74, .18 - .05 * sin(step_)), .04, .025));
  d = min(d, seg(p, vec2(-.46, .12), vec2(-.84, .02 + .10 * sin(step_ + 1.)), .07, .015));
  for (int i = ZERO; i < 4; i++) {
    float f = float(i), hind = step(1.5, f), a = step_ + f * .7 + hind * 2.2, sw = sin(a), lift = max(0., cos(a));
    vec2 hip = vec2(mix(.26, -.38, hind), -.02), knee = hip + vec2(.26 * sw + mix(.06, -.04, hind), -.27 + .07 * abs(sw)), hoof = knee + vec2(mix(-.20, .10, hind) * lift + .10 * sw, -.30 + .16 * lift);
    d = min(d, min(seg(p, hip, knee, .08, .036), seg(p, knee, hoof, .034, .024)));
  }
  // Whoever rides it is thinner than they ought to be, and holds their arms up.
  float wave_ = .06 * sin(step_ * .5 + id * 9.);
  d = min(d, seg(p, vec2(-.06, .14), vec2(-.10 + wave_, .60), .15, .055));
  d = min(d, length(p - vec2(-.11 + wave_ * 1.4, .74)) - .085);
  d = min(d, min(seg(p, vec2(-.09, .56), vec2(.10, .84 + wave_), .035, .018), seg(p, vec2(-.10, .56), vec2(-.32, .82 - wave_), .035, .018)));
  return d;
}
void main() {
  if (detail < 0.) { color = vec4(cloth(uv.x, uv.y), 1.); return; }
  float a = uv.x, h = uv.y, up_ = h * 1.5707963;
  vec3 p = TENT * vec3(-cos(a * 6.2831853) * cos(up_), sin(up_), -sin(a * 6.2831853) * cos(up_));
  float wound = a + shadows.y * h * (.35 + h), w = fract(wound * 9.), edge = abs(w - .5), soft = .012 + .05 * h * h;
  float light_ = smoothstep(.25 - soft, .25 + soft, edge);
  float pleat = 1. - (.12 + .26 * detail) * (1. - .8 * shadows.z) * (1. - cos(wound * 6.2831853 * 54.)) * smoothstep(.75, .3, h), old = .55 + .45 * noise(p.xz * 1.5 + vec2(p.y, -.6 * p.y)) * (.6 + .8 * noise(p.zx * .45 + vec2(3., .5 * p.y)));
  // What is heard climbs the cloth from the ground.
  float band = abs(fract(wound * 2.) * 2. - 1.), loud = heard(band, h * 1.7).y;
  vec3 col = cloth(wound + (light_ > .5 ? 0. : .37), h + (light_ > .5 ? 0. : .5)) * mix(mix(mix(.015, .17, smoothstep(.62, .12, h)), .22, shadows.z), .34 + .34 * loud * (1. - .7 * shadows.z), light_) * (1. + .15 * shadows.z) * pleat * old;
  // The lamp is in the middle of the ride: bright at the height of the horses, dim at the top.
  col *= (.30 + .95 * smoothstep(.62, .10, h)) * smoothstep(-.02, .07, h);
  // Bulbs along the seams.
  float seam = (abs(edge - .25) < .125 ? edge - .25 : 9.) / 9. * 6.2831853 * TENT * cos(h * 1.5707963), n = h * 26., along = (fract(n) - .5) * TENT * 1.5707963 / 26.;
  float dd = (seam * seam + along * along) / .0030, lit = bulbSpectrum(band, floor(n) * .055);
  col += hue(fract(band * .8 + .1)) * (exp(-dd) * 2.6 + exp(-dd * .10) * .10) * lit * step(h, .86) * detail;
  // Two lamps, so every shadow has two edges of different colour.
  if (h < .56) {
    float cell = a * 7. - shadows.x, id = mod(floor(cell), 7.); // the same seven all the way round, or one is cut where the circle closes
    vec2 q = vec2((.5 - fract(cell)) * 6.2831853 * TENT / 7., h * TENT * 1.5707963) - vec2(0., 1.62 + .16 * sin(shadows.x * 19. + id * 2.));
    q /= 2.05 + .30 * shadows.z;
    q.x += .10 * sin(q.y * 5. + travel * .6) * shadows.z;
    float gait = shadows.x * 40. + id * 2.4, blur = .020 + .03 * h; vec2 seen_ = vec2(0.);
    for (int i = ZERO; i < 2; i++) { float f = float(i), d = shadowRide(q * (1. - .06 * f) + vec2(.055, -.02) * f, gait, id); seen_[i] = smoothstep(-blur, blur, d); }
    col *= mix(vec3(.015), vec3(1.), .5 * (seen_.x + seen_.y));
    col += max(0., seen_.x - seen_.y) * hue(.92) * .30 + max(0., seen_.y - seen_.x) * hue(.15) * .30;
    vec2 look = vec2(abs(q.x + .11 - .06 * sin(gait * .5 + id * 9.) * 1.4) - .030, q.y - .75);
    col += mix(vec3(1.), hue(.5), .4) * smoothstep(.016, .006, length(look)) * stareAll * 1.6;
  }
  color = vec4(max(col, 0.) * (1. - restMix * .6), 1.);
}
