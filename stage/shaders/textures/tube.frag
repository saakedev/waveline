//: screen

void main() {
  // Spherical barrel distortion.
  vec2 c = uv * 2. - 1.;
  float r2 = dot(c, c);
  vec2 k = c * (1. + .115 * r2 + .045 * r2 * r2);
  vec2 p = k * .5 + .5;

  // Curved dark glass bezel edge.
  vec2 be = abs(k);
  float corner = length(max(be - vec2(.86, .84), 0.));
  float bezel = 1. - smoothstep(.115, .14, corner);
  if (bezel <= 0. || p.x < 0. || p.x > 1. || p.y < 0. || p.y > 1.) {
    color = vec4(0., 0., 0., 1.); return;
  }

  // Edge convergence misregistration (red right, blue left toward outer glass).
  vec2 conv = (k * vec2(1., .4)) * .0042 * r2;
  vec3 raw;
  raw.r = samp(p + conv).r;
  raw.g = samp(p).g;
  raw.b = samp(p - conv).b;

  // Wide phosphor bloom & horizontal electron-beam spread.
  vec3 bloom = vec3(0.);
  vec2 px = unit / size;
  for (int i = -2; i <= 2; i++) {
    float fi = float(i);
    if (i != 0) {
      float w = i == -1 || i == 1 ? .25 : .13;
      bloom += samp(p + vec2(fi * 4.2, 0.) * px) * w;
      bloom += samp(p + vec2(fi * 2.2, fi * 2.2) * px) * (w * .5);
    }
  }
  vec3 src = raw * .86 + bloom * .38;
  float lum = luma(src);
  float localLum = max(lum, luma(bloom) * .9);

  // Scanlines whose width follows beam brightness: tight glowing slits in dark, swollen touching bands in highlights.
  vec2 vpx = p * size / unit;
  float linePitch = 4.2;
  float ly = fract(vpx.y / linePitch) - .5;
  float beamWidth = mix(.15, .52, pow(clamp(lum * 1.18, 0., 1.), .7));
  float scan = exp(-pow(abs(ly) / beamWidth, 2.35));
  scan = mix(scan, 1., smoothstep(.62, 1.0, lum) * .58);

  // Fine RGB aperture grille / slot mask (tighter pitch avoids vertical moire against Planet grains).
  float triad = 2.6;
  float colId = floor(vpx.x / triad);
  float mx = fract(vpx.x / triad);
  float my = fract((vpx.y + mod(colId, 2.) * triad * .8) / (triad * 1.6));
  float rSub = sstep(.38, .14, abs(mx - .18));
  float gSub = sstep(.38, .14, abs(mx - .50));
  float bSub = sstep(.38, .14, abs(mx - .82));
  float slotBridge = smoothstep(.04, .18, my) * sstep(.96, .82, my);
  vec3 mask = mix(vec3(.38), vec3(rSub, gSub, bSub) * 1.32 * (.72 + .28 * slotBridge), mix(.68, .32, smoothstep(.45, .95, lum)));

  vec3 col = src * scan * mask * 1.56;
  col += bloom * .26 * smoothstep(.05, .45, luma(bloom));

  // Curved glass internal reflection & faint upper-left room glint strictly over illuminated glass.
  float reflArc = exp(-sq(length(k - vec2(-.38, .48)) - .62) * 26.) * smoothstep(-.2, .9, -k.x + k.y * .6);
  float glassRim = pow(smoothstep(.42, 1., length(k)), 2.8) * .28;
  float glassLit = smoothstep(.02, .30, localLum);
  col += vec3(.58, .72, .88) * (reflArc * .13 + glassRim * .20) * glassLit;

  float edgeVig = 1. - .26 * r2 * r2;
  col *= bezel * edgeVig * smoothstep(.004, .018, localLum);
  color = vec4(clamp(col, 0., 1.), 1.);
}
