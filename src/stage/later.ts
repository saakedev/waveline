// A full-screen program the graphics driver works on beside the running stage. Until it is ready, whoever wanted it
// goes without: a stalled picture is worse than a missing effect.
import { uniforms, type Setters } from '@core/visual/gl.js';

const WHOLE = `#version 300 es
out vec2 uv;
void main() { vec2 c = vec2(gl_VertexID == 1 ? 3. : -1., gl_VertexID == 2 ? 3. : -1.); uv = c * .5 + .5; gl_Position = vec4(c, 0., 1.); }`;

export interface Later { warm(): void; ready(): boolean; use(): Setters; made: WebGLProgram | null }
export function later(gl: WebGL2RenderingContext, frag: string): Later {
  const beside = gl.getExtension('KHR_parallel_shader_compile');
  let set: Setters | null = null;
  let done = false;
  const it: Later = {
    made: null,
    warm() {
      if (it.made) return;
      const made = it.made = gl.createProgram()!;
      for (const [type, source] of [[gl.VERTEX_SHADER, WHOLE], [gl.FRAGMENT_SHADER, frag]] as const) {
        const shader = gl.createShader(type)!;
        gl.shaderSource(shader, source.trim());
        gl.compileShader(shader);
        gl.attachShader(made, shader);
        gl.deleteShader(shader);
      }
      gl.linkProgram(made);
    },
    ready() {
      if (!it.made || gl.isContextLost()) return false;
      return done ||= !beside || Boolean(gl.getProgramParameter(it.made, beside.COMPLETION_STATUS_KHR));
    },
    use() {
      it.warm();
      if (!set) {
        if (!gl.getProgramParameter(it.made!, gl.LINK_STATUS) && !gl.isContextLost()) {
          throw new Error(`Effect: ${gl.getProgramInfoLog(it.made!)} ${gl.getAttachedShaders(it.made!)?.map(shader => gl.getShaderInfoLog(shader)).join(' ')}`);
        }
        set = uniforms(gl, it.made!) as Setters;
      }
      gl.useProgram(it.made);
      return set;
    },
  };
  return it;
}
