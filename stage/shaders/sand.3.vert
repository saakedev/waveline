#version 300 es
precision highp float;

//: common

uniform sampler2D posTex, velTex;
uniform vec3 camPos, camFwd, camRight, camUp;
uniform float fovScale, focusDist, focusWidth, plateShape, mixAB, overtone, twist, kickGlow, kickFlexAmt, modeParity;
uniform vec2 modeA, modeB;
out vec3 tone;
out float soft;

const float PI = 3.14159265;

// Signed distance to the plate edge (negative inside, 0 at rim).
// shape: 0 square, 1 circular disc, 2 tilted square skim, 3 hexagon, 4 concave dish.
float plateSdf(vec2 p, float shape) {
  vec2 q = abs(p);
  // Real machined metal plates have subtly rounded corners so edges catch crisp soft bevels.
  vec2 rc = q - vec2(0.92);
  float sq = length(max(rc, 0.0)) + min(max(rc.x, rc.y), 0.0) - 0.08;
  float disc = length(p) - 1.02;
  // Regular hexagon with softly chamfered vertices
  vec2 h = abs(p);
  float hx = max(h.x * 0.8660254 + h.y * 0.5, h.y) - 0.96;
  if (shape < 0.5) return sq;
  if (shape < 1.5) return disc;
  if (shape < 2.5) return sq;
  if (shape < 3.5) return hx;
  return disc;
}

float plateHeight(vec2 p, float shape) {
  if (shape > 3.5) {
    float r2 = dot(p, p);
    return 0.24 * r2;
  }
  return 0.0;
}

// Physical elastic dome flex when a kick strikes the center driver from below.
float kickFlex(vec2 p, float flex) {
  float r2 = dot(p, p);
  return flex * (1.0 - 0.55 * clamp(r2, 0.0, 1.4));
}

// Square Chladni eigenmodes on [-1, 1]^2.
// Smoothly alternates symmetric (+) and antisymmetric (-) modes via parity so figures break free of the trivial diagonal.
float sqMode(vec2 p, float n, float m, float parity) {
  vec2 u = p * 0.5 + 0.5;
  float a = cos(n * PI * u.x) * cos(m * PI * u.y);
  float b = cos(m * PI * u.x) * cos(n * PI * u.y);
  return 0.52 * (a + parity * b);
}

// Circular disc Bessel-like mode with radial nodes m and azimuthal petals n
float discMode(vec2 p, float n, float m, float twist) {
  float r = length(p);
  float a = atan(p.y, p.x) + twist;
  float rad = sin(m * PI * r * 0.96 + 0.25);
  float env = mix(1.0, smoothstep(0.05, 0.28 + 0.04 * min(n, 4.0), r), step(0.5, n));
  float f = cos(n * a) * rad * env;
  float f2 = cos((n + 2.0) * a) * sin(max(1.0, m - 1.0) * PI * r * 0.88 + 0.9) * 0.14;
  return (f + f2) * 0.9;
}

// Hexagonal 3-axis plane wave interference — crisp 6-fold stars, honeycombs, and snowflakes at every mode!
float hexMode(vec2 p, float n, float m, float twist) {
  vec2 q = turn(twist * 0.35) * p;
  float e1 = q.x;
  float e2 = 0.5 * q.x + 0.8660254 * q.y;
  float e3 = -0.5 * q.x + 0.8660254 * q.y;
  float k1 = n * 2.05;
  float k2 = m * 2.05;
  float s1 = cos(k1 * e1) + cos(k1 * e2) + cos(k1 * e3);
  float s2 = cos(k2 * e1) * cos(k2 * e2) + cos(k2 * e2) * cos(k2 * e3) + cos(k2 * e3) * cos(k2 * e1);
  return (s1 * 0.42 - s2 * 0.38);
}

float chladniField(vec2 p, vec2 modeA, vec2 modeB, float mixAB, float overtone, float twist, float shape, float parity) {
  float a, b, ov;
  if (shape < 0.5 || (shape > 1.5 && shape < 2.5)) {
    a = sqMode(p, modeA.x, modeA.y, parity);
    b = sqMode(p, modeB.x, modeB.y, -parity);
    ov = sqMode(p, modeA.x + 2.0, modeA.y + 3.0, -parity);
  } else if (shape < 1.5) {
    a = discMode(p, modeA.x, modeA.y, twist);
    b = discMode(p, modeB.x, modeB.y, -twist * 0.6);
    ov = discMode(p, modeA.x + 2.0, modeA.y + 2.0, twist * 1.3);
  } else if (shape < 3.5) {
    a = hexMode(p, modeA.x, modeA.y, twist);
    b = hexMode(p, modeB.x, modeB.y, -twist);
    ov = hexMode(p, modeA.x + 1.5, modeA.y + 2.5, twist * 0.5);
  } else {
    float r = length(p);
    a = discMode(p, modeA.x, modeA.y, twist + r * 0.95);
    b = discMode(p, modeB.x, modeB.y, -twist * 0.5 - r * 0.65);
    ov = discMode(p, modeA.x + 3.0, modeA.y + 1.5, r * 1.35 + twist);
  }
  return mix(a, b, mixAB) + ov * overtone;
}

vec2 chladniGrad(vec2 p, vec2 modeA, vec2 modeB, float mixAB, float overtone, float twist, float shape, float parity) {
  float e = 0.008;
  float fx = chladniField(p + vec2(e, 0.0), modeA, modeB, mixAB, overtone, twist, shape, parity)
           - chladniField(p - vec2(e, 0.0), modeA, modeB, mixAB, overtone, twist, shape, parity);
  float fy = chladniField(p + vec2(0.0, e), modeA, modeB, mixAB, overtone, twist, shape, parity)
           - chladniField(p - vec2(0.0, e), modeA, modeB, mixAB, overtone, twist, shape, parity);
  return vec2(fx, fy) / (2.0 * e);
}

