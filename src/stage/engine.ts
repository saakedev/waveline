// The stage. Scenes draw light into a picture that can hold more than white; the engine lets the
// brightest parts bloom, then brings everything down to what a screen can show.
import { createEar } from '@core/visual/ear.js';
import { fullscreen, halfFloat, pair, program, target, uniforms, type Pair, type Setters, type Target } from '@core/visual/gl.js';
import { createPace } from '@core/visual/pace.js';
import { createBend } from './bend';
import { createFrame, idle, type Frame } from './frame';
import { createGuest } from './guest';
import { HISTORY, ROWS_PER_SECOND, TILE } from './glsl';
import { createLimit } from './limit';
import { LIGHTS, type Light, type Rgb } from './lights';
import { createMelt } from './melt';
import { createStory } from './story';
import { SCENES } from './scenes';
import { TEXTURES } from './textures';
import { TRAIL, TRAILS } from './trails';

export interface Scene { draw(): void; dispose(): void }
export interface Kit {
  gl: WebGL2RenderingContext; frame: Frame;
  // Compiles a program that knows the light and the music; `use()` selects it and fills those in.
  make(vert: string | null, frag: string): { use(): Setters; dispose(): void };
  full(): void; add(): void; solid(): void;
  // Draws a scene that walks rays, twice: roughly to see how far each group of pixels can walk unharmed, then for real.
  // `to` when it draws into a picture of its own; `alone` when neighbouring pixels do not look the same way.
  walk(set: Setters, how?: { to?: { width: number; height: number; bind(): void }; alone?: boolean }): void;
  // Pictures a scene keeps for itself. They hold more than white; `canvas()` goes back to drawing the scene.
  // `pair` has two that take turns, for anything that grows out of its last frame.
  target(width: number, height: number): Target;
  pair(width: number, height: number): Pair;
  canvas(): void;
}

const STEPS = [1, .82, .66, .5, .38];
const MAX_PIXELS = 2560 * 1440;
const CHANGE = .9;
const clamp = (value: number, low: number, high: number) => Math.min(high, Math.max(low, value));

