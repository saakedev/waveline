// The last pass over every picture. It follows the finished picture the way WCAG 2.3.1 counts flashes and stops a
// stretch of it from brightening again once it has done so three times in little more than a second. Movement passes
// untouched. It works on what is about to be shown, so it does not matter which scene, skin or change made the flash,
// and the second screen and the clips are copies of this same canvas.
// This lowers the risk of a seizure. It does not remove it.

// The picture is watched as a grid; stretches are a third of it wide and high, and overlap.
const [W, H, VIEWS] = [112, 63, 9];
const [WIDE, HIGH] = [37, 21];
// Ages are kept as a part of two seconds, so they fit in any kind of texture.
const SPAN = '2.';

const VERT = `#version 300 es
out vec2 uv;
void main() { uv = vec2(gl_VertexID & 1, gl_VertexID >> 1) * 2.; gl_Position = vec4(uv * 2. - 1., 0., 1.); }`;
const HEAD = `#version 300 es
precision highp float; precision highp int;
const float UP = 1., DOWN = .5;
bool is(float way, float which) { return abs(way - which) < .1; }
vec3 linear(vec3 c) { return mix(c / 12.92, pow((c + .055) / 1.055, vec3(2.4)), step(.04045, c)); }
const vec2 STEP = vec2(${W - WIDE}., ${H - HIGH}.) / ${VIEWS - 1}.;
`;

const CELLS = `${HEAD}
uniform sampler2D picture, bright, red, marks, brights, reds; uniform float dt; uniform bool first;
layout(location = 0) out vec4 bright_; layout(location = 1) out vec4 red_; layout(location = 2) out vec4 marks_;
bool spent(vec4 view) {
  // x, y and z are how long ago it brightened, w how long ago it darkened. Three times is enough, but the
  // third may finish, unless they came so fast that the next one would slip in with it.
  return view.z * ${SPAN} < 1.25 && !(view.x < view.w && view.x * ${SPAN} < .1 && (view.y - view.x) * ${SPAN} > .12);
}
void follow(float now, float by, inout vec4 cell, inout vec2 since) {
  if (!is(cell.z, UP) && now - cell.x >= by && cell.x < .8) { cell = vec4(now, now, UP, cell.w); since.x = 0.; }
  else if (!is(cell.z, DOWN) && cell.y - now >= by && now < .8) { cell = vec4(now, now, DOWN, cell.w); since.y = 0.; }
  else { cell.x = min(cell.x, now); cell.y = max(cell.y, now); }
}
void main() {
  ivec2 at = ivec2(gl_FragCoord.xy);
  vec3 c = vec3(0.);
  for (int y = 0; y < 6; y++) for (int x = 0; x < 6; x++)
    c += linear(textureLod(picture, (vec2(at) + (vec2(x, y) + .5) / 6.) / vec2(${W}., ${H}.), 0.).rgb);
  c /= 36.;
  float now = dot(c, vec3(.2126, .7152, .0722));
  // Only pure red counts. It counts gradually, or grains that hover around that line would look like flashes.
  float hot = max(0., c.r - c.g - c.b) * smoothstep(.7, .8, c.r / max(c.r + c.g + c.b, 1e-4));
  if (first) { bright_ = vec4(now, now, 0., 1.); red_ = vec4(hot, hot, 0., 0.); marks_ = vec4(1.); return; }
  bright_ = texelFetch(bright, at, 0); red_ = texelFetch(red, at, 0);
  marks_ = min(texelFetch(marks, at, 0) + dt / ${SPAN}, vec4(1.));
  // Every stretch this spot lies in has a say. When many are held they are held as one: let go one by one, they would
  // flicker between them. Red is always held everywhere at once, so that no edge shows.
  float hold = 0.;
  vec2 many = vec2(0.);
  for (int y = 0; y < ${VIEWS}; y++) for (int x = 0; x < ${VIEWS}; x++) {
    vec2 low = vec2(x, y) * STEP - 1.;
    bvec2 over = bvec2(spent(texelFetch(brights, ivec2(x, y), 0)), texelFetch(reds, ivec2(x, y), 0).z * ${SPAN} < 1.25);
    many += vec2(over);
    // Inside a stretch it holds fully. Around it, it fades away, or its edge would show as a box.
    vec2 beyond = max(max(low - vec2(at), vec2(at) - low - vec2(${WIDE + 1}., ${HIGH + 1}.)), 0.);
    if (over.x) hold = max(hold, 1. - smoothstep(0., 12., length(beyond)));
  }
  if (many.x > ${(VIEWS * VIEWS * .3).toFixed(1)}) hold = 1.;
  float gain = 1.;
  if (hold > 0. && !is(bright_.z, UP)) gain = mix(1., min(1., (bright_.x + .02) / max(now, 1e-4)), hold);
  // Let go softly, not with a jump.
  gain = clamp(min(gain, bright_.w + dt * 6.), 0., 1.);
  follow(now * gain, .08, bright_, marks_.xy);
  // Red is not darkened, only kept from being pure, for only pure red counts.
  float mute = clamp(many.y > .5 ? red_.w + dt * 10. : red_.w - dt * 3., 0., 1.);
  // What counts is the red as it came, or letting go of it would look like the next flash.
  follow(hot * gain, .055, red_, marks_.zw);
  bright_.w = gain; red_.w = mute;
}`;

