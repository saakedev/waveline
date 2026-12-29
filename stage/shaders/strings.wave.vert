#version 300 es
precision highp float;

//: common

out float across; out vec3 tone; out float thick;
uniform float motion, count, samples, strength;
// How far the strings are apart, 1 as usual and 0 for one line, and how far they are folded into the loop.
uniform float open, knot;
// Seconds since a kick, and how hard it was. And the sound's own shape, left and right.
uniform vec2 plucks[4], trace[64];
const float TAU = 6.2831853;

// The line through its points, without corners.
vec2 traced(float x) {
  float at = clamp(x, 0., 1.) * 63.; int i = int(at); float f = at - float(i), g = 1. - f;
  return (trace[max(i - 1, 0)] * g * g * g + trace[i] * (3. * f * f * f - 6. * f * f + 4.)
    + trace[min(i + 1, 63)] * (3. * g * g * g - 6. * g * g + 4.) + trace[min(i + 2, 63)] * f * f * f) / 6.;
}
// A string that is plucked in the middle: the bend splits, half of it runs to either end, turns over there and comes
// back. One end to the other takes it a second. The loop has no ends, so there it only goes round.
float plucked(float s, float lane) {
  float from = abs(s - .5), sum = 0.;
  for (int i = 0; i < 4; i++) {
    float age = plucks[i].x - abs(lane) * .05;
    if (age < 0. || age > 2.2) continue;
    float way = mod(age, 1.), at = min(way, 1. - way), over_ = 1. - 2. * mod(floor(age + .5), 2.);
    float x = (from - at) / (.050 + .025 * age);
    sum += (1. - 1.1 * x * x) * exp(-x * x) * mix(over_, 1., knot) * plucks[i].y * exp(-age * 2.3);
  }
  return sum;
}
// A family of strings seen in perspective. Adjacent strings hear different
// pitches and successive moments, with the nearest string carrying the stereo trace.
vec3 strand(float s, float u, vec2 note) {
  float x = s * 2. - 1., lane = 2. * u - 1.;
  float t = travel * .42 * motion;
  float a = (2.1 + .9 * tension) * x + 1.45 * t + lane * 2.6;
  float breath = sin(TAU * s) * cos(1.9 * x - t);
  float width = (.16 + .28 * note.y + .12 * energy + .16 * hits.y) * open;
  float envelope = max(0., 1. - x * x);
  vec2 sound = traced(s);
  float line = 1. - smoothstep(.10, .75, open);
  // The nearer the middle, the more it is the sound itself. As one line, all of them are.
  float voice = mix(.03 + .13 * exp(-abs(lane) * 8.), .17, line);
  float wave = mix(sound.x, sound.y, u) * voice;
  float pulse = plucked(s, lane) * motion * mix(.12 + .07 * abs(lane), .05, line);
  // Under tension a string is straight.
  float slack = .30 + .70 * smoothstep(0., .9, open);
  float bend = ((.26 + .20 * motion * bass) * sin(3.3 * x + t) + .11 * breath) * slack;
  float fold = .38 * cos(a + lane * .9) * envelope * min(open, 1.2);
  vec3 ribbon = vec3(x * 1.20, bend + width * sin(a) + .07 * lane * open, fold);
  ribbon.y += wave * smoothstep(0., .12, min(s, 1. - s)) + pulse + .11 * sin(8. * x - t * 2. + lane * 2.) * note.y * min(open, 1.);
  ribbon.z += (sound.x - sound.y) * .10 * envelope;
  if (knot < .001) return ribbon;

  // On a phrase change the open ribbon folds through itself like an XY
  // trace. The two lobes lie at different depths where they cross. Its ends meet, so nothing here may tell them apart.
  float theta = TAU * s + .28 * t + .27 * lane * open;
  float radius = .68 + (.23 * lane + .11 * note.y) * open + .10 * plucked(s, lane) * motion;
  vec3 loop = vec3(sin(theta), .59 * sin(2. * theta + .36 * sin(t * .73)), .63 * cos(theta)) * radius;
  loop.y += wave * smoothstep(0., .10, min(s, 1. - s)) + .08 * cos(3. * theta + 1.45 * t + lane * 3.5) * lane * open;
  loop.xy = turn(.25 * sin(t * .55) + .18 * lane * open) * loop.xy;
  loop.x *= min(1.24, size.y / size.x * 1.28);
  return mix(ribbon, loop, knot);
}
// What a string hears, without the corners there are between two pictures of the past.
vec2 softly(float band, float age) {
  return heard(band, age + .034) * .25 + heard(band, age + .017) * .25 + heard(band, age) * .25 + heard(band, max(0., age - .017)) * .25;
}

void main() {
  float s = float(gl_VertexID / 2) / (samples - 1.);
  float u = (float(gl_InstanceID) + .5) / count;
  float band = .04 + .92 * u;
  vec2 note = softly(band, abs(s - .5) * .68 + u * .30);
  vec3 p = strand(s, u, note);
  vec3 q = strand(s + 1. / (samples - 1.), u, note);
  float z = max(.52, 1. - p.z * .42);
  vec2 normal = normalize(((q.xy / max(.52, 1. - q.z * .42) - p.xy / z) * size) + 1e-5);
  float side = float(gl_VertexID % 2) * 2. - 1.;
  float lead = 1. - smoothstep(.005, .065, abs(u - .5));
  float w = (.74 + .6 * note.y + .82 * lead) * max(.68, unit) / z;
  vec2 out_ = p.xy / z + vec2(-normal.y,normal.x) * side * w * 2. / size;
  gl_Position = vec4(out_, 0., 1.);
  float fade = mix(smoothstep(0., .065, min(s,1.-s)), 1., smoothstep(.75, 1., knot));
  float shimmer = .46 + .54 * pow(.5 + .5 * cos(TAU * s + u * 17. - travel * .7), 3.);
  float lit = (.08 + .20 * note.x + .57 * note.y + .45 * lead) * shimmer;
  // As one line they lie on top of each other: together they may only be a little brighter than the nearest one is.
  lit *= mix(.07 + .30 * lead, 1., smoothstep(.04, .65, open));
  vec3 strandColor = mix(hue(band), hue(.5 + .4 * cos(TAU * s)), .23);
  tone = mix(strandColor, vec3(1., .95, .87), lead * .50) * lit * strength * fade * clamp(1. + p.z, .30, 1.25);
  across = side;
  thick = .12 * note.y;
}
