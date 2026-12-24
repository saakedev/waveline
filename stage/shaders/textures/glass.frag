//: screen

void main() {
  vec2 vpx = uv * size / unit;
  float pxX = unit / size.x;
  float pxY = unit / size.y;
  float fluteW = 26.;

  float id = floor(vpx.x / fluteW);
  float fx = fract(vpx.x / fluteW) - .5;
  float nx = fx * 2.;

  // Tiny cast-glass vertical surface waviness unique to each reed.
  float wobble = (noise(vec2(id * 3.7, vpx.y * .018)) - .5) * .12;
  float bend = nx * (.70 + .30 * nx * nx) + wobble;

  // Cylindrical lens refraction: pulls adjacent content inward and repeats strips across flute curves.
  float shiftX = -bend * fluteW * .86 * pxX;
  float shiftY = (noise(vec2(id * 11.3, vpx.y * .012)) - .5) * 4. * pxY;
  vec2 rp = vec2(uv.x + shiftX, uv.y + shiftY);

  // Subtle chromatic edge dispersion through thick glass flutes.
  float disp = nx * abs(nx) * 2.8 * pxX;
  vec3 c;
  c.r = samp(rp + vec2(disp, 0.)).r;
  c.g = samp(rp).g;
  c.b = samp(rp - vec2(disp, 0.)).b;

  // Slight internal glass softness vertically.
  vec3 vSoft = (samp(rp + vec2(0., 3.2 * pxY)) + samp(rp - vec2(0., 3.2 * pxY))) * .5;
  c = mix(c, vSoft, .24);

  // Broad sample behind this flute powers bright vertical caustic edges (unlit flutes stay pure black).
  vec3 behind = (samp(uv) + samp(vec2(uv.x + 9. * pxX, uv.y)) + samp(vec2(uv.x - 9. * pxX, uv.y))) / 3.;
  float bLum = max(luma(c), luma(behind));

  // Specular ridge & valley groove highlights between vertical flutes.
  float edgeGroove = pow(abs(nx), 6.5);
  float specularLeft = exp(-sq((nx + .76) * 6.5));
  float specularRight = exp(-sq((nx - .82) * 8.5)) * .62;
  float valleyDark = 1. - smoothstep(.86, 1., abs(nx)) * .54;

  vec3 glassTint = vec3(.93, .98, 1.0);
  vec3 col = c * glassTint * valleyDark;
  float edgeLight = specularLeft * .62 + specularRight * .50 + edgeGroove * .30;
  col += mix(behind, glassTint * bLum, .50) * edgeLight * smoothstep(.015, .18, bLum);

  col *= smoothstep(.003, .016, bLum);
  color = vec4(clamp(col, 0., 1.), 1.);
}
