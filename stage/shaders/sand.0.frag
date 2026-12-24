#version 300 es
precision highp float;
in vec2 uv;
layout(location = 0) out vec4 outPos;
layout(location = 1) out vec4 outVel;

//: common

uniform float plateShape;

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
  vec2 id = floor(gl_FragCoord.xy);
  float idx = id.y * 384.0 + id.x;
  float s1 = hash(id * 0.731 + vec2(1.3, 7.1));
  float s2 = hash(id * 1.193 + vec2(19.7, 3.3));
  float s3 = hash(id * 2.417 + vec2(5.9, 13.7));
  float s4 = hash(id * 0.371 + vec2(29.1, 41.3));
  vec2 p;
  if (plateShape < 0.5 || (plateShape > 1.5 && plateShape < 2.5)) {
    p = vec2(s1, s2) * 1.9 - 0.95;
  } else {
    float ang = s1 * 6.2831853;
    float rad = sqrt(s2) * 0.92;
    p = vec2(cos(ang), sin(ang)) * rad;
  }
  float h = plateHeight(p, plateShape);
  // Start slightly pre-settled near a classic pattern so frame 0 reads immediately
  outPos = vec4(p, h + s3 * 0.004, 0.0);
  outVel = vec4(0.0, 0.0, 0.25, fract(s4 + idx * 0.00017));
}
