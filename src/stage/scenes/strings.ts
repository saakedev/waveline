// A wall of strings in the dark, each one singing its own pitch. Something is behind it.
// It is never seen: only the strings bend over it, a hand here, a face there, and light from below catches the bend.
// A build-up brings the face out with its mouth opening; the drop puts it through, and strings snap and curl away.
// They stay broken until the next part of the song strings the wall another way.
import type { Kit, Scene } from '../engine';
import { COMMON } from '../glsl';

const STRINGS = 440;
const POINTS = 230;

const VERT = `#version 300 es
precision highp float;
${COMMON}
uniform vec4 eye;                       // yaw, pitch, distance, roll
uniform vec4 ways;                      // strung this way, then that way, how far between, how often the pitches turn
uniform vec4 face0, face1, face2;       // where, how big, how far out
uniform vec4 mood0, mood1, mood2;       // mouth, tilt, eyes, turned to the side
uniform vec4 hand0, hand1, hand2, hand3; uniform vec4 turned, spread;
uniform vec3 torn;                      // where the wall is torn, and how far
out float across; out vec3 tone; out float thick;
const float PI = 3.14159265;

float more(float a, float b, float k) { float h = max(k - abs(a - b), 0.) / k; return max(a, b) + h * h * k * .25; }
// A rounded bar under cloth: over it the cloth lies on it, beside it the cloth falls away.
float bar(vec2 p, vec3 a, vec3 b, float r) {
  vec2 pa = p - a.xy, ba = b.xy - a.xy;
  float at = clamp(dot(pa, ba) / dot(ba, ba), 0., 1.), d = length(pa - ba * at) / r, z = mix(a.z, b.z, at);
  return z * exp(-max(d - .8, 0.) * 1.3) + r * sqrt(max(0., 1. - d * d * .8) + .001);
}
float head_(vec2 P, vec4 f, vec4 m, out float burn) {
  burn = 0.;
  vec2 p = turn(m.y) * (P - f.xy) / f.z;
  float open = m.x;
  float q = length(p / vec2(.56, .8 + open * .1) + vec2(0., .06 * open));
  if (q > 3.6 || f.w < .004) return 0.;
  // Turned a little to one side: the middle of the face slides across the head.
  vec2 c = p - vec2(m.w * .13 * (1. - min(1., q * q)), 0.);
  float side = abs(c.x);
  float h = .5 * sqrt(max(0., 1. - q * q * .92));
  h = more(h, bar(vec2(side, c.y), vec3(.07, .29, .47), vec3(.31, .17, .36), .075), .09);          // a brow drawn up in the middle
  h -= .16 * exp(-dot((vec2(side, c.y) - vec2(.33, -.32)) / .15, (vec2(side, c.y) - vec2(.33, -.32)) / .15));   // hollow cheeks
  h = more(h, bar(vec2(side, c.y), vec3(.3, .0, .3), vec3(.2, -.14, .42), .1), .1);                // cheekbones
  h -= .3 * exp(-dot((vec2(side, c.y) - vec2(.2, .08)) / vec2(.12, .095), (vec2(side, c.y) - vec2(.2, .08)) / vec2(.12, .095)));
  h = more(h, bar(c, vec3(0., .16, .43), vec3(0., -.1, .62), .055), .07);                         // nose
  h = more(h, bar(c, vec3(-.11, -.62 - open * .2, .3), vec3(.11, -.62 - open * .2, .3), .13), .12);// chin
  // The mouth: lips drawn back around a hole.
  vec2 lips = (c - vec2(0., -.36 - open * .09)) / vec2(.17 + .03 * open, .025 + .2 * open);
  float ring = length(lips);
  h += .07 * exp(-(ring - 1.15) * (ring - 1.15) * 9.);
  h -= (.1 + .5 * open) * smoothstep(1.1, .3, ring);
  // Wet eyes catch what light there is.
  vec2 ball = (vec2(side, c.y) - vec2(.2, .075)) / vec2(.062, .046);
  burn = m.z * smoothstep(1.25, .5, length(ball)) * smoothstep(.18, .42, length(ball * vec2(1.25, .8)));
  return f.w * exp(-max(0., q - 1.) * 2.1) + h * f.z * min(1., f.w * 3.2) * smoothstep(1.7, .92, q);
}
float hand_(vec2 P, vec4 f, float tilt, float wide) {
  float s = abs(f.z), way = sign(f.z);
  vec2 p = turn(tilt) * (P - f.xy) / s; p.x *= way;
  if (f.w < .004 || dot(p, p) > 2.6) return 0.;
  float h = bar(p, vec3(-.05, -.12, .0), vec3(.05, -.14, .0), .14);
  for (int i = 0; i < 4; i++) {
    float n = float(i), lean = (.27 - n * .19) * wide, long_ = i == 0 ? .36 : i == 1 ? .49 : i == 2 ? .54 : .46;
    vec2 root = vec2(-.14 + n * .092, .05 - (i == 0 ? .04 : 0.)), way2 = vec2(-sin(lean), cos(lean));
    vec2 knee = root + way2 * long_ * .55;
    h = more(h, bar(p, vec3(root, .06), vec3(knee, .2), .04), .02);
    h = more(h, bar(p, vec3(knee, .2), vec3(root + way2 * long_, .24), .034), .02);
  }
  h = more(h, bar(p, vec3(.13, -.13, .04), vec3(.24 + .14 * wide, .1, .2), .044), .04);
  return h * s * min(1., f.w * 2.6) + f.w * .55 * exp(-dot(p, p) * 3.);
}
vec3 burning;
float out_(vec2 P) {
  float a, b, c;
  float h = head_(P, face0, mood0, a);
  h = more(h, head_(P, face1, mood1, b), .12); h = more(h, head_(P, face2, mood2, c), .12);
  h = more(h, hand_(P, hand0, turned.x, spread.x), .06); h = more(h, hand_(P, hand1, turned.y, spread.y), .06);
  h = more(h, hand_(P, hand2, turned.z, spread.z), .06); h = more(h, hand_(P, hand3, turned.w, spread.w), .06);
  burning = vec3(a, b, c);
  // The wall itself hangs a little loose.
  return h + .1 * (noise(P * .9 + vec2(time * .05, travel * .12)) - .5) + .035 * noise(P * 2.6 - travel * .1);
}
// The ways the wall can be strung.
vec2 lay(float u, float s, float way) {
  if (way < .5) return vec2((u - .5) * 7.8, (s - .5) * 5.8);
  if (way < 1.5) { float a = s * 2. * PI, r = .03 + u * 4.; return vec2(cos(a), sin(a)) * r; }
  if (way < 2.5) return vec2((s - .5) * 7.8, (u - .5) * 5.8);
  if (way < 3.5) { float a = u * 2. * PI, r = .06 + s * s * .8 + s * 2.8; a += r * .55; return vec2(cos(a), sin(a)) * r; }
  float w = mod(u * ${STRINGS.toFixed(1)} - .5, 2.) < 1. ? 1. : -1.;
  return turn(w * .62) * vec2((u - .5) * 8.6, (s - .5) * 8.);
}
void main() {
  float s = float(gl_VertexID / 2) / ${(POINTS - 1).toFixed(1)}, side = float(gl_VertexID % 2) * 2. - 1.;
  float n = float(gl_InstanceID), u = (n + .5) / ${STRINGS.toFixed(1)};
  float luck = hash1(n + 3.), luck2 = hash1(n * 1.7 + 11.);
  float between = smoothstep(0., 1., clamp(ways.z * 1.6 - luck * .6, 0., 1.));
  vec2 P = mix(lay(u, s, ways.x), lay(u, s, ways.y), between);
  vec2 Q = mix(lay(u, s + .003, ways.x), lay(u, s + .003, ways.y), between);
  vec2 run = normalize(Q - P + 1e-6), off = vec2(-run.y, run.x);

  float band = abs(fract(u * ways.w + .25) * 2. - 1.) * .94 + .03;
  // Struck where the thing touches it: what was heard a moment ago has run further along the string.
  float away = length(P - face0.xy) * .45;
  vec2 h = (heard(band, away) + heard(band, away + .04) + heard(band, away + .08)) / 3.;
  float voice = pow(.5 + .5 * sin(n * 2.399 + travel * (.25 + luck * .3)), 5.) * 2.2 + .12;

  float z = out_(P);
  vec3 eyes_ = burning;
  float z1 = out_(P + run * .012), z2 = out_(P + off * .012);
  float dRun = (z1 - z) / .012, dOff = (z2 - z) / .012;
  vec3 normal = normalize(vec3(-run * dRun - off * dOff, 1.));

  // Broken strings: gone where it came through, their loose ends blown outwards and curling.
  vec2 from = P - torn.xy;
  float d = length(from), broken = step(luck2, .4) * smoothstep(0., .12, torn.z);
  float free_ = broken * smoothstep(1.5, .15, d) * torn.z;
  float gone = broken * smoothstep(.5 + luck * .5, .2 + luck * .5, d) * smoothstep(.02, .3, torn.z);
  vec3 p = vec3(P, z);
  float curl = d * (9. + luck * 8.) + time * (1. + luck * 2.) + n;
  p += free_ * free_ * vec3(normalize(from + 1e-4) * (.35 + luck * .4) + vec2(cos(curl), sin(curl)) * .16, .35 + luck * .5 + .14 * sin(curl * 1.3));

  // A struck bundle jumps out of the wall.
  float hit = h.y * h.y * (.3 + .7 * step(.6, hash1(floor(u * 40.) + floor(cue + .5) * 7.)));
  p.z += hit * .34 * sin(s * PI);

  vec3 e = p, q = p + vec3(run, dRun) * .01;
  for (int i = 0; i < 2; i++) {
    vec3 v = i == 0 ? e : q;
    v.xz = turn(eye.x) * v.xz; v.yz = turn(eye.y) * v.yz; v.xy = turn(eye.w) * v.xy;
    v.z = eye.z - v.z;
    if (i == 0) e = v; else q = v;
  }
  float w1 = max(e.z, .06), w2 = max(q.z, .06), near = 1.5 / w1;
  vec2 aspect = vec2(size.y / size.x, 1.) * (size.x < size.y ? 1.15 : 1.);
  vec2 along = normalize((q.xy / w2 - e.xy / w1) * aspect * size + 1e-6);

  float bellies = 2. + floor(band * 9.);
  float swing = (h.y * 1.1 + h.x * h.x * .3) * min(1.4, voice) * mix(.03, .008, sqrt(band)) * abs(sin(s * PI * bellies));
  float thin = max(unit, .6) * mix(.72, 1.5, clamp(near * .5, 0., 1.));
  float blur = clamp((.75 - e.z) * near * 9., 0., 16.) * unit;
  float wide = swing * near * size.y * .5 + thin + blur;
  gl_Position = vec4(e.xy * 1.5 * aspect + vec2(-along.y, along.x) * side * wide * 2. / size * w1, 0., w1);
  if (e.z < .05) gl_Position = vec4(3., 3., 0., 1.);
  across = side; thick = clamp(swing * near * size.y * .5 / wide, 0., 1.);

  // Lit from below, like a face over a torch, with a colder light creeping round from behind.
  vec3 low = normalize(vec3(.55 * sin(travel * .21), -.95, .13)), high = normalize(vec3(-.9 * cos(travel * .17), .55, .02));
  float under = pow(max(0., dot(normal, low)), 1.35), over = pow(max(0., dot(normal, high)), 1.7);
  float lifted = clamp(z * 1.1, 0., 1.);
  float played = h.x * h.x * .1 + h.y * h.y * 1.9;
  played /= 1. + played * .8;
  float tide = abs(fract(z * .8 + band * .35 - travel * .06) * 2. - 1.);
  vec3 col = hue(tide) * under * (.55 + 1.2 * played) * (.2 + .95 * lifted) * 1.5;
  col += hue(fract(tide * .5 + .5)) * over * .34 * (.25 + .75 * lifted);
  col += hue(band) * (.005 + rest * .03 + played * voice * .55 * (.3 + .7 * smoothstep(0., .5, lifted)));
  float burn = dot(eyes_, vec3(1.));
  col = mix(col, light[4] * 2.2 + light[2] * .6, min(1., burn));
  col += hue(tide) * free_ * free_ * .5;
  // Deep in a hollow there is nothing.
  float hollow = smoothstep(.0, 1.6, length(vec2(dRun, dOff)));
  col *= 1. - .35 * hollow * (1. - under);
  tone = col * (1. - gone) * min(1., thin * 2.6 / wide) * smoothstep(.05, .45, e.z) * 1.7;
  tone *= pow(min(1., unit / .8), 1.1);
}`;
const FRAG = `#version 300 es
precision highp float;
in float across; in vec3 tone; in float thick; out vec4 color;
void main() {
  float x = abs(across);
  // A string that sounds is seen as the shape it moves in, brightest at the edges where it turns.
  float still_ = exp(-x * x * 3.2), moving = min(2.6, .34 / sqrt(max(1e-3, 1. - x * x * .985))) * smoothstep(1., .93, x);
  color = vec4(tone * mix(still_, moving, smoothstep(.25, .8, thick)), 1.);
}`;

