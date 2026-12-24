#version 300 es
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
}
