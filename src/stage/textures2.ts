// More screen textures: these change what the picture is made of.
import { SCREEN } from './glsl';
import type { Texture } from './textures';

// Fur — lush dark pelt/grass growing straight out of the picture: crisp individual hairs comb along motion & contours, bristle on hits.
const FUR = `${SCREEN}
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
}`;

// Insects — glossy iridescent beetle backs crawling & shuffling toward bright light (<= 11 texture reads, works on dotty scenes too).
const INSECTS = `${SCREEN}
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
}`;

// Water — lying at the bottom of a night pool looking up: cellular Voronoi caustic web, dramatic kick rings, Snell's window & bubbles.
const WATER = `${SCREEN}
// Fast cellular caustic distance produces authentic bright swimming-pool light webs (never straight sine stripes).
float causticCell(vec2 p, float t) {
  vec2 i = floor(p);
  vec2 f = fract(p);
  float d1 = 9., d2 = 9.;
  for (int oy = -1; oy <= 1; oy++) {
    for (int ox = -1; ox <= 1; ox++) {
      vec2 nb = vec2(float(ox), float(oy));
      vec2 h = vec2(hash(i + nb + 3.1), hash(i + nb + 17.7));
      vec2 pt = nb + .5 + .38 * sin(t + 6.283 * h);
      float d = length(f - pt);
      if (d < d1) { d2 = d1; d1 = d; }
      else if (d < d2) { d2 = d; }
    }
  }
  return pow(clamp(1. - (d2 - d1) * 1.85, 0., 1.), 3.4);
}
vec3 waveField(vec2 p, float t) {
  float h = 0.;
  vec2 g = vec2(0.);
  vec2 d1 = vec2(.81, .58);
  float p1 = dot(p, d1) * .022 + t * .85;
  h += sin(p1) * .95; g += d1 * (.022 * .95 * cos(p1));
  vec2 d2 = vec2(-.58, .81);
  float p2 = dot(p, d2) * .034 - t * .68 + sin(p.x * .012) * 1.5;
  h += sin(p2) * .65; g += d2 * (.034 * .65 * cos(p2));
  vec2 d3 = vec2(.24, -.97);
  float p3 = dot(p, d3) * .061 + t * 1.1;
  h += sin(p3) * .28; g += d3 * (.061 * .28 * cos(p3));

  // Concentric circular drop rings expanding outward across the dark surface on kicks/beats.
  float aspect = size.x / size.y;
  for (int i = 0; i < 2; i++) {
    float fi = float(i);
    float age = fract(time * .32 + fi * .5);
    float id = floor(time * .32 + fi * .5) + fi * 17.3;
    vec2 center = vec2((hash1(id * 2.3) - .5) * .64 * aspect, (hash1(id * 6.1) - .5) * .64) * (size.y / unit);
    vec2 dv = p - center;
    float dist = length(dv) + 1e-3;
    float radius = age * 520.;
    float env = exp(-sq((dist - radius) * .016)) * (1. - age) * (1.15 + kick * 1.45 + hits.x * 1.0);
    float wave = sin((dist - radius) * .115);
    float dWave = cos((dist - radius) * .115) * .115;
    h += wave * env * .92;
    g += (dv / dist) * (dWave * env * .92);
  }
  return vec3(h, g);
}
void main() {
  vec2 vpx = (uv - .5) * size / unit;
  vec2 px = unit / size;
  float t = travel * .52 + time * .40;

  vec3 wf = waveField(vpx, t);
  vec2 grad = wf.yz;
  vec2 centered = uv - .5;
  float r2 = dot(centered, centered);
  vec2 lensUv = .5 + centered * (1. - .075 * r2) + grad * (260. + 115. * kick) * px;

  // Water dispersion splits R/G/B slightly along surface slopes.
  vec2 disp = grad * 72. * px;
  vec3 refr;
  refr.r = samp(lensUv + disp).r;
  refr.g = samp(lensUv).g;
  refr.b = samp(lensUv - disp).b;

  vec3 wide = (
    samp(lensUv + vec2(15., 0.) * px) + samp(lensUv - vec2(15., 0.) * px) +
    samp(lensUv + vec2(0., 15.) * px) + samp(lensUv - vec2(0., 15.) * px)
  ) * .25;
  vec3 base = mix(refr, wide, .14);
  float lit = max(luma(base), luma(wide));
  if (lit < .008) { color = vec4(0., 0., 0., 1.); return; }

  // Dual-layer Voronoi cellular swimming-pool caustic web refracted by surface waves.
  vec2 cp = (lensUv - .5) * size / unit * .0115 + grad * 1.9;
  float cNet = causticCell(cp, t * 1.05) + causticCell(cp * 1.55 + vec2(4.3, -2.7), -t * .85) * .62;
  float caustLight = cNet * smoothstep(.035, .36, lit) * .95;

  // Dark nocturnal surface sheen catches steep wave & kick-ring crests.
  float crest = smoothstep(.016, .052, length(grad));
  vec3 col = base * (.88 + caustLight * .58);
  col += mix(wide, base, .5) * caustLight * .42;
  col += mix(base, vec3(.86, .95, 1.), .48) * crest * smoothstep(.06, .52, lit) * .36;

  // Rising underwater air bubbles with crisp reflective rims.
  vec2 bvpx = uv * size / unit;
  for (int i = 0; i < 2; i++) {
    float fi = float(i);
    float bPitch = mix(125., 74., fi);
    vec2 bg = vec2(bvpx.x + sin(time * (.55 + fi * .25) + bvpx.y * .014) * 16., bvpx.y - time * (28. + fi * 20.));
    vec2 bc = floor(bg / bPitch);
    float bh = hash(bc + fi * 31.7);
    if (bh > .76) {
      vec2 bf = fract(bg / bPitch) - .5 - vec2(hash1(bh * 13.) - .5, hash1(bh * 31.) - .5) * .32;
      float br = mix(.09, .17, hash1(bh * 47.));
      float bd = length(bf);
      float rim = exp(-sq((bd - br) / (br * .22))) * smoothstep(.05, .30, lit);
      float glint = exp(-sq(length(bf - vec2(-br * .35, br * .38)) / (br * .26))) * smoothstep(.05, .32, lit);
      col += mix(base, vec3(1.), .62) * (rim * .65 + glint * .85);
    }
  }

  col *= (1. - smoothstep(.34, .88, r2) * .38) * smoothstep(.008, .026, lit);
  color = vec4(clamp(col, 0., 1.), 1.);
}`;

// Relief — wet black leather/skin embossed from behind with pores & pulsing branching veins, raking low side light.
const RELIEF = `${SCREEN}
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
}`;

// Oil — thick glossy crude oil floating on dark water: contour-wrapped swirling eddies & vivid Newton interference bands.
const OIL = `${SCREEN}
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
}`;

// Cells — organic warped dark-field stained living cells under a microscope: crisp nuclei & nucleoli pinching/dividing on hits.
const CELLS = `${SCREEN}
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
}`;

export const MORE: Texture[] = [
  { id: 'fur', name: 'Fur', frag: FUR },
  { id: 'insects', name: 'Insects', frag: INSECTS },
  { id: 'water', name: 'Pool', frag: WATER },
  { id: 'relief', name: 'Relief', frag: RELIEF },
  { id: 'oil', name: 'Oil', frag: OIL },
  { id: 'cells', name: 'Cells', frag: CELLS },
];
