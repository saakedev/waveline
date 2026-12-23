// What happens to the whole picture, whatever is in it. Before a drop that was seen coming the room draws breath: the
// picture is pulled in on itself. On the drop a wave runs out through it. And on a trip it slowly stops being solid.
import { fullscreen, pair, type Pair, type Target } from '@core/visual/gl.js';
import { later } from './later';

const BEND = `#version 300 es
precision highp float;
in vec2 uv; out vec4 color;
uniform sampler2D source, last; uniform vec2 size; uniform float inhale, since, deep, time, pulse, dt;
float hash(vec2 p) { p = fract(p * vec2(123.34, 456.21)); p += dot(p, p + 45.32); return fract(p.x * p.y); }
float noise(vec2 p) { vec2 i = floor(p), f = fract(p); f = f * f * f * (f * (f * 6. - 15.) + 10.); return mix(mix(hash(i), hash(i + vec2(1, 0)), f.x), mix(hash(i + vec2(0, 1)), hash(i + 1.), f.x), f.y); }
vec3 turn(vec3 c, float a) { const vec3 k = vec3(.57735); float s = sin(a), o = cos(a); return max(vec3(0.), c * o + cross(k, c) * s + k * dot(k, c) * (1. - o)); }
vec3 at(vec2 p, float wide) {
  // Past its edge the picture sinks into the dark. Only when nothing is solid any more does it go on, mirrored.
  vec2 q = p / vec2(wide, 1.) + .5, over = max(vec2(0.), max(-q, q - 1.));
  return texture(source, 1. - abs(1. - mod(q, 2.))).rgb * mix(exp(-(over.x + over.y) * 60.), 1., min(1., deep * 3.));
}
void main() {
  float wide = size.x / size.y;
  vec2 p = (uv - .5) * vec2(wide, 1.), out_ = p;
  float r = length(p);
  // Breathing in: the middle holds, the walls come closer, and it twists a little as it goes.
  float pull = inhale * inhale;
  float a = pull * .22 * smoothstep(0., 1., r);
  out_ = mat2(cos(a), -sin(a), sin(a), cos(a)) * out_ * (1. + pull * (.1 + .42 * r * r));
  // The drop: a ring of thick air, gone within a second and a half.
  float ring = since * 1.15 + .02, wave = 0.;
  if (since < 1.6) {
    float d = (r - ring) / (.09 + since * .12);
    wave = d * exp(-d * d) * exp(-since * 1.9) * smoothstep(.02, .3, r);
    out_ += p / max(r, 1e-3) * wave * .16;
  }
  float split = abs(wave) * .02;
  if (deep > .001) {
    // Walls that breathe. Never the same twice, and slow enough that nobody can say when it began.
    vec2 b = p * 1.7 + vec2(0., time * .045);
    vec2 sway = vec2(noise(b + 7.3) - .5, noise(b.yx + 31.7 - time * .03) - .5);
    vec2 fine = vec2(noise(p * 6.5 + sway * 3. + time * .11) - .5, noise(p.yx * 6.5 - sway * 3. - time * .09 + 11.) - .5);
    float breath = .75 + .25 * sin(time * .52) + pulse * .5;
    out_ += (sway * .1 + fine * .03 * smoothstep(.2, 1., deep)) * deep * breath;
    split += deep * .0035 * (.4 + r);
  }
  vec2 off = p / max(r, 1e-3) * split;
  vec3 now = split > 1e-5 ? vec3(at(out_ + off, wide).r, at(out_, wide).g, at(out_ - off, wide).b) : at(out_, wide);
  if (deep > .001) {
    // Further in, things begin to match themselves: the picture finds its own mirror image, here and there.
    float match_ = smoothstep(.5, 1., deep) * smoothstep(.42, .62, noise(p * .9 + vec2(time * .05, 40.)));
    if (match_ > .001) {
      float sector = 6.28318 / 6., angle = atan(out_.y, out_.x) + time * .03;
      angle = abs(mod(angle, sector) - sector * .5) - time * .03 + 1.5708;
      now = mix(now, at(vec2(cos(angle), sin(angle)) * length(out_) * .82, wide), match_ * .8);
    }
    // Colours wander off by themselves, a different way in every corner.
    now = turn(now, deep * (noise(p * 1.3 + vec2(-time * .06, 3.)) - .5) * 2.4);
    // Everything that moves leaves something behind.
    vec2 drift = p * (1. - .22 * dt) + vec2(noise(p * 3. + time * .1) - .5, noise(p.yx * 3. - time * .1) - .5) * .05 * dt;
    vec3 old = texture(last, drift / vec2(wide, 1.) + .5).rgb;
    old = max(turn(min(old, vec3(2.)), .5 * dt) * exp(-dt / (.04 + deep * deep * .4)) - .12 * dt, 0.);
    // Whichever is brighter stays, whole: taking the best of each colour would bleach everything.
    float is = dot(now, vec3(.3, .55, .15)), was = dot(old, vec3(.3, .55, .15));
    now = mix(now, old, smoothstep(-.02, .1, was - is) * .82);
  }
  // Drawn in, the light goes with it, from the outside.
  now *= 1. - pull * .55 * smoothstep(.1, .95, r);
  color = vec4(now, 1.);
}`;

export function createBend(gl: WebGL2RenderingContext, hdr: object) {
  const draw = fullscreen(gl);
  const pass = later(gl, BEND);
  let own: Pair | null = null;
  let [wide, high] = [0, 0];
  let inhale = 0;
  let since = 99;
  let deep = 0;
  let before = 0;
  // No two evenings wander off in the same direction.
  const start = Math.random() * 400;

  function drop() { own?.dispose(); own = null; }
  return {
    warm: pass.warm, ready: pass.ready,
    // `breath` is 1 at the very end of a build-up; `fell` is how hard something has just broken loose, 0 to 1.
    show(picture: Target, { breath, fell, aim, dt, time, pulse }: { breath: number; fell: number; aim: number; dt: number; time: number; pulse: number }): Target {
      // Let go at once, drawn in slowly.
      inhale = breath > inhale ? inhale + (breath - inhale) * (1 - Math.exp(-dt / .12)) : inhale * Math.exp(-dt / .07);
      if (inhale < .002) inhale = 0;
      since = fell > .97 && before <= .97 ? 0 : since + dt;
      before = fell;
      deep += (aim - deep) * (1 - Math.exp(-dt / 2));
      if (aim === 0 && deep < .003) deep = 0;
      if ((!inhale && since > 1.6 && !deep) || !pass.ready()) return picture;
      if (own && (wide !== picture.width || high !== picture.height)) drop();
      if (!own) { [wide, high] = [picture.width, picture.height]; own = pair(gl, wide, high, hdr); }
      const set = pass.use();
      gl.disable(gl.BLEND);
      own.write.bind();
      set.source(picture.texture, 0);
      set.last(own.read.texture, 1);
      set.size([wide, high]);
      set.inhale(inhale);
      set.since(since);
      set.deep(deep);
      set.time(time + start);
      set.pulse(pulse);
      set.dt(dt);
      draw();
      own.swap();
      return own.read;
    },
    drop,
  };
}
