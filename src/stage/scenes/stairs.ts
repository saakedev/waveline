// Stairs: a square stairwell with no bottom. Its steps are the notes, and what was just played runs down them into the
// dark. Hooded figures wind down it with lamps. In the build-up they stop and look up at you while the whole well is
// wrung like a cloth; on the drop it lets go and you fall. Afterwards they stand on the undersides, head down, watching.
import type { Kit, Scene } from '../engine';
import { COMMON, WALK } from '../glsl';

/** Half the open shaft, half the whole well, one floor to the next, steps on a side. */
const A = 1.35, B = 2.6, FLOOR = 3.7, STEPS = 9;

const FRAG = `#version 300 es
precision highp float;
in vec2 uv; out vec4 color;
${COMMON}${WALK}
const float A = ${A.toFixed(2)}, B = ${B.toFixed(2)}, M = ${((A + B) / 2).toFixed(3)}, H = ${FLOOR.toFixed(2)}, TALL = 1.5, RISE = ${(FLOOR / 4).toFixed(4)}, N = ${STEPS}., DZ = ${(2 * A / STEPS).toFixed(4)};
uniform vec3 eye, ahead_, right, up; uniform float zoom, wring, spin, march, look, over, slide; uniform vec2 sway, gaze; uniform vec4 orb; uniform float lid;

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

// What waits at the end of the well: an eye as wide as the shaft. It has a goat's pupil, and its threads are the spectrum.
vec3 watching(vec3 n, vec3 v, vec3 x, vec3 y, vec3 z) {
  vec2 q = vec2(dot(n, x), dot(n, y)) - gaze; float r = length(q), a = atan(q.y, q.x) / 6.2831853 + .5;
  float band = abs(fract(a * 2.) * 2. - 1.), loud = heard(band, r * .9).y;
  float thread = noise(vec2(a * 90., r * 5. - travel * .12)) * .6 + noise(vec2(a * 230. + r * 7., r * 9.)) * .4;
  float ring = .56 + .05 * loud;
  // The iris: threads that pull at the pupil, a dark rim, and a colour that turns as it goes out.
  vec3 iris = mix(hue(.12 + .5 * band), hue(.85), smoothstep(.18, ring, r)) * (.10 + 1.25 * thread * thread * (.45 + loud)) * smoothstep(ring + .02, ring - .07, r);
  iris *= smoothstep(.06, .22, r);
  float veins = smoothstep(.10, .0, abs(noise(q * 5. + 3. * noise(q * 3.)) - .5)) * smoothstep(ring, .95, r);
  vec3 white = mix(vec3(.30, .28, .27), hue(.05), .25 + .6 * veins) * .34 * (1. - .75 * smoothstep(.55, 1., r));
  vec3 col = mix(white, iris, smoothstep(ring + .05, ring + .0, r));
  // A goat's pupil: a bent slot, wider at its ends, with an edge that is never still.
  vec2 g = q; g.y += .10 * g.x * g.x * sin(travel * .21) + .018 * sin(g.x * 9. + travel * .7);
  vec2 slot = abs(g) - vec2(.265 + kick * .03, .045 + .035 * lid + .22 * g.x * g.x + .02 * loud);
  float pupil = length(max(slot, 0.)) + min(max(slot.x, slot.y), 0.) - .03 - .030 * (noise(q * 13. + travel * .1) - .4) - .012 * noise(q * 40.);
  col *= smoothstep(-.004, .02, pupil);
  // The lamps, mirrored in the wet of it.
  vec2 wet = vec2(dot(n, x), dot(n, y));
  for (int i = 0; i < 4; i++) { float f = float(i); vec2 l = wet - .34 * vec2(cos(f * 1.57 + march * 1.57), sin(f * 1.57 + march * 1.57)) - .05; col += mix(vec3(1.), hue(.1 + .25 * f), .5) * (.9 * smoothstep(.035, .008, length(l * vec2(1., 1.5))) + .05 * smoothstep(.2, 0., length(l))); }
  // Wet lids, folded, growing out of the walls. The upper one hangs.
  float uneven = .05 * noise(vec2(wet.x * 5., travel * .05)) + .02 * noise(vec2(wet.x * 21., 3.));
  float gap = lid * (1. - wet.x * wet.x * 1.05) * .80 + uneven, shut = wet.y > 0. ? wet.y - gap * .82 : -wet.y - gap * .98;
  float fold = .5 + .5 * sin(shut * 30. + 9. * noise(wet * vec2(3., 6.)) + 3. * noise(wet * vec2(13., 4.))), pore = noise(wet * 46.);
  float edge = smoothstep(.055, .012, abs(shut - .022));
  vec3 skin = mix(hue(.04), hue(.82), .25 + .3 * fold) * (.035 + .10 * fold * smoothstep(.5, .0, shut) + .05 * pore) + mix(vec3(1.), hue(.05), .6) * edge * (.10 + .22 * pore * pore);
  skin *= smoothstep(.93, .50, length(wet));
  // It is dark under them, and round where the ball goes in.
  col *= smoothstep(-.01, -.26, shut) * smoothstep(.95, .60, length(wet));
  return mix(col, skin, smoothstep(-.010, .010, shut));
}

void main() {
  vec2 sp = (pixel() * 2. - size) / min(size.x, size.y);
  vec3 rd = normalize(right * sp.x + up * sp.y + ahead_ * zoom), ro = eye;
  float wide = beam(2. / min(size.x, size.y) / zoom) * 1.6, t = max(.05, ahead().x), end = 34.;
  float d = 0., kind = 0., id = 0., loud = 0.;
  bool hit = false;
  // Nothing beyond the eye is looked at.
  float b = dot(orb.xyz, rd), c = dot(orb.xyz, orb.xyz) - orb.w * orb.w, disc = b * b - c, sees = disc > 0. ? b - sqrt(disc) : 99.;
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
    // A step that is played comes out over the shaft with its colour along the edge and down its front.
    if (kind > .5 && kind < 1.5) {
      float edge = smoothstep(.10, .0, abs(l.x - A + slide * loud)) + .55 * smoothstep(.5, .9, -m.z) + .16;
      col += hue(id) * loud * edge * (.35 + .65 * grit) * 2.3;
    }
    col *= mix(.25, 1., shade) * mix(.45, 1., deep);
    if (kind > 4.5 && kind < 5.5) col = mix(hue(.08 + .84 * fract(id * 7.)), vec3(1., .85, .62), .35) * 5.;
    if (kind > 5.5) col = mix(hue(.5), vec3(1.), .6) * 4.5 * look;
    col *= exp(-max(0., dist - 1.5) * .105) * smoothstep(.05, .5, dist);
  }
  if (!hit && sees < 90.) {
    vec3 m = normalize(rd * sees - orb.xyz), z = -normalize(orb.xyz), x = normalize(cross(vec3(.0, .02, 1.), z)), y = cross(z, x);
    col = watching(m, -rd, x, y, z) * exp(-sees * .035) * smoothstep(.0, .5, dot(m, z));
  }
  color = vec4(max(col, 0.), 1.);
}`;

