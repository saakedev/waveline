// Falling into a pattern that holds itself, for ever. Every copy, all the way down, wears the sound of a slightly
// earlier moment, so the music runs outwards through all of them. It is worked out fresh for every dot of the
// screen: it stays sharp however big the television and however long the fall.
import type { Kit, Scene } from '../engine';
import { COMMON } from '../glsl';

// Steps near the pivot, where nothing is drawn yet, and steps that are drawn.
const DEEP = 30;
const DRAWN = 22;

const FRAG = `#version 300 es
precision highp float;
in vec2 uv; out vec4 color;
${COMMON}
// lam says how much each copy is turned and shrunk; into is where this moment of the fall starts.
uniform vec2 lam, into; uniform float part, wind, fold, rich;
// What it looked like before the drop, and how far the hole has eaten into it and the new pattern has grown inside.
uniform vec2 wasLam, wasInto; uniform float wasPart, wasFold, hole, born;
vec2 mul(vec2 a, vec2 b) { return vec2(a.x * b.x - a.y * b.y, a.x * b.y + a.y * b.x); }
void main() {
  vec2 p = (gl_FragCoord.xy * 2. - size) / min(size.x, size.y);
  vec3 sum = vec3(0.);
  vec2 lam_ = lam, into_ = into;
  float part_ = part, fold_ = fold;
  if (born < 3.) {
    // It is not a round hole but a tear: cracks run ahead of it, wander, and the pieces between them give way later.
    float len = length(p), px = 2. / min(size.x, size.y);
    vec2 dir = p / max(len, 1e-4), roam = p * 2.6 + wasInto * 3.;
    roam += (vec2(noise(roam * 1.7), noise(roam * 1.7 + 31.)) - .5) * .9;
    float crack = 1. - abs(2. * noise(dir * 2.1 + roam * .22 + wasLam * 9.) - 1.), chip = noise(roam) + .5 * noise(roam * 2.7) + .25 * noise(roam * 6.1);
    float pitch = clamp(noise(roam * .55 + 7.) * 1.5 - .25, 0., 1.);
    vec2 torn = heard(pitch, .02);
    float reach = pow(crack, 5.) * .95 + (chip - .85) * .5 + .12 * torn.y;
    float lip = len - reach * min(1., hole * 1.6) - hole * 1.25 + .1;
    float seed = born - len + (noise(roam * 1.3 + 50.) - .5) * .7 * min(1., born * 2.) + (crack - .5) * .3 * min(1., born * 2.);
    // As far as it really is, so the edge is one thin burning line wherever it runs.
    float edge_ = lip / max(fwidth(lip) / px, .35), rim_ = seed / max(fwidth(seed) / px, .35);
    float alive = smoothstep(0., .12, hole) * smoothstep(3., 2., hole);
    sum += (mix(hue(pitch), vec3(1.), .25) * (.004 / (abs(edge_) + .004)) * smoothstep(.12, .0, abs(edge_)) * smoothstep(.45, .1, abs(lip)) * (.5 + torn.y * 2.4)
      + hue(pitch) * .1 * exp(-max(0., edge_) * 24.) * step(0., edge_) * smoothstep(.45, .1, abs(lip)) * (.4 + torn.x)) * alive * smoothstep(.05, .2, len);
    sum += hue(1. - pitch) * (.0018 / (abs(rim_) + .0018)) * smoothstep(.09, 0., abs(rim_)) * smoothstep(.4, .1, abs(seed)) * smoothstep(.02, .12, len) * (.25 + torn.x) * smoothstep(0., .3, born) * smoothstep(2.4, 1., born);
    if (lip > 0.) {
      // Outside it the old pattern still stands, stretched towards the edge it is about to go over.
      p *= 1. - .55 * exp(-lip * 4.5) * smoothstep(0., .3, hole);
      lam_ = wasLam; into_ = wasInto; part_ = wasPart; fold_ = wasFold;
    } else if (seed < 0.) { color = vec4(sum, 1.); return; }
    else p *= 1. + .5 * exp(-seed * 5.);
  }
  vec2 w = mul(p, into_), dw = into_, half_ = lam_ * .5;
  float dark = 1.;
  vec2 z = half_;
  int n = 0;
  float out_ = 0.;
  for (; n < ${DEEP + DRAWN}; n++) {
    dw = mul(lam_ + 2. * w, dw);
    w = mul(lam_, w) + mul(w, w);
    if (n < ${DEEP - 5}) continue;
    z = half_ + w;
    float r = length(z), slope = max(length(dw), 1e-9);
    // How far out this copy is: the centre is now, the edge is up to two seconds ago.
    float level_ = float(${DEEP + DRAWN - 1} - n) + part_;
    float age = level_ * .075;
    float a = atan(z.y, z.x) / 6.2831853;
    float band = abs(fract(a * fold_ + .25 + wind) * 2. - 1.);
    band = clamp(band * .94 + .03, 0., 1.);
    // Rounded between one pitch and the next, so the petals bend instead of breaking.
    float key = band * 63.;
    vec2 h = heard((floor(key) + smoothstep(0., 1., fract(key))) / 63., age);
    // The newest and the oldest copies come and go softly.
    float seen = smoothstep(0., 3., float(${DEEP + DRAWN} - n) - 1. + part_) * smoothstep(float(${DRAWN + 5}), float(${DRAWN - 1}), level_);
    float ring = .3 + .34 * h.y + .1 * h.x;
    float d = (r - ring) / slope;
    // Copies smaller than a few dots pile up, so each gives less and the pile keeps its colour.
    float small = smoothstep(.004, .09, r / slope);
    float line = .0016 / (abs(d) + .0016);
    float halo = .02 / (abs(d) + .02);
    vec3 tone = hue(band) * mix(vec3(1.), hue(band), .45);
    sum += tone * dark * seen * mix(.22, 1., small) * (line * line * (.1 + h.y * h.y * 3.4 + h.x * .25) + halo * halo * h.y * h.y * .3);
    // Inside each ring hangs a sheet of dark glass, with the colour gathered along its rim.
    float inside = smoothstep(0., -.004, d);
    float rim = exp(-max(0., -d) / (.012 + .05 * h.x));
    sum += tone * dark * seen * inside * rim * (.012 + h.x * h.x * .32);
    // After a drop the hollows are not empty: the same edge hangs in there again and again, each time an earlier sound.
    if (rich > .01 && inside > 0. && r > .02) {
      float deep = log(ring / r) * 3.4 + .25 * sin(a * 6.2831853 * fold_ + wind * 9.);
      float nth = floor(deep + .5), off = abs(deep - nth) * r / 3.4 / slope;
      vec2 then = heard((floor(key) + smoothstep(0., 1., fract(key))) / 63., age + nth * .11);
      float veil = .0014 / (off + .0014);
      sum += hue(fract(band * .7 + nth * .17)) * dark * seen * rich * small * inside * step(.5, nth) * exp(-nth * .16)
        * (veil * veil * (.45 + then.x * 1.6 + then.y * then.y * 3.) + (.02 / (off + .02)) * .14 * (.35 + then.x));
    }
    dark *= 1. - inside * .55 * seen;
    if (r > 6.) { out_ = 1.; break; }
  }
  if (out_ > 0.) {
    // Between the copies the pattern is a surface, lit from one side like beaten metal.
    float r = length(z);
    float smooth_ = float(n) - log2(log(r) / log(6.));
    // Around some points the pattern hardly changes at all; dividing by that would burn a white hole.
    vec2 slope = mul(z, vec2(dw.x, -dw.y) / max(max(abs(dw.x), abs(dw.y)), 1e-30));
    slope /= max(length(slope), 1e-6);
    vec2 from = vec2(cos(time * .23), sin(time * .23));
    float facing = dot(slope, from) * .5 + .5;
    float level_ = float(${DEEP + DRAWN - 1}) - smooth_ + part_;
    float band = .5 + .5 * sin(level_ * .42 + chapter * 1.3 + centre * 2.);
    vec2 h = heard(band, clamp(level_ * .075, 0., 3.5));
    float edge = r * log(r) / max(length(dw), 1e-9);
    // Loud songs would fill it with light, and a sheet of light on every passing copy is a flash. So only its ridges
    // shine, close to the lace, and the open water between stays black.
    float relief = pow(facing, 9.) * .8 + pow(facing, 40.) * 2.6;
    sum += hue(band) * dark * relief * (.008 + h.x * h.x * .06 + h.y * h.y * .5) * smoothstep(0., .02, edge) * exp(-edge * 5.);
  }
  color = vec4(sum * (1. - rest * .35), 1.);
}`;