const VIEW = `${HEAD}
uniform sampler2D marks, brights, reds; uniform float dt; uniform bool first;
layout(location = 0) out vec4 bright_; layout(location = 1) out vec4 red_;
void count(vec2 soon, vec2 near, inout vec4 view) {
  // A quarter at the very same moment always counts, even when as much goes dark: that is a pattern turning over.
  // Over a sixth of a second, half the time of the slowest flash that is too fast, it counts when most of it goes one way.
  // Fast movement in many directions hovers around those lines, so it counts sooner than the rule asks.
  bool up = soon.x >= .17 || (near.x >= .17 && near.x > near.y * 1.3), down = soon.y >= .17 || (near.y >= .17 && near.y > near.x * 1.3);
  bool bright = view.x < view.w, dim = view.w < view.x;
  // When a pattern turns over, half of it brightens every time. It ends neither bright nor dark, so whatever comes next
  // counts: taken for bright, it would let one flash too many through.
  bool turned = soon.x >= .17 && soon.y >= .17;
  if (turned) view = vec4(0., view.xy, 0.);
  else if (up && !bright) view = vec4(0., view.xy, view.w);
  else if (down && !dim) view.w = 0.;
}
void main() {
  ivec2 at = ivec2(gl_FragCoord.xy), corner = ivec2(round(vec2(at) * STEP));
  if (first) { bright_ = red_ = vec4(1.); return; }
  bright_ = min(texelFetch(brights, at, 0) + dt / ${SPAN}, vec4(1.)); red_ = min(texelFetch(reds, at, 0) + dt / ${SPAN}, vec4(1.));
  // What was part of the last change is not part of the next one.
  float slack = .002;
  vec4 since = vec4(vec2(min(bright_.x, bright_.w)), vec2(min(red_.x, red_.w))) - slack;
  vec4 soon = vec4(0.), near = vec4(0.);
  float moment = max(.045, dt * 1.5) / ${SPAN}, sixth = max(.14, dt * 1.5) / ${SPAN};
  for (int y = 0; y < ${HIGH}; y++) for (int x = 0; x < ${WIDE}; x++) {
    vec4 age = texelFetch(marks, corner + ivec2(x, y), 0);
    soon += vec4(lessThan(age, min(since, vec4(moment))));
    near += vec4(lessThan(age, min(since, vec4(sixth))));
  }
  soon /= ${(WIDE * HIGH).toFixed(1)}; near /= ${(WIDE * HIGH).toFixed(1)};
  count(soon.xy, near.xy, bright_);
  count(soon.zw, near.zw, red_);
}`;

