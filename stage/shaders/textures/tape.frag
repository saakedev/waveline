//: screen

vec3 toYIQ(vec3 c) {
  return vec3(
    dot(c, vec3(.299, .587, .114)),
    dot(c, vec3(.596, -.274, -.322)),
    dot(c, vec3(.211, -.523, .312))
  );
}
vec3 fromYIQ(vec3 y) {
  return vec3(
    y.x + .956 * y.y + .621 * y.z,
    y.x - .272 * y.y - .647 * y.z,
    y.x - 1.106 * y.y + 1.703 * y.z
  );
}
void main() {
  vec2 vpx = uv * size / unit;
  float lineY = floor(vpx.y / 2.4);
  float pxX = unit / size.x;
  float f24 = mod(floor(time * 24.), 67.);
  float f18 = mod(floor(time * 18.), 53.);

  // Wandering tracking band + head-switch distortion at very bottom.
  float bandY = fract(time * .068 + sin(time * .17) * .11);
  float bd = abs(uv.y - bandY);
  bd = min(bd, 1. - bd);
  float track = sstep(.085, .012, bd);
  float headSwitch = sstep(.038, 0., uv.y);

  // Horizontal line jitter: gentle tape flutter + sharp horizontal tear on hits.
  float jitterAmp = (hits.x * 14. + kick * 10. + hits.y * 4.) * smoothstep(.22, .95, noise(vec2(lineY * .12, f24 * .7)));
  float flutter = (noise(vec2(lineY * .16, mod(time, 40.) * 9.)) - .5) * 2.4;
  float trackTear = track * (sin(vpx.y * .16 + time * 9.) * 6. + (hash1(lineY + f24 * 1.7) - .5) * 18.);
  float headTear = headSwitch * (1. - uv.y / .038) * (12. + sin(time * 6.) * 6.) * (hash1(lineY * 1.3 + f24 * .9) - .35);
  float shiftX = (flutter + jitterAmp * (hash1(lineY + f24 * 2.3) - .5) + trackTear + headTear) * pxX;

  vec2 p = vec2(uv.x + shiftX, uv.y);
  vec3 c0 = samp(p);
  vec3 yiq0 = toYIQ(c0);

  // Luma edge sharpening (classic VCR edge enhancer).
  float yL = toYIQ(samp(p - vec2(2.4 * pxX, 0.))).x;
  float yR = toYIQ(samp(p + vec2(2.4 * pxX, 0.))).x;
  float ySharp = max(0., yiq0.x * 1.24 - (yL + yR) * .12);

  // Delayed & smeared chroma (color-under trails rightward ~10-22 virtual px).
  vec2 iq = vec2(0.);
  float wSum = 0.;
  for (int i = 0; i < 6; i++) {
    float fi = float(i);
    float dx = (-3. - fi * 4.2 - track * 5.) * pxX;
    float w = exp(-fi * .28);
    vec3 sy = toYIQ(samp(p + vec2(dx, 0.)));
    iq += sy.yz * w;
    wSum += w;
  }
  iq /= wSum;
  // Chroma phase wobble inside tracking band.
  float phase = track * .9 * sin(time * 3.1 + uv.y * 28.);
  iq = turn(phase) * iq;
  iq *= mix(1.25, .42, track * .75);
  // Subtle rainbow artifact strictly on crisp high-contrast edges (never in smooth bloom!).
  float edge = smoothstep(.05, .28, abs(yL - yR));
  iq += vec2(sin(vpx.x * .65 + vpx.y * .15), cos(vpx.x * .65 - vpx.y * .15)) * edge * .10;

  vec3 col = max(vec3(0.), fromYIQ(vec3(ySharp, iq)));

  // Soft analog horizontal scanline shading.
  float sl = .9 + .1 * cos(vpx.y * 2.65);
  col *= sl;

  // Fine horizontal tape grain & tracking snow strictly where real signal exists (keeps faint bloom clean).
  float sig = smoothstep(.055, .24, max(ySharp, max(c0.r, max(c0.g, c0.b))));
  float tNoise = hash(vec2(mod(floor(vpx.x * .35), 251.), mod(lineY + f24 * 3.7, 197.))) - .5;
  col += vec3(tNoise * .085) * sig;
  float trackSnow = track * step(.74, hash(vec2(mod(floor(vpx.x / 5.5), 211.), mod(lineY + f24 * 5.3, 173.)))) * sig;
  col = mix(col, vec3(.88, .90, .94) * (.55 + .45 * hash1(lineY)), trackSnow * .88);

  // Brief horizontal oxide dropouts over lit regions.
  float dy = mod(floor(vpx.y / 2.0), 307.);
  float dHit = step(.985, hash1(dy * 1.7 + f18 * 3.1));
  float dStart = hash1(dy * 3.7 + f18 * 1.9) * size.x / unit;
  float dLen = 18. + hash1(dy * 5.1 + f18) * 52.;
  float dMask = dHit * step(dStart, vpx.x) * step(vpx.x, dStart + dLen);
  col = mix(col, vec3(.92, .92, .95) * (.7 + .3 * hash1(mod(floor(vpx.x * .2), 97.) + f18)), dMask * sig * .85);

  // Subtle faded VHS lift only in strong picture regions; true black & deep fade stay pure black.
  col = col * (1. - .07 * sig) + vec3(.01, .009, .015) * sig;
  col *= smoothstep(.008, .032, max(ySharp, luma(col)));
  color = vec4(clamp(col, 0., 1.), 1.);
}
