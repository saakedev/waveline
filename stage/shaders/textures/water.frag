//: screen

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
    // The rows go by all day, and `hash` gives the same for every one of them once their number is large.
    float bh = hash(mod(bc, 97.) + fi * 31.7);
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
}
