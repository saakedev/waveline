// Real sand on a vibrating metal plate. Sixty-five thousand grains hop, roll downhill into the
// still nodal lines of the song's strongest pitches, pile into lit ridges, and fly up past the
// lens on every kick and drop.
import type { Kit, Scene } from '../engine';
import { COMMON } from '../glsl';

const SIM_W = 384;
const SIM_H = 256;
const GRAINS = SIM_W * SIM_H;

// Shared plate geometry and Chladni standing-wave eigenmodes across sim, plate, and grains.
const SHARED_CHLADNI = `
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
`;

// Initial scatter of grains across the plate surface.
const INIT_FRAG = `#version 300 es
precision highp float;
in vec2 uv;
layout(location = 0) out vec4 outPos;
layout(location = 1) out vec4 outVel;
${COMMON}
uniform float plateShape;
${SHARED_CHLADNI}
void main() {
  vec2 id = floor(gl_FragCoord.xy);
  float idx = id.y * ${SIM_W}.0 + id.x;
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
}`;

// Physics update pass (MRT: pos+height+vz, vel+energy+seed).
const SIM_FRAG = `#version 300 es
precision highp float;
in vec2 uv;
layout(location = 0) out vec4 outPos;
layout(location = 1) out vec4 outVel;
${COMMON}
uniform sampler2D posTex, velTex;
uniform float dt, kickImpulse, dropBurst, plateShape, mixAB, overtone, twist, modeShift, modeParity;
uniform vec2 modeA, modeB;
${SHARED_CHLADNI}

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
}`;

// Subtle dark brushed-metal plate rendered underneath the sand so you feel the real object.
const PLATE_FRAG = `#version 300 es
precision highp float;
in vec2 uv;
out vec4 color;
${COMMON}
uniform vec3 camPos, camFwd, camRight, camUp;
uniform float fovScale, plateShape, mixAB, overtone, twist, kickGlow, kickFlexAmt, modeParity;
uniform vec2 modeA, modeB;
${SHARED_CHLADNI}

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
}`;

// Sand grain renderer: low-angle macro lens with big soft near bokeh discs and far fade into black.
const GRAIN_VERT = `#version 300 es
precision highp float;
${COMMON}
uniform sampler2D posTex, velTex;
uniform vec3 camPos, camFwd, camRight, camUp;
uniform float fovScale, focusDist, focusWidth, plateShape, mixAB, overtone, twist, kickGlow, kickFlexAmt, modeParity;
uniform vec2 modeA, modeB;
out vec3 tone;
out float soft;

${SHARED_CHLADNI}

void main() {
  int idx = gl_VertexID;
  ivec2 ij = ivec2(idx % ${SIM_W}, idx / ${SIM_W});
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
}`;

const GRAIN_FRAG = `#version 300 es
precision highp float;
in vec3 tone;
in float soft;
out vec4 color;
void main() {
  vec2 c = gl_PointCoord - 0.5;
  float d = length(c) * 2.0;
  // Sharp focal grains are crystalline pinpoints; out-of-focus near grains are flat soft lens discs with a real optical rim!
  float disc = smoothstep(1.0, 0.84, d) * (0.56 + 0.44 * smoothstep(0.54, 0.95, d));
  float dot_ = exp(-d * d * 3.4);
  float shape = mix(dot_, disc, clamp(soft / 5.2, 0.0, 1.0));
  if (shape < 0.004) discard;
  color = vec4(tone * shape, 1.0);
}`;

interface SimTarget {
  posTex: WebGLTexture;
  velTex: WebGLTexture;
  fbo: WebGLFramebuffer;
  dispose(): void;
}

function makeMrtPair(gl: WebGL2RenderingContext, w: number, h: number) {
  const floatExt = gl.getExtension('EXT_color_buffer_float');
  const halfExt = floatExt || gl.getExtension('EXT_color_buffer_half_float');
  const useFloat = Boolean(floatExt);
  const internal = useFloat ? gl.RGBA32F : (halfExt ? gl.RGBA16F : gl.RGBA8);
  const type = useFloat ? gl.FLOAT : (halfExt ? gl.HALF_FLOAT : gl.UNSIGNED_BYTE);

  const createTex = () => {
    const tex = gl.createTexture()!;
    gl.bindTexture(gl.TEXTURE_2D, tex);
    gl.texImage2D(gl.TEXTURE_2D, 0, internal, w, h, 0, gl.RGBA, type, null);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.NEAREST);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.NEAREST);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
    return tex;
  };

  const makeSlot = (): SimTarget => {
    const posTex = createTex();
    const velTex = createTex();
    const fbo = gl.createFramebuffer()!;
    gl.bindFramebuffer(gl.FRAMEBUFFER, fbo);
    gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, posTex, 0);
    gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT1, gl.TEXTURE_2D, velTex, 0);
    gl.drawBuffers([gl.COLOR_ATTACHMENT0, gl.COLOR_ATTACHMENT1]);
    return {
      posTex,
      velTex,
      fbo,
      dispose() {
        gl.deleteFramebuffer(fbo);
        gl.deleteTexture(posTex);
        gl.deleteTexture(velTex);
      },
    };
  };

  let read = makeSlot();
  let write = makeSlot();
  return {
    get read() { return read; },
    get write() { return write; },
    swap() { [read, write] = [write, read]; },
    dispose() { read.dispose(); write.dispose(); },
  };
}

