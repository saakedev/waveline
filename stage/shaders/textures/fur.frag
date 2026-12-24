//: screen

// Returns crisp individual tapered hair blade value in [0..1] along rotated local fiber coordinates.
float hairField(float across, float along, float freq, float phase) {
  float lane = across * freq + sin(along * .085 + phase) * .55;
  float id = floor(lane);
  float f = fract(lane) - .5;
  float h = hash1(id * 17.3 + phase * 3.1);
  // Slight curl offset along the blade's length.
  float curl = (h - .5) * .36 * sin(along * .05 + h * 6.28);
  float w = mix(.16, .34, hash1(id * 41.7 + 5.));
  float strand = sstep(w, w * .18, abs(f - curl));
  // Natural tufting breaks along the comb axis so strands form overlapping locks instead of infinite stripes.
  float tuft = smoothstep(.08, .55, sin(along * (.09 + h * .07) + h * 6.28) * .5 + .5);
  return strand * (.38 + .62 * tuft) * (.68 + .32 * hash1(id * 9.1 + 1.3));
}
void main() {
  vec2 px = unit / size;
  vec2 vpx = uv * size / unit;

  vec3 c0 = samp(uv);
  float r = 10.0;
  vec3 cR = samp(uv + vec2(r, 0.) * px);
  vec3 cL = samp(uv - vec2(r, 0.) * px);
  vec3 cU = samp(uv + vec2(0., r) * px);
  vec3 cD = samp(uv - vec2(0., r) * px);
  float l0 = luma(c0);
  float peak = max(l0, max(max(luma(cR), luma(cL)), max(luma(cU), luma(cD))));
  if (peak < .008) { color = vec4(0., 0., 0., 1.); return; }

  // Smooth local gradient parts the fur outward around bright shapes & silhouettes.
  vec2 grad = vec2(luma(cR) - luma(cL), luma(cU) - luma(cD));
  float gLen = length(grad);
  vec2 outward = gLen > 1e-4 ? -grad / gLen : vec2(0., 1.);
  vec2 tangent = gLen > 1e-4 ? vec2(-grad.y, grad.x) / gLen : vec2(1., 0.);

  // Slow flowing breeze wave combs through the entire pelt.
  float windA = (fbm(vpx * .0038 + vec2(travel * .12, -time * .06)) - .5) * 3.14;
  vec2 wind = vec2(cos(windA), sin(windA));
  vec2 comb = normalize(mix(wind, mix(outward, tangent, .42), clamp(gLen * 1.2, 0., .3)) + vec2(1e-4, 0.));
  vec2 ortho = vec2(-comb.y, comb.x);

  // On hits the fur bristles straight up (shorter lean, sharper upright tips catching brighter sheen).
  float bristle = clamp(kick * .78 + hits.x * .68 + hits.y * .25 + drop * .22, 0., .95);
  float lean = mix(20.0, 13.0, bristle);

  // Sample 5 points stretching BACKWARD along the comb so luminous fur tufts spill out past bright edges into the dark.
  vec3 col = vec3(0.);
  float cov = 0.;
  vec3 rootBase = (c0 * 2. + cR + cL + cU + cD) / 6.;
  float lumBase = luma(rootBase);

  for (int i = 4; i >= 0; i--) {
    float h = float(i) / 4.; // 1 = outer tip, 0 = deep dark root
    vec2 sp = uv - comb * (lean * h * mix(.65, 1.0, float(i) * .12 + .52)) * px;
    vec3 sc = samp(sp);
    float sl = luma(sc);
    if (sl < .008) continue;

    vec2 svpx = sp * size / unit;
    float across = dot(svpx, ortho);
    float along = dot(svpx, comb);

    // Two overlapping lock scales: thick primary grass/fur tufts + fine gleaming guard hairs.
    float coarse = hairField(across, along, mix(.22, .32, h), float(i) * 1.9 + travel * .25);
    float fine = hairField(across + 1.7, along - 2.3, mix(.54, .74, h), float(i) * 3.7 - travel * .18);
    float blade = max(coarse * .95, fine * (.78 + .38 * h));
    // Tips taper sharply so outer hairs silhouette crisply against pure black.
    float taper = pow(smoothstep(mix(.08, .38, h), mix(.36, .84, h), blade), 1.15);
    // Anisotropic velvet sheen band rolls across curved locks as wind & music move.
    float sheenBand = pow(max(0., sin(along * .10 + travel * .55 + h * 2.2)), 4.0);
    float ao = mix(.26, 1.62, pow(h, .70));
    // Keep roots velvety dark and guard-hair tips vividly glowing with the picture's own colour.
    vec3 hairCol = mix(sc, rootBase, .26) * ao * (0.98 + .88 * sheenBand * (1. - bristle * .35));
    hairCol += mix(sc, vec3(1.), .30) * smoothstep(.52, 1., h) * (.62 + .12 * bristle) * smoothstep(.16, .90, sl);

    float w = taper * mix(.78, .96, h);
    col = mix(col, hairCol, w * (1. - cov * .42));
    cov = max(cov, w);
  }

  // Deep velvety undercoat holds silhouettes tightly so faces/skulls/planets stay unmistakable and never dim.
  vec3 under = mix(c0, rootBase, .20) * .76;
  col = mix(under, col * 1.22, clamp(cov, 0., 1.));
  // Rim highlight catches bristling silhouette edges.
  col += mix(rootBase, vec3(1.), .32) * smoothstep(.07, .40, gLen) * cov * (.32 + .06 * bristle);
  // Boost gently to keep average brightness right around 1.0x.
  col *= .6 * smoothstep(.008, .030, max(peak, lumBase));
  color = vec4(clamp(col, 0., 1.), 1.);
}
