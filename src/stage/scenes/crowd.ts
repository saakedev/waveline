// Crowd: a packed room, and everybody has their back to you. The room is the spectrum: each of them jumps when their own
// note is played, and the sound runs through them from you to the stage. In the build-up they stop. On the drop every
// head comes round to you, all with the same smile, their eyes throw your own light back, and they sing the song at you
// while the floor rolls up around you, until you fly down the inside of a roll of people.
// Parts: among them; low over their heads; on the floor under them; on the stage, with all of them facing you.
import type { Kit, Scene } from '../engine';
import { COMMON, WALK } from '../glsl';

/** People round a closed roll, how far apart they stand in it and on the flat, and one row to the next. */
const ROUND = 26, APART = 0.86, FLAT = 0.6, ROW = 0.66;
const BEAMS = 7;

const FRAG = `#version 300 es
precision highp float;
in vec2 uv; out vec4 color;
${COMMON}${WALK}
const float ROW = ${ROW}, ROUND = ${ROUND}.;
uniform vec3 eye, ahead_, right, up; uniform float early, clear_, rolled; uniform float zoom, bent, apart, twist, look, grin, torch, arms, still, reach, low, facing;
uniform vec3 from[${BEAMS}], toward[${BEAMS}]; uniform vec2 beamBand[${BEAMS}]; uniform vec3 stage_;

float smin(float a, float b, float k) { float h = clamp(.5 + .5 * (b - a) / k, 0., 1.); return mix(b, a, h) - k * h * (1. - h); }
float smax(float a, float b, float k) { return -smin(-a, -b, k); }
float limb(vec3 p, vec3 a, vec3 b, float ra, float rb) { p -= a; b -= a; float h = clamp(dot(p, b) / dot(b, b), 0., 1.); return length(p - b * h) - mix(ra, rb, h); }
float ellip(vec3 p, vec3 r) { return (length(p / r) - 1.) * min(r.x, min(r.y, r.z)); }

// What the nearest thing is: 0 cloth, 1 skin, 2 hair, 3 teeth, 4 eye, 5 the inside of a mouth, 6 floor. Whose, how loud
// their note is, and where on the head.
float made, whose, played, beat, around; vec3 spot;

// A head, looking along z, one unit from its middle to the side. The same face on all of them.
float head_(vec3 h, float id, float open, float far) {
  vec3 m = vec3(abs(h.x), h.yz);
  float skull = ellip(h - vec3(0., .32, -.14), vec3(.74, .88, .98));
  float jaw = limb(h, vec3(0., -.12, .24), vec3(0., -.86 - open * .30, .46), .56, .22);
  float d = smin(skull, jaw, .30);
  float bow = h.y + .56 - .62 * h.x * h.x * grin + open * .10, wide = mix(.30, .60, grin);
  float gape = .035 * grin + .010 + open * .30, end = smoothstep(wide, wide * .45, m.x);
  made = 1.;
  bool near = far < 6.;
  if (near) {
  d = smin(d, limb(m, vec3(.10, .30, .80), vec3(.50, .27, .60), .10, .10), .16);
  d = smin(d, length(m - vec3(.50, -.14, .52)) - .17, .20);
  // Sockets, deeper than they should be, and the hollow under the cheekbones.
  d = smax(d, -(length((m - vec3(.33, .09, .92)) * vec3(1., 1.1, 1.)) - .23), .09);
  d = smax(d, -(length((m - vec3(.66, -.52, .56)) * vec3(1., .8, 1.)) - .16), .22);
  d = smin(d, limb(h, vec3(0., .18, .82), vec3(0., -.24, 1.05), .055, .10), .10);
  d = smin(d, length(m - vec3(.10, -.27, .93)) - .07, .06);
  d = smin(d, ellip(m - vec3(.82, .02, -.05), vec3(.07, .22, .14)), .05);
  // The smile goes further back than a mouth does. It opens with the voice.
  float slot = max(abs(bow) - gape * end, m.x - wide);
  float lips = max(abs(slot) - .035, -.3 + abs(h.z - .8));
  d = smin(d, max(lips, d - .035), .03);
  float hole = max(slot, .30 - h.z);
  if (-hole > d) { d = -hole; made = 5.; }
  // Too many teeth, in two rows.
  float arch = length(vec2(h.x, (h.z - .20) * 1.05)) - .60;
  float tooth = abs(arch) - .030 - .018 * abs(sin(h.x * 24.)), g = gape * end, ragged = .022 * sin(floor(h.x * 7.64) * 2.7 + id * 20.);
  float bite = max(bow - g - .03, g - (.13 + ragged) * end - bow), below = max(-g - .03 - bow, bow + g - (.09 - ragged) * end);
  tooth = max(max(tooth, min(bite, below)), max(m.x - wide * .86, .3 - h.z));
  if (tooth < d) { d = tooth; made = 3.; }
  } else {
    // From far away a face is two holes and a row of teeth.
    d = smax(d, -(length(m - vec3(.33, .09, .92)) - .23), .09);
    if (h.z > .2 && m.x < wide && abs(bow) < (gape + .06) * end) made = abs(bow) < gape - .07 ? 5. : 3.;
  }
  float ball = length(m - vec3(.31, .08, .665)) - (.135 + far * .013);
  if (ball < d) { d = ball; made = 4.; }
  // Hair: cropped, long, or none.
  if (id > .22) {
    float round_ = atan(h.x, -h.z), strand = (.004 * sin(round_ * 61. + 5. * sin(h.y * 2.6 + round_ * 3. + id * 50.)) + .030 * sin(round_ * 7. + 2.5 * sin(h.y * 2.1 + id * 60.))) * smoothstep(-.2, .5, .9 - h.y);
    vec3 c = h - vec3(0., .36, -.20);
    float hair = ellip(c, vec3(.85, .92, 1.0)) + (near ? strand : 0.);
    if (id > .56) hair = smin(hair, max(limb(h * vec3(.72, 1., 1.), vec3(0., .2, -.35), vec3(.0, -1.55, -.40), .62, .30), -1.62 - h.y + .11 * sin(round_ * 6. + id * 40.) + .025 * sin(round_ * 17.)) + strand, .15);
    hair = smax(hair, -(ellip(h - vec3(0., -.22, .92), vec3(.60, .98, .85))), .07);
    if (hair < d) { d = hair; made = 2.; }
  }
  return d;
}

float hand_(vec3 q, float s, float curl, float far) {
  if (far > 8.) return ellip(q - vec3(0., .04, .01), vec3(.05, .085, .018));
  float d = ellip(q, vec3(.038, .048, .018));
  for (int i = ZERO; i < 5; i++) {
    float f = float(i) - 1.5;
    vec3 a = i == 4 ? vec3(-.032 * s, -.012, .0) : vec3(f * .020 * s, .036, 0.), b = i == 4 ? vec3(-.075 * s, .03, .02) : vec3(f * .037 * s, .125 - abs(f) * .010, .012 + curl * .05);
    d = smin(d, limb(q, a, b, .0105, .0065), .012);
  }
  return d;
}

// One of them. q stands on the floor and looks along z at the stage; you is where the lens is, seen from there.
float person(vec3 q, vec3 you, float id, float loud, float far, float sing) {
  float best = 9.;
  // Above everything they have there is nothing to look for.
  float up0 = smoothstep(fract(id * 7.3) * .9, fract(id * 7.3) * .9 + .25, arms + loud * .35), up1 = smoothstep(fract(id * 7.3 + .37) * .9, fract(id * 7.3 + .37) * .9 + .25, arms + loud * .35);
  float over = q.y - mix(1.80, 2.24, step(.001, max(up0, up1)));
  float beside = max(over, length(q.xz) - .34);
  if (beside > .06) return beside;
  // Cloth, hung from the shoulders.
  vec3 s = vec3(abs(q.x), q.yz);
  float fold = (sin(q.x * 40. + q.y * 9. + id * 30.) + sin(q.z * 50. - q.y * 14.)) * .004;
  float cloth = limb(s, vec3(0., 1.375, -.02), vec3(.18, 1.32, -.01), .10, .070);
  cloth = smin(cloth, limb(q * vec3(1., 1., 1.25), vec3(0., 1.22, 0.), vec3(0., .2, 0.), .175, .20), .10) + fold;
  best = cloth; made = 0.;
  float neck = limb(q, vec3(0., 1.38, -.02), vec3(0., 1.54, .0), .060, .052);
  if (neck < best) { best = smin(best, neck, .05); made = 1.; } else best = smin(best, neck, .05);
  // Arms go up with the music, and one after another.
  for (int j = ZERO; j < 2; j++) {
    float a = j == 0 ? 1. : -1., own = fract(id * 7.3 + float(j) * .37);
    float lift = j == 0 ? up0 : up1;
    if (lift < .01 && q.y > 1.5) continue;
    float sway = sin(travel * 1.1 + id * 6.) * mix(.05, .015, reach) * (1. - still);
    vec3 sh = vec3(.185 * a, 1.33, -.01), el = mix(vec3(.245 * a, 1.05, -.04), mix(vec3(.245 * a, 1.60, .08), vec3(.12 * a, 1.58, .13 * a), reach), lift), ha = mix(vec3(.20 * a, .88, .10), mix(vec3(.17 * a + sway, 1.88 + .12 * own, .05), vec3(.03 * a + sway, 1.84 + .12 * own, .21 * a), reach), lift);
    float arm = min(limb(q, sh, el, .056, .042), limb(q, el, mix(el, ha, lift < .01 ? 1. : .45), .042, .036)) + fold;
    if (arm < best) { best = arm; made = 0.; }
    if (lift < .01) continue;
    float fore = limb(q, mix(el, ha, .4), ha, .031, .023);
    vec3 w = q - ha - vec3(0., .05, 0.) * lift; float gone = length(w) - .16;
    if (gone > .05) fore = min(fore, gone); else { w.xy = turn(-sway * 3. + .15 * a) * w.xy; fore = smin(fore, hand_(lift > .5 ? w : w * vec3(1., -1., 1.), a, .3 + .7 * sin(id * 40.), far), .02); }
    if (fore < best) { best = fore; made = 1.; }
  }
  vec3 c = vec3(0., 1.615, .02), h = q - c;
  float round_ = length((h + vec3(0., .03, 0.)) * vec3(1.2, .9, 1.1)) - .19;
  if (round_ > .045) return min(best, round_);
  // Which way the face is turned: to the stage, or all the way round to you.
  float mine = max(smoothstep(id * .5, id * .5 + .5, look), early * step(id, .05));
  vec3 to = normalize(you - c), f = vec3(0., .10 * sin(travel * 1.3 + id * 9.) * (1. - still), 1. - 2. * facing);
  f = normalize(mix(f, to, mine) + vec3(sign(id - .5) * sin(mine * 3.14159) * .7, 0., 0.));
  vec3 x = normalize(cross(vec3(.22 * sin(id * 31.) * mine, 1., 0.), f)), y = cross(f, x);
  h = vec3(dot(h, x), dot(h, y), dot(h, f)) / .112;
  float keep = made, d = head_(h, id, sing * (.3 + .7 * mine), far) * .112 * .85;
  if (d < best) { best = d; spot = h; } else made = keep;
  return best;
}

// Where the ray is going, while it walks; nothing otherwise.
vec3 heading; float leave;
float room(vec3 p) {
  leave = 99.;
  float R = 1. / bent, s = sign(bent), r = length(vec2(p.x, R - p.y)), high = s * (abs(R) - r);
  float top = mix(2.62, 2.82, rolled);
  if (high > top) return high - top + .12;
  float row = floor(p.z / ROW + .5), a = atan(p.x * s, (R - p.y) * s), wind = twist * (row * ROW - eye.z), wedge = apart * bent;
  float odd = .5 * mod(row, 2.), col = floor((a - wind) / wedge + .5 - odd), mid_ = (col + odd) * wedge + wind;
  // Their own piece of floor, as stiff as they are, however the room is rolled.
  vec2 across = vec2(cos(mid_), sin(mid_)), upward = vec2(-across.y, across.x), base = vec2(R * across.y, R - R * across.x);
  float who = mod(col, ROUND), id = hash(vec2(who + 3.1, mod(row, 389.) + 7.7));
  float band = abs(mod(col + 7., 14.) - 7.) / 7.6 + .04 * id;
  float dist = abs(row * ROW - eye.z), age = min(3.6, dist * .11);
  float loud = heard(band, age).y * (1. - still);
  vec2 jitter = vec2(id - .5, fract(id * 17.) - .5) * vec2(.07, .16);
  beat = heard(.07, dist * .085).y;
  // In the roll the beat runs away down it, and everybody it passes lunges for you.
  float jump = loud * mix(.36, .16, rolled) + rolled * beat * .34 + .05 * kick * (1. - still) - .16 * fract(id * 5.);
  vec3 q = vec3(dot(p.xy - base, across), dot(p.xy - base, upward), p.z - row * ROW), you = vec3(dot(eye.xy - base, across), dot(eye.xy - base, upward), eye.z - row * ROW);
  // They get out of the way of the lens, downwards.
  float close = length(you.xz - jitter);
  jump -= low * smoothstep(.75, .25, close) * .8 + clear_ * smoothstep(1.05, .8, close) * 3.;
  vec3 shift = vec3(jitter.x, jump, jitter.y);
  float sing = clamp(heard(.42 + .16 * id, age).x * 1.5 - .25, 0., 1.);
  whose = id; played = loud; around = who / ROUND;
  float d = person(q - shift, you - shift, id, loud, length(you), sing);
  if (high < d) { d = high; made = 6.; }
  // Nobody reaches out of their own place. A pixel's ray may go straight to where it leaves it; the wide one that goes
  // ahead for many of them has to mind what is beside it.
  if (scout > .5 || heading == vec3(0.)) return min(d, max(min((abs(wedge) * .5 - abs(a - mid_)) * r, ROW * .5 - abs(q.z)), 0.) + .035);
  vec3 go = vec3(dot(heading.xy, across), dot(heading.xy, upward), heading.z);
  float h = wedge * .5, lift = (q.y - R) * sin(h), swing = q.x * cos(h), side = dot(go.xy, vec2(cos(h), sin(h))), other = dot(go.xy, vec2(-cos(h), sin(h)));
  float out_ = go.z > 0. ? (ROW * .5 - q.z) / go.z : (ROW * .5 + q.z) / max(1e-4, -go.z);
  if (side > 0.) out_ = min(out_, -(lift + swing) / side);
  if (other > 0.) out_ = min(out_, -(lift - swing) / other);
  leave = max(out_, 0.) + .004;
  return d;
}

void main() {
  vec2 sp = (pixel() * 2. - size) / min(size.x, size.y);
  vec3 rd = normalize(right * sp.x + up * sp.y + ahead_ * zoom), ro = eye;
  float wide = beam(2. / min(size.x, size.y) / zoom) * 1.6, start = max(.06, ahead().x), t = start, end = 21.;
  float d = 0., kind = 0., id = 0., loud = 0., ring_ = 0., turn_ = 0.; vec3 place = vec3(0.);
  bool hit = false; int stage = 0;
  vec3 p = ro, n = vec3(0.);
  float shade = 1., deep = 1., off = .003;
  for (int i = ZERO; i < 130; i++) {
    vec3 at = stage == 0 ? ro + rd * t : stage < 5 ? p + corner(stage - 1) * off : p + n * (stage == 5 ? .03 : .16);
    heading = stage == 0 ? rd : vec3(0.);
    d = room(at);
    if (stage == 0) {
      if (d < max(.0015 * t + .0009, wide * t)) {
        if (t == start && t > .07) { t = .06; continue; }
        if (scout > .5) break;
        hit = true; p = at; kind = made; id = whose; loud = played; place = spot; ring_ = beat; turn_ = around; off = .0011 * t + .0008; stage = 1; continue;
      }
      t += min(d * .96, leave);
      if (t > end) break;
    } else {
      if (stage < 5) n += corner(stage - 1) * d;
      if (stage == 4) n = normalize(n + 1e-6);
      if (stage == 5) shade = clamp(d / .03, 0., 1.);
      if (stage == 6) { deep = clamp(d / .12, 0., 1.); break; }
      stage++;
    }
  }
  if (scout > .5) { color = vec4(max(.06, t * .985 - .03)); return; }

  vec3 col = vec3(0.), v = -rd;
  if (hit) {
    float grain = noise(place.xy * 9. + id * 40.);
    vec3 skin = mix(vec3(.50, .48, .46), hue(.12 + .7 * id), .22) * (.75 + .35 * grain);
    // The hollows a face has when it does not sleep.
    if (kind > .5 && kind < 1.5 && place.y > -2.) { vec3 m = vec3(abs(place.x), place.yz); skin *= mix(.05, 1., smoothstep(.13, .36, length((m - vec3(.31, .07, .75)) * vec3(.9, 1.1, .8)))) * mix(.35, 1., smoothstep(.10, .42, length(m - vec3(.56, -.50, .60)))); }
    vec3 own = kind < .5 ? mix(vec3(.10), hue(id), .35) * .06 : kind < 1.5 ? skin : kind < 2.5 ? mix(vec3(.05), hue(fract(id * 3.)), .10) : kind < 3.5 ? vec3(.80, .74, .58) * mix(.12, 1., smoothstep(.05, .55, abs(sin(place.x * 24.)))) * (.6 + .4 * grain) : kind < 4.5 ? vec3(.5) : kind < 5.5 ? vec3(.10, .012, .012) : vec3(0.);
    float gloss = kind > 5.5 ? 0. : kind < .5 ? .025 : kind < 1.5 ? .30 : kind < 2.5 ? .55 : kind < 3.5 ? .9 : .6, tight = kind < 1.5 ? 18. : kind < 2.5 ? 26. : 60.;
    // Hair is many threads, not one shell.
    if (kind > 1.5 && kind < 2.5) { float w = atan(place.x, -place.z) * 30.; float th = noise(vec2(w, place.y * 1.7 + id * 9.)) + .6 * noise(vec2(w * 2.7, place.y * 3.)); n = normalize(n + (right * cos(w) + up * .3) * (th - .8) * .7); own *= .3 + th; gloss *= .15 + .75 * th * th; }
    float shut = mix(.30, 1., shade) * mix(.22, 1., deep), rim = pow(1. - max(0., dot(n, v)), 2.5);
    // The stage is behind them: it draws their edges.
    for (int i = ZERO; i < 3; i++) {
      float f = float(i) - 1.;
      vec3 to = stage_ + vec3(f * 7., 1.5 - abs(f), 0.) - p; float gone = length(to); to /= gone;
      vec3 c = hue(.5 + .42 * f) * 3.2 / (1. + gone * .12);
      float lit = max(0., dot(n, to) * .8 + .2) * mix(smoothstep(-.35, .75, -dot(v, to) * .6 + dot(n, to) * .5), 1., rolled);
      col += c * shut * (own * lit * .5 + gloss * (pow(max(0., dot(n, normalize(to + v))), tight) * .8 + (kind < .5 ? rim * rim * .22 : rim * .75) * lit));
    }
    // Your own light. It is what their eyes give back.
    vec3 to = eye + up * .32 + right * .22 - p; float dd = dot(to, to); to /= sqrt(dd);
    vec3 warm = mix(vec3(1., .93, .84), hue(fract(turn_ * 2. + travel * .03 + p.z * .045)), .55) * mix(1., .68 + .6 * ring_, rolled);
    float lit = max(0., dot(n, to));
    col += warm * torch * shut * 1.5 / (.35 + dd * .55) * (own * lit + gloss * .5 * pow(max(0., dot(n, normalize(to + v))), tight));
    // Whoever is playing glows at the edge, in the colour of their note.
    col += hue(fract(id * 3.)) * loud * rim * rim * (kind < .5 ? .5 : 1.3) * step(kind, 2.5) * deep;
    // Rolled up, stripes of colour wind down the room with the beat, along everybody's edges.
    col += hue(fract(turn_ * 3. + p.z * .07 - travel * .05)) * rolled * rim * (kind < .5 ? rim : 1.) * step(kind, 2.5) * deep * (.62 + 1.1 * ring_);
    if (kind > 3.5 && kind < 4.5) {
      vec2 e = vec2(abs(place.x) - .31, place.y - .08) / .135;
      float pupil = smoothstep(.20, .30, length(e)), ring = smoothstep(1.05, .5, length(e));
      vec3 shine = mix(vec3(1.), hue(fract(.2 + id * .6)), .45);
      col += shine * torch * (ring * pupil * 1.2 + .9 * smoothstep(.34, .05, length(e))) * (.8 + 2.6 * smoothstep(1.2, 5., t)) * mix(1., .85 + .4 * ring_, rolled);
    }
    col *= exp(-t * .09) * smoothstep(21., 15., t) * smoothstep(.06, .4, t);
  }
  // Beams from the stage, thick with smoke, that stop at whoever stands in them.
  for (int i = ZERO; i < ${BEAMS}; i++) {
    vec3 w = ro - from[i], D = toward[i]; float b = dot(rd, D), e = dot(rd, w), g = dot(D, w), den = max(1e-3, 1. - b * b);
    float tr = (b * g - e) / den, along = (g - b * e) / den;
    if (tr < 0. || along < 0.) continue;
    float width = .05 + along * .035, off_ = length(w + rd * tr - D * along) / width;
    float smoke = .62 + .75 * smoothstep(.02, .25, den) * noise(vec2(along * .9 - travel * .6, off_ * 1.1 + float(i) * 9.)) * noise(vec2(along * 2.7 - travel, float(i) * 5.));
    float body = smoothstep(1., .55, off_) * .55 + .45 * exp(-off_ * off_ * 5.);
    float solid_ = hit ? smoothstep(-.6, .6, t - tr) : 1.;
    col += hue(beamBand[i].x) * body * smoke * solid_ * beamBand[i].y / sqrt(den + .02) / (1. + along * .10) * exp(-tr * .03) * smoothstep(1.5, 7., tr);
  }
  color = vec4(max(col, 0.), 1.);
}`;

