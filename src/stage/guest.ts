// Somebody else. Now and then, far back in whatever is playing, a figure stands and looks. It comes when nobody would
// notice it coming, goes on a beat, and is a little closer the next time.
import { fullscreen } from '@core/visual/gl.js';
import type { Frame } from './frame';
import { later } from './later';

const FIGURE = `#version 300 es
precision highp float;
in vec2 uv; out vec4 color;
uniform sampler2D glow; uniform vec2 size, foot; uniform float tall, fade, time, tilt, lean, soft, eyes, reach; uniform vec3 light[5];
float hash(vec2 p) { p = fract(p * vec2(123.34, 456.21)); p += dot(p, p + 45.32); return fract(p.x * p.y); }
float noise(vec2 p) { vec2 i = floor(p), f = fract(p); f = f * f * (3. - 2. * f); return mix(mix(hash(i), hash(i + vec2(1, 0)), f.x), mix(hash(i + vec2(0, 1)), hash(i + 1.), f.x), f.y); }
float limb(vec2 p, vec2 a, vec2 b, float ra, float rb) { vec2 q = p - a, d = b - a; float h = clamp(dot(q, d) / dot(d, d), 0., 1.); return length(q - d * h) - mix(ra, rb, h); }
float join(float a, float b, float k) { float h = clamp(.5 + .5 * (b - a) / k, 0., 1.); return mix(b, a, h) - k * h * (1. - h); }
mat2 spin(float a) { float c = cos(a), s = sin(a); return mat2(c, -s, s, c); }
const vec2 NECK = vec2(.004, .815);
vec2 onHead(vec2 p) { return spin(tilt) * (p - NECK); }
// One unit tall, feet at nought: a thin one with hair over its face, in something long that has come apart at the hem.
float body(vec2 p) {
  p.x -= lean * p.y * p.y * .05 + sin(time * .5) * .0035 * p.y;
  // Nothing about it is quite even.
  float rag = (noise(p * vec2(46., 15.) + 3.) - .5) * .012 + (noise(p * vec2(120., 38.)) - .5) * .005;
  float low = smoothstep(.55, .06, p.y);
  float dress = abs(p.x + .006 * sin(p.y * 13.)) - mix(.036, .073, low) - (noise(vec2(p.x * 70., p.y * 5. + time * .12)) - .5) * .034 * low;
  dress = max(dress * .9, max(p.y - .56, -p.y + .018 + .07 * noise(vec2(p.x * 95., 2.))));
  float d = join(dress, limb(p, vec2(.0, .5), vec2(-.002, .735), .036, .05), .035);
  d = join(d, limb(p, vec2(-.066, .747), vec2(.071, .765), .017, .019), .05);
  vec2 left = mix(vec2(-.107, .5), vec2(-.142, .62), reach), hand = mix(vec2(-.094, .262), vec2(-.225, .77), reach);
  d = join(d, limb(p, vec2(-.076, .742), left, .0155, .0105), .02);
  d = join(d, limb(p, left, hand, .0105, .0065), .006);
  vec2 other = vec2(.128, .315);
  d = join(d, limb(p, vec2(.083, .758), vec2(.119, .53), .0155, .0105), .02);
  d = join(d, limb(p, vec2(.119, .53), other, .0105, .0065), .006);
  for (int i = 0; i < 4; i++) {
    float f = float(i) - 1.5;
    d = min(d, limb(p, hand, hand + mix(vec2(f * .0075 + .004, -.062 + abs(f) * .008), vec2(-.028 + f * .014, .056), reach), .0046, .0016));
    d = min(d, limb(p, other, other + vec2(f * .008 - .002, -.058 + abs(f) * .009), .0046, .0016));
  }
  vec2 h = onHead(p);
  float skull = (length((h - vec2(0., .078)) / vec2(.036, .056)) - 1.) * .036;
  // The hair hangs straight down, however the head is held.
  float hair = min(limb(p, NECK + spin(-tilt) * vec2(-.026, .085), vec2(-.05, .66), .017, .006), limb(p, NECK + spin(-tilt) * vec2(.026, .085), vec2(.054, .635), .017, .005));
  hair = min(hair, limb(p, NECK + spin(-tilt) * vec2(-.012, .09), vec2(-.03, .60), .015, .003));
  d = join(d, limb(p, vec2(0., .7), NECK + vec2(0., .03), .03, .017), .03);
  float hangs = smoothstep(.86, .74, p.y);
  float shag = (noise(vec2(p.x * 210., p.y * 9.)) - .5) * .013 * hangs;
  return join(d + rag, join(skull - .004, hair + shag, .02), .02);
}
void main() {
  vec2 p = (uv - foot) * vec2(size.x / size.y, 1.) / tall;
  if (fade <= 0. || abs(p.x) > .9 || p.y < -.2 || p.y > 1.45) { color = vec4(0.); return; }
  float d = body(p), in_ = smoothstep(soft, -soft, d);
  // The hem is lost in the dark.
  in_ *= smoothstep(.0, .13, p.y);
  // It is only ever seen against something, so mist in the colours of the place hangs behind it.
  vec3 behind = textureLod(glow, uv, 0.).rgb, room = textureLod(glow, vec2(.5, .55), 0.).rgb;
  vec3 haze = behind * .22 + room * .3;
  haze *= min(1., .16 / max(.001, max(haze.r, max(haze.g, haze.b))));
  vec2 q = (p - vec2(0., .62)) / vec2(.62, .74);
  // Gone well before the edge of where it is drawn, and never much of it: black stays black.
  float mist = pow(max(0., 1. - dot(q, q)), 2.) * (.25 + 1.5 * noise(p * vec2(2.6, 3.6) + vec2(time * .05, -time * .035)) * noise(p * 6. - time * .04));
  // Enough of the room's light round its edge to tell it from the dark.
  float rim = exp(-max(0., d) * 34.) * (.35 + .65 * noise(p * 7. + time * .06));
  // Something shines back from under the hair, the way it does in an animal.
  vec2 e = onHead(p) - vec2(0., .076);
  float look = exp(-pow(length((vec2(abs(e.x) - .0142, e.y)) / vec2(.0046, .0030)), 2.));
  // The mist stands before what lies behind, and the body before both.
  color = vec4(haze * (mist * .7 + rim * .5) * (1. - in_) + look * eyes * (light[4] * .4 + vec3(.6)) * 1.3, in_ + (1. - in_) * mist * .35) * fade;
}`;

