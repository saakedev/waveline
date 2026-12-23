// How one scene becomes the next. The last picture of the old scene stays, and the movement of the new one drags it
// about: every shape that moves arrives painted in the old picture's light, and only then turns into itself.
import { fullscreen, pair, target, type Pair, type Target } from '@core/visual/gl.js';
import { later } from './later';

const SMALL = `#version 300 es
precision highp float;
in vec2 uv; out vec4 color; uniform sampler2D source; uniform vec2 cell;
void main() {
  vec3 sum = vec3(0.);
  for (int y = 0; y < 5; y++) for (int x = 0; x < 5; x++) sum += min(textureLod(source, uv + (vec2(x, y) - 2.) * cell / 4., 0.).rgb, vec3(8.));
  sum = 1. - exp(-sum / 25. * 2.2);
  color = vec4(dot(sum, vec3(.3, .55, .15)), 0., 0., 1.);
}`;
// Which way everything went since the last frame (Lucas and Kanade, 1981), and in z how much has gone by here so far.
const FLOW = `#version 300 es
precision highp float;
in vec2 uv; out vec4 color; uniform sampler2D now, then, last; uniform vec2 cell; uniform float dt;
float at(sampler2D from, vec2 p) { return textureLod(from, p, 0.).r; }
void main() {
  float xx = 0., yy = 0., xy = 0., xt = 0., yt = 0.;
  for (int y = -3; y <= 3; y++) for (int x = -3; x <= 3; x++) {
    vec2 p = uv + vec2(x, y) * cell * 1.5;
    float w = exp(-float(x * x + y * y) * .16);
    float a = (at(now, p + vec2(cell.x, 0.)) - at(now, p - vec2(cell.x, 0.))) * .5, b = (at(now, p + vec2(0., cell.y)) - at(now, p - vec2(0., cell.y))) * .5;
    float t = at(now, p) - at(then, p);
    xx += a * a * w; yy += b * b * w; xy += a * b * w; xt += a * t * w; yt += b * t * w;
  }
  xx += 2e-4; yy += 2e-4;
  vec2 went = -vec2(yy * xt - xy * yt, xx * yt - xy * xt) / (xx * yy - xy * xy);
  went = went * cell;
  went *= min(1., .02 / max(length(went), 1e-6));
  vec4 before = textureLod(last, uv - went, 0.);
  color = vec4(mix(before.xy, went, .45), min(2., before.z + length(went) * 26.), 1.);
}`;
const DRAG = `#version 300 es
precision highp float;
in vec2 uv; out vec4 color; uniform sampler2D old, flow; uniform float dt, push;
void main() {
  vec2 went = texture(flow, uv).xy, far = uv - .5;
  // Dragged further than it went, and slowly sagging, so nothing of it stands still.
  color = vec4(texture(old, uv - went * 1.7 - (far * .12 * push + vec2(0., -.018)) * dt).rgb, 1.);
}`;
const MIX = `#version 300 es
precision highp float;
in vec2 uv; out vec4 color; uniform sampler2D scene, old, flow; uniform float part, time; uniform vec2 size;
float hash(vec2 p) { p = fract(p * vec2(123.34, 456.21)); p += dot(p, p + 45.32); return fract(p.x * p.y); }
float noise(vec2 p) { vec2 i = floor(p), f = fract(p); f = f * f * (3. - 2. * f); return mix(mix(hash(i), hash(i + vec2(1, 0)), f.x), mix(hash(i + vec2(0, 1)), hash(i + 1.), f.x), f.y); }
void main() {
  vec3 now = texture(scene, uv).rgb, was = texture(old, uv).rgb;
  float gone = texture(flow, uv).z, lit = 1. - exp(-dot(now, vec3(.3, .5, .2)) * 2.);
  float grain = noise(uv * vec2(size.x / size.y, 1.) * 5. + time * .2) * .7 + noise(uv * vec2(size.x / size.y, 1.) * 17.) * .3;
  // The new shape is already there, but it wears the old colours.
  was *= mix(1., .28 + 1.5 * lit, smoothstep(.05, .55, part));
  float here = smoothstep(0., .34, part * 1.7 - .36 - .62 * (1. - min(1., gone)) - .22 * grain);
  color = vec4(mix(was, now, here), 1.);
}`;

export function createMelt(gl: WebGL2RenderingContext, hdr: object) {
  const draw = fullscreen(gl);
  const passes = { small: later(gl, SMALL), flow: later(gl, FLOW), drag: later(gl, DRAG), mix: later(gl, MIX) };
  let own: { small: Pair; flow: Pair; old: Pair; mixed: Target; width: number; height: number } | null = null;
  let part = 1;
  let fresh = false;
  let seconds = 2.4;
  const W = 160, H = 90;

  function drop() {
    if (!own) return;
    for (const item of [own.small, own.flow, own.old, own.mixed]) item.dispose();
    own = null;
    part = 1;
  }
  return {
    get on() { return part < 1; },
    warm() { for (const one of Object.values(passes)) one.warm(); },
    ready: () => Object.values(passes).every(one => one.ready()),
    // `from` is what is on the stage now. Something still melting melts on from where it is.
    begin(from: Target, long: number) {
      const last = part < 1 && own ? own.mixed : from;
      if (own && (own.width !== from.width || own.height !== from.height)) drop();
      own ??= { small: pair(gl, W, H, hdr), flow: pair(gl, W, H, hdr), old: pair(gl, from.width, from.height, hdr), mixed: target(gl, from.width, from.height, hdr), width: from.width, height: from.height };
      gl.bindFramebuffer(gl.READ_FRAMEBUFFER, last.fbo);
      gl.bindFramebuffer(gl.DRAW_FRAMEBUFFER, own.old.read.fbo);
      gl.blitFramebuffer(0, 0, from.width, from.height, 0, 0, from.width, from.height, gl.COLOR_BUFFER_BIT, gl.NEAREST);
      part = 0;
      fresh = true;
      seconds = long;
    },
    // Returns the picture to go on with.
    step(scene: Target, dt: number, time: number, push: number): Target {
      if (part >= 1 || !own) return scene;
      part = Math.min(1, part + dt / seconds);
      gl.disable(gl.BLEND);
      const small = passes.small.use();
      own.small.write.bind();
      small.source(scene.texture, 0);
      small.cell([1 / W, 1 / H]);
      draw();
      own.small.swap();
      if (fresh) {
        gl.bindFramebuffer(gl.FRAMEBUFFER, own.flow.read.fbo);
        gl.clearColor(0, 0, 0, 1);
        gl.clear(gl.COLOR_BUFFER_BIT);
      } else if (dt) {
        const flow = passes.flow.use();
        own.flow.write.bind();
        flow.now(own.small.read.texture, 0);
        flow.then(own.small.write.texture, 1);
        flow.last(own.flow.read.texture, 2);
        flow.cell([1 / W, 1 / H]);
        flow.dt(dt);
        draw();
        own.flow.swap();
        const drag = passes.drag.use();
        own.old.write.bind();
        drag.old(own.old.read.texture, 0);
        drag.flow(own.flow.read.texture, 1);
        drag.dt(dt);
        drag.push(push);
        draw();
        own.old.swap();
      }
      fresh = false;
      const mix = passes.mix.use();
      own.mixed.bind();
      mix.scene(scene.texture, 0);
      mix.old(own.old.read.texture, 1);
      mix.flow(own.flow.read.texture, 2);
      mix.part(part);
      mix.time(time);
      mix.size([own.width, own.height]);
      draw();
      const { mixed } = own;
      return mixed;
    },
    drop,
  };
}
