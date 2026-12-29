#version 300 es
precision highp float;

//: common
//: planet

uniform float grains, round_, spin;
// The sound's own shape, left and right.
uniform vec2 trace[64];
out vec3 tone; out float soft;
// Where on the way out the wave lies.
const float WAVE = .29;
// The line through its points, without corners.
vec2 traced(float x) {
  float at = clamp(x, 0., 1.) * 63.; int i = int(at); float f = at - float(i), g = 1. - f;
  return (trace[max(i - 1, 0)] * g * g * g + trace[i] * (3. * f * f * f - 6. * f * f + 4.)
    + trace[min(i + 1, 63)] * (3. * g * g * g - 6. * g * g + 4.) + trace[min(i + 2, 63)] * f * f * f) / 6.;
}
// How much there is of the rings so far out, 0 to 1 on the way: broad bands, a wide gap, fine grooves.
float bands(float x) {
  float gap = smoothstep(.012, .03, abs(x - .56)) * smoothstep(.006, .016, abs(x - .80));
  float broad = smoothstep(0., .10, x) * (1. - smoothstep(.93, 1., x)) * mix(.45, 1., smoothstep(.16, .22, x)) * mix(1., .6, smoothstep(.56, .60, x));
  return broad * gap * (.55 + .45 * noise(vec2(x * 90., 3.)));
}
void main() {
  vec4 chance = dice(gl_VertexID, 2u);
  float x = chance.x, other = chance.y, third = chance.z;
  float much = bands(x);
  float r = mix(.74, 1.36, x);
  // What is near the planet goes round faster than what is far, and nobody holds it together: this is Kepler's third law.
  float around = other * 6.28318 + round_ * pow(.74 / r, 1.5);
  // Each ring hears its own pitch: the lowest are the nearest.
  vec2 h = heard(x, x * .25);
  // A kick runs outward through them and pushes them together on its way, a snare makes them flap.
  float push = (shaken[1].x * .95 - x) / .10, flap = (shaken[0].x * 1.1 - x) / .13;
  float pushed = exp(-push * push) * shaken[1].y * exp(-shaken[1].x * 1.1);
  float flapped = sin(flap * 2.4) * exp(-flap * flap * .5) * shaken[0].y * exp(-shaken[0].x * 1.2);
  r += push * exp(-push * push) * shaken[1].y * -.055 + pushed * .03;
  r *= mix(1., REACH, .35 + .65 * x) * mix(1., SIZE, .5);
  float up = (third - .5) * (.006 + .05 * h.y * h.y) + flapped * .11 + pushed * .085;
  up += h.y * .07 * sin(around * 2. + x * 9. - time * 1.7);
  // Between notes there is one thin line: the song's own wave, laid round the planet. There and back again, so that it
  // closes, one channel on the left of it and the other on the right.
  float ribbon = x - WAVE - .042 * sin(around * 2. - time * .7) - .026 * h.x;
  float thread = exp(-ribbon * ribbon * 530.);
  vec2 sound = traced(abs(fract(around / 6.28318) * 2. - 1.));
  up += mix(sound.x, sound.y, .5 + .5 * cos(around)) * (.045 + .05 * bass) * thread * (1. - rest);
  vec3 p = mat3(lies[0], lies[1], lies[2]) * vec3(cos(around) * r, up, sin(around) * r);

  float near;
  vec4 at = seen(p, near);
  float grain = .95 * max(unit, .6) * near * 1.75;
  soft = abs(p.z + hangs.z - hangs.w - .40) * 5. * unit;
  dot_(at, grain, soft);
  // Dust shines when the light comes through it, and the planet's own shadow lies across it.
  float through = .55 + .45 * pow(clamp(-dot(normalize(p), SUN), 0., 1.), 2.) + .3 * clamp(p.z + .4, 0., 1.);
  // A note opens the nearest bands out of that line, and they close into it again. A drop opens all of them: a crest
  // runs outwards, and what it lit draws back.
  float accent = smoothstep(.12, .74, form.w), fell = shaken[2].x, heavy = shaken[2].y;
  float open = heavy * smoothstep(-.10, .06, fell * 1.5 - abs(x - WAVE)) * exp(-fell * .8);
  float wide = .05 + .20 * accent + 1.1 * open, off_ = (x - WAVE) / wide;
  float crest = (fell * 1.5 - abs(x - WAVE)) / .09;
  float veil = (.35 + h.x * h.x * .5 + h.y * h.y * 1.85) * max(accent, open) * exp(-off_ * off_);
  veil += .55 * exp(-crest * crest) * heavy * exp(-fell * 1.4);
  float lit = much * (.007 + thread * (.72 + .28 * cos(around * 3. + time * .42)) * (.34 + .2 * h.y) + veil + pushed * .42 + abs(flapped) * .18) * through;
  lit *= mix(.06, 1., shadow(p)) * (1. - hidden(p) * .985);
  float area = grain / (grain + soft);
  tone = hue(x * .92 + .04) * lit * area * area * 2.4 * (.3 + 1.4 * third * third);
  if (much < .02) gl_Position = vec4(2., 2., 2., 1.);
}
