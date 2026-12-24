//: screen

void main() {
  vec2 px = unit / size;
  vec2 vpx = uv * size / unit;

  // Wide 5-tap light cluster keeps beetles densely packed on dotty scenes like skull & planet.
  vec3 c0 = samp(uv);
  float r = 13.0;
  vec3 cR = samp(uv + vec2(r, 0.) * px);
  vec3 cL = samp(uv - vec2(r, 0.) * px);
  vec3 cU = samp(uv + vec2(0., r) * px);
  vec3 cD = samp(uv - vec2(0., r) * px);
  vec3 maxC = max(c0, max(max(cR, cL), max(cU, cD)));
  vec3 avgC = (c0 * 2. + cR + cL + cU + cD) / 6.;
  float clusterLum = max(luma(maxC), luma(avgC));
  if (clusterLum < .014) { color = vec4(0., 0., 0., 1.); return; }

  // Brightness gradient points each beetle's head toward the brightest nearby light.
  vec2 grad = vec2(luma(cR) - luma(cL), luma(cU) - luma(cD));
  float gLen = length(grad);
  vec2 flowBias = gLen > 1e-4 ? (grad / gLen) * min(1., gLen * 4.2) : vec2(cos(travel * .2), sin(travel * .2)) * .4;

  // Single crisp high-readability scarab/beetle carapace layer (zero per-neighbor texture reads inside loop!).
  float pitch = 25.0;
  vec2 g = vpx / pitch;
  vec2 baseCell = floor(g);
  vec3 bestCol = vec3(0.);
  float bestAlpha = 0.;
  float bestZ = -99.;

  for (int oy = -1; oy <= 1; oy++) {
    for (int ox = -1; ox <= 1; ox++) {
      vec2 cell = baseCell + vec2(float(ox), float(oy));
      float h1 = hash(cell + 41.3);
      float h2 = hash(cell + 73.9);
      float h3 = hash(cell + 19.1);

      // Slow organic crawling scurry + frantic nervous twitch on treble hits.
      vec2 scur = vec2(
        sin(time * (1.35 + h1 * 1.9) + h2 * 6.28) * .20 + sin(travel * .7 + h3 * 6.28) * .11,
        cos(time * (1.2 + h2 * 1.8) + h1 * 6.28) * .20 + cos(travel * .62 + h3 * 6.28) * .11
      );
      float twitch = (hits.z * .16 + kick * .07) * (hash1(floor(time * 16.) + h1 * 89.) - .5);
      vec2 pos = (cell + .5 + scur + flowBias * .22 + vec2(twitch, -twitch * .7)) * pitch;
      vec2 d = vpx - pos;

      float bSize = pitch * mix(.40, .52, h3);
      float ang = atan(flowBias.y + scur.y * .95, flowBias.x + scur.x * .95 + 1e-4) + (h2 - .5) * .62;
      vec2 lp = turn(-ang) * d / bSize;
      float r2 = sq(lp.x * .72) + sq(lp.y * 1.16);
      if (r2 > 2.2) continue;

      // Keep beetles dense over lit shapes so dotty scenes like skull stay unmistakably covered.
      float present = smoothstep(.012, .085, clusterLum) * 1.25;
      if (h1 > present) continue;

      // Distinct elongated scarab/beetle body + rounded head nub + tiny splayed flank legs.
      float body = sstep(1.02, .80, sqrt(r2));
      float head = sstep(.50, .28, length((lp - vec2(1.04, 0.)) * vec2(1.3, 1.55)));
      float legs = 0.;
      if (r2 > .72 && r2 < 2.1 && abs(lp.x) < .78 && abs(lp.y) < 1.22) {
        float lx = abs(fract((lp.x + .84) * 1.85) - .5);
        legs = sstep(.15, .035, lx) * sstep(1.22, .78, abs(lp.y)) * .62;
      }
      float mask = max(body, head);
      if (mask <= .01 && legs <= .01) continue;

      // Deep glossy domed carapace with delicate wing-case seam & subtle pronotum crease (never slices beetle into dots).
      float nz = sqrt(max(.06, 1. - min(r2, .94)));
      vec3 N = normalize(vec3(lp.x * .72, lp.y * 1.16, nz));
      float seam = sstep(.058, .012, abs(lp.y)) * step(lp.x, .36) * body;
      float collar = sstep(.062, .015, abs(lp.x - .40)) * body;
      float groove = clamp(seam * .52 + collar * .36, 0., .65);
      // Dark rounded rim outline keeps packed beetles visually distinct from one another.
      float rimDark = smoothstep(.66, 1.0, sqrt(r2)) * .45;

      // Wet metallic-chitin specular highlight + iridescent Fresnel sheen derived from scene light.
      vec3 L = normalize(vec3(.48, .58, .74));
      vec3 H = normalize(L + vec3(0., 0., 1.));
      float spec = pow(max(0., dot(N, H)), 16.) * 1.45;
      float spec2 = pow(max(0., dot(N, normalize(vec3(-.55, -.4, .8) + vec3(0., 0., 1.)))), 22.) * .55;
      float rim = pow(1. - nz, 2.0) * .72;

      vec3 baseTone = mix(avgC, maxC, .76);
      vec3 irid = baseTone * .66 + baseTone.brg * .42;
      float diff = .42 + .98 * max(0., dot(N, L));

      vec3 bCol = mix(baseTone, irid, rim * .68) * diff * (1. - groove) * (1. - rimDark);
      bCol += mix(baseTone, vec3(1.), .56) * (spec + spec2) * (1. - groove) * smoothstep(.03, .28, clusterLum);
      bCol += baseTone * legs * .46 * (1. - mask);
      bCol *= mix(1., .76, head * (1. - body));

      float z = h3 + mask * .5;
      if (z > bestZ) {
        bestZ = z;
        float a = clamp(max(mask, legs * .72), 0., 1.);
        bestCol = bCol;
        bestAlpha = a;
      }
    }
  }

  // Soft shadowed mass beneath gleaming carapaces preserves scene silhouettes on sparse dot scenes.
  vec3 under = mix(c0, avgC, .52) * .56;
  vec3 col = mix(under, bestCol * 1.12, bestAlpha);
  col *= smoothstep(.012, .038, max(clusterLum, luma(col)));
  color = vec4(clamp(col, 0., 1.), 1.);
}
