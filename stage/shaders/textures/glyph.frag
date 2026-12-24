//: screen

float seg(vec2 p, vec2 a, vec2 b) {
  vec2 pa = p - a, ba = b - a;
  float h = clamp(dot(pa, ba) / max(dot(ba, ba), 1e-5), 0., 1.);
  return length(pa - ba * h);
}
float ring(vec2 p, float r) { return abs(length(p) - r); }
float rune(vec2 p, int lvl, float var) {
  if (var > .5 && lvl < 9) p.x = -p.x;
  float d = 10.;
  if (lvl <= 0) return 10.;
  if (lvl == 1) {
    d = length(p) - .055;
  } else if (lvl == 2) {
    d = min(seg(p, vec2(0., -.24), vec2(0., .16)), length(p - vec2(0., .30)) - .045);
  } else if (lvl == 3) {
    d = min(seg(p, vec2(-.23, -.17), vec2(.0, .25)), seg(p, vec2(.0, .25), vec2(.23, -.17)));
    if (var > .35) d = min(d, length(p - vec2(0., -.24)) - .038);
  } else if (lvl == 4) {
    d = min(seg(p, vec2(-.23, -.29), vec2(.23, .29)), seg(p, vec2(-.22, .05), vec2(.20, .05)));
    d = min(d, length(p - vec2(-.19, .26)) - .042);
  } else if (lvl == 5) {
    d = min(seg(p, vec2(-.19, -.32), vec2(-.19, .30)), seg(p, vec2(-.19, .30), vec2(.21, .12)));
    d = min(d, seg(p, vec2(-.26, -.06), vec2(.22, -.06)));
    d = min(d, length(p - vec2(.19, -.26)) - .045);
  } else if (lvl == 6) {
    vec2 ap = abs(p);
    d = abs(ap.x * 1.15 + ap.y - .34);
    d = min(d, seg(p, vec2(0., -.35), vec2(0., .35)));
    d = min(d, length(p) - .06);
  } else if (lvl == 7) {
    d = min(ring(p, .26), seg(p, vec2(-.31, 0.), vec2(.31, 0.)));
    d = min(d, seg(p, vec2(0., -.36), vec2(0., .36)));
    d = min(d, length(p - vec2(.22, .26)) - .04);
  } else if (lvl == 8) {
    vec2 ap = abs(p);
    d = min(ring(p, .29), abs(ap.x + ap.y - .35));
    d = min(d, min(seg(p, vec2(-.33, -.12), vec2(.33, -.12)), seg(p, vec2(-.33, .12), vec2(.33, .12))));
    d = min(d, seg(p, vec2(0., -.38), vec2(0., .38)));
  } else {
    vec2 ap = abs(p);
    float box = max(ap.x - .31, ap.y - .35);
    d = min(abs(box), ring(p, .16) - .03);
    d = min(d, seg(p, vec2(-.30, -.32), vec2(.30, .32)));
    d = min(d, seg(p, vec2(-.30, .32), vec2(.30, -.32)));
    d = min(d, length(p) - .09);
  }
  return d;
}
void main() {
  vec2 vpx = uv * size / unit;
  vec2 cellSize = vec2(12.2, 14.2);
  vec2 cell = floor(vpx / cellSize);
  vec2 f = fract(vpx / cellSize) - .5;
  vec2 lp = f * vec2(1., 1.16);

  vec2 cellUv = (cell + .5) * cellSize * unit / size;
  vec3 c = samp(cellUv);
  float lum = luma(c);

  if (lum < .016) { color = vec4(0., 0., 0., 1.); return; }

  int lvl = int(clamp(floor(pow(lum, .68) * 10.), 0., 9.));
  float h = hash(cell + 17.3);
  float drift = h > .86 ? mod(floor(time * .45 + h * 11.), 29.) : 0.;
  float var = hash(cell + vec2(drift * 3.1, 7.9));
  if (h > .82) lp = vec2(lp.y, -lp.x) * (lvl == 9 ? 1. : .92);

  float d = rune(lp, lvl, var);
  float thick = mix(.074, .110, smoothstep(.18, .88, lum));
  float stroke = sstep(thick + .038, thick - .015, d);
  float glow = exp(-max(0., d) * 8.5) * .36;

  vec3 col = c * (stroke * 2.15 + glow);
  col += mix(c, vec3(1.), .28) * stroke * smoothstep(.45, .95, lum) * .48;
  color = vec4(clamp(col, 0., 1.), 1.);
}
