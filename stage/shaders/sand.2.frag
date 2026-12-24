#version 300 es
precision highp float;
in vec2 uv;
out vec4 color;

//: common

uniform vec3 camPos, camFwd, camRight, camUp;
uniform float fovScale, plateShape, mixAB, overtone, twist, kickGlow, kickFlexAmt, modeParity;
uniform vec2 modeA, modeB;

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
  vec2 ndc = uv * 2.0 - 1.0;
  float aspect = size.x / size.y;
  vec2 screen = ndc;
  screen.x *= aspect;
  vec3 rd = normalize(camFwd * fovScale + camRight * screen.x + camUp * screen.y);
  vec3 ro = camPos;

  // Flat plate plane y = 0 (or slight bowl/kick-flex approximation).
  vec3 sum = vec3(0.0);
  if (rd.y < -0.002) {
    float t = (kickFlexAmt - ro.y) / rd.y;
    if (t > 0.08 && t < 16.0) {
      vec3 hit = ro + rd * t;
      vec2 p = hit.xz;
      if (plateShape > 3.5) {
        // One Newton refinement against y = 0.24 * r^2 bowl + kick flex.
        float hy = plateHeight(p, plateShape) + kickFlex(p, kickFlexAmt);
        t = (hy - ro.y) / rd.y;
        hit = ro + rd * t;
        p = hit.xz;
      } else {
        float hy = kickFlex(p, kickFlexAmt);
        t = (hy - ro.y) / rd.y;
        hit = ro + rd * t;
        p = hit.xz;
      }
      float sdf = plateSdf(p, plateShape);
      if (sdf < 0.010) {
        // Razor-thin beveled metal rim glint — real machined dark steel, fading smoothly into black.
        float rim = smoothstep(0.008, -0.001, sdf) * smoothstep(-0.022, -0.001, sdf);
        float inside = smoothstep(0.002, -0.010, sdf);

        float brush = noise(vec2(p.x * 120.0, p.y * 9.0)) * 0.5 + noise(vec2(p.x * 48.0, p.y * 34.0)) * 0.5;
        vec3 n = vec3(0.0, 1.0, 0.0);
        if (plateShape > 3.5) {
          n = normalize(vec3(-0.48 * p.x, 1.0, -0.48 * p.y));
        }
        vec3 viewDir = -rd;
        vec3 keyDir = normalize(vec3(sin(travel * 0.14) * 0.85, 0.34, cos(travel * 0.14) * 0.55 - 0.5));
        vec3 halfVec = normalize(keyDir + viewDir);
        float spec = pow(max(0.0, dot(n, halfVec)), 52.0) * (0.55 + 0.45 * brush);
        float fres = pow(1.0 - max(0.0, dot(n, viewDir)), 4.5);

  // Far metal dissolves seamlessly into pure black before the back rim!
        float farFade = smoothstep(3.05, 1.45, t);
        float nearFade = smoothstep(0.28, 0.72, t);
        float edgeMask = inside * farFade * nearFade;

        // Faint brushed sheen + subtle machined center mounting nut glint.
        float r = length(p);
        float bolt = smoothstep(0.068, 0.052, r) * smoothstep(0.028, 0.044, r);
        float sheen = (0.0025 + spec * 0.022 + fres * 0.008) * (0.5 + 0.5 * brush);
        vec3 metalTint = mix(hue(0.08), hue(0.72), 0.3 + 0.4 * fres);
        sum += metalTint * (sheen + bolt * 0.018) * edgeMask;

        // Crisp hairline bevel glint on the dark plate edge
        float rimGlow = rim * (0.012 + 0.042 * fres + 0.022 * kickGlow) * farFade * nearFade;
        sum += mix(hue(0.18), hue(0.72), 0.42) * rimGlow;
      }
    }
  }
  color = vec4(sum, 1.0);
}
