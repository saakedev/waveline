//: screen

float ringEdge(vec2 p, vec2 px, out float avg, out vec3 tint) {
  vec3 c = samp(p);
  float l0 = luma(c);
  float r = 6.8;
  float rL = luma(samp(p - vec2(r, 0.) * px));
  float rR = luma(samp(p + vec2(r, 0.) * px));
  float rD = luma(samp(p - vec2(0., r) * px));
  float rU = luma(samp(p + vec2(0., r) * px));
  float d1 = luma(samp(p + vec2(r, r) * px * .8));
  float d2 = luma(samp(p + vec2(-r, r) * px * .8));
  float d3 = luma(samp(p + vec2(r, -r) * px * .8));
  float d4 = luma(samp(p + vec2(-r, -r) * px * .8));
  avg = (rL + rR + rD + rU + (d1 + d2 + d3 + d4) * .7) / 6.8;
  vec2 grad = vec2(rR - rL, rU - rD) + vec2(d1 - d2 + d3 - d4, d1 + d2 - d3 - d4) * .45;
  float edge = length(grad);
  // Hollow X-ray cavity: blazing outline, deeply sunken dark middle.
  float hollow = edge * 1.95 + max(0., avg - l0 * .85) * 1.35;
  float sink = smoothstep(.14, .65, l0 * avg * 1.8);
  tint = c;
  return max(0., hollow * (1. - sink * .68) + l0 * .10 * (1. - sink * .90));
}
void main() {
  vec2 px = unit / size;
  vec2 drift = vec2(sin(time * .41) * 12. + cos(time * .23) * 6., cos(time * .37) * 7. + sin(time * .29) * 3.5) * px;
  float scale = 1.038 + .020 * sin(time * .31) + kick * .022;

  float avg1, avg2;
  vec3 t1, t2;
  float g1 = ringEdge(uv, px, avg1, t1);
  vec2 p2 = .5 + (uv - .5) / scale + drift;
  float g2 = ringEdge(p2, px * 1.55, avg2, t2);

  vec3 xrayCol = vec3(.52, .84, 1.0);
  vec3 ghostCol = vec3(.78, .60, 1.0);
  vec3 c1 = mix(xrayCol, clamp(t1 * 1.4, 0., 1.), .32) * g1 * .72;
  vec3 c2 = mix(ghostCol, clamp(t2 * 1.2, 0., 1.), .25) * g2 * .48;

  vec3 col = c1 + c2;
  float solidCore = smoothstep(.28, .82, luma(t1) * smoothstep(.16, .58, avg1));
  col *= 1. - solidCore * .62;

  float lum = luma(col);
  float f16 = mod(floor(time * 16.), 59.);
  float grain = (hash(vec2(mod(floor(uv.x * size.x / (1.5 * unit)), 251.), mod(floor(uv.y * size.y / (1.5 * unit)) + f16 * 3.1, 197.))) - .5) * .07;
  col += xrayCol * grain * smoothstep(.02, .2, lum);

  col *= smoothstep(.004, .02, max(max(luma(t1), avg1), max(luma(t2), avg2)));
  color = vec4(clamp(col, 0., 1.), 1.);
}