const SHOW = `${HEAD}
in vec2 uv; out vec4 color; uniform sampler2D picture, bright, red;
void main() {
  color = vec4(texelFetch(picture, ivec2(gl_FragCoord.xy), 0).rgb, 1.);
  float gain = 0., mute = 0., all_ = 0., tight = 0.;
  for (int y = -2; y <= 2; y++) for (int x = -2; x <= 2; x++) {
    float part = float((3 - abs(x)) * (3 - abs(y)));
    vec2 cell = vec2(x, y) / vec2(${W}., ${H}.), at = uv + cell * 1.3;
    gain += texture(bright, at).w * part; mute += texture(red, at).w * part; all_ += part;
    tight += texture(bright, uv + cell * .5).w * part;
  }
  // A soft edge, but never one that lets more through than a sharp one would.
  gain = min(gain, tight) / all_; mute /= all_;
  if (gain < .999 || mute > .001) {
    vec3 c = linear(color.rgb);
    // What was burnt out to white would turn grey when it is darkened. It takes the colour of what is around it
    // instead, at the very same brightness.
    float held_ = 1. - gain, was = dot(c, vec3(.2126, .7152, .0722));
    if (held_ > .02) {
      vec3 around = vec3(0.);
      for (int i = 0; i < 12; i++) {
        float a = float(i) * 2.4, r = .5 + float(i) * .22;
        vec3 one = linear(textureLod(picture, uv + vec2(cos(a), sin(a)) * r / vec2(${W}., ${H}.), 0.).rgb);
        around += one * (.02 + max(one.r, max(one.g, one.b)) - min(one.r, min(one.g, one.b)));
      }
      float top = max(around.r, max(around.g, around.b));
      if (top > 1e-5 && was > 1e-5) {
        around = pow(around / top, vec3(1.3)) + .004;
        around *= was / dot(around, vec3(.2126, .7152, .0722));
        // Never purer red than the picture itself.
        float pure = around.r / (around.r + around.g + around.b), own = c.r / max(c.r + c.g + c.b, 1e-5);
        c = mix(c, around, min(1., held_ * 1.4) * (1. - smoothstep(.66, .74, pure) * step(own, .74)));
      }
    }
    c *= gain;
    // Red that is held leans the way it leaned already, to orange or to rose, until it is just short of pure, and stays
    // as bright as it was.
    float before = dot(c, vec3(.2126, .7152, .0722)), more = max(0., c.r / .75 - (c.r + c.g + c.b)) * mute;
    float orange = clamp(.42 + (c.g - c.b) / max(c.r * .16, 1e-5), .15, .85);
    c += more * vec3(0., orange, 1. - orange);
    c *= before / max(dot(c, vec3(.2126, .7152, .0722)), 1e-5);
    color.rgb = mix(12.92 * c, 1.055 * pow(max(c, 0.), vec3(1. / 2.4)) - .055, step(.0031308, c));
  }
}`;

interface Set { fbo: WebGLFramebuffer; textures: WebGLTexture[]; width: number; height: number }

