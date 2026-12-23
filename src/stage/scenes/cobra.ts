// A pit of snakes without a floor, and something standing up in it that never takes its eyes off you.
// The bodies lie still and slide along themselves, the way snakes do; the notes run out through them from where it
// stands. A build-up draws it back and spreads its hood. The drop is the strike, and while its mouth is over the
// screen the whole place changes.
import type { Kit, Scene } from '../engine';
import { COMMON, WALK } from '../glsl';

const FRAG = `#version 300 es
precision highp float;
in vec2 uv; out vec4 color;
${COMMON}${WALK}
uniform vec3 eye, aim, crown; uniform float jaw, hood, crawl, tongue, others, stare, zoom, blink, tip;

float ball(vec3 p, vec3 r) { float k = length(p / r); return k * (k - 1.) / max(length(p / (r * r)), .0001); }
float join(float a, float b, float k) { float h = max(k - abs(a - b), 0.) / k; return min(a, b) - h * h * k * .25; }
float cut(float a, float b, float k) { return -join(-a, b, k); }
float bone(vec3 p, vec3 a, vec3 b, float ra, float rb) {
  vec3 pa = p - a, ba = b - a;
  float h = clamp(dot(pa, ba) / dot(ba, ba), 0., 1.);
  return length(pa - ba * h) - mix(ra, rb, h);
}

// The pit: three layers of bodies, each layer lying its own way.
const float ACROSS = .47;
struct Body { float d, along, id, fat; vec2 off; };
void lie(vec3 p, int layer_, float row, vec2 q, inout Body near) {
  float h = hash(vec2(row, float(layer_) * 7.3 + 1.7)), h2 = fract(h * 37.7);
  float f = .8 + h * .9, w = q.x * f + h * 40. + crawl * (h2 - .5) * .22;
  float middle = (row + .5) * ACROSS + .16 * sin(w) + .05 * sin(w * 2.3 + h * 9.);
  float lean = .16 * f * cos(w) + .115 * f * cos(w * 2.3 + h * 9.);
  float way = h2 < .5 ? -1. : 1., along = q.x - crawl * way * (.35 + h * .5);
  float fat = (.115 + .075 * h2) * (1. + .16 * sin(along * 1.3 + h * 20.));
  float high = -.05 - .2 * float(layer_) + .075 * sin(q.x * (1.4 + h2) + h * 25.) + .05 * kick * sin(row * 2.1 + float(layer_));
  vec2 c = vec2((q.y - middle) / sqrt(1. + lean * lean), p.y - high);
  float d = length(c) - fat;
  if (d < near.d) near = Body(d, along, h, fat, c);
}
Body pit(vec3 p) {
  Body near = Body(9., 0., 0., .1, vec2(0.));
  for (int k = ZERO; k < 6; k++) {
    int i = k / 2;
    // Nothing in this layer reaches higher than that.
    if (p.y - .3 + .2 * float(i) > near.d) break;
    float a = i == 0 ? .5 : i == 1 ? 1.75 : 2.75;
    vec2 q = vec2(p.x * cos(a) + p.z * sin(a), p.z * cos(a) - p.x * sin(a));
    lie(p, i, floor(q.y / ACROSS - .5) + float(k & 1), q, near);
  }
  return near;
}

// The nearest place on a bent line: how far, and how far along.
vec2 bent(vec3 p, vec3 A, vec3 B, vec3 C) {
  vec3 a = B - A, b = A - 2. * B + C, c = a * 2., d = A - p;
  float kk = 1. / max(dot(b, b), 1e-5), kx = kk * dot(a, b), ky = kk * (2. * dot(a, a) + dot(d, b)) / 3., kz = kk * dot(d, a);
  float P = ky - kx * kx, P3 = P * P * P, q = kx * (2. * kx * kx - 3. * ky) + kz, h = q * q + 4. * P3;
  if (h >= 0.) {
    h = sqrt(h);
    vec2 x = (vec2(h, -h) - q) / 2.;
    vec2 u = sign(x) * pow(abs(x), vec2(1. / 3.));
    float t = clamp(u.x + u.y - kx, 0., 1.);
    vec3 at = d + (c + b * t) * t;
    return vec2(dot(at, at), t);
  }
  float z = sqrt(-P), v = acos(clamp(q / (P * z * 2.), -1., 1.)) / 3., m = cos(v), n = sin(v) * 1.732050808;
  vec2 t = clamp(vec2(m + m, -n - m) * z - kx, 0., 1.);
  vec3 one = d + (c + b * t.x) * t.x, two = d + (c + b * t.y) * t.y;
  float da = dot(one, one), db = dot(two, two);
  return da < db ? vec2(da, t.x) : vec2(db, t.y);
}

// One of them. what: 1 skin, 2 eye, 3 inside of the mouth, 4 fang, 5 tongue.
struct Snake { float d; int what; float t, side; vec3 q; };
Snake snake(vec3 p, vec3 at, vec3 foot, float open_, float spread, float lick) {
  // It looks at you, or tips its head back so that its mouth does.
  vec3 f = normalize(eye + vec3(0., tip * length(eye - at), 0.) - at), r = normalize(cross(vec3(0., 1., 0.), f)), u = cross(f, r);
  Snake s = Snake(9., 1, 0., 0., vec3(0.));
  vec3 neck = at - f * .13 - u * .02;
  // Far away only a ball around all of it is asked for.
  vec3 mid = (foot + at) * .5;
  float around = length(p - mid) - length(at - foot) * .5 - .62;
  if (around > .25) { s.d = around; return s; }
  // The neck bows away from whoever is looking, from wherever they look, or the hood would fold over itself.
  vec2 away = normalize(at.xz - eye.xz + vec2(1e-4)), go = at.xz - foot.xz, across_ = vec2(away.y, -away.x);
  vec2 low_ = foot.xz + go * .1 + across_ * dot(go, across_) * .84 + away * .3;
  vec3 bow = vec3(low_.x, at.y * .92, low_.y);
  vec2 on = bent(p, foot, bow, neck);
  float t = on.y;
  vec3 c = mix(mix(foot, bow, t), mix(bow, neck, t), t), run_ = normalize(mix(bow - foot, neck - bow, t));
  vec3 across = normalize(r - run_ * dot(r, run_)), front = cross(across, run_);
  vec3 off = p - c;
  float a = dot(off, across), b = dot(off, front);
  // The hood: ribs pushed out sideways, edges curling forward.
  float flat_ = smoothstep(.3, .68, t) * smoothstep(1.05, .7, t);
  float wide = mix(.125, .082, t) + spread * .46 * flat_, thick = mix(mix(.125, .082, t), .036, flat_ * min(1., spread * 1.4));
  b -= a * a * .75 * spread * flat_;
  float past = dot(off, run_);
  float body = ball(vec3(a, b, past), vec3(wide, thick, thick)) * mix(.8, .24, flat_ * min(1., spread));
  s.t = t; s.side = a / wide;

  vec3 q = vec3(dot(p - at, r), dot(p - at, u), dot(p - at, f)), m = vec3(abs(q.x), q.yz);
  s.q = q;
  float top = ball(m - vec3(.085, .005, -.09), vec3(.115, .095, .17));
  top = join(top, ball(q - vec3(0., .02, .02), vec3(.14, .095, .23)), .05);
  top = join(top, ball(q - vec3(0., -.005, .21), vec3(.092, .062, .15)), .06);
  // A brow it cannot lift: that is what makes it look angry.
  top = join(top, bone(m, vec3(.04, .05, .27), vec3(.138, .082, .06), .012, .017), .035);
  top = cut(top, length(m - vec3(.118, .032, .175)) - .034, .012);
  top = cut(top, length(m - vec3(.036, .022, .345)) - .013, .01);
  top = -join(-top, q.y + .036, .012);
  // The lower jaw drops from a hinge at the very back.
  vec3 j = m - vec3(0., -.035, -.13);
  j.yz = turn(-open_ * 1.2) * j.yz;
  j += vec3(0., -.035, -.13);
  float low = ball(j - vec3(0., -.045, .1), vec3(.1, .05, .235));
  low = join(low, ball(j - vec3(.085, -.03, -.08), vec3(.05, .055, .13)), .05);
  low = -join(-low, -(j.y + .04), .012);
  float skin = join(top, low, .012 + .02 * open_);
  skin = join(skin, body, .07);
  s.d = skin;
  float ball_ = length(m - vec3(.103, .03, .163)) - .03;
  if (ball_ < s.d) { s.d = ball_; s.what = 2; }
  if (open_ > .04) {
    float in_ = ball(q - vec3(0., -.05 - .07 * open_, -.03), vec3(.105, .035 + .13 * open_, .15));
    in_ = cut(in_, ball(q - vec3(0., -.05 - .06 * open_, .06), vec3(.055, .02 + .085 * open_, .22)), .03);
    if (in_ < s.d) { s.d = in_; s.what = 3; }
    float out_ = smoothstep(.1, .6, open_);
    vec3 root = vec3(.05, -.02, .27);
    vec2 tooth = bent(m, root, root + vec3(.006, -.1, .075) * out_, root + vec3(-.006, -.2, -.012) * out_);
    float fang = sqrt(tooth.x) - mix(.0135, .0008, tooth.y);
    // And a row of small ones below.
    vec3 k = j - vec3(0., -.04, .1);
    float turn_ = atan(k.x * 2.4, k.z) * 5.5, notch = (fract(turn_) - .5) * .034;
    float ring = (length(k.xz / vec2(.082, .2)) - 1.) * .09, up_ = clamp(k.y / .042, 0., 1.);
    if (k.z > -.02 && open_ > .3) fang = min(fang, max(length(vec2(ring + up_ * .008, notch)) - .0085 * (1. - up_), abs(k.y - .015) - .027) * .6);
    if (fang < s.d) { s.d = fang; s.what = 4; }
  }
  if (lick > .02) {
    float reach = .3 * lick, z = q.z - .33;
    float wag = .05 * sin(z * 16. - time * 38.) * clamp(z / .3, 0., 1.);
    float fork = max(0., z - reach * .55) * .45;
    vec3 l = vec3(abs(q.x) - fork, q.y + .034 - wag, z - clamp(z, 0., reach));
    float thin = (length(l) - .0065 * (1.1 - clamp(z / .35, 0., 1.))) * .7;
    if (thin < s.d) { s.d = thin; s.what = 5; }
  }
  return s;
}
// Two more hunt on their own, one on each side of the middle.
uniform vec3 leftAt, rightAt, leftFoot, rightFoot; uniform vec2 sideJaw; uniform vec4 circle;
// Left and right are the viewer's, who goes round the pit: cos, sin, and what they turn about.
float aside(vec3 p) { return circle.z + (p.x - circle.z) * circle.x - (p.z - circle.w) * circle.y; }
Snake snakes(vec3 p, out bool side) {
  side = false;
  float over = aside(p); bool left = over < 0.;
  vec2 behind = normalize(aim.xz - eye.xz) * .35;
  Snake one = Snake(99., 1, 0., 0., vec3(0.));
  for (int i = ZERO; i < (others > .5 ? 2 : 1); i++) {
    bool main_ = i == 0;
    Snake two = snake(p, main_ ? crown : left ? leftAt : rightAt, main_ ? vec3(behind.x, -.35, behind.y) : left ? leftFoot : rightFoot,
      main_ ? jaw : left ? sideJaw.x : sideJaw.y, main_ ? hood : hood * .9, main_ ? tongue : 0.);
    // Never step past the plane where the other one's half begins.
    if (!main_) two.d = min(two.d, max(abs(over), .12) + .3);
    if (two.d < one.d) { side = !main_; one = two; }
  }
  return one;
}
float world(vec3 p, out Snake s, out Body b, out bool side) {
  s = snakes(p, side);
  b = Body(9., 0., 0., .1, vec2(0.));
  if (p.y > .42) return min(s.d, p.y - .22);
  b = pit(p);
  return min(s.d, b.d * .85);
}
// Scales in a net of diamonds. xy: the slope of the scale here, z: 0 in the gaps to 1 in the middle.
vec3 scales(vec2 at, out float id) {
  vec2 d = vec2(at.x + at.y, at.x - at.y), c = floor(d), f = fract(d) - .5;
  id = hash(c);
  float edge = .5 - max(abs(f.x), abs(f.y));
  return vec3(f.x + f.y, f.x - f.y, smoothstep(.03, .2, edge));
}

void main() {
  vec2 at = (pixel() * 2. - size) / min(size.x, size.y * 1.3);
  vec3 w = normalize(aim - eye), r = normalize(cross(w, vec3(0., 1., 0.))), u = cross(r, w);
  vec3 rd = normalize(at.x * r + at.y * u + w * zoom);
  float t = max(.02, ahead().x), d = 0., wide = beam(2.6 / min(size.x, size.y * 1.3) / zoom);
  bool hit = false, side = false;
  Snake s; Body b;
  for (int i = ZERO; i < 128 && t < 10.; i++) {
    vec3 p = eye + rd * t;
    d = world(p, s, b, side);
    if (d < max(.0011 * t + .0003, wide * t)) {
      // Already inside something at the first look: the ray ahead went too far, so this one walks by itself.
      if (i == 0 && t > .02) { t = .02; continue; }
      hit = true; break;
    }
    t += (d - wide * t) * .92;
    if (p.y > 2.6 && rd.y > 0.) break;
  }
  if (scout > .5) { color = vec4(t * .995, 0., 0., 1.); return; }
  vec3 sum = vec3(0.);
  vec3 hoodAt = crown - vec3(0., .3, .05);
  float glow_ = .25 + hood * 1.2 + bass * .8;
  if (hit) {
    vec3 p = eye + rd * t, n = vec3(0.), see = -rd;
    // Four times for the way the surface faces, once more for the room in front of it.
    float room = 1., e_ = .0012 * t + .0006, off_ = b.d < s.d ? .09 : .07;
    for (int i = ZERO; i < 5; i++) {
      Snake s_; Body b_; bool side_;
      float to_ = world(i < 4 ? p + corner(i) * e_ : p + n * off_, s_, b_, side_);
      if (i < 3) n += corner(i) * to_;
      else if (i == 3) n = normalize(n + corner(i) * to_);
      else room = to_ / off_;
    }
    bool left = aside(p) < 0.; vec3 second = left ? leftAt : rightAt; float secondJaw = left ? sideJaw.x : sideJaw.y;
    float ndv = max(0., dot(n, see));
    vec3 lamp = normalize(vec3(.6 * sin(time * .21), .75, -.55)), low = normalize(vec3(.3, -.35, .8));
    if (b.d < s.d) {
      // The pit. The notes run outwards through it.
      float out_ = length(p.xz - vec2(0., -.35));
      vec2 h = heard(b.id, out_ * .33);
      float id, count = floor(b.fat * 62.), round_ = atan(b.off.x, b.off.y);
      vec3 c = scales(vec2(b.along * 10., round_ / 6.2831853 * count), id);
      // Its own markings: saddles along the back, on some of them.
      float mark = smoothstep(.1, .25, sin(b.along * 5.5) * .5 + .5 - abs(round_) * .42) * step(.35, fract(b.id * 11.3));
      vec3 side_ = normalize(cross(n, vec3(.3, .2, .9)));
      vec3 m = normalize(n + (side_ * c.x + cross(n, side_) * c.y) * .34);
      float deep = smoothstep(-.52, .12, p.y), far = exp(-max(0., t - 1.2) * .5);
      float shade = deep * clamp(room, .12, 1.);
      vec3 ink = hue(b.id);
      float shine = pow(max(0., dot(reflect(-lamp, m), see)), 22.);
      sum += ink * (.006 + .02 * mark + mark * h.x * .03) * c.z * (.2 + .8 * max(0., dot(m, lamp))) * shade;
      sum += mix(ink, vec3(1.), .45) * shine * c.z * (.35 + id * .9) * shade * (.5 + treble * .8);
      sum += ink * pow(1. - ndv, 5.) * .1 * shade * (.4 + level);
      // Light leaks out between the scales wherever its note is sounding.
      sum += ink * (1. - c.z) * h.y * h.y * h.y * 3.2 * deep / (1. + out_ * .35) + ink * h.y * h.y * .06 * deep;
      // What stands in the middle lights the ones around it.
      vec3 to = hoodAt - p; float gap = dot(to, to);
      sum += hue(.2 + .3 * mid) * max(0., dot(m, normalize(to))) * c.z * shade * glow_ * .045 / (.12 + gap);
      sum *= far;
    } else {
      float far = side ? .55 : 1.;
      float shade = clamp(room, .15, 1.) * smoothstep(-.3, .15, p.y);
      vec3 toEye = normalize(eye - (side ? second : crown)), rightOf = normalize(cross(vec3(0., 1., 0.), toEye));
      // The roof of its mouth is flesh too.
      if (s.what == 1 && (side ? secondJaw : jaw) > .04 && s.q.y < -.012 && s.q.y > -.06 && s.q.z > -.12 && dot(n, normalize(cross(toEye, rightOf) - toEye * tip)) < -.55) s.what = 3;
      if (s.what == 1) {
        bool isHead = s.q.z > -.12 && length(s.q) < .5;
        float id;
        vec2 net = isHead ? vec2(s.q.z * 17. + s.q.y * 6., s.q.x * 17.) : vec2(s.t * 34., s.side * 7. * (.6 + hood));
        vec3 c = scales(net, id);
        // The head wears a few big plates, not small scales.
        if (isHead && s.q.y > .03 && s.q.z < .3) c.xy *= .35;
        vec3 side_ = normalize(cross(n, vec3(.1, .9, .2)));
        vec3 m = normalize(n + (side_ * c.x + cross(n, side_) * c.y) * .3);
        vec3 ink = hue(.12 + .25 * abs(s.side));
        float shine = pow(max(0., dot(reflect(-lamp, m), see)), 26.) + .5 * pow(max(0., dot(reflect(-low, m), see)), 18.);
        sum += ink * .025 * c.z * (.3 + max(0., dot(m, lamp))) * shade;
        sum += mix(ink, vec3(1.), .5) * shine * c.z * (.5 + .5 * id) * shade * (isHead ? 1.3 : .7);
        sum += hue(.85) * pow(1. - ndv, 5.) * (.3 + treble * .8) * shade * (.35 + .65 * c.z);
        if (!isHead) {
          // Inside the hood the song falls from its head: low notes at the spine, high notes at the edge.
          float open_ = smoothstep(.36, .62, s.t) * smoothstep(1., .86, s.t) * step(0., dot(n, normalize(eye - p)));
          float x = abs(s.side);
          vec2 h = heard(x * .95, (1. - s.t) * 1.9);
          float rib = pow(abs(cos(s.t * 74. - x * x * 5.)), 5.);
          sum += hue(x) * (h.y * h.y * 2.6 + h.x * h.x * .35) * (.35 + .65 * c.z) * (.4 + rib) * open_ * (.35 + hood * .9);
          // Two eyes that are not eyes, opening as the hood does.
          vec2 e = vec2((x - .55) * (.12 + .36 * hood), (s.t - .76) * 1.15);
          float ring = length(e * vec2(1., .8)), wave_ = pow(.5 + .5 * cos(ring * 105. - travel * 3.), 3.);
          float on = smoothstep(.15, .5, hood) * smoothstep(.135, .1, ring);
          sum = mix(sum, hue(.5 + 2.5 * ring) * wave_ * (.25 + bass * 1.6 + kick * .5) * step(.03, ring), on * open_ * .85);
        } else {
          // A throat about to open is lit from behind the lips.
          sum += hue(.05) * smoothstep(.03, .0, abs(s.q.y + .036)) * smoothstep(-.1, .1, s.q.z) * jaw * .8;
          vec2 h = heard(clamp(.5 + s.q.z, 0., 1.), .02);
          sum += hue(.7) * (1. - c.z) * h.y * h.y * 1.4;
        }
      } else if (s.what == 2) {
        // The slit always points up and always at you; it narrows when it is about to strike.
        vec3 e = vec3(abs(s.q.x), s.q.yz) - vec3(.103, .03, .163);
        vec2 g = vec2(e.x - .009, e.y) / .03;
        float slit = smoothstep(.0, .12, abs(g.x) - mix(.24, .09, stare) * (1. - g.y * g.y));
        float iris = .6 + .4 * noise(vec2(atan(g.y, g.x) * 9., 3.));
        sum = hue(.35 + .2 * abs(g.y)) * slit * iris * (1.1 + stare * 2.6 + kick * .8) * smoothstep(1.2, .6, abs(g.y));
        sum += vec3(1.) * pow(max(0., dot(reflect(-lamp, n), see)), 60.);
      } else if (s.what == 3) {
        // Wet, ridged, and black further in.
        float in_ = smoothstep(-.06, .26, s.q.z);
        float ridge = s.q.z * 105. + abs(s.q.x) * 60. + noise(s.q.xz * 34.) * 3.;
        vec3 m = normalize(n + vec3(0., .35, .5) * cos(ridge) * .5);
        float wet = pow(max(0., dot(reflect(-low, m), see)), 14.) + pow(max(0., dot(reflect(-lamp, m), see)), 30.);
        sum = hue(.03) * (.03 + .2 * max(0., dot(m, low))) * (.55 + .45 * sin(ridge)) * in_ + mix(hue(.1), vec3(1.), .5) * wet * .55 * in_;
        sum *= .5 + .5 * shade;
      } else if (s.what == 4) {
        sum = mix(hue(.5), vec3(1.), .7) * (.04 + .5 * max(0., dot(n, normalize(vec3(.5, .5, .6)))) + pow(1. - ndv, 2.) * .3 + pow(max(0., dot(reflect(-lamp, n), see)), 30.)) * .75 * smoothstep(-.42, -.03, -abs(s.q.y) * .8);
      } else sum = hue(.02) * (.7 + pow(1. - ndv, 2.));
      // Down its throat there is nothing.
      if (s.what == 1) sum *= 1. - smoothstep(.05, .3, side ? secondJaw : jaw) * smoothstep(.085, .06, abs(s.q.x)) * smoothstep(.02, -.03, s.q.z) * smoothstep(-.03, -.05, s.q.y) * smoothstep(-.3, -.22, s.q.y) * smoothstep(-.6, -.4, s.q.z);
      sum *= far;
    }
  }
  // The others, further back, where the light does not reach. More of them look up as something is about to happen.
  for (int i = 0; i < 9; i++) {
    float k = float(i), luck = hash1(k * 3.1 + 1.), luck2 = hash1(k * 7.7 + 5.);
    float shown = smoothstep(0., .15, blink * 1.25 - luck * 1.15) * step(.035, fract(time * (.11 + luck2 * .1) + luck));
    if (shown <= 0.) continue;
    float x = (k - 4.) * .85 + luck2 * .5;
    vec3 e = vec3(x * 1.1 + .06 * sin(time * .4 + k), .3 + luck * .75 + .04 * sin(time * .5 + k * 2.), -1.7 - luck2 * 2.);
    vec3 v = e - eye; float along = dot(v, rd);
    if (along > t) continue;
    vec3 o = v - rd * along;
    float gap = .055, ox = abs(dot(o, r)) - gap, oy = dot(o, u) + .22 * (abs(dot(o, r)) - gap);
    float ring = length(vec2(ox, oy * 1.9));
    float slit = smoothstep(.002, .006, abs(ox));
    sum += hue(.3 + .2 * luck) * shown * (smoothstep(.022, .014, ring) * slit * 1.2 + .00005 / (ring * ring + .0006)) * .8;
  }
  color = vec4(max(sum, 0.) * (1. - rest * .3), 1.);
}`;

