//: screen

void main() {
  float f = mod(floor(time * 24.), 97.);
  // Gentle mechanical gate weave (stronger vertically like a 16mm claw).
  vec2 weave = vec2(
    sin(time * 1.73) * .8 + sin(time * 4.1) * .35 + (hash1(f * 1.13) - .5) * .9,
    sin(time * 2.31) * 1.2 + sin(time * 5.3) * .55 + (hash1(f * 2.71 + 9.) - .5) * 1.4
  ) * unit / size;
  vec2 p = uv + weave;

  // Rounded 16mm projector gate corners stay true black.
  vec2 gc = abs(uv - .5) * 2.;
  vec2 gr = max(gc - vec2(.945, .925), 0.);
  float gate = 1. - smoothstep(.032, .052, length(gr));
  if (gate <= 0.) { color = vec4(0., 0., 0., 1.); return; }

  vec3 base = samp(p);
  // Subtle emulsion softness from 4 close taps.
  vec2 s1 = vec2(1.45 * unit) / size;
  vec3 soft = base * .46 + (samp(p + vec2(s1.x, 0.)) + samp(p - vec2(s1.x, 0.)) + samp(p + vec2(0., s1.y)) + samp(p - vec2(0., s1.y))) * .135;

  // Dual-ring halation: warm crimson-amber scatter off the film base behind bright emulsion.
  vec3 hInner = vec3(0.), hOuter = vec3(0.);
  float rIn = 8.5 * unit;
  float rOut = 27. * unit;
  for (int i = 0; i < 8; i++) {
    float a = float(i) * .785398 + .39;
    vec2 d = vec2(cos(a), sin(a)) / size;
    vec3 c1 = samp(p + d * rIn);
    float l1 = max(0., luma(c1) - .20);
    hInner += c1 * l1;
    vec2 d2 = vec2(cos(a + .39), sin(a + .39)) / size;
    vec3 c2 = samp(p + d2 * rOut);
    float l2 = max(0., luma(c2) - .30);
    hOuter += c2 * l2;
  }
  vec3 hal = hInner * .12 * vec3(1.45, .42, .10) + hOuter * .095 * vec3(1.55, .26, .06);
  hal += mix(hInner, hOuter, .5) * .03;

  vec3 col = soft + hal * .58;

  // Print film tone curve: rich warm midtones, subtle cool toe, creamy shoulder.
  float lum0 = luma(base);
  float lum = luma(col);
  float litMask = smoothstep(.01, .14, lum);
  col = mix(col, col * vec3(1.03, .97, .91) + col * col * vec3(.08, .02, -.05), litMask * .62);
  col = col / (1. + col * .16) * 1.15;

  // Slow projector lamp breath (well under 1 Hz).
  col *= 1. + .018 * sin(time * 2.9) + .012 * sin(time * 1.37);

  // Clumpy 16mm silver-halide grain at 24 fps, strictly where there is light.
  vec2 gp = uv * size / (1.75 * unit);
  vec2 gOff = vec2(hash1(f * 3.17), hash1(f * 7.91)) * 47.;
  float gFine = noise(gp + gOff) - .5;
  float gCoarse = noise(gp * .48 - gOff * .6) - .5;
  vec3 grain = vec3(
    gFine * .7 + gCoarse * .55,
    (noise(gp * 1.06 + gOff + 11.) - .5) * .62 + gCoarse * .42,
    (noise(gp * .94 + gOff - 17.) - .5) * .78 + gCoarse * .58
  );
  float grainEnv = smoothstep(.025, .18, lum) * (1.2 - .68 * clamp(lum, 0., 1.));
  col += grain * .115 * grainEnv;

  // Rare vertical emulsion scratch & floating gate dust — only visible against light/halation.
  vec2 vpx = uv * size / unit;
  float scrSlot = mod(floor(time * .35), 41.);
  float scrX = hash1(scrSlot * 13.7 + 4.) * (size.x / unit);
  float scrOn = step(.62, hash1(scrSlot * 3.3));
  float scrW = abs(vpx.x - (scrX + sin(vpx.y * .018 + time) * 2.2));
  float scrMask = scrOn * sstep(1.15, .18, scrW) * smoothstep(.22, .72, noise(vec2(vpx.y * .042, mod(time, 50.) * 2.2)));
  col = mix(col, col * .35 + vec3(.22, .18, .13) * litMask, scrMask * litMask * .82);

  for (int i = 0; i < 2; i++) {
    float ds = f * 3.1 + float(i) * 19.7;
    if (hash1(ds + 1.3) > .90) {
      vec2 dc = vec2(hash1(ds * 2.1), hash1(ds * 5.7)) * size / unit;
      vec2 dv = vpx - dc;
      float r = 2.0 + hash1(ds * 9.2) * 4.2;
      float hair = sstep(r, r * .25, length(dv * vec2(1., .42 + hash1(ds * 4.4))));
      col *= 1. - hair * .78 * smoothstep(.02, .18, lum0 + luma(hal) * 1.5);
    }
  }

  col *= gate * smoothstep(.003, .016, max(lum, max(col.r, max(col.g, col.b))));
  color = vec4(max(col, 0.), 1.);
}
