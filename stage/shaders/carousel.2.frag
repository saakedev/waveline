#version 300 es
precision highp float;
in vec2 uv; out vec4 color;

//: common

uniform float canopyAngle, bulbAlive, restMix;

// Smooth steady spectrum bulb response using heard(band, age) — never blinks!
float bulbSpectrum(float band, float ageOffset) {
  vec2 h0 = heard(band, clamp(ageOffset, 0., 3.2));
  vec2 h1 = heard(band, clamp(ageOffset + .32, 0., 3.2));
  return clamp(.26 + ((h0.x + h1.x) * .28 + (h0.y + h1.y) * .22) * .88, .18, 1.25);
}

void main() {
  float angNorm = uv.x, a = uv.x * 6.2831853, isValance = step(uv.y, .2);
  float r = isValance > .5 ? 3.18 : (uv.y - .21) / .79 * 3.3;
  vec3 p = vec3(0., 1.38 + uv.y / .19 * .5, 0.);
  float panels = 16.;
  float pIdx = floor(angNorm * panels);
  float pFrac = fract(angNorm * panels);
  float even = mod(pIdx, 2.);

  float grime = noise(vec2(a * 6.5, r * 3.4));
  float flake = smoothstep(.66, .80, noise(vec2(a * 16., r * 10.)));

  vec3 base = mix(vec3(.003, .002, .005), hue(even > .5 ? .04 : .78) * .19, smoothstep(.06, .20, pFrac) * smoothstep(.94, .80, pFrac));
  base = mix(base, mix(hue(.46), vec3(.72, .70, .68), .4) * .045, flake * .30) * (.38 + .62 * grime);
  base *= (1. - smoothstep(.045, .012, min(pFrac, 1. - pFrac)) * .92);

  if (isValance < .5 && even > .5 && r > 1.35 && r < 2.65 && pFrac > .22 && pFrac < .78) {
    float tarnish = smoothstep(.30, .75, noise(vec2(a * 9., r * 6. + 3.1)));
    float swirl = .5 + .5 * sin(a * 6. - canopyAngle * 2. + r * 4.2);
    vec3 mCol = mix(hue(fract(angNorm * 2. + r * .18)), vec3(.55, .62, .70), .35) * (.035 + .055 * swirl) * (1. - tarnish * .82);
    base = mix(mCol, hue(.48) * .09, smoothstep(.06, .015, min(min(pFrac - .22, .78 - pFrac), min((r - 1.35) * .4, (2.65 - r) * .4))));
  }
  if (isValance > .5) {
    float scallop = 1.42 + .14 * abs(sin(angNorm * panels * 3.14159265));
    base = mix(base, hue(.48) * .18, smoothstep(.055, .01, abs(p.y - scallop - .03)));
  }

  float alive = mix(.32, 1.0, bulbAlive) * (1. - restMix * .68);
  vec3 lit = base * (.28 + .82 * alive);
  // The nearest bulb: how far off, its pitch, how long ago. The sound is looked up once, for this one.
  float d2 = 99., bBand = 0., bAge = 0., power = alive;
  if (isValance > .5) {
    float count = 32.;
    float bIdx = floor(angNorm * count);
    float bFrac = fract(angNorm * count) - .5;
    float dy = (p.y - (1.63 + .05 * sin(bIdx * 1.57))) / .062;
    float dx = bFrac * (6.2831853 * r / count) / .062;
    d2 = dx * dx + dy * dy;
    bBand = abs(fract((bIdx + .5) / count * 2. + .1) * 2. - 1.);
    bAge = fract(bIdx / count - travel * .045) * 1.2;
  } else {
    float ribIdx = floor(angNorm * panels + .5);
    float ribAng = (fract(angNorm * panels + .5) - .5) * 6.2831853 * r / panels;
    float rLo = 1.18, rHi = 3.02;
    if (r > rLo - .1 && r < rHi + .1) {
      float rn = (r - rLo) / (rHi - rLo) * 5.;
      float rIdx = clamp(floor(rn), 0., 4.);
      float dy = (fract(rn) - .5) * ((rHi - rLo) / 5.) / .055;
      float dx = ribAng / .055;
      d2 = dx * dx + dy * dy;
      bBand = abs(fract(ribIdx / panels * 2. + .08) * 2. - 1.);
      bAge = (rIdx / 5.) * 1.5 + .04;
      power = alive * mix(.30, 1., smoothstep(-.1, .45, bulbAlive - hash1(ribIdx * 3.1 + 1.7) * .65));
    }
    float cDist = abs(r - 1.24) / .050;
    float cFrac = (fract(angNorm * 16.) - .5) * (6.2831853 * 1.24 / 16.) / .050;
    float cd2 = cDist * cDist + cFrac * cFrac;
    if (cd2 < d2) { d2 = cd2; bBand = abs(fract(angNorm * 2. + .35) * 2. - 1.); bAge = .15; power = alive * .85; }
  }
  vec3 bulbCol = hue(bBand) * (exp(-d2 * 8.5) * 2.2 + exp(-d2 * .82) * .115) * bulbSpectrum(bBand, bAge) * power;
  color = vec4(lit + bulbCol, 1.);
}