void main() {
  int idx = gl_VertexID;
  ivec2 ij = ivec2(idx % 384, idx / 384);
  vec4 P = texelFetch(posTex, ij, 0);
  vec4 V = texelFetch(velTex, ij, 0);

  vec2 p = P.xy;
  float z = P.z;
  float vz = P.w;
  float heat = V.z;
  float seed = V.w;

  // Map plate coordinates to 3D world space (y is UP above the plate, flexing physically on kicks!).
  float baseZ = plateHeight(p, plateShape);
  float flexY = kickFlex(p, kickFlexAmt) * smoothstep(0.35, 0.0, max(0.0, z - baseZ));
  vec3 world = vec3(p.x, z + flexY, p.y);
  vec3 q = world - camPos;
  float camZ = dot(q, camFwd);
  if (camZ < 0.07) {
    gl_Position = vec4(2.0, 2.0, 2.0, 1.0);
    gl_PointSize = 0.0;
    tone = vec3(0.0);
    soft = 0.0;
    return;
  }

  float camX = dot(q, camRight);
  float camY = dot(q, camUp);
  float aspect = size.x / size.y;
  vec2 at = vec2(camX, camY) / camZ * fovScale;
  at.x /= aspect;
  // Subtle rest nudge to keep bottom-left quiet
  at.y += rest * 0.14;
  at.x += rest * 0.08;

  gl_Position = vec4(at, 0.0, 1.0);

  // Depth of field: near grains (especially thrown up toward camera!) blow up into big soft bokeh discs!
  float diff = camZ - focusDist;
  float nearFactor = smoothstep(focusDist, focusDist * 0.22, camZ);
  float absDefocus = abs(diff) / focusWidth;
  // Asymmetric blur: foreground swells dramatically like a macro f/1.4 lens!
  float coc = diff < 0.0
    ? pow(absDefocus, 1.15) * (1.25 + nearFactor * 2.4)
    : pow(absDefocus, 1.05) * 0.85;

  float liftH = max(0.0, z - baseZ);
  float grainCore = (0.78 + 0.65 * seed * seed) * max(unit, 0.55);
  // Depth of field: crisp razor-sharp focal band across the nodal pattern; big soft flat discs near the lens!
  float focalSoft = max(0.0, absDefocus - 0.24);
  soft = diff < 0.0
    ? min(pow(focalSoft, 1.18) * (11.5 + nearFactor * 24.0) * unit + liftH * nearFactor * 9.5 * unit, 34.0 * unit)
    : min(pow(focalSoft, 1.15) * 4.6 * unit, 9.5 * unit);
  gl_PointSize = grainCore * 2.0 + soft * 2.0;

  // Far grains vanish smoothly into true black — NO glowing cotton blobs at the horizon!
  float farFade = smoothstep(focusDist * 1.72, focusDist * 0.98, camZ);
  float veryNearFade = smoothstep(0.10, 0.34, camZ);

  // Raking studio side-light sculpted across the nodal ridges!
  float f = chladniField(p, modeA, modeB, mixAB, overtone, twist, plateShape, modeParity);
  vec2 g = chladniGrad(p, modeA, modeB, mixAB, overtone, twist, plateShape, modeParity);
  vec2 ridgeDir = normalize(g + vec2(1e-4)) * sign(f + 1e-4);
  vec3 ridgeN = normalize(vec3(ridgeDir.x * 0.88, 0.48, ridgeDir.y * 0.88));
  vec3 keyLight = normalize(vec3(sin(travel * 0.14) * 0.92, 0.30, cos(travel * 0.14) * 0.5 - 0.55));
  float rake = clamp(dot(ridgeN, keyLight), 0.0, 1.0);
  float crest = exp(-f * f * 52.0);

  // Full Planet-inspired hue() temperature spread across the plate!
  float r = length(p);
  float band = clamp(
    0.04 + r * 0.52 + clamp((p.y * 0.5 + 0.5) * 0.16, 0.0, 0.18) + clamp(liftH * 0.28, 0.0, 0.24) + clamp(heat * 0.08, 0.0, 0.12) + (seed - 0.5) * 0.14,
    0.0, 1.0
  );
  // Crisp individual crystal glints in the sharp zone catching raking side-light
  float glint = pow(fract(seed * 17.31 + dot(p, vec2(11.3, 7.1)) * 0.05), 15.0) * smoothstep(1.25, 0.1, absDefocus);
  float lit = 0.040 + 0.30 * rake * rake + 0.092 * crest + 0.105 * clamp(heat, 0.0, 1.15) + 0.13 * clamp(liftH, 0.0, 0.8) + 0.095 * kickGlow + glint * 3.1;
  // Strong grain-to-grain dynamic range so piles sparkle like real sand rather than smooth neon tubes!
  lit *= (0.18 + 2.05 * pow(seed, 2.5));
  lit *= (1.0 - rest * 0.18);

  // Grains thrown high during the drop catch crisp rim light without tripping the flash guard
  lit += smoothstep(0.16, 0.85, liftH) * (0.10 + drop * 0.14);

  // Area-conserving energy so huge near bokeh discs stay silky and translucent!
  float area = grainCore / (grainCore + soft);
  float areaEnergy = pow(area, 1.82);

  float fallFade = smoothstep(-0.95, -0.05, z - baseZ);

  tone = hue(band) * lit * areaEnergy * farFade * veryNearFade * fallFade * 0.96;
}
