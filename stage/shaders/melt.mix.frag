#version 300 es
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
}