export function createLimit(gl: WebGL2RenderingContext, float: boolean) {
  const compile = (frag: string) => {
    const made = gl.createProgram()!;
    for (const [type, code] of [[gl.VERTEX_SHADER, VERT], [gl.FRAGMENT_SHADER, frag]] as const) {
      const shader = gl.createShader(type)!;
      gl.shaderSource(shader, code);
      gl.compileShader(shader);
      gl.attachShader(made, shader);
      gl.deleteShader(shader);
    }
    gl.linkProgram(made);
    if (!gl.getProgramParameter(made, gl.LINK_STATUS) && !gl.isContextLost()) throw new Error(`Limit: ${gl.getProgramInfoLog(made)} ${gl.getAttachedShaders(made)!.map(shader => gl.getShaderInfoLog(shader)).join(' ')}`);
    const at = new Map<string, WebGLUniformLocation | null>();
    return { made, at: (name: string) => { if (!at.has(name)) at.set(name, gl.getUniformLocation(made, name)); return at.get(name)!; } };
  };
  const target = (width: number, height: number, count: number): Set => {
    const fbo = gl.createFramebuffer()!;
    gl.bindFramebuffer(gl.FRAMEBUFFER, fbo);
    const textures = Array.from({ length: count }, (_, i) => {
      const texture = gl.createTexture()!;
      gl.activeTexture(gl.TEXTURE0);
      gl.bindTexture(gl.TEXTURE_2D, texture);
      gl.texStorage2D(gl.TEXTURE_2D, 1, float ? gl.RGBA16F : gl.RGBA8, width, height);
      for (const [name, value] of [[gl.TEXTURE_MIN_FILTER, gl.LINEAR], [gl.TEXTURE_MAG_FILTER, gl.LINEAR], [gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE], [gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE]]) gl.texParameteri(gl.TEXTURE_2D, name, value);
      gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0 + i, gl.TEXTURE_2D, texture, 0);
      return texture;
    });
    gl.drawBuffers(textures.map((_, i) => gl.COLOR_ATTACHMENT0 + i));
    return { fbo, textures, width, height };
  };
  const cells = [target(W, H, 3), target(W, H, 3)], views = [target(VIEWS, VIEWS, 2), target(VIEWS, VIEWS, 2)];
  const programs = { cells: compile(CELLS), view: compile(VIEW), show: compile(SHOW) };
  const empty = gl.createVertexArray();
  let turn = 0, first = true, last = 0;

  const run = ({ made, at }: typeof programs.cells, to: Set | null, inputs: Record<string, WebGLTexture>, dt: number) => {
    gl.useProgram(made);
    if (to) { gl.bindFramebuffer(gl.FRAMEBUFFER, to.fbo); gl.viewport(0, 0, to.width, to.height); }
    Object.entries(inputs).forEach(([name, texture], i) => {
      gl.activeTexture(gl.TEXTURE0 + i);
      gl.bindTexture(gl.TEXTURE_2D, texture);
      gl.uniform1i(at(name), i);
    });
    gl.uniform1f(at('dt'), dt);
    gl.uniform1i(at('first'), first ? 1 : 0);
    gl.bindVertexArray(empty);
    gl.drawArrays(gl.TRIANGLES, 0, 3);
  };
  return {
    // Shows the picture. `screen` points drawing at where it is shown; now is in milliseconds.
    show(picture: WebGLTexture, now: number, screen: () => void) {
      const dt = first ? 0 : Math.min(2, Math.max(0, now - last) / 1000);
      last = now;
      const [was, next, wasView, nextView] = [cells[turn], cells[1 - turn], views[turn], views[1 - turn]];
      gl.disable(gl.BLEND);
      run(programs.cells, next, { picture, bright: was.textures[0], red: was.textures[1], marks: was.textures[2], brights: wasView.textures[0], reds: wasView.textures[1] }, dt);
      run(programs.view, nextView, { marks: next.textures[2], brights: wasView.textures[0], reds: wasView.textures[1] }, dt);
      turn = 1 - turn;
      first = false;
      screen();
      run(programs.show, null, { picture, bright: next.textures[0], red: next.textures[1] }, dt);
    },
    forget() { first = true; },
    // For tools: how much of the picture is being held back right now, in brightness and in red, 0 to 1.
    held(): [number, number] {
      const share = (index: number, over: (value: number) => boolean) => {
        const values = new Float32Array(W * H * 4);
        gl.bindFramebuffer(gl.READ_FRAMEBUFFER, cells[turn].fbo);
        gl.readBuffer(gl.COLOR_ATTACHMENT0 + index);
        gl.readPixels(0, 0, W, H, gl.RGBA, gl.FLOAT, values);
        gl.bindFramebuffer(gl.READ_FRAMEBUFFER, null);
        let sum = 0;
        for (let i = 3; i < values.length; i += 4) if (over(values[i])) sum++;
        return sum / (W * H);
      };
      return float ? [share(0, gain => gain < .7), share(1, mute => mute > .3)] : [0, 0];
    },
  };
}