// Curated musical Chladni mode pairs (n, m) with n != m, alternating symmetric (+) and antisymmetric (-)
// square modes so consecutive notes jump into unmistakably different figures!
const SQ_MODES: [number, number][] = [
  [1, 3], [2, 4], [1, 4], [3, 5], [2, 5], [3, 4], [1, 5], [4, 6],
  [2, 7], [3, 6], [4, 7], [3, 8], [5, 7], [4, 8], [5, 8], [6, 9],
];
const DISC_MODES: [number, number][] = [
  [2, 2], [3, 2], [1, 3], [4, 2], [2, 3], [5, 2], [3, 3], [4, 3],
  [6, 3], [3, 4], [5, 4], [7, 3], [4, 5], [8, 4], [6, 5], [9, 5],
];
const HEX_MODES: [number, number][] = [
  [1.8, 2.4], [2.2, 3.2], [2.6, 1.9], [3.1, 2.3], [3.5, 2.8], [2.8, 4.1], [4.0, 3.0], [4.4, 3.6],
  [3.6, 5.1], [5.0, 3.2], [5.4, 4.1], [4.7, 5.6], [6.0, 4.4], [5.6, 6.4], [6.6, 5.2], [7.2, 6.0],
];

const vecSub = (a: number[], b: number[]) => [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
const vecNorm = (v: number[]) => {
  const l = Math.hypot(v[0], v[1], v[2]) || 1;
  return [v[0] / l, v[1] / l, v[2] / l];
};
const vecCross = (a: number[], b: number[]) => [
  a[1] * b[2] - a[2] * b[1],
  a[2] * b[0] - a[0] * b[2],
  a[0] * b[1] - a[1] * b[0],
];

export default function create({ gl, make, full, add, solid, canvas, frame }: Kit): Scene {
  const initProg = make(null, INIT_FRAG);
  const simProg = make(null, SIM_FRAG);
  const plateProg = make(null, PLATE_FRAG);
  const grainProg = make(GRAIN_VERT, GRAIN_FRAG);
  const empty = gl.createVertexArray();
  const sim = makeMrtPair(gl, SIM_W, SIM_H);

  let seeded = false;
  let lastKick = 0;
  let lastDrop = 0;
  let lastChapter = -1;
  let kickGlow = 0;
  let twist = 0;
  let modeShift = 0;

  // Smoothly tracked dominant pitches for mode selection
  let modeAx = 1, modeAy = 3;
  let modeBx = 2, modeBy = 5;
  let modeParity = 1.0;
  let mixAB = 0.15;
  let overtone = 0.0;
  let activePeak = 1;
  let secondPeak = 4;
  let holdTimer = 0;

  const pickModes = (shape: number, dt: number) => {
    // Score melodic bins (skipping sub-kick thump so melodies actually steer the figure!).
    let bestI = activePeak, bestScore = 0;
    let twoI = secondPeak, twoScore = 0;
    for (let i = 9; i < 58; i++) {
      const score = frame.lift[i] * 1.65 + frame.spectrum[i] * 0.22;
      if (score > bestScore) {
        twoScore = bestScore; twoI = bestI;
        bestScore = score; bestI = i;
      } else if (score > twoScore && Math.abs(i - bestI) > 4) {
        twoScore = score; twoI = i;
      }
    }
    holdTimer -= dt;
    if (frame.signal && holdTimer <= 0 && bestScore > 0.16) {
      if (Math.abs(bestI - activePeak) > 1) {
        activePeak = bestI;
        holdTimer = frame.drop > 0.25 ? 0.65 : 1.05;
        modeShift = 1.0;
      }
      secondPeak = twoI;
    }
    modeShift *= Math.exp(-dt / 0.5);

    const bank = (shape === 1 || shape === 4) ? DISC_MODES : (shape === 3 ? HEX_MODES : SQ_MODES);
    const complexBoost = (frame.drop > 0.2 ? 5 : 0) + (frame.tension > 0.45 ? 1 : 0) + (shape === 2 ? 3 : 0);
    const cueStep = Math.floor(frame.cue + 0.1);
    const pitchSlot = (activePeak + cueStep * 2) % 9;
    const idxA = Math.min(bank.length - 1, pitchSlot + complexBoost);
    const idxB = Math.min(bank.length - 1, ((secondPeak + 3) % 8) + complexBoost);
    const [txA, tyA] = bank[idxA];
    const [txB, tyB] = bank[idxB];
    // Smoothly morph between symmetric (+) and antisymmetric (-) square eigenmodes — never snap!
    const targetParity = ((txA + tyA) % 2 === 0) ? 1.0 : -1.0;

    // Smooth glide so you literally watch the sand run out of the old figure into the new one!
    const rate = 1 - Math.exp(-dt / (frame.drop > 0.25 ? 0.34 : 0.46));
    modeAx += (txA - modeAx) * rate;
    modeAy += (tyA - modeAy) * rate;
    modeBx += (txB - modeBx) * rate;
    modeBy += (tyB - modeBy) * rate;
    modeParity += (targetParity - modeParity) * (1 - Math.exp(-dt / 0.42));

    // Keep mixAB subtle so the dominant Chladni figure always reads razor-clearly!
    const targetMix = frame.signal ? Math.min(0.24, twoScore / (bestScore + twoScore + 0.25)) : 0.06;
    mixAB += (targetMix - mixAB) * (1 - Math.exp(-dt / 0.5));
    const targetOver = Math.min(0.28, frame.drop * 0.24 + frame.treble * 0.08 + frame.tension * 0.08);
    overtone += (targetOver - overtone) * (1 - Math.exp(-dt / 0.35));
  };

  const bindSim = (slot: SimTarget) => {
    gl.bindFramebuffer(gl.FRAMEBUFFER, slot.fbo);
    gl.viewport(0, 0, SIM_W, SIM_H);
    gl.drawBuffers([gl.COLOR_ATTACHMENT0, gl.COLOR_ATTACHMENT1]);
  };

  const seedPlate = (shape: number) => {
    solid();
    const set = initProg.use();
    set.plateShape(shape);
    bindSim(sim.read);
    full();
    bindSim(sim.write);
    full();
    canvas();
    seeded = true;
  };

  return {
    draw() {
      const dt = Math.min(0.05, Math.max(0, frame.dt));
      const shape = ((frame.chapters % 5) + 5) % 5;

      if (!seeded || lastChapter !== shape) {
        if (!seeded) {
          seedPlate(shape);
        } else {
          // On a chapter change, scatter slightly or gently kick into the new plate geometry.
          modeShift = 1.0;
        }
        lastChapter = shape;
      }

      // Detect crisp kick onset and drop trigger.
      const kickJump = Math.max(0, frame.kick - lastKick);
      const kickImpulse = frame.signal ? Math.max(0, kickJump > 0.10 ? kickJump * 1.45 + frame.kick * 0.35 : 0) : 0;
      lastKick = frame.kick;

      const dropBurst = (frame.drop > 0.72 && lastDrop <= 0.72) ? 1.0 : 0.0;
      lastDrop = frame.drop;
      kickGlow = Math.max(kickGlow * Math.exp(-dt / 0.11), frame.kick * frame.kick * 0.75, dropBurst);

      if (dt > 0) {
        pickModes(shape, dt);
        twist += dt * (0.04 + frame.energy * 0.12 + frame.treble * 0.08) * (shape % 2 ? -1 : 1);

        // Physics update pass (reads sim.read, writes sim.write, then swaps).
        solid();
        const s = simProg.use();
        s.posTex(sim.read.posTex, 0);
        s.velTex(sim.read.velTex, 1);
        s.dt(dt);
        s.kickImpulse(kickImpulse);
        s.dropBurst(dropBurst);
        s.plateShape(shape);
        s.modeA([modeAx, modeAy]);
        s.modeB([modeBx, modeBy]);
        s.mixAB(mixAB);
        s.overtone(overtone);
        s.twist(twist);
        s.modeShift(modeShift);
        s.modeParity(modeParity);
        bindSim(sim.write);
        full();
        sim.swap();
      }

      // Return to main HDR scene canvas.
      canvas();

      // Low-angle macro camera tuned per chapter — angled off the 45° diagonal so ridges curve across frame!
      const t = frame.travel;
      const isTall = frame.width < frame.height;
      const phoneBack = isTall ? 1.80 : 1.0;
      let yaw = 0.28 + Math.sin(t * 0.14) * 0.26 + Math.sin(t * 0.053) * 0.14;
      let elev = 0.35 + Math.sin(t * 0.09) * 0.04; // low ~20 deg grazing macro angle filling frame boldly!
      let dist = (1.88 + Math.sin(t * 0.07) * 0.10 - frame.tension * 0.15 + frame.drop * 0.16) * phoneBack;
      let targetY = -0.02;
      let focusDist = dist * 0.84;
      let focusWidth = 0.68;
      let fovScale = isTall ? 1.48 : 1.72;

      if (shape === 1) {
        // Circular brass disc: slightly higher sweeping orbit around the rim
        yaw = t * 0.18 + Math.sin(t * 0.06) * 0.3;
        elev = 0.42 + Math.sin(t * 0.11) * 0.06;
        dist = 1.78 * phoneBack;
        focusDist = dist * 0.86;
        focusWidth = 0.72;
      } else if (shape === 2) {
        // Ultra-low macro skim right across the crests — off diagonal!
        yaw = 0.34 + Math.sin(t * 0.12) * 0.24;
        elev = 0.28 + Math.sin(t * 0.08) * 0.03;
        dist = 1.54 * phoneBack;
        targetY = 0.02;
        focusDist = dist * 0.80;
        focusWidth = 0.62;
        fovScale = isTall ? 1.38 : 1.65;
      } else if (shape === 3) {
        // Hexagonal resonator: dramatic cross-lit 3/4 tilt
        yaw = 0.20 + Math.sin(t * 0.13) * 0.30;
        elev = 0.45 + Math.cos(t * 0.07) * 0.05;
        dist = 1.78 * phoneBack;
        focusDist = dist * 0.88;
        focusWidth = 0.70;
      } else if (shape === 4) {
        // Concave dish/bowl
        yaw = -0.42 + t * 0.12;
        elev = 0.50 + Math.sin(t * 0.09) * 0.06;
        dist = 1.90 * phoneBack;
        targetY = 0.07;
        focusDist = dist * 0.88;
        focusWidth = 0.72;
      }

      // Gentle camera jolt + physical plate flex on hard kicks!
      const kickFlexAmt = frame.signal ? (frame.kick * frame.kick * 0.058 + kickGlow * 0.018) * (1 - frame.rest) : 0;
      elev = Math.max(0.16, elev - frame.kick * 0.036);

      const camPos = [
        Math.sin(yaw) * Math.cos(elev) * dist,
        Math.sin(elev) * dist + targetY + frame.rest * 0.06,
        Math.cos(yaw) * Math.cos(elev) * dist,
      ];
      const target = [0, targetY, 0];
      const camFwd = vecNorm(vecSub(target, camPos));
      let camRight = vecNorm(vecCross(camFwd, [0, 1, 0]));
      let camUp = vecCross(camRight, camFwd);
      // Subtle horizon roll for sculptural drama
      const roll = shape === 3 ? 0.14 * Math.sin(t * 0.08 + 0.5) : 0.06 * Math.sin(t * 0.07);
      const cr = Math.cos(roll), sr = Math.sin(roll);
      const r2 = [camRight[0] * cr + camUp[0] * sr, camRight[1] * cr + camUp[1] * sr, camRight[2] * cr + camUp[2] * sr];
      const u2 = [camUp[0] * cr - camRight[0] * sr, camUp[1] * cr - camRight[1] * sr, camUp[2] * cr - camRight[2] * sr];
      camRight = r2;
      camUp = u2;

      // 1. Subtle dark brushed metal plate & beveled rim glint underneath.
      solid();
      const pSet = plateProg.use();
      pSet.camPos(camPos);
      pSet.camFwd(camFwd);
      pSet.camRight(camRight);
      pSet.camUp(camUp);
      pSet.fovScale(fovScale);
      pSet.plateShape(shape);
      pSet.modeA([modeAx, modeAy]);
      pSet.modeB([modeBx, modeBy]);
      pSet.mixAB(mixAB);
      pSet.overtone(overtone);
      pSet.twist(twist);
      pSet.kickGlow(kickGlow);
      pSet.kickFlexAmt(kickFlexAmt);
      pSet.modeParity(modeParity);
      full();

      // 2. Additive glowing sand grains with macro bokeh depth-of-field.
      add();
      const gSet = grainProg.use();
      gSet.posTex(sim.read.posTex, 0);
      gSet.velTex(sim.read.velTex, 1);
      gSet.camPos(camPos);
      gSet.camFwd(camFwd);
      gSet.camRight(camRight);
      gSet.camUp(camUp);
      gSet.fovScale(fovScale);
      gSet.focusDist(focusDist);
      gSet.focusWidth(focusWidth);
      gSet.plateShape(shape);
      gSet.modeA([modeAx, modeAy]);
      gSet.modeB([modeBx, modeBy]);
      gSet.mixAB(mixAB);
      gSet.overtone(overtone);
      gSet.twist(twist);
      gSet.kickGlow(kickGlow);
      gSet.kickFlexAmt(kickFlexAmt);
      gSet.modeParity(modeParity);
      gl.bindVertexArray(empty);
      gl.drawArrays(gl.POINTS, 0, GRAINS);
    },
    dispose() {
      initProg.dispose();
      simProg.dispose();
      plateProg.dispose();
      grainProg.dispose();
      sim.dispose();
      gl.deleteVertexArray(empty);
    },
  };
}