// Copies a second.
const FASTEST = 2.4;

type Complex = [number, number];
const polar = (r: number, a: number): Complex => [r * Math.cos(a), r * Math.sin(a)];
// How many arms the pattern winds into, as a part of a full turn, and how far apart its copies stand.
const SHAPES = [[.2, 1.34, 2], [.3333, 1.3, 3], [.1429, 1.26, 1], [.4, 1.42, 2], [.25, 1.36, 4], [.4286, 1.3, 1], [.125, 1.3, 3], [.375, 1.46, 5]];

export default function create({ make, full, solid, frame }: Kit): Scene {
  const picture = make(null, FRAG);
  let fall = 0;
  let angle = SHAPES[0][0];
  let apart = SHAPES[0][1];
  let fold = SHAPES[0][2];
  let wind = 0;
  let speed = 0;
  let was = 0;
  let since = 99;
  let rich = .25;
  let kept = -1;
  let old: { angle: number; apart: number; fold: number } | null = null;
  return {
    draw() {
      const { dt, travel, tension, drop } = frame;
      const [turn, gap, folds] = SHAPES[frame.chapters % SHAPES.length];
      const ease = 1 - Math.exp(-dt / 2.4);
      since += dt;
      // The drop opens a hole in the middle. It swallows the picture, and what comes up through it is built differently.
      if (drop > was + .3 && since > 4) {
        old = { angle, apart, fold };
        since = 0;
        angle = turn; apart = gap + .15; fold = folds;
        kept = -2;
      }
      // What the drop filled stays filled until the next part.
      if (kept === -2 && since > 3) kept = frame.chapters;
      if (kept >= 0 && kept !== frame.chapters) kept = -1;
      rich += ((kept === -1 ? .25 : 1) - rich) * (1 - Math.exp(-dt / 1.6));
      was = drop;
      // It never holds still: the arms keep opening and closing around the shape they are heading for.
      angle += (turn + .011 * Math.sin(travel * .21) + .007 * Math.sin(travel * .083 + 1.7) - angle) * ease;
      // A build-up winds everything tight; the drop lets it fly open.
      apart += (gap - tension * .13 + drop * .12 + .05 * Math.sin(travel * .13) - apart) * (1 - Math.exp(-dt / (drop > .6 ? .35 : 1.8)));
      fold += (folds - fold) * ease;
      // Every copy that passes brightens a spot once, so more than three a second would be a flashing screen, which can
      // set off a seizure. A drop falls harder by standing the copies further apart, never by sending more of them.
      const aim = Math.min(FASTEST, .3 + frame.energy * 1.3 + frame.kick * .6 + drop * 1.6 - tension * .2);
      speed += (aim - speed) * (1 - Math.exp(-dt / .28));
      fall += speed * dt;
      wind += dt * (.012 + frame.treble * .05) * (frame.chapters % 2 ? -1 : 1);
      const part = fall - Math.floor(fall);
      // The start of the fall: this many steps inwards, then the sum comes back out to the size of the screen.
      const start = (angle: number, apart: number): Complex => polar(apart ** -(DEEP + part) * .62, -angle * Math.PI * 2 * (DEEP + part) + travel * .05);
      const set = picture.use();
      set.lam(polar(apart, angle * Math.PI * 2));
      set.into(start(angle, apart));
      const before = old ?? { angle, apart, fold };
      set.wasLam(polar(before.apart, before.angle * Math.PI * 2));
      set.wasInto(start(before.angle, before.apart));
      set.wasPart(part);
      set.wasFold(before.fold);
      set.hole(2.6 * (1 - (1 - Math.min(1, since / 1.5)) ** 2.2));
      set.born(since > 2.6 ? 9 : 2.7 * Math.max(0, (since - .55) / 1.9) ** 1.6);
      set.part(part);
      set.wind(wind);
      set.fold(fold);
      set.rich(rich);
      solid();
      full();
    },
    dispose() { picture.dispose(); },
  };
}
