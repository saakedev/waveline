//: screen

void main() {
  vec2 px = unit / size;
  vec2 vpx = uv * size / unit;

  vec3 tintSrc = samp(uv);
  float c0 = luma(tintSrc);
  float g1 = 3.8, g2 = 9.0;
  float rL = luma(samp(uv - vec2(g1, 0.) * px));
  float rR = luma(samp(uv + vec2(g1, 0.) * px));
  float rD = luma(samp(uv - vec2(0., g1) * px));
  float rU = luma(samp(uv + vec2(0., g1) * px));

  float wL = luma(samp(uv - vec2(g2, 0.) * px));
  float wR = luma(samp(uv + vec2(g2, 0.) * px));
  float wD = luma(samp(uv - vec2(0., g2) * px));
  float wU = luma(samp(uv + vec2(0., g2) * px));

  float dL = luma(samp(uv + vec2(g1, g1) * px * .85));
  float dR = luma(samp(uv + vec2(-g1, g1) * px * .85));
  float dB = luma(samp(uv + vec2(g1, -g1) * px * .85));
  float dC = luma(samp(uv + vec2(-g1, -g1) * px * .85));

  float avg = (c0 * 2. + rL + rR + rD + rU + (wL + wR + wD + wU) * .9 + (dL + dR + dB + dC) * .65) / 12.2;

  vec2 grad = vec2((rR - rL) + (wR - wL) * 1.5, (rU - rD) + (wU - wD) * 1.5);
  float gMag = length(grad);
  float ang = (gMag > 1e-4 ? atan(grad.y, grad.x) : 0.) + 1.570796;
  float w0 = .5 + .5 * cos(2. * ang);
  float w1 = .5 + .5 * cos(2. * (ang - 1.0472));
  float w2 = .5 + .5 * cos(2. * (ang - 2.0944));
  float wSum = w0 + w1 + w2 + 1e-4;
  w0 /= wSum; w1 /= wSum; w2 /= wSum;

  float wob = (noise(vpx * .042) - .5) * .85;
  // Under a few pixels per stroke, the hatching aliases as the surface
  // moves. Keep the engraved direction but soften the unresolved cuts.
  float detail = smoothstep(.24, .84, unit);
  float sp = max(5., 3.25 / max(unit, .01));
  float h0 = abs(fract((vpx.y + wob) / sp) - .5) * 2.;
  float h1 = abs(fract(((turn(1.0472) * vpx).y + wob) / sp) - .5) * 2.;
  float h2 = abs(fract(((turn(2.0944) * vpx).y + wob) / sp) - .5) * 2.;
  float dirWave = h0 * w0 + h1 * w1 + h2 * w2;

  // Sweeping topographic contour engraving lines directly hug shape gradients.
  float rings = avg * mix(4., 11.5, detail) + wob * .07;
  float contourPhase = abs(fract(rings) - .5) * 2.;
  float contourMix = smoothstep(.012, .11, gMag) * (1. - smoothstep(.18, .65, fwidth(rings)));
  float lineDist = mix(dirWave, mix(dirWave, contourPhase, .68), contourMix);

  // Brightness thickens the cut silver line.
  float ton = clamp(mix(avg, c0, .38) * 1.48, 0., 1.);
  float width = mix(.09, .78, pow(ton, .74));
  float aa = max(.095, min(.36, .55 * fwidth(lineDist)));
  float primary = sstep(width + aa, width - aa, lineDist) * smoothstep(.018, .055, ton);

  // Cross-hatch burin cuts emerge in bright highlights.
  float crossWave = abs(fract(((turn(.7854) * vpx).y - wob * .6) / (sp * .96)) - .5) * 2.;
  float crossWidth = smoothstep(.28, .92, ton) * .58;
  float crossLine = sstep(crossWidth + .1, crossWidth - .1, crossWave) * smoothstep(.28, .44, ton);

  float ridge = smoothstep(.04, .34, gMag) * .32;
  float silver = clamp(primary * 1.08 + crossLine * .64 + ridge * primary, 0., 1.28);

  vec3 silverCol = vec3(.88, .91, .97);
  vec3 origHue = tintSrc / max(c0, .06);
  vec3 ink = mix(silverCol, clamp(origHue, .2, 1.35) * silverCol, .14);
  float cut = silver * (.32 + 1.08 * ton);
  vec3 col = ink * mix(ton * .59, cut, mix(.51, 1., detail));

  col *= smoothstep(.012, .05, max(c0, avg));
  color = vec4(clamp(col, 0., 1.), 1.);
}