const WHOLE = `#version 300 es
out vec2 uv;
void main() { vec2 c = vec2(gl_VertexID == 1 ? 3. : -1., gl_VertexID == 2 ? 3. : -1.); uv = c * .5 + .5; gl_Position = vec4(c, 0., 1.); }`;
const DOWN = `#version 300 es
precision highp float;
in vec2 uv; out vec4 color; uniform sampler2D source; uniform vec2 texel;
void main() {
  vec3 sum = texture(source, uv).rgb * 4.;
  sum += texture(source, uv + texel).rgb + texture(source, uv - texel).rgb;
  sum += texture(source, uv + texel * vec2(1, -1)).rgb + texture(source, uv + texel * vec2(-1, 1)).rgb;
  // A dot a scene could not work out must not spread through the glow.
  color = vec4(sum.r + sum.g + sum.b >= 0. && sum.r + sum.g + sum.b < 1e6 ? min(sum / 8., vec3(24.)) : vec3(0.), 1.);
}`;
const UP = `#version 300 es
precision highp float;
in vec2 uv; out vec4 color; uniform sampler2D source; uniform vec2 texel; uniform float carry;
void main() {
  vec3 sum = vec3(0.);
  for (int y = -1; y <= 1; y++) for (int x = -1; x <= 1; x++)
    sum += texture(source, uv + texel * vec2(x, y)).rgb * float((2 - abs(x)) * (2 - abs(y)));
  color = vec4(sum / 16. * carry, 1.);
}`;
const FINISH = `#version 300 es
precision highp float;
in vec2 uv; out vec4 color;
uniform sampler2D scene, glow, before, meter; uniform vec2 size; uniform float bloom, change, seed, flash, exposure; uniform vec4 grade; uniform float dark;
float hash(vec2 p) { p = fract(p * vec2(123.34, 456.21)); p += dot(p, p + 45.32); return fract(p.x * p.y); }
void main() {
  vec3 now = texture(scene, uv).rgb;
  vec2 far = uv - .5;
  if (grade.z > .001) {
    vec2 apart = far * (.004 + .016 * dot(far, far)) * grade.z;
    now.r = texture(scene, uv + apart).r;
    now.b = texture(scene, uv - apart).b;
  }
  if (!(now.r + now.g + now.b >= 0. && now.r + now.g + now.b < 1e6)) now = vec3(0.);
  // A new scene burns through the last one.
  if (change < 1.) {
    vec3 last = texture(before, uv).rgb;
    float t = smoothstep(0., 1., change);
    now = now * t + last * (1. - t) * (1. + 2.2 * sin(t * 3.1416));
  }
  now += texture(glow, uv).rgb * bloom;
  now *= exposure * (1. + flash) * texelFetch(meter, ivec2(0), 0).g;
  // Light that is too bright for the screen loses its colour and turns white, as film does.
  float over = max(0., max(now.r, max(now.g, now.b)) - 1.1);
  now = mix(now, vec3(dot(now, vec3(.3, .5, .2))), clamp(over * .11, 0., .55));
  now = 1. - exp(-now * 1.25);
  float bright = dot(now, vec3(.2126, .7152, .0722));
  // Colour taken out first, then the shadows fall: only what stood out is left.
  now = mix(now, vec3(max(bright, max(now.r, max(now.g, now.b)) * .72)) * vec3(.93, .985, 1.04), grade.y * .93);
  now *= mix(1., smoothstep(-.02, .5, bright) * 1.3 + bright * .25, grade.x);
  now += (hash(floor(uv * size / max(1., size.y / 720.)) + seed * 3.7) - .5) * .32 * grade.w * sqrt(max(0., bright)) * (1. - bright);
  now = clamp(now, 0., 1.);
  now *= 1. - dot(far, far) * .55;
  now *= 1. - dark;
  now = mix(12.92 * now, 1.055 * pow(max(now, 0.), vec3(1. / 2.4)) - .055, step(.0031308, now));
  // A little noise keeps slow gradients from showing steps. Black stays black.
  now += (hash(floor(uv * size) + seed) - .5) * .012 * smoothstep(0., .04, max(now.r, max(now.g, now.b)));
  color = vec4(now, 1.);
}`;

// Watches how bright the whole picture is and lets it rise only so fast. Quick flashes that fill the screen can
// make people ill, and in a dark room more so; a slow swell or a small bright thing passes untouched.
const METER = `#version 300 es
precision highp float;
in vec2 uv; out vec4 color; uniform sampler2D source, last; uniform float dt, rise;
void main() {
  float sum = 0.;
  for (int y = 0; y < 6; y++) for (int x = 0; x < 10; x++) {
    vec3 c = 1. - exp(-texture(source, (vec2(x, y) + .5) / vec2(10., 6.)).rgb * 1.25);
    sum += dot(c, vec3(.2126, .7152, .0722));
  }
  float now = sum / 60., before = texelFetch(last, ivec2(0), 0).r;
  float allowed = min(now, before + rise * dt);
  color = vec4(allowed, now > .001 ? pow(allowed / now, 1.15) : 1., 0., 1.);
}`;

export type Engine = ReturnType<typeof createEngine>;

