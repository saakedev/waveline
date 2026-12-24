#version 300 es
precision highp float;

//: common

uniform float uBreath, uDropBurst, uTight;

in vec2 vUv;
in vec3 vNormal;
in vec3 vWorld;
in float vFade;
in float vFocusZ;
out vec4 color;

void main() {
  if (vFade < 0.004) discard;
  float u = vUv.x;
  float phi = vUv.y * 6.283185;
  vec3 N = normalize(vNormal);
  vec3 V = normalize(vec3(0., 0., 2.95) - vWorld);
  float ndv = abs(dot(N, V));
  float fresnel = pow(clamp(1. - ndv, 0., 1.), 2.4);

  // Pure black central pupil/throat void staring straight out of the flower!
  float pupilVoid = smoothstep(0.20, 0.38, u);
  float irisFibres = pow(max(0., cos(phi * 20. + sin(u * 14. + time * 0.6) * 0.85)), 12.) * smoothstep(0.22, 0.58, u) * smoothstep(1., 0.62, u);
  float lipRing = exp(-pow((u - 0.54) / 0.13, 2.));
  vec2 hLow = heard(0.08 + u * 0.14, 0.1);
  vec3 L = normalize(vec3(0.35 * sin(time * 0.37), 0.55, 0.78));
  float spec = pow(max(0., dot(reflect(-L, N), V)), 26.) * (0.4 + 0.65 * lipRing);

  float lum = (0.008 + irisFibres * 0.12 + lipRing * (0.055 + hLow.y * 0.22 + uBreath * 0.10) + fresnel * 0.18 + spec * 0.52);
  lum *= (1. + uTight * 0.55 + uDropBurst * 0.35);
  lum *= pupilVoid * smoothstep(1., 0.80, u) * vFade;

  vec3 col = hue(clamp(0.02 + u * 0.22 + spec * 0.28 + hLow.y * 0.14, 0., 1.));
  color = vec4(col * (lum * 1.5 + lum * lum * 5.), 1.);
}
