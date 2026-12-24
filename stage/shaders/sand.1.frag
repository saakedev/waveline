#version 300 es
precision highp float;
in vec2 uv;
layout(location = 0) out vec4 outPos;
layout(location = 1) out vec4 outVel;

//: common

uniform sampler2D posTex, velTex;
uniform float dt, kickImpulse, dropBurst, plateShape, mixAB, overtone, twist, modeShift, modeParity;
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
  ivec2 ij = ivec2(gl_FragCoord.xy);
  vec4 P = texelFetch(posTex, ij, 0);
  vec4 V = texelFetch(velTex, ij, 0);

  vec2 p = P.xy;
  float z = P.z;
  float vz = P.w;
  vec2 v = V.xy;
  float heat = V.z;
  float seed = V.w;

  float sA = hash(vec2(seed * 91.7, time * 17.3 + float(ij.x) * 0.13));
  float sB = hash(vec2(seed * 53.3 + 4.1, time * 23.1 + float(ij.y) * 0.17));
  float sC = hash(vec2(seed * 127.9 + 9.7, time * 11.7));

  float sdf = plateSdf(p, plateShape);
  float baseZ = plateHeight(p, plateShape);
  bool onPlate = (sdf < 0.0) && (z <= baseZ + 0.014) && (z >= baseZ - 0.04);

  // Standing wave field and downhill direction toward nodal zeros (f == 0).
  float f = chladniField(p, modeA, modeB, mixAB, overtone, twist, plateShape, modeParity);
  vec2 g = chladniGrad(p, modeA, modeB, mixAB, overtone, twist, plateShape, modeParity);
  float gLen = length(g);
  vec2 downhill = -(f / sqrt(f * f + 0.005)) * (g / max(gLen, 0.14));

  // Query the actual spectrum history directly inside the sim shader: waves radiate from the center!
  float r = length(p);
  float localBand = clamp(r * 0.58 + (seed - 0.5) * 0.2 + centre * 0.25, 0.0, 1.0);
  vec2 localH = heard(localBand, r * 0.22);
  vec2 bassH = heard(0.08, r * 0.10);

  // Standing wave amplitude at this grain (0 on nodal ridge, high in antinodes).
  float anti = abs(f);
  // Crisp sculpted Chladni sand ridges with clean dark empty metal pools between them!
  float spreadWidth = 0.011 + 0.036 * seed * seed;
  float ridgeTaper = smoothstep(spreadWidth * 0.25, spreadWidth * 1.4, anti);
  // Only 1 grain in 24 stays loose dusting the bare metal valleys.
  float loose = step(0.96, seed);

  float activeDrive = 0.22 + energy * 0.8 + localH.y * 0.9 + bassH.y * 0.35 + level * 0.4 + tension * 0.75;
  activeDrive *= (1.0 - rest * 0.92);

  float excited = clamp(anti * activeDrive * 1.15 + kickImpulse * 1.2 + tension * 0.5, 0.0, 2.0);

  if (onPlate) {
    // 1. Strong crisp downhill migration so new notes make sand RUN visibly into the new figure!
    float pull = (3.8 + modeShift * 5.2) * (0.36 + energy * 0.72 + localH.y * 0.9 + bass * 0.45 + drop * 1.15);
    pull *= (1.0 - rest * 0.92);
    pull *= mix(1.0, 0.16, loose);
    float grainSpread = 0.78 + 0.44 * seed;
    v += downhill * ridgeTaper * pull * grainSpread * dt;

    // 2. Quiet-valley crispness: strong scatter only in loud antinodes so nodal lines settle sharp between kicks!
    vec2 randDir = normalize(vec2(sA - 0.5, sB - 0.5) + vec2(1e-4));
    float hopLat = (anti * (0.20 + energy * 0.36 + localH.y * 0.48) + 0.018 * (1.0 - ridgeTaper) * energy + loose * 0.18 * activeDrive) * (1.0 - rest);
    v += randDir * hopLat * dt;

    // 3. Build-up boil: tension^1.15 starts shivering early so the WHOLE plate visibly boils!
    if (tension > 0.04) {
      float boil = pow(tension, 1.15);
      v += randDir * boil * (0.75 + 1.05 * sC) * dt;
      if (sA > 0.62) {
        vz += boil * (0.36 + 0.58 * anti + 0.34 * sB);
      }
    }

    // 4. Kick impact: crisp vertical leap proportional to local standing-wave energy so ridges stay legible!
    if (kickImpulse > 0.015) {
      float launch = kickImpulse * (0.22 + 0.92 * anti + 0.28 * sC + loose * 0.32);
      vz += launch * (0.68 + 0.52 * sA);
      // Small outward ripple — strong enough to visibly kick the figure, tight enough to keep lace crisp!
      v += (normalize(p + vec2(1e-4)) * (0.09 * sB) + randDir * 0.32) * kickImpulse * (0.22 + anti);
    }

    // 5. Subtle micro-hops on loud local melodic peaks (between kicks).
    float microHop = smoothstep(0.46, 0.96, anti * (localH.y * 1.05 + bassH.y * 0.3));
    if (microHop > 0.08 && sB > 0.86) {
      vz += microHop * (0.16 + 0.28 * sA) * (1.0 - rest);
    }

    // 6. Gentle inward gravity slope on the concave dish chapter.
    if (plateShape > 3.5) {
      v -= p * 0.30 * dt;
    }

    // 7. Heavy real sand friction & crisp settling inside quiet nodal troughs.
    float friction = mix(7.6, 13.0, rest);
    friction *= mix(1.0, 2.5, 1.0 - ridgeTaper);
    v *= exp(-friction * dt);

    // Sculpted 3D ridge pile height for grazing raking light.
    float pile = (1.0 - ridgeTaper) * (0.016 + 0.040 * (1.0 - seed) * (1.0 - seed)) * (1.0 - clamp(length(v) * 1.8, 0.0, 0.8));
    z = baseZ + pile;
    if (vz < 0.0) {
      vz = -vz * (0.10 + 0.12 * seed);
      if (vz < 0.09) vz = 0.0;
    }
  } else {
    // Airborne: crisp heavy gravity so kick hops land cleanly before the quiet tail of the beat!
    float grav = 8.8;
    vz -= grav * dt;
    vec2 curl = vec2(
      noise(p * 2.6 + vec2(time * 0.45, z * 1.5)) - 0.5,
      noise(p * 2.6 + vec2(z * 1.5 + 9.2, time * 0.4)) - 0.5
    );
    v += curl * (0.22 + drop * 0.55) * dt;
    v *= exp(-1.25 * dt);

    float nextZ = z + vz * dt;
    if (sdf < 0.0 && nextZ <= baseZ && z >= baseZ - 0.05) {
      z = baseZ;
      vz = -vz * (0.12 + 0.14 * seed);
      if (vz < 0.10) vz = 0.0;
      v += (vec2(sA, sB) - 0.5) * 0.20;
      v += downhill * 1.65 * ridgeTaper;
    }
  }

  // 8. THE DROP: explosive eruption throws ALL sand high up past the camera!
  if (dropBurst > 0.01) {
    float spread = 0.55 + 0.85 * sC;
    vz += dropBurst * (2.35 + 2.65 * sA + 0.95 * (1.0 - r * 0.4));
    vec2 outward = normalize(p + vec2(1e-4) + (vec2(sA, sB) - 0.5) * 0.65);
    v += outward * dropBurst * (0.28 + 0.48 * sB) * spread;
    heat = 1.15;
  }

  // Integrate position.
  p += v * dt;
  z += vz * dt;

  // Spill over rim cleanly; respawn softly inside plate so density stays rich.
  float newSdf = plateSdf(p, plateShape);
  if (newSdf > 0.02 && z < baseZ + 0.04) {
    v += normalize(p + vec2(1e-4)) * 0.5 * dt;
  }
  bool lost = (z < -1.1) || (length(p) > 2.2) || (z > 3.0);
  if (lost || (newSdf > 0.18 && z < -0.18)) {
    float r1 = hash(vec2(seed * 31.7 + time * 3.1, float(ij.x) * 0.23));
    float r2 = hash(vec2(seed * 73.1 + time * 5.7, float(ij.y) * 0.31));
    if (plateShape < 0.5 || (plateShape > 1.5 && plateShape < 2.5)) {
      p = vec2(r1, r2) * 1.84 - 0.92;
    } else {
      float ang = r1 * 6.2831853;
      p = vec2(cos(ang), sin(ang)) * sqrt(r2) * 0.90;
    }
    z = plateHeight(p, plateShape) + (drop > 0.25 ? 0.55 + r1 * 0.65 : 0.02);
    vz = drop > 0.25 ? -0.5 : 0.0;
    v = vec2(0.0);
  }

  float targetHeat = clamp(excited + length(v) * 0.75 + max(0.0, z - baseZ) * 3.5, 0.0, 2.0);
  heat += (targetHeat - heat) * (1.0 - exp(-dt / (targetHeat > heat ? 0.05 : 0.26)));

  outPos = vec4(p, z, vz);
  outVel = vec4(v, heat, seed);
}
