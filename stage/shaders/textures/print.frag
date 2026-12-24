//: screen

float plate(vec2 vpx, float angle, float pitch, vec2 misreg, int ch) {
  mat2 rot = turn(angle);
  mat2 irot = turn(-angle);
  vec2 gp = rot * (vpx + misreg) / pitch;
  vec2 cell = floor(gp);
  vec2 f = fract(gp) - .5;
  vec2 sampleUv = (irot * (cell + .5) * pitch - misreg) * unit / size;
  vec3 c = samp(sampleUv);
  float val = ch == 0 ? c.r : (ch == 1 ? c.g : (ch == 2 ? c.b : max(0., luma(c) - .40) * 1.65));
  float inkNoise = (noise(vpx * .52 + float(ch) * 13.) - .5) * .045;
  float rad = sqrt(clamp(val, 0., 1.)) * .60;
  float aa = .07;
  float d = length(f) + inkNoise * smoothstep(.05, .3, val);
  return sstep(rad + aa, rad - aa, d) * step(.022, val);
}
void main() {
  vec2 vpx = uv * size / unit;
  float pitch = 8.8;

  // Classic screenprint rosette angles: 15°, 75°, 0°, 45° with visible plate misregistration.
  float dR = plate(vpx, .2618, pitch, vec2(1.9, -.85), 0);
  float dG = plate(vpx, 1.3090, pitch, vec2(-.45, .62), 1);
  float dB = plate(vpx, 0.0, pitch, vec2(-1.75, 1.35), 2);
  float dK = plate(vpx, .7854, pitch * .92, vec2(.7, 1.15), 3);

  vec3 col = vec3(dR * 1.16, dG * 1.12, dB * 1.18);
  col += vec3(.95, .93, .89) * dK * .64;

  // Paper tooth visible only inside printed ink dots.
  float tooth = .86 + .25 * noise(vpx * .82);
  float hasInk = smoothstep(.01, .15, max(dR, max(dG, max(dB, dK))));
  col *= mix(1., tooth, hasInk);

  color = vec4(clamp(col, 0., 1.), 1.);
}
