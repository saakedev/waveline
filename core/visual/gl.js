// Small WebGL2 helpers for the stage and its modes.
const FULLSCREEN = `#version 300 es
out vec2 uv;
void main() {
  vec2 corner = vec2(gl_VertexID == 1 ? 3. : -1., gl_VertexID == 2 ? 3. : -1.);
  uv = corner * .5 + .5;
  gl_Position = vec4(corner, 0., 1.);
}`;

function compile(gl, type, source) {
  const shader = gl.createShader(type);
  gl.shaderSource(shader, source.trim());
  gl.compileShader(shader);
  if (!gl.getShaderParameter(shader, gl.COMPILE_STATUS) && !gl.isContextLost()) {
    const log = gl.getShaderInfoLog(shader);
    const line = Number(/ERROR: \d+:(\d+)/.exec(log)?.[1] ?? 0);
    throw new Error(`Shader: ${log}\n${source.trim().split('\n').slice(Math.max(0, line - 2), line + 1).join('\n')}`);
  }
  return shader;
}

// `vert` can be left out for a full-screen pass, which gives the fragment shader `in vec2 uv`.
// `feedback` names the vertex outputs to write back into buffers, for things that move on the GPU.
export function program(gl, vert, frag, { feedback } = {}) {
  const made = gl.createProgram();
  const parts = [compile(gl, gl.VERTEX_SHADER, vert || FULLSCREEN), compile(gl, gl.FRAGMENT_SHADER, frag)];
  for (const part of parts) gl.attachShader(made, part);
  if (feedback) gl.transformFeedbackVaryings(made, feedback, gl.SEPARATE_ATTRIBS);
  gl.linkProgram(made);
  if (!gl.getProgramParameter(made, gl.LINK_STATUS) && !gl.isContextLost()) throw new Error(`Program: ${gl.getProgramInfoLog(made)}`);
  for (const part of parts) gl.deleteShader(part);
  return made;
}

// Uniform setters by name: `set.time(1.5)`, `set.size([w, h])`, `set.scene(texture, unit)`.
// A name the compiler dropped is ignored.
export function uniforms(gl, made) {
  const setters = {};
  const count = gl.getProgramParameter(made, gl.ACTIVE_UNIFORMS) ?? 0;
  for (let i = 0; i < count; i++) {
    const { name, type } = gl.getActiveUniform(made, i);
    const at = gl.getUniformLocation(made, name);
    setters[name.replace(/\[0\]$/, '')] = {
      [gl.FLOAT]: value => (value.length ? gl.uniform1fv(at, value) : gl.uniform1f(at, value)),
      [gl.INT]: value => gl.uniform1i(at, value),
      [gl.BOOL]: value => gl.uniform1i(at, value ? 1 : 0),
      [gl.FLOAT_VEC2]: value => gl.uniform2fv(at, value),
      [gl.FLOAT_VEC3]: value => gl.uniform3fv(at, value),
      [gl.FLOAT_VEC4]: value => gl.uniform4fv(at, value),
      [gl.FLOAT_MAT3]: value => gl.uniformMatrix3fv(at, false, value),
      [gl.FLOAT_MAT4]: value => gl.uniformMatrix4fv(at, false, value),
      [gl.SAMPLER_2D]: (texture, unit = 0) => {
        gl.activeTexture(gl.TEXTURE0 + unit);
        gl.bindTexture(gl.TEXTURE_2D, texture);
        gl.uniform1i(at, unit);
      },
    }[type];
  }
  return new Proxy(setters, { get: (all, name) => all[name] ?? (() => {}) });
}

// Draws the full-screen triangle. No buffers are needed, only an empty vertex array.
export function fullscreen(gl) {
  const empty = gl.createVertexArray();
  return () => {
    gl.bindVertexArray(empty);
    gl.drawArrays(gl.TRIANGLES, 0, 3);
  };
}

export function texture(gl, {
  width = 1, height = 1, internal = gl.RGBA8, format = gl.RGBA, type = gl.UNSIGNED_BYTE, data = null,
  filter = gl.LINEAR, wrap = gl.CLAMP_TO_EDGE,
} = {}) {
  const made = gl.createTexture();
  gl.bindTexture(gl.TEXTURE_2D, made);
  gl.texImage2D(gl.TEXTURE_2D, 0, internal, width, height, 0, format, type, data);
  for (const [name, value] of [
    [gl.TEXTURE_MIN_FILTER, filter], [gl.TEXTURE_MAG_FILTER, filter], [gl.TEXTURE_WRAP_S, wrap], [gl.TEXTURE_WRAP_T, wrap],
  ]) gl.texParameteri(gl.TEXTURE_2D, name, value);
  return made;
}