type V3 = [number, number, number];
const clamp = (x: number, a: number, b: number) => Math.min(b, Math.max(a, x));
const mix = (a: number, b: number, t: number) => a + (b - a) * t;
const blend = (a: V3, b: V3, t: number): V3 => [mix(a[0], b[0], t), mix(a[1], b[1], t), mix(a[2], b[2], t)];
const normal = (v: V3): V3 => { const l = Math.hypot(...v) || 1; return [v[0] / l, v[1] / l, v[2] / l]; };
const cross = (a: V3, b: V3): V3 => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
const CLOSED = (Math.PI * 2) / (ROUND * APART);

export default function create({ make, walk, solid, frame }: Kit): Scene {
  const prog = make(null, FRAG);
  let part = -1, mode = 0, wasDrop = 0, fallen = false, since = 0, waited = 0, look = 0, roll = 0, torch = 0, still = 0, grin = 0, arms = 0.4;
  let z = 0, speed = 0.3, height = 1.8, side = 0, lean = 0, wind = 0, bump = 0;
  let ahead: V3 = [0, 0, 1], top: V3 = [0, 1, 0];
  const from = new Float32Array(BEAMS * 3), toward = new Float32Array(BEAMS * 3), bands = new Float32Array(BEAMS * 2);

  return {
    draw() {
      const { dt, travel, tension, drop, kick, energy, rest } = frame;
      const ease = (seconds: number) => 1 - Math.exp(-dt / seconds);
      if (drop > wasDrop + 0.22) { part = frame.chapters; fallen = true; since = waited = 0; }
      else if (part < 0 || (frame.chapters !== part && drop < 0.25)) { part = frame.chapters; mode = ((part % 4) + 4) % 4; fallen = false; waited = 0; }
      wasDrop = drop; since += dt;
      const hold = clamp((tension - 0.04) / 0.3, 0, 1), seen = mode === 3 ? 1 : 0;
      // A song without a drop does not save you: after a while they notice you by themselves, and later they forget.
      waited += dt * (energy > 0.25 ? 1 : 0.5) * (1 - hold * 0.5);
      if (!fallen && waited > 11 && hold < 0.3 && kick > 0.3) { fallen = true; since = waited = 0; }
      else if (fallen && waited > 19 && drop < 0.1 && kick > 0.3) { fallen = false; waited = 0; mode = (mode + 1) % 4; }
      still += ((fallen ? 0 : hold) - still) * ease(fallen ? 0.2 : 0.5);
      look += ((fallen ? 1 : seen * 0.6 + (mode === 2 ? 0.7 + hold * 0.3 : hold * 0.12)) - look) * ease(fallen ? 0.22 : 0.9);
      grin += (Math.max(fallen ? 1 : 0, hold * 0.8, seen * 0.3) - grin) * ease(fallen ? 0.8 : 0.6);
      torch += ((fallen ? 1 : mode === 2 ? 0.3 + hold * 0.3 : seen * 0.16 + 0.05 + hold * 0.1) - torch) * ease(fallen ? 0.35 : 1);
      arms += ((fallen ? 0.5 + 0.35 * Math.sin(travel * 0.3) : (0.25 + energy * 0.65) * (1 - hold)) - arms) * ease(fallen ? 0.9 : 0.5);
      bump += (kick - bump) * ease(0.05);

      // The floor comes up at both sides, and closes over you. In one part it falls away instead, and you go along the ridge.
      // After a while that hill turns inside out. Until then the floor only breathes, up into a bowl and down again.
      const away = mode === 1 && fallen && since < 8;
      const bowl = 0.05 + 0.24 * (0.5 - 0.5 * Math.cos(travel * 0.2)) * (1 - hold);
      roll += ((fallen ? (away ? -1.02 : 1.02) : bowl) - roll) * ease(fallen ? 0.9 : 0.7);
      const much = clamp(Math.abs(roll), 0, 1), curl = much * much * (3 - 2 * much), hill = roll < 0;
      const bent = Math.max(0.004, (hill ? 0.24 : CLOSED) * curl) * (hill ? -1 : 1), inside = hill ? 0 : curl;
      const s = Math.sin(travel * 0.17), c = Math.cos(travel * 0.131);

      const wantSpeed = fallen ? (mode === 3 ? -1 : 1) * (0.55 + energy * 0.55 + kick * 0.5) : (mode === 1 ? 1.4 : mode === 2 ? 0.05 : 0.42) * (0.5 + energy) * (1 - hold) * (1 - rest * 0.6);
      speed += (wantSpeed - speed) * ease(0.5); z += speed * dt;
      wind += ((fallen ? 0.22 * Math.sin(travel * 0.19) + 0.05 : 0) - wind) * ease(1.6);

      let wantHeight: number, wantSide = 0.25 * s, wantAhead: V3, wantTop: V3 = [0.10 * s, 1, 0], zoom: number;
      if (mode === 1) { wantHeight = 2.75 + 0.25 * c; wantAhead = [0.25 * s, -0.42, 1]; zoom = 1.1; }
      else if (mode === 2) { const a = travel * 0.16; wantHeight = 0.62 + 0.12 * c; wantAhead = [Math.sin(a), 1.05 + 0.2 * s, Math.cos(a)]; wantTop = [0.25 * s, 1, 0.2 * c]; zoom = 0.8; }
      else if (mode === 3) { wantHeight = 2.05 + 0.15 * c; wantAhead = [0.2 * s, -0.20, 1]; zoom = 1.2; }
      else { const u = Math.sin(travel * 0.37), w = Math.sin(travel * 0.23 + 1); wantHeight = 1.80 + 0.16 * w; wantSide = 0.6 * u; wantAhead = [0.42 * Math.sin(travel * 0.29) + 0.2 * s, -0.04 - 0.10 * w, 1]; wantTop = [0.22 * Math.sin(travel * 0.31 + 2), 1, 0]; zoom = 1.12 + 0.18 * u; }
      if (fallen) {
        // In the middle of the roll, never quite; and closer to some of them than is right.
        const R = 1 / CLOSED, near = 0.55 + 0.35 * Math.sin(travel * 0.23), a = travel * 0.21;
        wantHeight = away ? 2.35 + 0.35 * c : R + Math.cos(a) * near; wantSide = away ? 0.3 * s : Math.sin(a) * near;
        wantAhead = away ? [0.5 * s, -0.34 + 0.1 * c, 1] : [Math.sin(a) * 0.55 + 0.2 * s, Math.cos(a) * 0.55 + 0.15 * c, mode === 3 ? -1 : 1];
        if (mode === 3) wantAhead[2] = -1;
        wantTop = away ? [0.35 * Math.sin(travel * 0.2), 1, 0] : [Math.sin(travel * 0.11) * 0.9, Math.cos(travel * 0.11), 0];
        zoom = away ? 1.05 : 0.95 + 0.25 * Math.sin(travel * 0.16);
      }
      height += (wantHeight - height) * ease(fallen ? 0.8 : 0.6); side += (wantSide - side) * ease(0.8);
      ahead = normal(blend(ahead, wantAhead, ease(fallen ? 0.8 : 0.6))); top = blend(top, wantTop, ease(0.8));
      lean += (Math.sin(travel * 0.9) * 0.03 * energy - lean) * ease(0.3);
      const right = normal(cross(top, ahead)), up = cross(ahead, right);
      zoom *= 1 + bump * 0.04; if (frame.width < frame.height) zoom *= 1.05;
      const shake = fallen ? 0 : bump * 0.045 * (1 - hold);
      const eye: V3 = [side + lean, height + shake, z];

      const far = mode === 3 && fallen ? -17 : 17, R = 1 / Math.max(0.02, bent), axis = mix(5.4, Math.min(R, 5.4), inside);
      for (let i = 0; i < BEAMS; i++) {
        const f = i / (BEAMS - 1) * 2 - 1, turn = i / BEAMS * Math.PI * 2 + travel * 0.13;
        const start: V3 = [mix(f * 7.5, Math.cos(turn) * 0.5, inside), mix(4.6 - Math.abs(f), axis + Math.sin(turn) * 0.5, inside), z + far];
        const swing = Math.sin(travel * 0.35 + i * 1.7) * (1 - hold * 0.8);
        const aim: V3 = [mix(f * 5 + swing * 4, Math.cos(turn) * 3, inside), mix(3.4 + Math.cos(travel * 0.27 + i * 2.1) * 2.2, axis + Math.sin(turn) * 3, inside), z + far * mix(0.1, 0.35, inside)];
        const line = normal([aim[0] - start[0], aim[1] - start[1], aim[2] - start[2]]);
        from.set(start, i * 3); toward.set(line, i * 3); bands.set([0.04 + i / BEAMS * 0.92, 0.34 * (1 - hold * 0.45) * (1 - inside * 0.45)], i * 2);
      }

      const set = prog.use();
      set.eye(eye); set.ahead_(ahead); set.right(right); set.up(up); set.zoom(zoom);
      set.bent(bent); set.apart(mix(FLAT, APART, inside)); set.twist(wind); set.look(look); set.grin(grin); set.torch(torch);
      set.arms(arms); set.still(still); set.reach(inside); set.low(mode === 2 ? 0 : 1 - inside); set.facing(seen * (1 - much));
      set.early(mode === 3 || fallen ? 0 : clamp(energy * 1.5, 0, 1)); set.clear_(mode === 2 ? 1 - much : 0); set.rolled(clamp(much * 1.4 - 0.4, 0, 1));
      set.stage_([0, axis, z + far]);
      set.from(from); set.toward(toward); set.beamBand(bands);
      solid();
      walk(set);
    },
    dispose() { prog.dispose(); },
  };
}