type V3 = [number, number, number];
const clamp = (x: number, a: number, b: number) => Math.min(b, Math.max(a, x));
const mix = (a: number, b: number, t: number) => a + (b - a) * t;
const blend = (a: V3, b: V3, t: number): V3 => [mix(a[0], b[0], t), mix(a[1], b[1], t), mix(a[2], b[2], t)];
const normal = (v: V3): V3 => { const l = Math.hypot(...v) || 1; return [v[0] / l, v[1] / l, v[2] / l]; };
const cross = (a: V3, b: V3): V3 => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];

export default function create({ make, walk, solid, frame }: Kit): Scene {
  const prog = make(null, FRAG);
  let part = -1, mode = 0, wasDrop = 0, fallen = false, fall = 0, speed = 0, height = 0;
  let march = 40, look = 0, wring = 0.05, wringing = 0, spin = 0, over = 1, turnOver = 0;
  let open = 0, deep = 30, gx = 0, gy = 0;
  let ahead: V3 = [0, -1, 0], top: V3 = [0, 0, 1], at: V3 = [0.4, 0, 0.2];

  return {
    draw() {
      const { dt, travel, tension, drop, kick, energy, rest } = frame;
      const ease = (seconds: number) => 1 - Math.exp(-dt / seconds);
      if (drop > wasDrop + 0.22) { part = frame.chapters; fallen = true; speed = 13; turnOver = over > 0 ? 1 : turnOver; }
      else if (part < 0 || (frame.chapters !== part && drop < 0.25)) { part = frame.chapters; mode = ((part % 4) + 4) % 4; fallen = false; }
      wasDrop = drop;
      fall += ((fallen ? 1 : 0) - fall) * ease(fallen ? 0.12 : 0.6);

      // The well is wrung in the build-up. Letting go, it swings past straight and back like a spring.
      const wantWring = tension * 0.55 + Math.sin(travel * 0.17) * 0.09 + (fallen ? Math.sin(travel * 0.23) * 0.24 : 0.09);
      wringing += ((wantWring - wring) * 26 - wringing * 3.4) * dt; wring = clamp(wring + wringing * dt, -0.5, 0.7);
      const hold = clamp((tension - 0.04) / 0.3, 0, 1);
      look += (Math.max(hold, fall) - look) * ease(0.35);
      march -= dt * (0.09 + energy * 0.13 + kick * 0.12) * (1 - hold) * (1 - fall * 0.75) * (1 - rest * 0.7);
      // They change feet while you fall and cannot see it.
      if (fallen && speed < 11) over = -1; else if (!fallen && fall < 0.5) over = 1;

      const steady = mode === 1 ? 0.28 : mode === 3 ? -0.2 : -0.24;
      const wantSpeed = fallen ? -(1.5 + energy * 1.6 + kick * 1.2) : steady * (0.6 + energy) * (1 - hold * 0.9) - (mode === 1 ? -1 : 1) * kick * 0.25;
      speed = fallen && speed > 1.6 ? speed * Math.exp(-dt / 1.6) : speed;
      height += dt * (fallen && speed > 1.6 ? -speed : wantSpeed);
      spin += dt * ((0.05 + energy * 0.06) * (1 - hold * 0.8) + fall * (0.10 + 0.05 * speed));

      // The eye at the end: a slit while they walk, wide in the build-up, and on the drop you fall at it.
      const way = mode === 1 || mode === 3 ? mix(1, -1, fall) : -1;
      const blink = Math.max(0, Math.sin(travel * 0.47) * Math.sin(travel * 0.31 + 1) * 6 - 4.6);
      open += (clamp(0.16 + 0.10 * Math.sin(travel * 0.21) + hold * 0.75 + fall * (0.62 + 0.3 * Math.sin(travel * 0.33)), 0.03, 1) * (1 - Math.min(0.96, blink)) - open) * ease(fallen ? 0.25 : 0.7);
      deep += (mix(mix(22, 13, hold), 7.6 + 2.3 * Math.sin(travel * 0.29 + 2) + 1.2 * Math.sin(travel * 0.17) - kick * 0.9, fall) - deep) * ease(fallen ? 0.6 : 1.4);
      const stray = clamp(Math.sin(travel * 0.53) * 3 - 1.2, 0, 1);
      gx += (0.30 * stray * Math.sin(Math.floor(travel * 0.6) * 2.4) + 0.04 * Math.sin(travel * 0.91) - gx) * ease(0.07); gy += (0.22 * stray * Math.cos(Math.floor(travel * 0.6) * 1.7) + 0.03 * Math.cos(travel * 0.7) - gy) * ease(0.07);
      const sway = [Math.sin(travel * 0.11) * 2.2 + Math.sin(travel * 0.041) * 1.5, Math.cos(travel * 0.087) * 2.2], bend = deep * deep / (34 + 1.6 * deep);

      const s = Math.sin(travel * 0.13), c = Math.cos(travel * 0.103);
      let wantAt: V3, wantAhead: V3, wantTop: V3 = [0, 0, 1], zoom: number;
      if (mode === 1) { wantAt = [0.5 + 0.2 * s, 0, -0.35 + 0.2 * c]; wantAhead = [-0.25 + s * 0.14, 1, 0.22 * c]; zoom = 1.0; }
      else if (mode === 2) { wantAt = [-0.95, 0, 0.1 * s]; wantAhead = [1, -0.34 + c * 0.12, 0.35 + 0.2 * s]; wantTop = [0, 1, 0.2 * s]; zoom = 1.0; }
      else if (mode === 3) { wantAt = [-0.7, 0, 0.5 * c]; wantAhead = [0.75, 0.62, 0.3 * s]; wantTop = [0.2 * s, -1, 0]; zoom = 0.95; }
      else { wantAt = [0.42 + 0.2 * s, 0, 0.3 * c]; wantAhead = [-0.16 + s * 0.10, -1, 0.12 * c]; zoom = 0.8; }
      wantAhead = blend(wantAhead, [0.15 * s, -1, 0.15 * c], fall); wantTop = blend(wantTop, [0, 0, 1], fall); wantAt = blend(wantAt, [0.5 * s, 0, 0.5 * c], fall);
      // In the build-up you lean over the rail, and see what is down there.
      if (mode === 0) { wantAhead = blend(wantAhead, [0, -1, 0], hold); wantAt = blend(wantAt, [0.12 * s, 0, 0.12 * c], hold); }
      const aimed: V3 = [sway[0] * bend - at[0], way * deep, sway[1] * bend - at[2]];
      if (mode < 2 || fall > 0.3) wantAhead = blend(wantAhead, normal(aimed), Math.max(fall * (0.72 + 0.26 * Math.sin(travel * 0.41 + 1)), mode === 0 ? hold * 0.9 : 0));
      zoom = mix(mix(zoom, zoom * 1.25, hold), 1.28 + 0.22 * Math.sin(travel * 0.19), fall) + kick * 0.05;
      ahead = normal(blend(ahead, wantAhead, ease(0.5))); top = blend(top, wantTop, ease(0.5)); at = blend(at, wantAt, ease(0.7));
      const right = normal(cross(ahead, top)), up = cross(right, ahead);
      if (frame.width < frame.height) zoom *= 1.1;

      const set = prog.use();
      set.orb([sway[0] * bend - at[0], way * deep, sway[1] * bend - at[2], 3.0]); set.lid(open); set.gaze([gx, gy]);
      set.eye([at[0], height, at[2]]); set.ahead_(ahead); set.right(right); set.up(up); set.zoom(zoom);
      set.wring(wring); set.spin(spin); set.march(march); set.look(look); set.over(over);
      set.slide(0.55);
      set.sway(sway);
      solid();
      walk(set);
    },
    dispose() { prog.dispose(); },
  };
}
