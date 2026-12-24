//: screen

vec3 thinFilm(float nm) {
  vec3 wave = vec3(650., 532., 450.);
  vec3 s = sin(3.14159265 * nm / wave);
  return pow(s * s, vec3(1.45)) * 1.25 + .08;
}
void main() {
  vec2 px = unit / size;
  vec2 vpx = uv * size / unit;

  vec3 c0 = samp(uv);
  float r = 9.5;
  vec3 cR = samp(uv + vec2(r, 0.) * px);
  vec3 cL = samp(uv - vec2(r, 0.) * px);
  vec3 cU = samp(uv + vec2(0., r) * px);
  vec3 cD = samp(uv - vec2(0., r) * px);
  float l0 = luma(c0);
  vec3 avg = (c0 * 1.6 + cR + cL + cU + cD) / 5.6;
  float lAvg = luma(avg);
  if (max(l0, lAvg) < .008) { color = vec4(0., 0., 0., 1.); return; }

  // Contour tangent lets oil pools curl & wrap smoothly around bright silhouettes.
  vec2 grad = vec2(luma(cR) - luma(cL), luma(cU) - luma(cD));
  float gLen = length(grad);
  vec2 swirlVec = gLen > 1e-4 ? vec2(-grad.y, grad.x) / gLen : vec2(0., 1.);
  float eddy = fbm(vpx * .0052 + swirlVec * .9 + vec2(travel * .085, -time * .055));
  float eddy2 = fbm(vpx * .0105 - vec2(eddy * 1.7, travel * .045));
  vec2 warpUv = uv + swirlVec * 8. * sin(lAvg * 10. - travel * .65 + eddy * 4.) * px;
  vec3 cW = samp(warpUv);

  // Brightness directly becomes film thickness in nm; kicks push outward Newton ripple rings.
  float thickness = 195. + (lAvg * 780. + l0 * 310.) + (eddy - .5) * 480. + (eddy2 - .5) * 240. + travel * 34.;
  // Only the colour runs through the rainbow. Equal brightness everywhere, or every beat would turn bright bands dark.
  vec3 irid = mix(thinFilm(thickness), vec3(.5), .1);
  irid *= .52 / max(luma(irid), .05);

  // Anchor oil sheen strongly to the picture's own light palette while preserving vivid swirling rainbow slicks.
  vec3 picCol = mix(avg, cW, .45);
  vec3 picHue = clamp(picCol / max(luma(picCol), .08), 0., 1.85);
  vec3 oilCol = mix(irid, irid * picHue, .52) * (1.38 * max(lAvg, l0 * .85) + .05);

  vec3 N = normalize(vec3(-grad * 4.5 + (vec2(eddy, eddy2) - .5) * .72, 1.));
  vec3 L = normalize(vec3(sin(travel * .09) * .62, cos(travel * .07) * .62, .70));
  vec3 H = normalize(L + vec3(0., 0., 1.));
  float spec = pow(max(0., dot(N, H)), 28.) * 1.35;
  float fresnel = pow(1. - max(0., N.z), 2.1);

  vec3 col = mix(mix(c0, cW, .32) * .84, oilCol, .78);
  col += irid * fresnel * smoothstep(.03, .32, lAvg) * .64;
  col += mix(picHue, vec3(1.), .52) * spec * smoothstep(.04, .38, lAvg) * .66;

  col *= .62 * smoothstep(.008, .026, max(l0, lAvg));
  color = vec4(clamp(col, 0., 1.), 1.);
}
