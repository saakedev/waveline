//: screen

float bayer8(vec2 p) {
  ivec2 i = ivec2(mod(p, 8.));
  int x = i.x ^ i.y, y = i.y;
  int v = ((x & 1) << 5) | ((y & 1) << 4) | ((x & 2) << 2) | ((y & 2) << 1) | ((x & 4) >> 1) | ((y & 4) >> 2);
  return (float(v) + .5) / 64.;
}
void main() {
  vec2 vpx = uv * size / unit;
  float pxSize = 7.0;
  vec2 cell = floor(vpx / pxSize);
  vec2 cellUv = (cell + .5) * pxSize * unit / size;
  vec3 c = samp(cellUv);
  float lum = luma(c);

  // Strictly keep true black pixels at tone 0 (zero dither scatter on dead black).
  if (lum < .014) { color = vec4(0., 0., 0., 1.); return; }

  float thr = (bayer8(cell) - .5) * .32;
  float val = clamp(pow(lum, .72) + thr, 0., .999);
  int tone = int(floor(val * 4.));

  vec3 col = vec3(0.);
  if (tone == 1) col = hue(.16) * .38;
  else if (tone == 2) col = hue(.52) * .84;
  else if (tone >= 3) col = mix(hue(.90), vec3(1., .98, .94), .40);

  color = vec4(clamp(col, 0., 1.), 1.);
}
