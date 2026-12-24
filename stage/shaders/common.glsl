uniform sampler2D history; uniform float head; uniform vec3 light[5];
uniform vec2 size; uniform float time, unit, kick, level, bass, mid, treble, calm, energy, rest, cue, centre, tension, drop, chapter, travel;
uniform vec3 hits; uniform sampler2D wave;

float hash(vec2 p) { p = fract(p * vec2(123.34, 456.21)); p += dot(p, p + 45.32); return fract(p.x * p.y); }
float hash1(float n) { return fract(sin(n * 91.3458) * 47453.5453); }
float noise(vec2 p) {
  vec2 i = floor(p), f = fract(p);
  f = f * f * (3. - 2. * f);
  return mix(mix(hash(i), hash(i + vec2(1, 0)), f.x), mix(hash(i + vec2(0, 1)), hash(i + vec2(1, 1)), f.x), f.y);
}
float fbm(vec2 p) {
  float sum = 0., amount = .5;
  for (int i = 0; i < 5; i++) { sum += amount * noise(p); p = mat2(1.6, 1.2, -1.2, 1.6) * p; amount *= .5; }
  return sum;
}
// Start loops at ZERO when they call something long. It is always 0, but Windows' shader compiler cannot know that, and
// so it does not copy the loop out turn by turn: with copies a scene can take half a minute to open for the first time.
#define ZERO min(0, int(time))
// The corners of a pyramid, for feeling out which way a surface faces: call the distance once, in a loop.
vec3 corner(int i) { return vec3(((i + 3) >> 1) & 1, (i >> 1) & 1, i & 1) * 2. - 1.; }
mat2 turn(float a) { float c = cos(a), s = sin(a); return mat2(c, s, -s, c); }

// x: how loud a pitch was, y: how far it stood out. band 0 low to 1 high, age in seconds.
vec2 heard(float band, float age) {
  float x = clamp(band, 0., 1.) * 63.;
  float row = head - clamp(age, 0., 4.) * 60.0;
  float lowRow = floor(row), lowX = floor(x);
  int r0 = int(mod(lowRow, 256.)), r1 = int(mod(lowRow + 1., 256.));
  if (lowRow + 1. > head) r1 = r0;
  int x0 = int(lowX), x1 = min(63, x0 + 1);
  vec2 a = mix(texelFetch(history, ivec2(x0, r0), 0).xy, texelFetch(history, ivec2(x1, r0), 0).xy, x - lowX);
  vec2 b = mix(texelFetch(history, ivec2(x0, r1), 0).xy, texelFetch(history, ivec2(x1, r1), 0).xy, x - lowX);
  return mix(a, b, row - lowRow);
}
// The shape of the sound itself right now, -1 to 1. side 0 left, 1 right.
float shape(float x, int side) {
  float at = clamp(x, 0., 1.) * 1023.;
  int low = int(at);
  return mix(texelFetch(wave, ivec2(low, side), 0).x, texelFetch(wave, ivec2(min(1023, low + 1), side), 0).x, at - float(low));
}
vec3 hue(float band) {
  float x = clamp(band, 0., .9999) * 4.;
  int i = int(x);
  return mix(light[i], light[i + 1], x - float(i));
}