const TURNS = [4, 3, 3, 5, 4];
const luck = (n: number) => { const x = Math.sin(n * 127.1) * 43758.5453; return x - Math.floor(x); };

interface Thing { x: number; y: number; big: number; out: number; speed: number; tilt: number; side: number; until: number; open: number; eyes: number }

export default function create({ gl, make, add, frame }: Kit): Scene {
  const lines = make(VERT, FRAG);
  const empty = gl.createVertexArray();
  const thing = (big: number): Thing => ({ x: 0, y: 0, big, out: 0, speed: 0, tilt: 0, side: 0, until: 0, open: 0, eyes: 0 });
  const faces = [thing(1), thing(.62), thing(.5)];
  const hands = [thing(1.15), thing(-1.15), thing(1.), thing(-1.05)].map((hand, i) => ({ ...hand, x: i % 2 ? 1.2 : -1.2, y: -.2, wide: 1, aim: 0 }));
  let shape = -1, next = 0, morph = 1, part = 0, turns = 4, was = 0, near = 2.5, torn = 0, seed = 1, slot = 0, calls = 0, lunge = 0;
  const tornAt = [0, 0];
  // Everything behind the wall leans on it like a weight on cloth: quick out, slow back.
  const press = (it: Thing, aim: number, dt: number, stiff = 26) => {
    const steps = Math.max(1, Math.ceil(dt / .012));
    for (let i = 0; i < steps; i++) { it.speed += ((aim - it.out) * stiff - it.speed * 7) * dt / steps; it.out = Math.max(0, it.out + it.speed * dt / steps); }
  };
  return {
    draw() {
      const { dt, time, travel, tension, drop, kick, chapters, energy, rest } = frame;
      const tall = frame.width < frame.height;
      if (shape < 0) shape = next = (part = chapters) % TURNS.length;
      if (morph >= 1 && chapters !== part && drop < .3) { shape = next; next = (next + 1) % TURNS.length; morph = 0; part = chapters; }
      morph = Math.min(1, morph + dt / 3.2);
      turns = morph < .5 ? TURNS[shape] : TURNS[next];
      const hitNow = drop > was + .2;
      was = drop;
      torn = hitNow ? 1 : Math.max(0, torn - dt * (morph < 1 ? .5 : .022));
      lunge = hitNow ? 1 : Math.max(0, lunge - dt * .42);

      // The big face. It leans in, slides back, and comes again somewhere else.
      const main = faces[0];
      if (time > main.until && tension < .3 && lunge < .1) {
        if (main.out < .06) {
          seed++;
          main.x = (luck(seed) - .5) * (tall ? .5 : 2.1); main.y = (luck(seed + .3) - .5) * .5 + .08;
          main.tilt = (luck(seed + .6) - .5) * 1.1; main.side = luck(seed + .8) * 2 - 1; main.big = .85 + luck(seed + .1) * .5;
          main.until = time + 9 + luck(seed + .5) * 7;
        }
      }
      const going = time > main.until - 1.6 && tension < .3 && lunge < .1;
      const lean = going || rest > .6 ? 0 : .2 + energy * .3 + tension * .4 + kick * .1;
      if (hitNow) { main.speed = 4.5; tornAt[0] = main.x; tornAt[1] = main.y - .15; }
      press(main, lunge > .05 ? .42 + lunge * .5 : lean, dt, lunge > .5 ? 44 : 16);
      if (tension > .3 || lunge > 0) { main.x += (0 - main.x) * (1 - Math.exp(-dt * .9)); main.y += (.24 - main.y) * (1 - Math.exp(-dt * 1.2)); main.tilt += (Math.sin(time * .8) * .16 - main.tilt) * (1 - Math.exp(-dt * 1.2)); }
      const mouth = Math.min(1, .06 + tension * .55 + lunge * 1.4 + frame.hits.mid * .28 + frame.bass * .22);
      main.open += (mouth - main.open) * (1 - Math.exp(-dt / (mouth > main.open ? .09 : .35)));
      main.eyes += ((tension > .55 || torn > .45 ? 1 : 0) - main.eyes) * (1 - Math.exp(-dt / .5));

      // After it has broken through, it turns out it was not alone.
      for (let i = 1; i < 3; i++) {
        const it = faces[i];
        if (time > it.until && it.out < .05) {
          seed++;
          const way = (i === 1 ? -1 : 1) * (luck(seed) > .2 ? 1 : -1);
          it.x = tall ? way * .35 : way * (1.05 + luck(seed + .2) * .7); it.y = tall ? way * .85 : (luck(seed + .4) - .5) * .9;
          it.tilt = (luck(seed + .6) - .5) * 1.5; it.side = -way * .8; it.big = .5 + luck(seed + .7) * .35;
          it.until = time + 5 + luck(seed + .5) * 6;
        }
        const here = time < it.until - 1.2 && (torn > .1 || chapters % 2 === 1) && rest < .5 && lunge < .55;
        press(it, here ? .22 + energy * .28 + kick * .1 : 0, dt, 14);
        const wide = Math.min(1, .1 + frame.hits[i === 1 ? 'mid' : 'high'] * .5 + energy * .35);
        it.open += (wide - it.open) * (1 - Math.exp(-dt / .16));
        it.eyes += ((torn > .2 ? .8 : 0) - it.eyes) * (1 - Math.exp(-dt / .8));
      }

      // Every hard beat a hand slaps against the wall, each time somewhere else.
      if (frame.beat && kick > .25 && frame.beats !== slot) {
        slot = frame.beats;
        const it = hands[calls++ % 4];
        if (it.out < .16) {
          seed++;
          const close = tension > .3, way = Math.sign(it.big);
          it.x = close ? main.x + way * (.72 + luck(seed) * .3) : (luck(seed) - .5) * (tall ? 1.3 : 3.9);
          it.y = close ? main.y - .35 + luck(seed + .2) * .7 : (luck(seed + .2) - .5) * 1.7;
          it.tilt = (luck(seed + .4) - .5) * 1.6 + (it.y > .5 ? Math.PI * .8 : 0);
          it.wide = .6 + luck(seed + .6) * .8;
          it.speed = 3.2 + kick * 2;
        }
        it.aim = 1;
      }
      for (const it of hands) {
        it.aim = Math.max(tension > .4 ? .7 : 0, it.aim - dt * .5);
        press(it, rest > .6 ? 0 : Math.min(1, it.aim * 1.6) * (.26 + energy * .3), dt, 24);
        // Fingers drag down the strings.
        it.y -= dt * .1 * it.aim * energy;
      }

      const want = 2.55 - energy * .25 - tension * .45 + lunge * .25;
      near += (want - near) * (1 - Math.exp(-dt / (lunge > .5 ? .5 : 1.8)));
      const small = tall ? .6 : 1;
      const set = lines.use();
      set.eye([.24 * Math.sin(travel * .13), .16 * Math.sin(travel * .09 + 1), near, .1 * Math.sin(travel * .07)]);
      set.ways([shape, next, morph, turns]);
      faces.forEach((it, i) => {
        set[`face${i}`]([it.x + .16 * Math.sin(travel * .31 + i * 2), it.y + .07 * Math.sin(travel * .43 + i) - kick * .05, it.big * small, it.out]);
        set[`mood${i}`]([it.open, it.tilt + Math.sin(travel * .37 + i * 3) * .2, it.eyes, it.side + Math.sin(time * .37 + i * 2) * .3]);
      });
      hands.forEach((it, i) => set[`hand${i}`]([it.x, it.y, it.big * small, it.out]));
      set.turned(hands.map(it => it.tilt));
      set.spread(hands.map(it => it.wide));
      set.torn([tornAt[0], tornAt[1], torn]);
      add();
      gl.bindVertexArray(empty);
      gl.drawArraysInstanced(gl.TRIANGLE_STRIP, 0, POINTS * 2, STRINGS);
    },
    dispose() { lines.dispose(); gl.deleteVertexArray(empty); },
  };
}