// A texture to draw into: { fbo, texture, width, height, dispose() }.
export function target(gl, width, height, options = {}) {
  const w = Math.max(1, Math.round(width));
  const h = Math.max(1, Math.round(height));
  const surface = texture(gl, { ...options, width: w, height: h });
  const fbo = gl.createFramebuffer();
  gl.bindFramebuffer(gl.FRAMEBUFFER, fbo);
  gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, surface, 0);
  gl.viewport(0, 0, w, h);
  gl.clearColor(0, 0, 0, 0);
  gl.clear(gl.COLOR_BUFFER_BIT);
  return {
    fbo, texture: surface, width: w, height: h,
    bind() {
      gl.bindFramebuffer(gl.FRAMEBUFFER, fbo);
      gl.viewport(0, 0, w, h);
    },
    dispose() {
      gl.deleteFramebuffer(fbo);
      gl.deleteTexture(surface);
    },
  };
}

// Two targets that take turns, for simulations: read from `read`, draw into `write`, then `swap()`.
export function pair(gl, width, height, options) {
  let read = target(gl, width, height, options);
  let write = target(gl, width, height, options);
  return {
    get read() { return read; },
    get write() { return write; },
    swap() { [read, write] = [write, read]; },
    dispose() {
      read.dispose();
      write.dispose();
    },
  };
}

// Options for a texture that holds values outside 0..1, or null where the device cannot draw into one.
export function halfFloat(gl) {
  if (!gl.getExtension('EXT_color_buffer_float') && !gl.getExtension('EXT_color_buffer_half_float')) return null;
  return { internal: gl.RGBA16F, format: gl.RGBA, type: gl.HALF_FLOAT, filter: gl.LINEAR };
}

// A one-row texture that carries numbers (a spectrum or a wave) into a shader.
export function dataRow(gl, size) {
  const made = texture(gl, { width: size, internal: gl.R32F, format: gl.RED, type: gl.FLOAT, filter: gl.NEAREST });
  return {
    texture: made,
    size,
    update(values) {
      gl.bindTexture(gl.TEXTURE_2D, made);
      gl.texSubImage2D(gl.TEXTURE_2D, 0, 0, 0, size, 1, gl.RED, gl.FLOAT, values);
    },
    dispose() { gl.deleteTexture(made); },
  };
}

// Shared GLSL that runs in vertex shaders too: hashes, noise and turning.
export const NOISE = `
float hash(vec2 p) { p = fract(p * vec2(123.34, 456.21)); p += dot(p, p + 45.32); return fract(p.x * p.y); }
vec2 hash2(vec2 p) { return fract(sin(vec2(dot(p, vec2(127.1, 311.7)), dot(p, vec2(269.5, 183.3)))) * 43758.5453); }
float noise(vec2 p) {
  vec2 i = floor(p), f = fract(p);
  f = f * f * (3. - 2. * f);
  return mix(mix(hash(i), hash(i + vec2(1, 0)), f.x), mix(hash(i + vec2(0, 1)), hash(i + vec2(1, 1)), f.x), f.y);
}
float fbm(vec2 p) {
  float sum = 0., size = .5;
  for (int i = 0; i < 5; i++) { sum += size * noise(p); p = mat2(1.6, 1.2, -1.2, 1.6) * p; size *= .5; }
  return sum;
}
mat2 turn(float a) { float c = cos(a), s = sin(a); return mat2(c, s, -s, c); }
`;

// The same with the print tools for fragment shaders: ordered dots and Bayer dither.
export const GLSL = `${NOISE}
// Coverage of a halftone dot: 1 inside, 0 outside. p in cells, value 0..1.
float dotScreen(vec2 p, float value) {
  vec2 cell = fract(p) - .5;
  float radius = sqrt(clamp(value, 0., 1.)) * .72;
  float edge = fwidth(length(cell)) * .75 + 1e-4;
  return smoothstep(radius + edge, radius - edge, length(cell)) * step(.004, value);
}
float bayer(vec2 p) {
  ivec2 i = ivec2(mod(p, 8.));
  int x = i.x ^ i.y, y = i.y;
  int v = ((x & 1) << 5) | ((y & 1) << 4) | ((x & 2) << 2) | ((y & 2) << 1) | ((x & 4) >> 1) | ((y & 4) >> 2);
  return (float(v) + .5) / 64.;
}
`;

// Reads a dataRow with smooth steps between values, x from 0 to 1.
export const READ_ROW = `
float readRow(sampler2D row, float x) {
  float n = float(textureSize(row, 0).x);
  float at = clamp(x, 0., 1.) * (n - 1.);
  float low = floor(at);
  return mix(texelFetch(row, ivec2(int(low), 0), 0).r, texelFetch(row, ivec2(int(min(low + 1., n - 1.)), 0), 0).r, at - low);
}
`;
