#version 300 es
precision highp float;
in vec2 uv; out vec4 color;

//: common

//: walk

const float A = 1.35, B = 2.60, M = 1.975, H = 3.70, TALL = 1.5, RISE = 0.9250, N = 9., DZ = 0.3000;
uniform vec3 eye, ahead_, right, up; uniform float zoom, wring, spin, march, look, over, slide; uniform vec2 sway; uniform vec4 orb; uniform float lid, chase;
// How dark the steps are, and how long ago the drop was that lit them again, and how heavy.
uniform float dusk; uniform vec2 shock;

float box(vec3 p, vec3 b) { p = abs(p) - b; return length(max(p, 0.)) + min(max(p.x, max(p.y, p.z)), 0.); }
float smin(float a, float b, float k) { float h = clamp(.5 + .5 * (b - a) / k, 0., 1.); return mix(b, a, h) - k * h * (1. - h); }
float limb(vec3 p, vec3 a, vec3 b, float ra, float rb) { p -= a; b -= a; float h = clamp(dot(p, b) / dot(b, b), 0., 1.); return length(p - b * h) - mix(ra, rb, h); }

// What the nearest thing is: 0 wall, 1 step, 2 rail, 3 cloth, 4 the dark in a hood, 5 lamp, 6 eye. And whose it is.
float made, whose, played;

// The well hangs, sways and is wrung around the place where you are.
float wrung(float y) { return spin + wring * (y - eye.y); }
vec2 hang(float y) { float d = y - eye.y; return sway * d * d / (34. + 1.6 * abs(d)); }
vec3 straight(vec3 p) { p.xz -= hang(p.y); p.xz = turn(wrung(p.y)) * p.xz; return p; }

// One of the four sides, seen as if it were the only one: x out from the shaft, z along it, climbing.
vec3 side(vec3 p, out float k) {
  if (abs(p.x) > abs(p.z)) { k = p.x > 0. ? 0. : 2.; return vec3(abs(p.x), p.y, p.x > 0. ? p.z : -p.z); }
  k = p.z > 0. ? 1. : 3.; return vec3(abs(p.z), p.y, p.z > 0. ? -p.x : p.x);
}
// Somebody on their way down. Everyone on a side is equally far along it.
float along() { return (fract(march) * 2. - 1.) * M; }
float climb(float z) { return clamp((z + A) / (2. * A), 0., 1.) * RISE; }
float who(float n, float k) { return hash1(n * 4. + k + floor(march) * 1. + 7.3); }

float figure(vec3 q, float id, float best) {
  float far = length(q - vec3(0., .5, 0.)) - .72;
  if (far > .2) return min(best, far);
  float pace = march * 26. + id * 40.;
  q.y -= abs(sin(pace)) * .022 * (1. - look);
  q.x += sin(pace) * .016 * (1. - look);
  float t = clamp(q.y / .8, 0., 1.), a = atan(q.x, q.z);
  float cloth = length(q.xz * vec2(1., 1.12)) - mix(.235, .10, pow(t, .8)) - (sin(a * 8. + id * 20.) * .016 + sin(a * 13. - q.y * 6.) * .008) * (1. - t);
  cloth = max(cloth, max(-q.y, q.y - .80)) * .8;
  cloth = smin(cloth, limb(vec3(abs(q.x), q.yz), vec3(.02, .75, 0.), vec3(.135, .69, .01), .072, .05), .05);
  // The hood: bent over the stairs, until it lifts to you.
  vec3 h = q - vec3(0., .86, -.02);
  h.yz = turn(mix(.55, -.95 * over, look)) * h.yz;
  float hood = limb(h, vec3(0., -.03, .01), vec3(0., .13, .07), .118, .045);
  float hole = length((h - vec3(0., -.005, -.095)) * vec3(1., .82, 1.)) - .083;
  hood = max(hood, -hole);
  cloth = smin(cloth, hood, .035);
  if (cloth < best) { best = cloth; made = 3.; whose = id; }
  float dark = length(h - vec3(0., 0., -.035)) - .075;
  if (dark < best) { best = dark; made = 4.; whose = id; }
  float eyes = length(vec3(abs(h.x) - .030, h.y - .012, h.z + .108)) - .0125 * look - .0005;
  if (eyes < best) { best = eyes; made = 6.; whose = id; }
  if (id > .42) {
    best = min(best, limb(q, vec3(-.13, .66, -.02), vec3(-.17, .50, -.26), .040, .024));
    vec3 l = q - vec3(-.17, .37, -.28);
    float cage = max(box(l, vec3(.052, .075, .052)), -box(l, vec3(.040, .060, .2)));
    cage = min(max(cage, -box(l, vec3(.2, .060, .040))), limb(l, vec3(0., .07, 0.), vec3(0., .14, .01), .05, .008));
    if (cage < best) { best = cage; made = 2.; }
    float flame = length(l * vec3(1., .75, 1.)) - .032;
    if (flame < best) { best = flame; made = 5.; whose = id; }
  }
  return best;
}