export interface GuestState { fade: number; level: number; x: number; y: number; tall: number }
const LEVELS = [
  // How tall it stands on the screen, where its feet are, and how blurred it is.
  { tall: .1, y: .39, soft: .02 }, { tall: .15, y: .36, soft: .015 }, { tall: .23, y: .31, soft: .012 }, { tall: .36, y: .22, soft: .010 },
  { tall: .56, y: .1, soft: .009 }, { tall: .92, y: -.13, soft: .009 }, { tall: 2.1, y: -1.1, soft: .010 },
];

// `near` is how close it stood last time; `closer` hears about it, so that it is not further away on another evening.
export function createGuest(gl: WebGL2RenderingContext, near = 0, closer: (level: number) => void = () => {}, random = Math.random) {
  let level = near % LEVELS.length;
  const draw = fullscreen(gl);
  const pass = later(gl, FIGURE);
  let at: WebGLUniformLocation | null = null;
  let wait = 50 + random() * 40;
  let here = false;
  let stayed = 0;
  let fade = 0;
  let long = 0;
  let x = .5;
  let turn = 0;
  let turned = 0;
  let lean = 0;
  let on = false;

  function come() {
    here = true;
    stayed = 0;
    fade = 0;
    long = 9 + random() * 9;
    // Never in the very middle until it is close.
    const side = random() < .5 ? -1 : 1;
    x = .5 + side * (level > 4 ? .06 : .13 + random() * .23);
    lean = (random() - .5) * 2;
    turn = 0;
    turned = (random() < .5 ? -1 : 1) * (.22 + random() * .3);
  }
  function go(on = true) {
    here = false;
    fade = 0;
    if (on) level++;
    // Right in front of you once, and then not for a long time.
    if (level >= LEVELS.length) { level = 0; wait = 420 + random() * 300; } else wait = 45 + random() * 75;
    if (on) closer(level);
  }
  return {
    get state(): GuestState { const { tall, y } = LEVELS[Math.min(level, LEVELS.length - 1)]; return { fade: here ? fade : 0, level, x, y, tall }; },
    warm: pass.warm,
    set(next: boolean) { on = next; if (!next && here) go(false); },
    // For looking at one of them; nothing on the page calls it.
    summon(at: number) { on = true; level = at; come(); },
    // A new scene takes it away: it belongs to the place it was seen in.
    leave() { if (here) go(stayed > 5); },
    update(frame: Frame) {
      if (!on || !frame.signal) { if (here && !frame.signal) fade *= Math.exp(-frame.dt * 2); return; }
      if (!here) {
        wait -= frame.dt;
        // It waits for a moment when nobody is looking for it: not in a drop, not in the middle of a build-up.
        if (wait < 0 && pass.ready() && frame.drop < .15 && frame.tension < .45) come();
        return;
      }
      stayed += frame.dt;
      // Slower than anybody notices.
      fade = Math.min(1, stayed / 4.5);
      if (stayed > long * .55) turn += (1 - turn) * (1 - Math.exp(-frame.dt * 1.1));
      if ((stayed > 5 && frame.drop > .9) || (stayed > long && frame.beat && frame.kick > .5) || stayed > long + 8) go();
    },
    // Straight onto the picture. `glow` is a small, soft copy of the last one.
    show(glow: WebGLTexture, size: [number, number], frame: Frame, stops: number[][]) {
      if (!here || fade <= 0) return;
      const { tall, y, soft } = LEVELS[level], set = pass.use();
      gl.uniform3fv(at ??= gl.getUniformLocation(pass.made!, 'light'), stops.flat());
      set.glow(glow, 0);
      set.size(size);
      set.foot([x, y]);
      set.tall(tall);
      set.fade(fade * fade * (3 - 2 * fade));
      set.time(frame.time);
      set.tilt(turned * turn);
      set.lean(lean);
      set.soft(soft);
      // Not from the start, and only when it is close enough to have a face.
      set.eyes(level > 1 ? turn * (.25 + .75 * frame.kick) * Math.min(1, level / 4) : 0);
      set.reach(level === 5 ? turn : 0);
      gl.enable(gl.BLEND);
      gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
      draw();
      gl.disable(gl.BLEND);
    },
  };
}