export function createEngine(canvas: HTMLCanvasElement, read: (frame: Frame, now: number) => boolean, scenes = SCENES, guest: { near: number; closer(level: number): void } = { near: 0, closer() {} }) {
  const gl = canvas.getContext('webgl2', { alpha: false, antialias: false, depth: false, stencil: false, preserveDrawingBuffer: true, powerPreference: 'high-performance' });
  const frame = createFrame();
  const ear = createEar();
  const story = createStory();
  const pace = createPace(STEPS.length);
  const watchers = new Set<(frame: Frame, now: number) => void>();
  const rows = new Float32Array(64 * 2);
  let kit: Kit | null = null;
  let drawTo: Target | null = null;
  let parts: any = null;
  let scene: { id: string; run: Scene } | null = null;
  // Scenes are kept once they are made: compiling one takes long enough to freeze the picture.
  type Made = { run: Scene; ready(): boolean };
  const made = new Map<string, Promise<Made | null>>();
  const warm = new Set<string>();
  let compiling: (() => boolean)[] = [];
  let warming = 0;
  let wanted = scenes[0].id;
  let stops = LIGHTS[0].stops;
  let aim = stops;
  let sizes = { width: 0, height: 0 };
  let fixed: [number, number] | null = null;
  let head = 0;
  let clock = 0;
  let last = 0;
  let request = 0;
  let running = false;
  let paused = false;
  let changing = 1;
  let flash = 0;
  let peak = .4;
  let intensity = .5;
  let instant = false;
  let guarded = true;
  let strobing = false;
  let source = LIGHTS[0];
  let grade = [0, 0, 0, 0];
  let trail = TRAILS[0];
  let texture = '';
  const textures = new Map<string, { use(): Setters; dispose(): void } | null>();
  let cueAim = 0;
  let company = false;
  let deep = 0;
  let ahead = () => Infinity;

  function build() {
    if (!gl) return;
    const history = gl.createTexture()!;
    gl.bindTexture(gl.TEXTURE_2D, history);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RG32F, 64, HISTORY, 0, gl.RG, gl.FLOAT, new Float32Array(64 * HISTORY * 2));
    for (const [name, value] of [[gl.TEXTURE_MIN_FILTER, gl.NEAREST], [gl.TEXTURE_MAG_FILTER, gl.NEAREST], [gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE], [gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE]]) gl.texParameteri(gl.TEXTURE_2D, name, value);
    const draw = fullscreen(gl);
    const pass = (frag: string) => {
      const made = program(gl, null, frag);
      return { made, set: uniforms(gl, made) };
    };
    const wave = gl.createTexture()!;
    gl.bindTexture(gl.TEXTURE_2D, wave);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.R32F, 1024, 2, 0, gl.RED, gl.FLOAT, new Float32Array(2048));
    for (const [name, value] of [[gl.TEXTURE_MIN_FILTER, gl.NEAREST], [gl.TEXTURE_MAG_FILTER, gl.NEAREST], [gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE], [gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE]]) gl.texParameteri(gl.TEXTURE_2D, name, value);
    parts = { wave, flat: null, shown: null, history, draw, down: pass(DOWN), up: pass(UP), finish: pass(FINISH), meter: pass(METER), trail: pass(TRAIL), past: null as Pair | null, hdr: halfFloat(gl) ?? {}, scene: null, before: null, glow: [] as Target[], seen: null as Target | null, level: null as Pair | null, limit: null as ReturnType<typeof createLimit> | null, melt: null as ReturnType<typeof createMelt> | null, guest: null as ReturnType<typeof createGuest> | null, bend: null as ReturnType<typeof createBend> | null };
    // Movement goes both ways, so it needs numbers below nought. Without them scenes fade into each other.
    if ('internal' in parts.hdr) parts.melt = createMelt(gl, parts.hdr);
    parts.guest = createGuest(gl, guest.near, level => { guest.near = level; guest.closer(level); });
    parts.bend = createBend(gl, parts.hdr);
    parts.guest.set(company);
    parts.limit = createLimit(gl, 'internal' in parts.hdr);
    parts.level = pair(gl, 1, 1, parts.hdr);
    kit = {
      gl, frame,
      make(vert, frag) {
        // The graphics driver works on this beside the running stage, as long as nobody asks how it went.
        const made = gl.createProgram()!;
        const shaders = [[gl.VERTEX_SHADER, vert ?? WHOLE], [gl.FRAGMENT_SHADER, frag]] as const;
        for (const [type, source] of shaders) {
          const shader = gl.createShader(type)!;
          gl.shaderSource(shader, source.trim());
          gl.compileShader(shader);
          gl.attachShader(made, shader);
          gl.deleteShader(shader);
        }
        gl.linkProgram(made);
        const later = gl.getExtension('KHR_parallel_shader_compile');
        compiling.push(() => !later || gl.isContextLost() || Boolean(gl.getProgramParameter(made, later.COMPLETION_STATUS_KHR)));
        let set: Setters | null = null;
        let at: WebGLUniformLocation | null = null;
        const check = () => {
          if (!gl.getProgramParameter(made, gl.LINK_STATUS) && !gl.isContextLost()) {
            throw new Error(`Scene: ${gl.getProgramInfoLog(made)} ${gl.getAttachedShaders(made)?.map(shader => gl.getShaderInfoLog(shader)).join(' ')}`);
          }
          at = gl.getUniformLocation(made, 'light');
          return uniforms(gl, made) as Setters;
        };
        return {
          use() {
            set ??= check();
            gl.useProgram(made);
            set.history(history, 7);
            set.head(head);
            gl.uniform3fv(at, stops.flat());
            set.size([sizes.width, sizes.height]);
            set.wave(parts.wave, 6);
            set.hits([frame.hits.low, frame.hits.mid, frame.hits.high]);
            for (const name of ['time', 'unit', 'kick', 'level', 'bass', 'mid', 'treble', 'calm', 'energy', 'rest', 'cue', 'centre', 'tension', 'drop', 'chapter', 'travel'] as const) set[name](frame[name]);
            return set;
          },
          dispose: () => gl.deleteProgram(made),
        };
      },
      full: draw,
      walk(set, { to, alone } = {}) {
        // Distances need numbers above one; without them every pixel walks all the way by itself.
        const [w, h] = to ? [to.width, to.height] : drawTo ? [16, 16] : [sizes.width, sizes.height];
        const goes = !alone && 'internal' in parts.hdr;
        if (goes) {
          if (!parts.seen || parts.seen.width !== Math.ceil(w / TILE) || parts.seen.height !== Math.ceil(h / TILE)) {
            parts.seen?.dispose();
            gl.activeTexture(gl.TEXTURE5); // a new picture must not push the sound off its place
            parts.seen = target(gl, Math.ceil(w / TILE), Math.ceil(h / TILE), parts.hdr);
          }
          parts.seen.bind();
          set.seen(null, 5);
          set.scout(1);
          draw();
          if (to) to.bind(); else kit!.canvas();
        }
        set.scout(goes ? 0 : -1);
        set.seen(goes ? parts.seen.texture : null, 5);
        draw();
      },
      add() { gl.enable(gl.BLEND); gl.blendFunc(gl.ONE, gl.ONE); },
      solid() { gl.disable(gl.BLEND); },
      target: (width, height) => target(gl, width, height, parts.hdr),
      pair: (width, height) => pair(gl, width, height, parts.hdr),
      canvas: () => (drawTo ?? parts.scene).bind(),
    };
  }

  function drop() {
    parts?.melt?.drop();
    parts?.bend?.drop();
    for (const item of [parts?.scene, parts?.before, parts?.flat, parts?.shown, parts?.past, parts?.seen, ...(parts?.glow ?? [])]) item?.dispose();
    if (parts) Object.assign(parts, { scene: null, before: null, flat: null, shown: null, past: null, seen: null, glow: [] });
  }

  function measure() {
    const box = canvas.getBoundingClientRect();
    const [width, height] = fixed ?? [box.width, box.height];
    if (!gl || !width || !height) return false;
    const ratio = fixed ? 1 : Math.min(devicePixelRatio || 1, 2);
    const cap = Math.min(1, Math.sqrt(MAX_PIXELS / (width * height * ratio * ratio)));
    const scale = ratio * cap * (fixed ? 1 : STEPS[pace.step]);
    const next = { width: Math.max(2, Math.round(width * scale)), height: Math.max(2, Math.round(height * scale)) };
    if (next.width === sizes.width && next.height === sizes.height && parts.scene) return true;
    sizes = next;
    Object.assign(canvas, sizes);
    drop();
    parts.scene = target(gl, sizes.width, sizes.height, parts.hdr);
    parts.before = target(gl, sizes.width, sizes.height, parts.hdr);
    parts.flat = target(gl, sizes.width, sizes.height);
    parts.shown = target(gl, sizes.width, sizes.height);
    let [w, h] = [sizes.width, sizes.height];
    for (let i = 0; i < 7 && Math.min(w, h) > 8; i++) parts.glow.push(target(gl, w /= 2, h /= 2, parts.hdr));
    changing = 1;
    return true;
  }

  const make = (id: string) => {
    let making = made.get(id);
    if (!making) {
      making = scenes.find(item => item.id === id)!.load().then(({ default: create }) => {
        if (!kit || gl!.isContextLost()) { made.delete(id); return null; }
        compiling = [];
        const run = create(kit);
        const waits = compiling;
        return { run, ready: () => waits.every(done => done()) };
      });
      making.catch(() => made.delete(id));
      made.set(id, making);
    }
    return making;
  };
  // The first drawing of a scene is slow too, so it happens where nobody sees it.
  async function prepare(id: string) {
    const item = await make(id);
    while (item && !item.ready()) await new Promise(resolve => setTimeout(resolve, 24));
    if (!item || !gl || gl.isContextLost() || made.size === 0) return null;
    if (!warm.has(id)) {
      warm.add(id);
      const corner = target(gl, 16, 16, parts.hdr);
      drawTo = corner;
      corner.bind();
      try { item.run.draw(); } finally { drawTo = null; }
      gl.disable(gl.BLEND);
      corner.dispose();
    }
    return item;
  }
  // The scenes on either side get ready while this one plays, and the ones left behind longest are let go.
  const used: string[] = [];
  function prepareRest() {
    clearTimeout(warming);
    // What may be needed at any moment comes before the neighbours.
    for (const effect of [parts.melt, parts.bend, parts.guest]) effect?.warm();
    const at = scenes.findIndex(item => item.id === scene?.id);
    const near = [1, -1].map(by => scenes[(at + by + scenes.length) % scenes.length]);
    for (const id of [...near.map(item => item.id), scene?.id ?? '']) {
      if (used.includes(id)) used.splice(used.indexOf(id), 1);
      used.push(id);
    }
    while (used.length > 7) {
      const old = used.shift()!;
      warm.delete(old);
      void made.get(old)?.then(item => item?.run.dispose()).catch(() => {});
      made.delete(old);
    }
    const next = near.find(item => !warm.has(item.id));
    if (next && gl && !gl.isContextLost()) warming = window.setTimeout(() => void prepare(next.id).catch(() => warm.add(next.id)).then(prepareRest), 350);
  }

  async function setScene(id: string) {
    const entry = scenes.find(item => item.id === id) ?? scenes[0];
    wanted = entry.id;
    if (!kit || scene?.id === entry.id) return;
    const item = await prepare(entry.id);
    if (!item || wanted !== entry.id || !kit || scene?.id === entry.id) return;
    parts.guest.leave();
    // On a drop the old scene is torn away; anywhere else it takes its time.
    if (scene && parts.scene && !instant && parts.melt?.ready()) parts.melt.begin(parts.scene, frame.drop > .5 ? 1.3 : 2.6);
    else if (scene && parts.scene && !instant) {
      gl!.bindFramebuffer(gl!.READ_FRAMEBUFFER, parts.scene.fbo);
      gl!.bindFramebuffer(gl!.DRAW_FRAMEBUFFER, parts.before.fbo);
      gl!.blitFramebuffer(0, 0, sizes.width, sizes.height, 0, 0, sizes.width, sizes.height, gl!.COLOR_BUFFER_BIT, gl!.NEAREST);
      changing = 0;
    }
    scene = { id: entry.id, run: item.run };
    if (paused) still();
    prepareRest();
  }

  function remember(dt: number) {
    const from = Math.floor(head);
    head += dt * ROWS_PER_SECOND;
    for (let i = 0; i < 64; i++) {
      rows[i * 2] = frame.spectrum[i];
      rows[i * 2 + 1] = frame.lift[i];
    }
    gl!.activeTexture(gl!.TEXTURE7);
    gl!.bindTexture(gl!.TEXTURE_2D, parts.history);
    gl!.activeTexture(gl!.TEXTURE6);
    gl!.bindTexture(gl!.TEXTURE_2D, parts.wave);
    gl!.texSubImage2D(gl!.TEXTURE_2D, 0, 0, 0, 1024, 1, gl!.RED, gl!.FLOAT, frame.left);
    gl!.texSubImage2D(gl!.TEXTURE_2D, 0, 0, 1, 1024, 1, gl!.RED, gl!.FLOAT, frame.right);
    gl!.activeTexture(gl!.TEXTURE7);
    // A slow frame fills every row it skipped.
    for (let row = Math.max(from + 1, Math.floor(head) - 8); row <= Math.floor(head) + 1; row++) {
      gl!.texSubImage2D(gl!.TEXTURE_2D, 0, 0, ((row % HISTORY) + HISTORY) % HISTORY, 64, 1, gl!.RG, gl!.FLOAT, rows);
    }
  }

  function listen(now: number, dt: number) {
    clock += dt;
    Object.assign(frame, { dt, time: clock, ...sizes, unit: Math.min(sizes.width, sizes.height) / 900 });
    frame.signal = read(frame, now);
    if (!frame.signal) {
      idle(frame, clock);
      ear.reset();
      story.rest(frame, dt);
    } else {
      // Quiet recordings are lifted and loud ones settle, so every song fills the stage.
      peak = Math.max(frame.level, peak * Math.exp(-dt / 9), .12);
      const gain = clamp(.62 / peak, .85, 2.1) * (.5 + intensity);
      for (let i = 0; i < 64; i++) frame.spectrum[i] = Math.min(1, frame.spectrum[i] * (.62 + intensity * .76));
      for (const name of ['bass', 'mid', 'treble', 'level'] as const) frame[name] = Math.min(1, frame[name] * gain);
      frame.kick = Math.min(1, frame.kick * (.5 + intensity));
      frame.energy = clamp(frame.bass * .55 + frame.level * .3 + frame.kick * .35, 0, 1);
      ear.update(frame, dt);
      frame.ahead = ahead();
      story.update(frame, dt);
      if (frame.beat && frame.beats % 4 === 0) cueAim++;
    }
    let sum = 0;
    let weighed = 0;
    for (let i = 0; i < 64; i++) {
      const value = frame.lift[i] ** 2 + frame.spectrum[i] ** 3 * .2;
      sum += value;
      weighed += value * i / 63;
    }
    frame.rest += ((frame.signal ? 0 : 1) - frame.rest) * (1 - Math.exp(-dt / .7));
    frame.centre += ((sum > .001 ? weighed / sum : .35) - frame.centre) * (1 - Math.exp(-dt / .25));
    frame.cue += (cueAim - frame.cue) * (1 - Math.exp(-dt / .35));
    if (!frame.signal) cueAim = frame.cue = frame.cue + dt * .12;
    if (source.live) aim = source.live(clock, frame);
    const develop = source.grade ?? [0, 0, 0, 0];
    grade = grade.map((value, i) => value + (develop[i] - value) * (dt ? 1 - Math.exp(-dt / .22) : 1));
    stops = stops.map((stop, i) => stop.map((value, c) => value + (aim[i][c] - value) * (dt ? 1 - Math.exp(-dt / .22) : 1)) as Rgb);
  }

  function screen() {
    gl!.bindFramebuffer(gl!.FRAMEBUFFER, null);
    gl!.viewport(0, 0, sizes.width, sizes.height);
  }
  // The texture laid over the finished picture, once the graphics driver has it ready.
  const readying = new Map<string, () => boolean>();
  function overlay() {
    const entry = TEXTURES.find(item => item.id === texture && item.frag);
    if (!entry || !kit) return null;
    if (!textures.has(entry.id)) {
      compiling = [];
      textures.set(entry.id, kit.make(null, entry.frag));
      const waits = compiling;
      readying.set(entry.id, () => waits.every(done => done()));
    }
    return readying.get(entry.id)!() ? textures.get(entry.id)! : null;
  }

  function render(now: number, dt: number) {
    if (!gl || !kit || !scene || !parts.scene) return;
    listen(now, dt);
    remember(dt);
    changing = Math.min(1, changing + dt / CHANGE);
    flash *= Math.exp(-dt / .5);
    gl.disable(gl.BLEND);
    parts.scene.bind();
    gl.clearColor(0, 0, 0, 1);
    gl.clear(gl.COLOR_BUFFER_BIT);
    scene.run.draw();
    gl.disable(gl.BLEND);

    const { down, up, finish, glow, draw } = parts;
    // Old light goes under the new before anything glows, so trails glow too.
    let picture = (parts.melt?.step(parts.scene, dt, clock, .4 + frame.energy + frame.drop * 2) ?? parts.scene) as Target;
    if (trail.keep) {
      parts.past ??= pair(gl, sizes.width, sizes.height, parts.hdr);
      const { made, set } = parts.trail;
      gl.useProgram(made);
      parts.past.write.bind();
      set.source(picture.texture, 0);
      set.last(parts.past.read.texture, 1);
      set.size([sizes.width, sizes.height]);
      set.dt(dt);
      set.time(clock);
      // The music pushes it along: kicks shove, a drop throws it wide open, a build-up holds its breath.
      const push = (.45 + frame.energy * .9 + frame.kick * 1.1 + frame.drop * 1.6) * (1 - frame.tension * .5);
      for (const name of ['zoom', 'turn', 'rise', 'melt'] as const) set[name](trail[name] * push);
      set.keep(Math.min(.6, trail.keep * (1 + frame.drop * .8)));
      set.hue(trail.hue);
      set.folds(trail.folds);
      draw();
      parts.past.swap();
      picture = parts.past.read;
    }
    parts.guest.update(frame);
    (parts.past && picture === parts.past.read ? parts.past.read : picture).bind();
    parts.guest.show(glow[Math.min(glow.length - 1, 4)].texture, [sizes.width, sizes.height], frame, stops);
    // The last second and a half before it breaks.
    const breath = instant || !frame.signal ? 0 : clamp(1 - frame.ahead / 1.6, 0, 1) * (frame.ahead > .03 ? 1 : 0);
    picture = parts.bend.show(picture, { breath, fell: instant ? 0 : frame.drop, aim: instant ? 0 : deep, dt, time: clock, pulse: frame.kick * .6 + frame.bass * .4 });
    gl.useProgram(down.made);
    let from = picture;
    for (const step of glow as Target[]) {
      step.bind();
      down.set.source(from.texture, 0);
      down.set.texel([1 / from.width, 1 / from.height]);
      draw();
      from = step;
    }
    gl.useProgram(up.made);
    gl.enable(gl.BLEND);
    gl.blendFunc(gl.ONE, gl.ONE);
    for (let i = glow.length - 1; i > 0; i--) {
      glow[i - 1].bind();
      up.set.source(glow[i].texture, 0);
      // Each wider ring of glow is weaker, or the room would fill with fog.
      up.set.carry(.6);
      up.set.texel([1 / glow[i].width, 1 / glow[i].height]);
      draw();
    }
    gl.disable(gl.BLEND);
    const { meter, level } = parts;
    gl.useProgram(meter.made);
    level.write.bind();
    meter.set.source(glow[Math.min(glow.length - 1, 5)].texture, 0);
    meter.set.last(level.read.texture, 1);
    meter.set.dt(dt || 1);
    meter.set.rise(guarded ? .55 : 60);
    draw();
    level.swap();

    const over = overlay();
    const last_ = () => { if (guarded) parts.shown.bind(); else screen(); };
    if (over) parts.flat.bind(); else last_();
    gl.useProgram(finish.made);
    finish.set.scene(picture.texture, 0);
    finish.set.grade(grade);
    finish.set.glow(glow[0].texture, 1);
    finish.set.before(parts.before.texture, 2);
    finish.set.meter(level.read.texture, 3);
    finish.set.size([sizes.width, sizes.height]);
    finish.set.bloom(.16);
    finish.set.change(changing);
    finish.set.flash(flash);
    // Hard blinks, only when somebody asked for them, and only where the song is at its loudest.
    finish.set.dark(strobing && (frame.drop > .12 || frame.energy > .82) && clock * 9 % 1 < .5 ? .97 : 0);
    finish.set.exposure(1);
    finish.set.seed(Math.floor(now / 60) % 61);
    draw();
    if (over) {
      last_();
      over.use().source(parts.flat.texture, 0);
      draw();
    }
    if (guarded) parts.limit.show(parts.shown.texture, now, screen);
    for (const watch of watchers) watch(frame, now);
  }

  function tick(now: number) {
    request = 0;
    if (!running || paused) return;
    const elapsed = last ? now - last : 1000 / 60;
    last = now;
    if (sizes.width || measure()) render(now, Math.min(.05, elapsed / 1000));
    if (!fixed && !document.hidden && pace.push(now, elapsed)) measure();
    request = requestAnimationFrame(tick);
  }
  function schedule() {
    if (!running || paused || request) return;
    last = 0;
    request = requestAnimationFrame(tick);
  }
  // One picture while paused. The limiter may have held part of it back, so it is looked at again a few times.
  let settling = 0;
  function still(again = 4) {
    clearTimeout(settling);
    if (measure()) render(performance.now(), 0);
    if (again && guarded) settling = window.setTimeout(() => { if (paused) still(again - 1); }, 400);
  }

  const watchSize = new ResizeObserver(() => { if (measure() && paused) still(); });
  canvas.addEventListener('webglcontextlost', event => {
    event.preventDefault();
    cancelAnimationFrame(request);
    request = 0;
    scene = null;
    made.clear();
    warm.clear();
    textures.clear();
    used.length = 0;
    clearTimeout(warming);
  });
  canvas.addEventListener('webglcontextrestored', () => {
    build();
    sizes = { width: 0, height: 0 };
    measure();
    void setScene(wanted).then(schedule);
  });
  build();

  return {
    canvas, frame, works: Boolean(gl), setScene,
    start() { running = true; watchSize.observe(canvas); measure(); schedule(); },
    stop() { running = false; watchSize.disconnect(); cancelAnimationFrame(request); request = 0; },
    setLight(next: Light) { source = next; aim = next.stops; if (paused) still(); },
    // The colours of this moment, for the page around the stage.
    get stops() { return stops; },
    setTrail(id: string) {
      const next = TRAILS.find(item => item.id === id) ?? TRAILS[0];
      if (next === trail) return;
      trail = next;
      // Light left from an earlier trail must not come back.
      if (parts?.past) { parts.past.dispose(); parts.past = null; }
      if (paused) still();
    },
    setTexture(id: string) { texture = id; if (paused) still(); },
    // Called when somebody points at a scene, so it is ready by the time they press.
    prepare(id: string) { void prepare(id).catch(() => {}); },
    // How far from solid the picture may get, 0 to 1. It gets there slowly.
    setDeep(next: number) { deep = next; },
    // How many seconds until the next drop, asked before every picture.
    setAhead(next: () => number) { ahead = next; },
    // Somebody else in the room.
    setCompany(next: boolean) { company = next; parts?.guest?.set(next); },
    summon(level: number) { company = true; parts?.guest?.summon(level); },
    setIntensity(value: number) { intensity = value; },
    setPaused(next: boolean) {
      paused = next;
      if (next) { cancelAnimationFrame(request); request = 0; } else schedule();
    },
    // Reduced motion changes scenes with a cut.
    setInstant(next: boolean) { instant = next; },
    flash(amount = 1) { if (!instant) flash = amount; },
    // Off unless somebody has asked for strobing and read what it can do. The flash guard steps aside with it.
    setStrobe(next: boolean) { strobing = next; guarded = !next; parts?.limit?.forget(); },
    // For measuring what the limiter does. Nothing on the page calls it.
    setLimit(next: boolean) { guarded = next; parts?.limit?.forget(); },
    held: () => parts?.limit?.held() ?? [0, 0],
    // Exact pixels for pictures and clips; null follows the page again.
    setSize(next: [number, number] | null) { fixed = next; measure(); if (paused) still(); },
    // One picture at a time, for the bench and for anything drawn slower or faster than it plays.
    step(now: number, dt: number) { if (measure()) render(now, dt); },
    onFrame(watch: (frame: Frame, now: number) => void) { watchers.add(watch); return () => { watchers.delete(watch); }; },
    get paused() { return paused; },
    get quality() { return STEPS[pace.step]; },
  };
}