float well(vec3 world) {
  float k; vec3 p = side(straight(world), k);
  float slope = climb(p.z), base = k * RISE;
  // The flight under this point, and the bottom of the one above it.
  float n = floor((p.y - base - slope + .42) / H);
  p.y -= n * H + base;
  float best = B - p.x;
  made = 0.; whose = n * 4. + k; played = 0.;
  // Doorways that lead nowhere.
  vec3 door = vec3(p.x - B, p.y - slope * .0 - RISE * .5 - 1.0, p.z);
  float open = max(max(abs(door.z) - .34, abs(door.y) - .52), -door.x - .6);
  open = min(open, max(length(door.yz - vec2(.52, 0.)) - .34, -door.x - .6));
  best = max(best, -open); best = max(best, -(.45 - (B + .45 - p.x)) - 9.);
  best = min(best, max(abs(open) - .055, abs(door.x) - .05));

  float near = max(A - p.x, 0.);
  float leaning = .966;
  float under = (p.y - slope + .30) * leaning, roof = (slope + H - .40 - p.y) * leaning;
  roof = length(vec2(max(roof, 0.), near)) + min(max(roof, -near), 0.) * step(near, 0.);
  if (roof < best) { best = roof; made = 0.; }
  float carriage = max(abs(under) - .10, max(A + .06 - p.x, abs(p.z) - A));
  if (carriage < best) { best = carriage; made = 0.; }

  // The landing at this end of the flight, and the step here with the next one up.
  float top = p.z > 0. ? RISE : 0.;
  float landing = box(vec3(p.x - (M + .02), p.y - top + .13, abs(p.z) - M), vec3((B - A) * .5 + .02, .13, (B - A) * .5));
  if (landing < best) { best = landing; made = 1.; played = 0.; }
  float at = floor((p.z + A) / DZ);
  for (int j = ZERO; j < 2; j++) {
    float i = clamp(at + float(j), 0., N - 1.);
    float id = k * N + i, band = fract((id + .5) / (N * 4.));
    float loud = heard(band, min(3.4, abs(world.y - eye.y) * .085)).y;
    float out_ = slide * loud;
    vec3 q = vec3(p.x - (A + B) * .5 + out_ * .5, p.y - RISE * (i + 1.) / (N + 1.) + .10 - loud * .05, p.z + A - (i + .5) * DZ);
    float s = box(q, vec3((B - A) * .5 + out_ * .5, .10, DZ * .5 + .018) - .014) - .014;
    // Worn hollow in the middle by everybody who ever came down.
    s += .022 * exp(-q.x * q.x * 7.) * step(0., q.y);
    if (s < best) { best = s; made = 1.; whose = band; played = loud; }
  }

  // The rail, and a bar on every other step.
  float hold = length(vec2(p.x - A - .07, (p.y - slope - .60) * leaning)) - .034;
  float bar = max(length(vec2(p.x - A - .07, mod(p.z + A, DZ * 1.5) - DZ * .75)) - .013, abs(p.y - slope - .30) - .30);
  hold = min(hold, bar);
  float knob = length(vec3(p.x - A - .07, p.y - top - .70, abs(p.z) - A - .07)) - .075;
  float post = max(length(vec2(p.x - A - .07, abs(p.z) - A - .07)) - .045, abs(p.y - top - .34) - .36);
  hold = min(hold, min(knob, post));
  if (hold < best) { best = hold; made = 2.; }

  // Whoever is on this side, and near a corner whoever is about to come round it.
  float z = along();
  for (int j = ZERO; j < 2; j++) {
    vec3 q = p; float kk = k;
    if (j == 1) {
      if (abs(p.z) < p.x * .5) break;
      if (p.z > 0.) { q = vec3(p.z, p.y - RISE, -p.x); kk += 1.; } else { q = vec3(-p.z, p.y + RISE, p.x); kk -= 1.; }
    }
    float id = who(n + floor(kk / 4.), mod(kk, 4.));
    if (id < .12) continue;
    q -= vec3(M, climb(z), z);
    if (over < 0.) q.y = -(q.y - (H - .42));
    best = min(best, 9.);
    best = figure(q / TALL, id, best / TALL) * TALL;
  }
  return best;
}

