// A skull made of grains, with nothing in its eyes. It is never drawn: every grain flies towards it from outside and
// stops where bone begins, then asks how much bone is around it, so the holes are truly black.
// The mouth follows the voices until it comes off its hinge, hard hits shake the head faster than an eye can follow,
// loud parts wear the face away, and a drop blows it to pieces.
import type { Kit, Scene } from '../engine';
import { COMMON } from '../glsl';

const GRAINS = 230000;

const VERT = `#version 300 es
precision highp float;
${COMMON}
uniform float voices, form, shake, skew, loom, dark, crowd, dive;
float jaw;
out vec3 tone; out float soft;

// An even scatter that stays even: whole numbers do not run out of digits the way fractions do.
float spread(uint i, uint by) { return float(i * by) / 4294967296.; }
float ball(vec3 p, vec3 r) { float k = length(p / r); return k * (k - 1.) / max(length(p / (r * r)), .0001); }
float join(float a, float b, float k) { float h = max(k - abs(a - b), 0.) / k; return min(a, b) - h * h * k * .25; }
float cut(float a, float b, float k) { return -join(-a, b, k); }
float bone(vec3 p, vec3 a, vec3 b, float ra, float rb) {
  vec3 pa = p - a, ba = b - a;
  float h = clamp(dot(pa, ba) / dot(ba, ba), 0., 1.);
  return length(pa - ba * h) - mix(ra, rb, h);
}
// A row of teeth on a horseshoe, no two the same length and some missing. y runs from the gum down.
float teeth(vec3 p, float gum, float tip, float wide, float set_) {
  vec2 q = vec2(p.x, max(p.z - .13, -.02));
  float a = atan(q.x, q.y + .001) * 3.7 + .5, id = floor(a), in_ = abs(fract(a) - .5) * 2.;
  float luck = hash1(id * 3.7 + set_);
  float each = sqrt(max(0., 1. - in_ * in_));
  float ring = abs(length(q * vec2(1. / wide, 1.)) - .272) - .03 * each * step(.1, luck);
  float end_ = mix(gum, tip, .62 + .5 * luck), mid = (gum + end_) * .5, tall = abs(gum - end_) * .5;
  return max(ring, abs(p.y - mid) - tall * (.7 + .3 * each)) * .75;
}
float skull(vec3 p) {
  // form: 0 as it was in life, 1 a long scream, 2 horned, 3 three faces.
  float scream = smoothstep(0., 1., form) * smoothstep(2., 1., form);
  float horned = smoothstep(1., 2., form) * smoothstep(3., 2., form);
  p.y = p.y > -.05 ? p.y : -.05 + (p.y + .05) / (1. + scream * .3);
  vec3 m = vec3(abs(p.x), p.yz);
  float d = ball(p - vec3(0., .27, -.12), vec3(.4, .4, .52));
  d = join(d, ball(p - vec3(0., .2, .24), vec3(.3, .22, .2)), .12);
  // What the brain rests on, or the back of the head would show through the eyes.
  d = join(d, ball(p - vec3(0., -.06, .02), vec3(.29, .2, .3)), .1);
  // The brow comes down towards the nose.
  d = join(d, bone(m, vec3(.045, .045, .465), vec3(.285, .135, .33), .05, .036), .045);
  d = cut(d, ball(m - vec3(.5, .08, .16), vec3(.16, .25, .26)), .08);
  // Cheekbones like blades, with nothing under them.
  d = join(d, bone(m, vec3(.17, -.175, .4), vec3(.315, -.13, .235), .045, .034), .05);
  d = join(d, bone(m, vec3(.295, .12, .3), vec3(.29, -.12, .27), .026, .03), .04);
  d = join(d, bone(m, vec3(.315, -.13, .235), vec3(.375, -.1, -.04), .026, .022), .04);
  d = join(d, bone(p, vec3(0., .05, .45), vec3(0., -.07, .5), .036, .022), .04);
  d = join(d, ball(p - vec3(0., -.22, .3), vec3(.15, .14, .185)), .09);
  d = cut(d, ball(m - vec3(.25, -.29, .33), vec3(.085, .1, .17)), .05);
  // Sockets far too deep, hanging at the outer corner.
  vec3 e = m - vec3(.152, -.035, .44);
  e.xy = turn(-.32) * e.xy;
  d = cut(d, ball(e, vec3(.112, .105 + scream * .04, .23)), .018);
  d = cut(d, ball(m - vec3(.034, -.165, .5), vec3(.04, .07, .2)), .015);
  d = cut(d, ball(p - vec3(0., -.11, .5), vec3(.026, .075, .16)), .015);
  d = min(d, teeth(p, -.29, -.42, .64, 0.));
  if (horned > .01) {
    vec3 h = m - vec3(.23, .48, .12);
    float up = clamp(h.y / .55, 0., 1.);
    h.x -= sin(up * 2.9) * .27; h.z += up * up * .26;
    d = join(d, max(length(h.xz) - .075 * pow(1. - up, .8) * horned - .003, abs(h.y - .26) - .29) * .6, .05);
  }
  // The jaw swings from the ear, and past a point it leaves its hinge and hangs to one side.
  float off = smoothstep(.45, 1., jaw);
  vec3 j = p - vec3(skew * off * .07, -.1 - off * .07, -.02);
  j.xy = turn(skew * off * .16) * j.xy;
  j.yz = turn(-jaw * .74) * j.yz;
  j += vec3(0., -.1, -.02);
  vec3 k = vec3(abs(j.x), j.yz);
  float low = bone(k, vec3(.335, -.08, -.02), vec3(.29, -.36, .03), .034, .044);
  low = join(low, bone(k, vec3(.29, -.36, .03), vec3(.07, -.575, .36), .046, .05), .05);
  low = join(low, ball(j - vec3(0., -.585, .37), vec3(.1, .06, .06)), .05);
  low = join(low, ball(j - vec3(0., -.52, .33), vec3(.13, .05, .1)), .04);
  low = min(low, teeth(j, -.51, -.4, .62, 9.));
  return min(d, low);
}
// Cracks: the borders between scattered cells.
float crack(vec3 p) {
  vec3 c = floor(p); float one = 9., two = 9.;
  for (int k = ZERO; k < 27; k++) {
    vec3 o = c + vec3(k % 3 - 1, (k / 3) % 3 - 1, k / 9 - 1);
    float a = dot(o, vec3(7., 157., 113.));
    vec3 q = o + vec3(hash1(a), hash1(a + 31.), hash1(a + 77.)) - p;
    float d = dot(q, q);
    if (d < one) { two = one; one = d; } else two = min(two, d);
  }
  return sqrt(two) - sqrt(one);
}
void main() {
  float i = float(gl_VertexID), v = (i + .5) / ${GRAINS}.;
  uint n_ = uint(gl_VertexID);
  float seed = spread(n_ ^ (n_ >> 7u), 1597334677u), other = spread(n_ + (n_ >> 3u) * 7u, 3812015801u), third = spread(n_ + (n_ >> 5u) * 13u, 2912667907u);
  bool eyes = seed > .99, loose = seed > .955 && !eyes;
  vec3 p, dir;
  // Behind its eye there are more of them, lining a passage. Each opens its mouth to a pitch of its own.
  bool many = crowd > .001;
  float who = floor(spread(n_ ^ (n_ >> 6u), 3266489917u) * 14.), whose = hash1(who * 3.7 + 1.), whose2 = hash1(who * 9.1 + 5.);
  jaw = voices;
  if (many) { vec2 own = heard(.06 + .86 * fract(who * .618), .03); jaw = clamp(own.x * .75 + own.y * .9, .03, 1.); }
  if (seed < .66) {
    // From the front, where the face is.
    p = vec3((spread(n_, 3242174889u) - .5) * 1.1, (spread(n_, 2447445414u) - .5) * (1.6 + jaw * .4) - jaw * .17, 1.3);
    dir = vec3(0., 0., -1.);
  } else {
    float lat = 1. - 2. * v, around = spread(n_, 2654435769u) * 6.2831853, belt = sqrt(1. - lat * lat);
    dir = -vec3(cos(around) * belt, lat, sin(around) * belt);
    p = vec3(0., .05, -.05) - dir * 1.5;
  }
  // The third form turns the head into three that share one mind.
  float three = smoothstep(2., 3., form);
  float gone = 1.;
  for (int s = ZERO; s < 24; s++) {
    float d = skull(p);
    if (d < .0025) { gone = 0.; break; }
    p += dir * d * .93;
    if (dot(p, p) > 6.) break;
  }
  vec3 n = vec3(0., 0., 1.);
  if (gone < .5) {
    n = vec3(0.);
    for (int k = ZERO; k < 4; k++) n += corner(k) * skull(p + corner(k) * .006);
    n = normalize(n);
  }
  float band = clamp(p.y * .62 + .5, 0., 1.);
  vec2 h = heard(band, abs(p.x) * .12);
  vec3 bonePlace = p, p0 = p;
  // Where it is loud the face wears away and blows off, first in one place, then in another.
  float weak = noise(bonePlace.xy * 3.1 + vec2(bonePlace.z * 2. + travel * .3, -travel * .22));
  float worn = smoothstep(.98 - h.y * .42 - level * .08, 1.08 - h.y * .36, weak + third * .2) * (1. - tension);
  vec3 wind = vec3(cos(travel * .13) * .9, .35, -.35);
  p += (wind + 1.4 * (vec3(noise(bonePlace.yz * 5. + time * .7), noise(bonePlace.zx * 5. - time * .6), noise(bonePlace.xy * 5.)) - .5)) * worn * (.05 + third * third * .75);
  p += n * kick * .02;
  // Before something happens, it trembles.
  p += (vec3(seed, other, third) - .5) * tension * tension * .05 * sin(time * 47. + i);

  float turned = (sin(time * .19) * .42 + sin(time * .083 + 2.) * .3) * (1. - tension * .85) * (1. - loom);
  float nod = .06 * sin(time * .23) - kick * .05 + tension * .1 - jaw * .1;
  float roll = .1 * sin(time * .13 + 1.);
  if (many) { turned = .3 * sin(time * .31 + who * 2.1); nod = .1 * sin(time * .23 + who) - jaw * .12 - kick * .06; roll = (whose - .5) * .7; }
  float close = many ? 1.76 : 1.76 + jaw * .1 + max(0., 1. - abs(form - 2.)) * .2 - tension * .34 - kick * .05 + rest * .5 - loom * .42;
  // How open the bone is here, felt along the way out.
  float open_ = 1., seen = 1.;
  vec3 placeN = n;
  if (gone < .5) {
    float near_ = 0.;
    for (int k = 1 + ZERO; k < 5; k++) { float t = float(k * k) * .013; near_ += max(0., t - skull(p0 + n * t)) / t; }
    open_ = clamp(1. - near_ * .36, 0., 1.);
    // Bone hides what is behind it.
    vec3 eye = vec3(0., 0., close);
    eye.xy = turn(-roll) * eye.xy; eye.xz = turn(-turned - rest * .35) * eye.xz; eye.yz = turn(-nod) * eye.yz;
    vec3 to = normalize(eye - p0);
    float gap = .035;
    for (int k = ZERO; k < 9; k++) { float d = skull(p0 + to * gap); if (d < -.004) { seen = 0.; break; } gap += max(.03, d); if (gap > 1.1) break; }
    // The light from below has to get past the cheeks and the teeth.
    vec3 lamp = normalize(vec3(.75 * sin(time * .31), -.62 + .25 * sin(time * .17), .62));
    float way = .03;
    for (int k = ZERO; k < 6; k++) { float d = skull(p0 + lamp * way); open_ *= smoothstep(-.012, .02, d) * .75 + .25; way += max(.035, d); }
  }
  float lit;
  float inside = 0.;
  if (eyes) {
    // Nothing looks out of the sockets, until something is about to happen.
    float side = other > .5 ? 1. : -1.;
    float a = third * 6.28318, r = .002 + .02 * pow(fract(third * 57.), 3.) * (1. + drop * 2.);
    p = vec3(side * .15 + sin(time * .37 + cue) * .015 + cos(a) * r, -.03 + sin(a) * r, .2);
    n = vec3(0., 0., 1.);
    lit = drop * 1.6 + tension * tension * 1.5 + dark * .8;
    inside = 1.;
    band = .92 - centre * .5;
  } else if (gone > .5 && !loose) {
    gl_Position = vec4(3., 3., 0., 1.); gl_PointSize = 1.; tone = vec3(0.); soft = 0.; return;
  } else if (loose) {
    // Dust that belongs to nobody.
    float life = fract(other * 7. + travel * .05 * (.4 + third));
    float a = other * 251. + life * 1.6;
    float r = .3 + life * life * 1.1;
    p = vec3(cos(a) * r, (third - .55) * 1.1 + life * life * .7, sin(a) * r * .8 + .1);
    p += .12 * vec3(noise(vec2(a, time * .3)) - .5, noise(vec2(a + 9., time * .3)) - .5, 0.);
    n = normalize(p);
    band = .15 + .75 * clamp(p.y * .6 + .5, 0., 1.);
    lit = .028 * sin(life * 3.14159) * (.2 + level + kick * .6);
    inside = .5;
  } else {
    lit = 1.;
  }
  if (three > .001) p.xz = turn(floor(other * 3.) * 2.0944 * three) * p.xz + vec2(0., .22 * three);

  // The drop: everything flies apart, hangs, and comes home.
  float broken = many ? 0. : smoothstep(0., .25, drop) * drop;
  // It breaks along the bone: whole pieces tumble out, and one grain in five is only dust.
  vec3 where_ = bonePlace * 2.7 + .35 * vec3(noise(bonePlace.xy * 7.), noise(bonePlace.yz * 7. + 5.), noise(bonePlace.zx * 7. + 9.));
  vec3 piece = floor(where_);
  bool dust = other > .8 || inside > 0.;
  vec3 centre_ = (piece + .5) / 2.7;
  vec3 kind = vec3(hash1(dot(piece, vec3(7., 157., 113.))), hash1(dot(piece, vec3(31., 73., 11.)) + 4.), hash1(dot(piece, vec3(3., 17., 211.)) + 8.));
  // The outer bone tears away; what is left keeps facing you.
  float push = broken * broken * (dust ? .2 + third * 1.5 : (.3 + kind.x * 1.15) * step(.42, kind.y));
  if (inside != .5) {
    vec3 out_ = normalize((dust ? p : centre_) + vec3(0., .05, .12) + (dust ? vec3(seed, other, third) - .5 : (kind - .5) * .5));
    if (!dust) {
      vec3 q = p - centre_;
      float roll = push * (kind.y - .5) * 7., pitch = push * (kind.z - .5) * 6.;
      q.xy = turn(roll) * q.xy; n.xy = turn(roll) * n.xy;
      q.yz = turn(pitch) * q.yz; n.yz = turn(pitch) * n.yz;
      p = q + centre_;
    }
    p += out_ * push;
  }

  float look = turned;
  // Shaken too fast to see: every grain is caught at its own moment of the shake, and most at either end of it.
  float moment = other * 6.28318;
  look += shake * .36 * sin(moment);
  float tip_ = shake * .1 * sin(moment * 2. + 1.);
  p.xy = turn(tip_) * p.xy; n.xy = turn(tip_) * n.xy;
  p.yz = turn(nod) * p.yz; n.yz = turn(nod) * n.yz;
  p.xz = turn(look + rest * .35) * p.xz; n.xz = turn(look + rest * .35) * n.xz;
  p.xy = turn(roll) * p.xy; n.xy = turn(roll) * n.xy;

  float away = 1.;
  if (many) {
    // They come out of the dark ahead and pass on every side.
    float deep = fract((who + .5) / 14. + travel * .045), a = who * 2.39996 + .5 * sin(travel * .05) + deep * 1.2, r = .86 + .16 * whose2;
    p = p * .74;
    p.xz = turn(-cos(a) * .55) * p.xz;
    p += vec3(cos(a) * r * 1.45, sin(a) * r * .86, mix(-6.6, 1.45, deep));
    away = smoothstep(0., .22, deep) * smoothstep(1., .9, deep) * crowd;
  }
  // Through the socket: the eye is where the middle of the picture goes, and then it is all there is.
  p.xy -= vec2(.15, -.03) * dive;
  float ahead = close - p.z - dive * 1.5;
  if (ahead < .06) { gl_Position = vec4(3., 3., 0., 1.); gl_PointSize = 1.; tone = vec3(0.); soft = 0.; return; }
  float near = 1. / max(.06, ahead);
  vec2 at = p.xy * near * 2.1;
  at.x *= size.y / size.x;
  if (size.x < size.y) at *= size.x / size.y * 1.32;
  at.y += many ? 0. : (.06 + jaw * .06) * (1. - dive) + rest * .1;
  at.x += rest * .2;
  gl_Position = vec4(at, 0., 1.);
  float focus = many ? abs(p.z + .6) * .24 : abs(p.z - .32) * (1. - dive * .7);
  float grain = 1.15 * max(unit, .55);
  soft = focus * focus * 9. * unit + (dust ? push * 1.6 * unit : 0.) + worn * third * 2. * unit;
  gl_PointSize = grain * 2. + min(soft, 26. * unit) * 2.;

  vec3 light_ = vec3(0.);
  if (inside == 0.) {
    vec3 see = normalize(vec3(0., 0., close) - p);
    // One hard light from below, moved about as if somebody carried it. How much bone is around decides what it reaches.
    vec3 lamp = normalize(vec3(.75 * sin(time * .31), -.62 + .25 * sin(time * .17), .62));
    float under = max(0., dot(placeN, lamp));
    float facing = smoothstep(-.05, .15, dot(n, see));
    float edge = pow(1. - max(0., dot(n, see)), 4.);
    float grit = .55 + .75 * noise(bonePlace.xy * 38. + bonePlace.z * 21.) * noise(bonePlace.yz * 9. + 3.) * 2.;
    light_ += hue(.05 + bass * .12 + .1 * under) * under * grit * open_ * open_ * (.42 + bass * 1.5 + kick * .7 + rest * .3 + drop * .5);
    light_ += hue(.5) * pow(max(0., dot(placeN, normalize(lamp + vec3(0., 0., 1.)))), 28.) * open_ * (.3 + mid * 1.5);
    light_ += hue(.88) * edge * open_ * (.1 + treble * .8 + rest * .12);
    light_ += hue(band) * h.y * h.y * h.y * open_ * .9 + hue(band) * worn * .22;
    // The bone is cracked, and what burns inside shows through on every hit, spreading from the brow.
    if (bonePlace.y > -.06) {
      vec3 at_ = bonePlace * 4.3 + .8 * vec3(noise(bonePlace.xy * 9.), noise(bonePlace.yz * 9.), noise(bonePlace.zx * 9.));
      float line = crack(at_);
      vec2 then = heard(.06, max(0., bonePlace.y) * .7);
      light_ *= smoothstep(.0, .035, line) * .9 + .1;
      light_ += hue(.12 + .3 * then.y) * smoothstep(.035, .0, line) * open_ * (then.y * then.y * 2.2 + tension * tension * 2.4);
    }
    // Now and then everything goes out but the teeth.
    float bite = smoothstep(.15, .07, abs(bonePlace.y + .43 + jaw * .1)) * smoothstep(.2, .3, bonePlace.z);
    light_ *= 1. - dark * (1. - bite * .75);
    light_ *= facing * mix(seen, 1., min(1., broken * 2. + worn));
    light_ += hue(band) * broken * (.05 + .5 * pow(1. - abs(n.z), 3.));
  } else light_ = hue(band) * lit;
  float area = grain / (grain + soft);
  tone = light_ * area * area * (.45 + 1.1 * third) * (inside == 1. ? 1.2 : 1.5) * (dust ? 1. - min(.8, push * .5) : 1.);
  // The further off, the closer together its grains stand, so each gives less.
  if (many) {
    float lum = dot(tone, vec3(.4, .4, .2));
    tone = mix(tone, hue(fract(who * .382 + .1)) * lum * 1.5, .72) * away * min(5., .5 + near * near * 11.) * (inside == .5 ? .25 : 1.);
  }
  tone *= 1. - dive * .35;
}`;
const FRAG = `#version 300 es
precision highp float;
in vec3 tone; in float soft; out vec4 color;
void main() {
  float d = length(gl_PointCoord - .5) * 2.;
  float shape = mix(exp(-d * d * 3.), smoothstep(1., .82, d) * .75, clamp(soft / 6., 0., 1.));
  color = vec4(tone * shape, 1.);
}`;

