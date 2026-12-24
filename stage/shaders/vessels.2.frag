#version 300 es
precision highp float;

//: common

uniform sampler2D heartTex;
uniform float blackout, beatV;
uniform highp int mode;

in float vSide;
in float vBlur;
in float vDist;
in float vBand;
in float vT;
in float vGen;
in float vSeed;
in float vDepth;
in float vKeep;
in float vAlpha;
in float vEdge;
out vec4 color;

void main() {
  if (blackout > 0.99) discard;

  ivec2 px = ivec2(gl_FragCoord.xy);
  float sceneD = texelFetch(heartTex, px, 0).a;
  if (vDepth > sceneD + 0.05) discard;
  float behind = 1.0 - smoothstep(-0.03, 0.05, vDepth - sceneD); // it sinks into the muscle

  float x = abs(vSide);
  float nz = sqrt(max(0.0, 1.0 - x * x));
  float edge = smoothstep(1.0, 0.62 - vBlur * 0.35, x);
  if (edge <= 0.002) discard;

  // Travelling blood light: each vessel is a pitch, age grows along it!
  float age = clamp(vDist * 0.92 + x * 0.04, 0.0, 3.85);
  vec2 h = heard(vBand, age);
  float played = clamp(h.y * 1.35, 0.0, 1.65);
  float pulseWave = played * played * 0.85 + h.x * h.x * 0.12;

  float flow = 0.72 + 0.28 * sin(vDist * 26.0 - travel * 5.2 + vSeed * 21.0);

  float tipFade = mode == 1 ? smoothstep(0.0, 0.08, vT) * smoothstep(1.0, 0.90, vT)
                : mode == 2 ? 1.0
                : smoothstep(1.0, 0.32, vT) * (vGen < 0.5 ? smoothstep(0.0, 0.14, vT) : smoothstep(0.0, 0.03, vT));
  float farFade = smoothstep(mode == 2 ? 8.2 : 5.8, 1.6, vDepth);

  float isTendon = (mode == 1 && vGen < 0.5) ? 1.0 : 0.0;
  vec3 skinCol = isTendon > 0.5
    ? mix(hue(0.06), vec3(0.84, 0.76, 0.72), 0.42) * (0.05 + 0.12 * nz)
    : mix(hue(0.02), hue(0.90), 0.22) * (0.025 + 0.075 * nz);

  float spec = pow(max(0.0, 1.0 - abs(vSide - 0.36) * 3.2), 10.0) * (1.0 - vBlur * 0.72);
  float rim = pow(1.0 - nz, 3.2) * (0.06 + 0.12 * isTendon);

  float bloodMask = exp(-x * x * mix(4.8, 2.2, vBlur));
  vec3 bloodCol = hue(clamp(vBand + played * 0.05, 0.0, 1.0));
  vec3 lit = skinCol
           + mix(hue(0.44), vec3(1.0), 0.55) * spec * (0.34 + 0.28 * isTendon + vEdge * 0.22)
           + hue(0.88) * rim * (0.18 + 0.18 * isTendon) * (0.28 + 0.22 * level) * (1.0 - vEdge * 0.45)
           + bloodCol * bloodMask * (0.022 + pulseWave * 0.85 * flow) * (isTendon > 0.5 ? 0.14 : (vEdge > 0.5 ? 0.52 : 0.74));

  float alpha = behind * edge * vKeep * vAlpha * tipFade * farFade * (isTendon > 0.5 ? 0.88 : 0.88) * (1.0 - blackout);
  color = vec4(lit * alpha * (1.0 - blackout), alpha);
}