type V = [number, number, number];
const mix = (a: number, b: number, k: number) => a + (b - a) * k;
// Where it is watched from: eye, what it looks at, how close the lens is, where it holds its head, and how many there are.
const VIEWS: { eye: V; aim: V; zoom: number; head: V; others: number }[] = [
  { eye: [0, .4, 1.8], aim: [0, .68, 0], zoom: 1.6, head: [0, .98, .2], others: 0 },
  { eye: [0, .5, 2.35], aim: [0, .64, -.2], zoom: 1.6, head: [0, 1.02, .25], others: 1 },
  { eye: [0, 3.1, 1.5], aim: [0, .35, .12], zoom: 1.7, head: [0, 1.12, .3], others: 0 },
  { eye: [-.75, .28, 1.5], aim: [.1, .68, 0], zoom: 1.3, head: [.1, 1.05, .2], others: 0 },
  { eye: [.3, .34, 2.15], aim: [-.1, .7, -.1], zoom: 1.45, head: [-.1, 1.12, -.1], others: 1 },
];

export default function create({ make, walk, solid, frame }: Kit): Scene {
  const picture = make(null, FRAG);
  let view = -1;
  let struck = 99;
  let was = 0;
  let crawl = 0;
  let hood = .1;
  let jaw = 0;
  let lick = 9;
  let sway = 0;
  let jab = 0;
  let blink = 0;
  // It lunges at the lens now and then without striking, and a drop leaves two more of them behind.
  let feint = 99;
  let rested = 6;
  let after = false;
  let reach = 1;
  // The two at the sides: where each one waits, how far it has come out, and when it struck last.
  const pack = [-1, 1].map(way => ({ way, foot: [way * 1.5, -.35, -1.15] as V, home: [way * 1.3, .9, -.5] as V, at: [way * 1.3, .9, -.5] as V, jaw: 0, struck: 99, since: 0, phase: way * 2 }));
  let turn = 0;
  let luck = .37;
  const next = () => (luck = (luck * 97.31 + .417) % 1);
  return {
    draw() {
      const { dt, time, tension, drop, kick, energy } = frame;
      struck += dt;
      if (drop > was + .3) { struck = 0; after = true; }
      was = drop;
      // The place changes while its mouth is over the screen, or at once when a part begins without a bang.
      if (view < 0 || (view !== frame.chapters && (struck > .34 && struck < 1 || struck > 3))) { view = frame.chapters; if (struck > 3) after = false; }
      const place = VIEWS[view % VIEWS.length], { eye, aim, zoom, head } = place, others = after ? 1 : place.others;
      crawl += dt * (.12 + energy * .9 + tension * .8 + drop * 1.6);
      sway += dt * (.5 + energy * .9) * (1 - tension * .9);
      jab += ((frame.beat ? kick : 0) - jab) * (1 - Math.exp(-dt / (frame.beat ? .03 : .16)));
      const spread = Math.min(1, .12 + energy * .4 + tension * .75 + drop * 1.1) * (1 - frame.rest * .8);
      hood += (spread - hood) * (1 - Math.exp(-dt / (spread > hood ? .3 : 1.4)));
      // Out in a tenth of a second, there for half a one, and back as if nothing had happened.
      const out = struck < .14 ? (struck / .14) ** 2 : struck < .5 ? 1 : Math.max(0, 1 - (struck - .5) / 1.5) ** 3;
      // Whoever watches goes round it, nearer and further, as far as the song travels. It turns with them.
      const above = eye[1] > 2, { travel } = frame;
      const round = above ? travel * .09 : .5 * Math.sin(travel * .11 + view) + .25 * Math.sin(travel * .047);
      reach += ((1 - (above ? .12 : .3) * (.5 + .5 * Math.sin(travel * .083 + 1)) - tension * .16) - reach) * (1 - Math.exp(-dt / .8));
      const [ox, oz] = [(eye[0] - aim[0]) * reach, (eye[2] - aim[2]) * reach];
      const eyeNow: V = [aim[0] + ox * Math.cos(round) + oz * Math.sin(round), eye[1] + (above ? 0 : .16 * Math.sin(travel * .061)) + .05 * Math.sin(time * .19), aim[2] + oz * Math.cos(round) - ox * Math.sin(round)];
      // The two at the sides live in the viewer's own left and right, or one of them would come up where the lens is.
      const [cr, sr] = [Math.cos(round), Math.sin(round)], lens: V = [aim[0] + ox, eyeNow[1], aim[2] + oz];
      const turned = (v: V): V => [aim[0] + (v[0] - aim[0]) * cr + (v[2] - aim[2]) * sr, v[1], aim[2] + (v[2] - aim[2]) * cr - (v[0] - aim[0]) * sr];
      // It arrives in front of the lens and goes on until the lens is in its throat.
      const deep = Math.min(1, Math.max(0, (struck - .12) / .22));
      const far = Math.hypot(head[0] - eyeNow[0], head[1] - eyeNow[1], head[2] - eyeNow[2]);
      const near = eyeNow.map((value, i) => value + (head[i] - value) * (struck < .34 ? mix(.66, .2, deep * deep) : .7) / far) as V;
      const back = tension * .3 - jab * .16;
      const rest: V = [
        head[0] + (.2 * Math.sin(sway) + .07 * Math.sin(sway * 2.3)) * (1 - tension * .8),
        head[1] + .05 * Math.sin(sway * 2) - tension * .1 - frame.rest * .3,
        head[2] + .06 * Math.cos(sway * 1.3) - back,
      ];
      feint += dt; rested -= dt;
      if (frame.beat && kick > .3 && energy > .3 && rested < 0 && struck > 2.5 && tension < .5) { feint = 0; rested = 4 + next() * 8; }
      const lunge = feint < .11 ? (feint / .11) ** 2 : feint < .26 ? 1 : Math.max(0, 1 - (feint - .26) / .9) ** 2;
      const at = rest.map((value, i) => mix(value, near[i], Math.max(out, lunge * .6))) as V;
      const gape = Math.max(struck < .75 ? 1 : 0, feint < .4 ? .8 : 0, tension > .75 ? (tension - .75) * 1.2 : 0, frame.hits.mid * energy * .14);
      jaw += (gape - jaw) * (1 - Math.exp(-dt / (gape > jaw ? .04 : .3)));
      // The tongue comes out on bright sounds, and stops when it means it.
      lick += dt;
      if (frame.hits.high > .4 && lick > 1.1 && tension < .4 && struck > 3) lick = 0;
      const tongue = lick < .55 ? Math.sin(lick / .55 * Math.PI) : 0;
      const watched = frame.rest > .5 ? .25 : Math.min(1, .2 + energy * .3 + tension * .9);
      blink += (watched - blink) * (1 - Math.exp(-dt / .7));
      if (others && frame.beat && Math.max(kick, frame.bass) > .3 && struck > 2.2 && tension < .6 && pack.every(it => it.struck > 2.6)) {
        // They take turns, but not evenly, so nobody can tell where the next mouth comes from.
        turn = next() > .3 ? 1 - turn : turn;
        if (pack[turn].since > 3) { pack[turn].struck = 0; pack[turn].since = 0; }
      }
      for (const it of pack) {
        it.struck += dt; it.since += dt;
        // Once it has struck it sinks into the pit and comes up in another place: close and low, or far back and tall.
        if (it.since > 1.7 && it.since - dt <= 1.7 || it.since > 15) {
          if (it.since > 15) it.since = 1.7;
          const close = next() > .5;
          it.home = [it.way * (close ? .7 + next() * .3 : .8 + next() * .9), close ? .34 + next() * .25 : .85 + next() * .55, close ? .55 + next() * .35 : -1.1 - next() * .7];
        }
        // Its body moves over while all of it is out of sight.
        const under = it.since > .9 && it.since < 2.3 ? -.8 : 0, slow = 1 - Math.exp(-dt / (under ? .16 : 1.1));
        const p = it.phase + sway * (it.way < 0 ? .83 : 1.17);
        const hit = it.struck < .13 ? (it.struck / .13) ** 2 : it.struck < .36 ? 1 : Math.max(0, 1 - (it.struck - .36) / .6) ** 2;
        for (let i = 0; i < 3; i++) it.foot[i] += ((i === 0 ? it.home[0] + it.way * .25 : i === 1 ? -.4 : it.home[2] - .5) - it.foot[i]) * slow;
        const want: V = [it.home[0] + .16 * Math.sin(p) , Math.max(-.6, it.home[1] + .07 * Math.sin(p * 1.9) + under - frame.rest * .3), Math.min(it.home[2], lens[2] - .85) + .08 * Math.cos(p * 1.3) - tension * .2];
        const gap = Math.hypot(...want.map((value, i) => value - lens[i]));
        const bite = want.map((value, i) => mix(value, lens[i] + (value - lens[i]) * .75 / gap, hit));
        for (let i = 0; i < 3; i++) it.at[i] += (bite[i] - it.at[i]) * (hit > .02 ? 1 - Math.exp(-dt / .03) : 1 - Math.exp(-dt / .35));
        it.at[0] = it.way * Math.max(.3, it.way * it.at[0]);
        const wide = Math.max(it.struck < .5 ? .95 : 0, struck > .3 && struck < 1.4 ? .7 : 0);
        it.jaw += (wide - it.jaw) * (1 - Math.exp(-dt / (wide > it.jaw ? .04 : .28)));
      }
      const set = picture.use();
      set.eye(eyeNow);
      set.aim([aim[0] + .05 * Math.sin(time * .17), aim[1] + .015 * kick, aim[2]]);
      set.zoom(zoom * (1 + tension * .12));
      set.crown(at);
      set.leftAt(turned(pack[0].at)); set.leftFoot(turned(pack[0].foot));
      set.circle([cr, sr, aim[0], aim[2]]);
      set.rightAt(turned(pack[1].at)); set.rightFoot(turned(pack[1].foot));
      set.sideJaw([pack[0].jaw, pack[1].jaw]);
      set.others(others);
      set.tip(out * (struck < .34 ? .3 + .5 * deep : .34));
      set.jaw(jaw);
      set.hood(hood);
      set.crawl(crawl);
      set.tongue(tongue);
      set.stare(Math.max(tension, Math.min(1, drop * 1.5)));
      set.blink(blink);
      solid();
      walk(set);
    },
    dispose() { picture.dispose(); },
  };
}
