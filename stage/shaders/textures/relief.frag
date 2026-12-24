//: screen

// Fast 2-octave noise for crisp veins & pores at low GPU cost.
float fbm2(vec2 p) {
  return noise(p) * .65 + noise(mat2(1.6, 1.2, -1.2, 1.6) * p) * .35;
}
float skinDetail(vec2 vpx, float litEnv) {
  // Bold organic branching veins swollen gently by bass/kick.
  float v1 = abs(fbm2(vpx * .014 + vec2(3.1, 7.4)) - .5);
  float v2 = abs(fbm2(vpx * .027 - vec2(11.2, 4.8)) - .5);
  float vein = sstep(.075, .006, v1) * .88 + sstep(.050, .005, v2) * .52;
  // Tactile leather/skin pore dimples.
  vec2 pp = vpx * .12;
  float p1 = noise(pp + noise(pp * .28) * 1.6);
  float pores = smoothstep(.60, .89, p1) * .38;
  float pulse = 1. + kick * .48 + bass * .30;
  return (vein * .76 * pulse - pores * .60) * litEnv;
}
void main() {
  vec2 px = unit / size;
  vec2 vpx = uv * size / unit;

  vec3 c0 = samp(uv);
  float h0 = luma(c0);
  float r1 = 4.5, r2 = 12.5;
  vec3 cR = samp(uv + vec2(r1, 0.) * px);
  vec3 cL = samp(uv - vec2(r1, 0.) * px);
  vec3 cU = samp(uv + vec2(0., r1) * px);
  vec3 cD = samp(uv - vec2(0., r1) * px);
  vec3 wR = samp(uv + vec2(r2, 0.) * px);
  vec3 wL = samp(uv - vec2(r2, 0.) * px);
  vec3 wU = samp(uv + vec2(0., r2) * px);
  vec3 wD = samp(uv - vec2(0., r2) * px);

  float hAvg = (h0 * 1.6 + luma(cR) + luma(cL) + luma(cU) + luma(cD) + (luma(wR) + luma(wL) + luma(wU) + luma(wD)) * 1.1) / 10.;
  if (hAvg < .008 && h0 < .008) { color = vec4(0., 0., 0., 1.); return; }

  float litEnv = smoothstep(.014, .16, hAvg);
  // Smoother wide macro height gradient makes dotty scenes (planet/skull) read as one continuous embossed wet hide.
  vec2 macroG = vec2(
    (luma(cR) - luma(cL)) * .45 + (luma(wR) - luma(wL)) * 1.15,
    (luma(cU) - luma(cD)) * .45 + (luma(wU) - luma(wD)) * 1.15
  ) * 7.5;
  float eps = 1.8;
  float sd0 = skinDetail(vpx, litEnv);
  float sdX = skinDetail(vpx + vec2(eps, 0.), litEnv);
  float sdY = skinDetail(vpx + vec2(0., eps), litEnv);
  vec2 microG = vec2(sdX - sd0, sdY - sd0) * 2.8;

  vec3 N = normalize(vec3(-(macroG + microG), 1.));

  // Dramatic low raking side light orbiting slowly.
  float lightAng = travel * .10 + time * .13 + sin(time * .06) * .75;
  float elev = mix(.30, .18, tension);
  vec3 L = normalize(vec3(cos(lightAng), sin(lightAng), elev));
  vec3 H = normalize(L + vec3(0., 0., 1.));

  float diff = max(0., dot(N, L));
  float specTight = pow(max(0., dot(N, H)), 38.) * 1.6;
  float specWet = pow(max(0., dot(N, H)), 9.5) * .62;
  float rim = pow(1. - max(0., N.z), 2.5);

  vec3 skinTint = mix(c0, (cR + cL + cU + cD + wR + wL + wU + wD) / 8., .36);
  float occ = 1. - smoothstep(.03, .28, max(0., -sd0)) * .50;

  vec3 col = skinTint * (.38 + 1.18 * diff) * occ;
  vec3 specCol = mix(skinTint, vec3(1.), .50);
  col += specCol * (specTight * .98 + specWet * .66 + rim * .42) * litEnv;
  col *= mix(1., 1.24, smoothstep(.16, .52, sd0) * diff);

  col *= smoothstep(.008, .026, max(h0, hAvg));
  color = vec4(clamp(col, 0., 1.), 1.);
}
