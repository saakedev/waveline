#version 300 es
precision highp float;

//: common

layout(location = 0) in vec3 aPos;
layout(location = 1) in vec3 aPrev;
layout(location = 2) in vec3 aNext;
layout(location = 3) in vec4 aMeta; // side, radius, dist, band
layout(location = 4) in vec4 aInfo; // tAlong, mode, gen, seed

uniform vec3 camPos, camTarget;
uniform float camFov, beatV, flutter, heartScale, edgeGrip;
uniform highp int mode;

out float vSide;
out float vBlur;
out float vDist;
out float vBand;
out float vT;
out float vGen;
out float vSeed;
out float vDepth;
out float vKeep;
out float vAlpha;
out float vEdge;

vec3 deformPt(vec3 p, float dist, float m, float seed) {
  if (m > 2.5) {
    float sq = 1.0 - beatV * 0.08;
    p.xy *= sq;
    p.xy = turn(beatV * 0.04 * (seed - 0.5)) * p.xy;
    p.x += sin(travel * 0.25 + p.y * 2.2 + seed * 11.0) * 0.03;
    return p;
  }
  if (m > 0.5 && m < 1.5) {
    float tighten = 1.0 - beatV * 0.06;
    p.xy *= tighten;
    p.x += flutter * sin(time * 42.0 + seed * 29.0 + p.z * 14.0) * 0.012;
    return p;
  }
  if (m > 1.5 && m < 2.5) {
    p.x += sin(travel * 0.22 + p.y * 1.4 + seed * 9.0) * 0.04;
    p.z += cos(travel * 0.19 + p.x * 1.2 + seed * 7.0) * 0.03;
    return p;
  }
  float nearHeart = exp(-dist * dist * 1.9);
  p *= mix(1.0, heartScale, nearHeart);
  p.xz = turn(beatV * nearHeart * 0.12 * smoothstep(0.6, -0.4, p.y)) * p.xz;
  float sway = (0.018 + 0.055 * dist) * (1.0 - tension * 0.45);
  p.x += sin(travel * 0.26 + p.y * 1.5 + seed * 8.0) * sway;
  p.y += cos(travel * 0.21 + p.x * 1.4 + seed * 5.0) * sway * 0.65;
  return p;
}

void main() {
  float m = aInfo.y;
  bool visible = (mode == 0 && m < 0.5)
              || (mode == 1 && m > 0.5 && m < 1.5)
              || (mode == 2 && m > 1.5 && m < 2.5)
              || (mode == 3 && (m < 0.5 || m > 2.5));
  if (!visible) { gl_Position = vec4(2.0, 2.0, 0.0, 1.0); return; }

  float side = aMeta.x;
  float baseR = aMeta.y;
  float dist = aMeta.z;
  float band = aMeta.w;
  float tAlong = aInfo.x;
  float gen = aInfo.z;
  float seed = aInfo.w;

  float age = clamp(dist * 0.92, 0.0, 3.8);
  vec2 h = heard(band, age);
  float bulge = 1.0 + h.y * 0.55 + beatV * exp(-dist * 1.4) * 0.22;

  vec3 w0 = deformPt(aPos, dist, m, seed);
  vec3 wP = deformPt(aPrev, dist, m, seed);
  vec3 wN = deformPt(aNext, dist, m, seed);

  vec3 fwd = normalize(camTarget - camPos);
  vec3 wUp = abs(fwd.y) > 0.95 ? vec3(0.0, 0.0, 1.0) : vec3(0.0, 1.0, 0.0);
  vec3 right = normalize(cross(fwd, wUp));
  vec3 up = cross(right, fwd);

  vec3 r0 = w0 - camPos, rP = wP - camPos, rN = wN - camPos;
  vec3 v0 = vec3(dot(r0, right), dot(r0, up), dot(r0, fwd));
  vec3 vP = vec3(dot(rP, right), dot(rP, up), dot(rP, fwd));
  vec3 vN = vec3(dot(rN, right), dot(rN, up), dot(rN, fwd));

  if (v0.z < 0.16) { gl_Position = vec4(2.0, 2.0, 0.0, 1.0); return; }
  float z = v0.z;
  vec2 aspect = vec2(size.x / size.y, 1.0);
  float tallScale = size.x < size.y ? 1.12 : 1.0;
  vec2 restOff = vec2(rest * 0.16, rest * 0.12);

  vec2 s0 = v0.xy * camFov / (z * tallScale) + restOff;
  vec2 sP = vP.xy * camFov / (max(0.16, vP.z) * tallScale) + restOff;
  vec2 sN = vN.xy * camFov / (max(0.16, vN.z) * tallScale) + restOff;
  vec2 tan2 = normalize(sN - sP + vec2(1e-5));
  vec2 nrm2 = vec2(-tan2.y, tan2.x);

  float focus = mode == 2 ? 3.5 : mode == 1 ? 1.65 : mode == 3 ? 2.10 : 2.45;
  float coc = abs(z - focus) * 0.42;
  float blur = clamp(coc / (0.28 + 0.06 * z), 0.0, 1.0);

  float minR = max(unit, 0.6) * 0.0028;
  float coreR = max(minR, baseR * bulge * camFov / (z * tallScale) * (m > 2.5 ? 1.15 : 1.0));
  float padBlur = min(m > 2.5 ? 0.030 : 0.048, coc * (m > 2.5 ? 0.013 : 0.020));
  float drawR = coreR + padBlur;

  vec2 p = s0 + nrm2 * side * drawR;
  gl_Position = vec4(p.x / aspect.x, p.y, 0.0, 1.0);

  vSide = side;
  vBlur = blur;
  vDist = dist;
  vBand = band;
  vT = tAlong;
  vGen = gen;
  vSeed = seed;
  vDepth = z;
  vKeep = clamp(coreR / max(drawR, 1e-6), 0.16, 1.0);
  vAlpha = smoothstep(0.16, 0.48, z);
  vEdge = m > 2.5 ? 1.0 : 0.0;
}