export default function create({ gl, make, add, frame }: Kit): Scene {
  const grains = make(VERT, FRAG);
  const empty = gl.createVertexArray();
  let jaw = 0;
  let form = 0;
  let shake = 0;
  let skew = 1;
  let rested = 0;
  let loom = 0;
  let dark = 0;
  let night = 9;
  let chapter = -1;
  let was = 0, into = 99, among = false, crowd = 0, came = 0;
  return {
    draw() {
      // Voices sit in the middle of the sound: the mouth follows them, opening faster than it shuts.
      const sung = frame.signal ? Math.min(1, frame.hits.mid * .55 + frame.mid * .75 + frame.drop * .5) * (1 - frame.tension * .9) : .05 + .04 * Math.sin(frame.time * .6);
      // The drop turns it on whoever is watching, mouth hanging.
      const facing = frame.drop > .12 ? Math.min(1, frame.drop * 1.6) : 0;
      loom += (facing - loom) * (1 - Math.exp(-frame.dt / (facing > loom ? .09 : 1.1)));
      // In a quiet stretch, or when a new part begins without a bang, it goes dark for a moment and comes back.
      night += frame.dt;
      if ((frame.chapters !== chapter && frame.drop < .1) || (night > 26 && frame.energy < .45 && frame.beat)) { if (chapter >= 0 && night > 12) night = 0; chapter = frame.chapters; }
      const out = night < 2.6 && frame.drop < .1 && frame.rest < .5 ? 1 : 0;
      dark += (out - dark) * (1 - Math.exp(-frame.dt / (out > dark ? .3 : .7)));
      jaw += (Math.max(sung, loom * 1.05) - jaw) * (1 - Math.exp(-frame.dt / (Math.max(sung, loom) > jaw ? .045 : .13)));
      // Every part of the song has its own head.
      const aim = [0, 1, 2, 0, 3][frame.chapters % 5];
      form += (aim - form) * (1 - Math.exp(-frame.dt / .8));
      // It shakes only now and then, on the hardest hits, and never for long: that is what makes it frightening.
      rested += frame.dt;
      if (frame.beat && frame.kick > .55 && frame.energy > .5 && rested > 4.5) { rested = 0; skew = -skew; }
      const shaking = rested < .5 && frame.rest < .5 ? 1 : frame.tension ** 3 * .3;
      shake += (shaking - shake) * (1 - Math.exp(-frame.dt / (shaking > shake ? .07 : .22)));
      // Every other drop pulls the viewer in through its eye, and leaves them among the others until the song turns.
      into += frame.dt;
      if (frame.drop > was + .3 && !among) { into = 0; came = frame.chapters; }
      was = frame.drop;
      if (into < .5 && into + frame.dt >= .42) { among = true; into = 9; }
      if (among && into > 15 && (frame.chapters !== came || into > 40 || frame.tension > .75)) among = false;
      crowd = among ? Math.min(1, crowd + frame.dt * 1.6) : Math.max(0, crowd - frame.dt * .9);
      const fall = !among && into < .5 ? Math.min(1, into / .42) ** 2 : 0;
      const set = grains.use();
      set.crowd(crowd);
      set.dive(fall);
      set.shake(shake * (1 - crowd));
      set.skew(skew);
      set.loom(loom);
      set.dark(dark);
      set.voices(jaw);
      set.form(form);
      add();
      gl.bindVertexArray(empty);
      gl.drawArrays(gl.POINTS, 0, GRAINS);
    },
    dispose() { grains.dispose(); gl.deleteVertexArray(empty); },
  };
}
