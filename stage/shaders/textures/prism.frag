//: screen

vec3 spectrum(float t) {
  // Narrower spectral bands give vivid continuous rainbow separation through flint glass.
  vec3 c;
  c.r = smoothstep(.52, .88, t) + sstep(.20, .0, t) * .45;
  c.g = smoothstep(.18, .48, t) * sstep(.80, .52, t) * 1.25;
  c.b = sstep(.50, .14, t);
  return c;
}
void main() {
  vec2 d = uv - .5;
  vec2 da = d * vec2(size.x / size.y, 1.);
  float r = length(da);

  // Dispersion fans out radially with distance from center, flaring vividly on hits.
  float punch = 1. + hits.x * 1.55 + kick * 1.35 + hits.y * .75 + drop * .75;
  float spread = (.042 + .058 * pow(r, 1.15)) * pow(r, 1.05) * punch;
  float bend = 1. + r * r * (.06 + kick * .045);

  vec3 acc = vec3(0.);
  vec3 wSum = vec3(0.);
  for (int i = 0; i < 7; i++) {
    float t = float(i) / 6.;
    float off = (t - .5) * 2. * spread;
    vec2 sp = .5 + d * (bend + off);
    vec3 sw = spectrum(t);
    acc += samp(sp) * sw;
    wSum += sw;
  }
  vec3 col = acc / max(wSum, vec3(1e-4));

  // Crisp subtle anchor sample near dead center keeps the subject readable.
  float sharpMix = sstep(.24, .02, r) * .45;
  col = mix(col, samp(uv), sharpMix);

  // Slight luminous prismatic boost on outer refracted rays.
  col *= 1. + smoothstep(.12, .58, r) * (.22 + .12 * kick);

  color = vec4(clamp(col, 0., 1.), 1.);
}
