//: screen

vec2 cellPoint(vec2 id, float t) {
  float h1 = hash(id + 3.17);
  float h2 = hash(id + 19.73);
  return id + .5 + .34 * vec2(sin(t * (.68 + h1 * .65) + h2 * 6.28), cos(t * (.60 + h2 * .58) + h1 * 6.28));
}
void main() {
  vec2 vpx = uv * size / unit;
  float cellScale = 34.0;
  // Gentle organic FBM warp turns rigid polygons into squishy living tissue cells.
  vec2 orgWarp = vec2(fbm(vpx * .018) - .5, fbm(vpx * .018 + vec2(17.3, 9.1)) - .5) * .38;
  vec2 p = vpx / cellScale + orgWarp;
  vec2 ip = floor(p);
  float t = travel * .38 + time * .45;

  float f1 = 99., f2 = 99.;
  vec2 bestP = vec2(0.), bestId = vec2(0.), secondP = vec2(0.);
  for (int oy = -1; oy <= 1; oy++) {
    for (int ox = -1; ox <= 1; ox++) {
      vec2 id = ip + vec2(float(ox), float(oy));
      vec2 cp = cellPoint(id, t);
      float d = length(p - cp);
      if (d < f1) {
        f2 = f1; secondP = bestP;
        f1 = d; bestP = cp; bestId = id;
      } else if (d < f2) {
        f2 = d; secondP = cp;
      }
    }
  }

  float edgeDist = abs(dot(p - (bestP + secondP) * .5, normalize(secondP - bestP + 1e-5)));

  // Blend stained cell center with sharp underlying pixel so intricate faces/skulls remain vivid & unmistakable.
  vec2 cellUv = (bestP - orgWarp) * cellScale * unit / size;
  vec3 cellCol = samp(cellUv);
  vec3 pixCol = samp(uv);
  float lum = max(luma(cellCol), luma(pixCol));
  if (lum < .012) { color = vec4(0., 0., 0., 1.); return; }

  vec3 stain = mix(cellCol, pixCol, .56);
  vec2 lp = p - bestP;
  float ch = hash(bestId + 41.9);

  // Mitosis: kick & low hits stretch chosen cells and pull twin daughter nuclei apart.
  float divPhase = clamp((kick * 1.25 + hits.x * 1.0 + drop * .55) * step(.26, ch), 0., 1.);
  float rotA = ch * 6.283 + time * .14 * (ch > .5 ? 1. : -1.);
  vec2 np = turn(-rotA) * lp;
  float nucR = mix(.135, .185, hash(bestId + 7.7));
  float sep = divPhase * .19;
  float dN1 = length((np - vec2(sep, 0.)) * vec2(1. - divPhase * .14, 1. + divPhase * .18));
  float dN2 = length((np + vec2(sep, 0.)) * vec2(1. - divPhase * .14, 1. + divPhase * .18));
  float dNuc = divPhase > .06 ? min(dN1, dN2) : length(np * vec2(.88, 1.12));

  float nucBody = sstep(nucR, nucR * .70, dNuc);
  float nucRing = exp(-sq((dNuc - nucR) / .026));
  float nucleolus = sstep(nucR * .34, nucR * .06, dNuc);

  // Crisp glowing dark-field double plasma membrane separated by dark intercellular fluid.
  float gap = smoothstep(.014, .052, edgeDist);
  float membrane = exp(-sq((edgeDist - .052) / .026));
  float cytGran = .88 + .26 * noise(lp * 20. + bestId * 5.7);

  float dome = clamp(1. - f1 * 1.48, 0., 1.);
  vec3 col = stain * (.80 + .56 * dome) * cytGran * gap;
  col = mix(col, col * .36 + stain * .10, nucBody * .88);
  col += mix(stain, vec3(1.), .42) * (membrane * .90 + nucRing * .78 + nucleolus * .48) * smoothstep(.025, .28, lum);

  if (divPhase > .14) {
    float furrow = sstep(.036, .005, abs(np.x)) * sstep(.29, .08, abs(np.y)) * divPhase;
    col *= 1. - furrow * .55;
  }

  col *= smoothstep(.012, .038, lum);
  color = vec4(clamp(col, 0., 1.), 1.);
}
