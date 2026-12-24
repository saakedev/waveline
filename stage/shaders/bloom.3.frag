#version 300 es
precision highp float;
in vec3 vTone;
in float vSoft;
flat in vec4 vEye;
uniform float time, uBreath;
out vec4 color;
void main() {
  if (vEye.x > 0.) {
    vec2 q = (gl_PointCoord - .5) * vec2(2., -2.) * 1.15;
    float soft = .05 + vEye.w * .6;
    // The lids: two arcs meeting in a point at each corner.
    float lid = (1. - q.x * q.x) * .62 * vEye.y;
    q.y += (1. - q.x * q.x) * .3 * (1. - vEye.y);
    float inside = smoothstep(-soft, soft, lid - abs(q.y)) * step(abs(q.x), 1.);
    float rim = exp(-abs(abs(q.y) - lid) / (soft * .9)) * smoothstep(1.02, .8, abs(q.x));
    // They all look the same way, and all look away at once.
    float turnAt = floor(time * .7), go = smoothstep(0., .12, fract(time * .7));
    vec2 was = sin((turnAt - 1.) * vec2(2.4, 5.1)), now = sin(turnAt * vec2(2.4, 5.1));
    vec2 p = q - mix(was, now, go) * vec2(.3, .12);
    float r = length(p), a = atan(p.y, p.x);
    // Fibres of uneven length and strength, no two eyes alike, running in to a slit that widens with the bass.
    float w = a + .35 * sin(a * 3. + vEye.z * 50.) + .12 * sin(r * 22. + vEye.z * 31.);
    float fib = .5 + .5 * sin(w * 23. + vEye.z * 90.) * (.55 + .45 * sin(w * 9. + vEye.z * 17.));
    fib = mix(fib, .5 + .5 * sin(w * 41. - r * 9.), .35);
    float wide = 4.6 - 2.6 * clamp(uBreath, 0., 1.) - vEye.z;
    float slit = smoothstep(.0, soft * 1.2, length(p * vec2(max(wide, 1.3), 1.)) - .42);
    float iris = smoothstep(.52 + soft, .52 - soft, r) * (.1 + .9 * fib * fib) * mix(1.5, .35, smoothstep(.12, .52, r))
      + exp(-abs(r - .5) / .035) * .35;
    float shade = smoothstep(-.02, .5, lid - q.y) * .8 + .2;
    float wet = smoothstep(.1 + soft * .5, .02, length(q - vec2(-.17, .2))) * 1.6;
    float it = inside * ((iris * slit * 2.6 + .035) * shade + wet) + rim * .8;
    color = vec4(vTone * it, inside * smoothstep(0., .3, vEye.y) * (1. - vEye.w * .8));
    return;
  }
  float d = length(gl_PointCoord - .5) * 2.;
  float shape = mix(exp(-d * d * 3.5), smoothstep(1., 0.78, d) * 0.66, clamp(vSoft / 6., 0., 1.));
  color = vec4(vTone * shape * 2.2, 0.);
}