// The last visible flight opens into a much deeper, turning shaft. Every
// square is another landing seen in perspective, lit by a different band.
vec3 beyond(vec2 p) {
  vec3 col = vec3(0.);
  float run = fract(chase * .5);
  for (int i = ZERO; i < 9; i++) {
    float depth = float(i) - run;
    float size_ = 1.43 * exp(-.24 * depth);
    vec2 q = turn(.14 * depth * (1. + .35 * tension)) * p;
    float radius = max(abs(q.x), abs(q.y));
    float d = abs(radius - size_);
    float line = .013 + .012 * size_;
    float band = .08 + .8 * float(i) / 9.;
    float pitch = heard(band, .08 * float(i)).y;
    float glow = .34 * exp(-d / (.04 + .04 * size_)) + .82 * (1. - smoothstep(0., line, d));
    float lit = (.24 + .42 * pitch + .24 * kick) * smoothstep(-1., .1, depth) * (1. - smoothstep(5., 8., depth));
    col += hue(band) * lit * glow;
  }
  return col * (.48 + .65 * lid) * (1. + .5 * dusk);
}

void main() {
  vec2 sp = (pixel() * 2. - size) / min(size.x, size.y);
  vec3 rd = normalize(right * sp.x + up * sp.y + ahead_ * zoom), ro = eye;
  float wide = beam(2. / min(size.x, size.y) / zoom) * 1.6, t = max(.05, ahead().x), end = 34.;
  float d = 0., kind = 0., id = 0., loud = 0.;
  bool hit = false;
  // Continue the masonry to an actual plane across the well. Rays going
  // the other way still reach the steps above the camera.
  float sees = abs(rd.y) > .1 && rd.y * orb.y > 0. && abs(orb.y) > 4. ? orb.y / rd.y : 99.;
  end = min(end, sees);
  int stage = 0;
  vec3 p = ro, n = vec3(0.);
  float shade = 1., deep = 1., off = .004;
  vec3 lamp = vec3(0.); vec2 reach = vec2(0.);
  // One loop for the walk, the way the surface faces and how closed in it is: the well is written into the shader once.
  for (int i = ZERO; i < 124; i++) {
    vec3 at = stage == 0 ? ro + rd * t : stage < 5 ? p + corner(stage - 1) * off : p + n * (stage == 5 ? .12 : .5);
    d = well(at);
    if (stage == 0) {
      if (d < max(.0016 * t + .0008, wide * t)) {
        if (t == ahead().x && d < 0.) { t = .05; continue; }
        if (scout > .5) break;
        hit = true; p = at; kind = made; id = whose; loud = played; off = .0016 * t + .0012; stage = 1; continue;
      }
      t += d * .6;
      if (t > end) break;
    } else {
      if (stage < 5) n += corner(stage - 1) * d;
      if (stage == 4) n = normalize(n + 1e-6);
      if (stage == 5) shade = clamp(d / .12, 0., 1.);
      if (stage == 6) { deep = clamp(d / .5, 0., 1.); break; }
      stage++;
    }
  }
  if (scout > .5) { color = vec4(max(.05, t * .985 - .02)); return; }

  vec3 col = vec3(0.);
  if (hit) {
    float k; vec3 w = straight(p), l = side(w, k);
    vec3 m = n; m.xz = turn(wrung(p.y)) * m.xz;
    float a = k * 1.5707963; mat2 r = mat2(cos(a), -sin(a), sin(a), cos(a)); m.xz = r * m.xz;
    vec3 v = -rd; v.xz = turn(wrung(p.y)) * v.xz; v.xz = r * v.xz;
    float slope = climb(l.z), floor_ = floor((l.y - k * RISE - slope + .42) / H);
    l.y -= floor_ * H + k * RISE;
    float far = p.y - eye.y, dist = t;

    // Old stone: courses of blocks, stains that ran down, chips and grit.
    vec3 face = abs(m); vec2 st = face.x > .6 ? l.zy : face.y > .6 ? l.xz : l.xy;
    vec2 cell = vec2(st.x * 1.7, st.y * 3.1); cell.x += .5 * mod(floor(cell.y), 2.) + hash1(floor(cell.y) + k * 7.) * .4;
    vec2 e = abs(fract(cell) - .5);
    float joint = kind < .5 && face.x > .6 ? smoothstep(.5, .455, e.x) * smoothstep(.5, .44, e.y) : 1.;
    float grit = .35 + .65 * (noise(st * 58. + k * 9.) * .5 + noise(st * 17. + k * 3.) * .5), stain = noise(vec2(st.x * 3.1 + k * 5., st.y * .8 + floor_ * 3.)), damp = smoothstep(.45, .8, stain);
    float tone = (.45 + .55 * noise(floor(cell) * 7.3)) * mix(.5, 1., joint) * (.55 + .6 * grit) * (1. - .55 * damp);
    if (kind < 2.5) m = normalize(m + (vec3(grit, noise(st * 21. + 3.), noise(st * 27. + 8.)) - .5) * (kind > 1.5 ? .1 : .24));
    vec3 stone = mix(vec3(.62), hue(.5), .30) * tone * .55;
    if (kind > .5 && kind < 1.5) stone = mix(vec3(.62), hue(id), .35) * (.35 + .5 * grit) * .6;
    if (kind > 1.5 && kind < 2.5) stone = mix(vec3(.3), hue(.35), .5) * .16;
    if (kind > 2.5) stone = mix(vec3(.2), hue(.85), .6) * .10;
    if (kind > 3.5) stone = vec3(0.);

    // Lamps: whoever is on this side, on the one before and on the one after, a floor up and a floor down.
    float z = along(), shine = mix(14., 70., damp);
    for (int j = ZERO; j < 6; j++) {
      float s = float(j % 3) - 1., kk = k + s, lift = j < 3 ? 0. : (l.y > 1.2 ? 1. : -1.);
      float idd = who(floor_ + lift + floor(kk / 4.), mod(kk, 4.));
      if (idd < .42) continue;
      vec3 q = vec3(M - .17 * TALL, climb(z) + .37 * TALL, z - .28 * TALL);
      if (over < 0.) q.y = climb(z) + H - .42 - .37 * TALL;
      if (s > .5) q = vec3(-q.z, q.y + RISE, q.x); else if (s < -.5) q = vec3(q.z, q.y - RISE, -q.x);
      q.y += lift * H;
      vec3 to = q - l; float dd = dot(to, to); to /= sqrt(dd);
      float lit = max(0., dot(m, to)) * (.3 + .7 * smoothstep(-.1, .3, deep)), power = 2.6 / (.12 + dd) * smoothstep(3.1, .5, sqrt(dd));
      vec3 warm = mix(hue(.08 + .84 * fract(idd * 7.)), vec3(1., .82, .6), .22);
      col += warm * power * (stone * lit * 1.5 + pow(max(0., dot(m, normalize(to + v))), shine) * (.05 + .5 * damp) * step(kind, 3.5));
    }
    // What comes up from below, or down from above: the far end of the well has a light of its own that turns.
    vec3 to_ = orb.xyz - (p - ro); float gone = length(to_);
    col += stone * mix(hue(.3), hue(.85), .5 + .5 * sin(far * .2 + travel * .05)) * max(0., dot(n, to_ / gone)) * lid * 26. / (20. + gone * gone) * deep;
    float rim = pow(1. - max(0., dot(m, v)), 3.);
    col += hue(fract(.7 + far * .03)) * rim * (kind > 2.5 && kind < 3.5 ? .30 : .05) * deep;
    // The light the drop lets go runs down the well, faster than you fall, over everything there is.
    float run_ = (abs(far) - shock.x * 17.) / (1.3 + shock.x * 1.6);
    float burst = exp(-run_ * run_) * shock.y * exp(-shock.x * 1.3);
    col += stone * hue(fract(.15 + far * .045)) * burst * (1.1 + 2.2 * max(0., dot(n, -rd))) * step(kind, 3.5);
    // A step that is played comes out over the shaft with its colour along the edge and down its front.
    if (kind > .5 && kind < 1.5) {
      float edge = smoothstep(.10, .0, abs(l.x - A + slide * loud)) + .55 * smoothstep(.5, .9, -m.z) + .16;
      float tread = abs(fract(far * .24 + chase * .5) - .5);
      float passing = 1. - smoothstep(.025, .14, tread);
      // While the song holds its breath they go out, the nearest first, and what is left is the light at the end.
      float lit_ = 1. - .9 * smoothstep(0., 1., dusk * 2.2 - abs(far) * .09);
      float note = max(loud, passing * (.12 + .60 * bass + .30 * hits.x)) * lit_ + burst * .8;
      col += hue(id) * note * edge * (.35 + .65 * grit) * 2.3;
    } else if (kind > 1.5 && kind < 2.5) {
      float pulse = 1. - smoothstep(.018, .11, abs(fract(far * .24 + chase * .5) - .5));
      col += hue(fract(.35 + .09 * far)) * (.06 + pulse * (.18 + .48 * hits.y) * (1. - .8 * dusk)) * (.3 + rim);
    }
    col *= mix(.25, 1., shade) * mix(.45, 1., deep);
    if (kind > 4.5 && kind < 5.5) col = mix(hue(.08 + .84 * fract(id * 7.)), vec3(1., .85, .62), .35) * 5.;
    if (kind > 5.5) col = mix(hue(.5), vec3(1.), .6) * 4.5 * look;
    col *= exp(-max(0., dist - 1.5) * .105) * smoothstep(.05, .5, dist);
  }
  if (!hit && sees <= 34.) {
    vec2 portal = turn(wrung(eye.y + orb.y)) * (rd * sees - orb.xyz).xz;
    col = beyond(portal) * exp(-sees * .025);
  }
  color = vec4(max(col, 0.), 1.);
}
