#version 300 es
precision highp float;

//: common

uniform float uTight;

in vec2 vUv;
in vec3 vNormal;
in vec3 vWorld;
in float vRing;
in float vBand;
in float vSeed;
in float vFade;
in float vFocusZ;
in float vKickWave;
in float vHeardY;
in float vOrchidLip;
in float vLoose;
in float vDensity;
in vec4 vSp1;
in vec2 vSp2;
out vec4 color;

float veins(vec2 uv, float seed, out float midrib, out float fineNet) {
  float u = uv.x;
  float v = uv.y;
  float av = abs(v);
  float sRose = vSp1.x, sLily = vSp1.y, sDahlia = vSp1.z, sPass = vSp1.w, sOrchid = vSp2.x, sPeony = vSp2.y;

  float midW = mix(0.048, 0.010, u);
  midrib = exp(-pow(av / midW, 1.75)) * smoothstep(0., 0.06, u) * smoothstep(1.02, 0.85, u);

  // Rose & Peony: sweeping dichotomous fanning veins.
  float fanCoord = av * 9.5 - pow(u, 0.72) * 5.2 + sin(u * 6. + seed * 6.28) * 0.16;
  float fanPrimary = pow(max(0., cos(fanCoord * 3.14159)), 20.);
  float fanSub = pow(max(0., cos((fanCoord * 2.1 + u * 2.8) * 3.14159)), 26.) * 0.6;
  float roseV = (fanPrimary + fanSub * smoothstep(0.25, 0.85, u)) * (0.45 + 0.55 * smoothstep(0., 0.15, u));

  // Lily: sleek parallel arched veins converging at tip.
  float lilyCoord = v * (6.5 + 1.5 * sin(seed * 9.)) * (1. - 0.14 * u);
  float lilyV = pow(max(0., cos(lilyCoord * 3.14159)), 22.) * (0.65 + 0.35 * smoothstep(0., 0.2, u));

  // Dahlia: sharp hollow fluted ribs.
  float dahliaV = pow(max(0., cos(v * 9.5 * 3.14159)), 22.) * (0.5 + 0.5 * u);

  // Passion flower: ornate diamond reticulate web lattice.
  float pA = pow(max(0., cos((v * 7.5 + u * 6.2) * 3.14159)), 18.);
  float pB = pow(max(0., cos((v * 7.5 - u * 6.2) * 3.14159)), 18.);
  float passV = max(pA, pB) * 0.95;

  // Orchid: branching arches + crisp dappled throat spots on labellum lip.
  float orchCoord = av * 6.2 - pow(u, 0.65) * 2.6;
  float orchV = pow(max(0., cos(orchCoord * 3.14159)), 18.) + 0.38 * pow(max(0., cos((u * 14. + av * 5.) * 3.14159)), 26.);
  float spots = vOrchidLip * smoothstep(0.76, 0.96, sin(u * 38. + sin(v * 17.) * 2.) * sin(v * 26. + seed * 12.)) * smoothstep(0.65, 0.12, u);
  orchV += spots * 1.25;

  fineNet = pow(max(0., cos((u * 26. + sin(av * 9. + seed * 7.) * 0.6) * 3.14159)), 22.) * 0.48;

  return roseV * (sRose + sPeony * 1.1) + lilyV * sLily + dahliaV * sDahlia + passV * sPass + orchV * sOrchid;
}

void main() {
  if (vFade < 0.004) discard;
  float u = vUv.x;
  float v = vUv.y;
  float av = abs(v);

  vec3 N = normalize(vNormal);
  vec3 V = normalize(vec3(0., 0., 2.95) - vWorld);
  float ndv = abs(dot(N, V));
  // Steep Fresnel power: flat glass stays obsidian smoke-thin, curled/edge-on rims blaze razor bright!
  float fresnel = pow(clamp(1. - ndv, 0., 1.), 2.9);
  float grazing = pow(clamp(1. - ndv, 0., 1.), 6.2);

  float dof = clamp(abs(vWorld.z - vFocusZ) * 0.78 + (vLoose * 0.35), 0., 1.35);
  float sharpMask = 1. - smoothstep(0.14, 0.92, dof);

  float edgeFeather = mix(0.025, 0.24, smoothstep(0.1, 1.05, dof));
  float margin = smoothstep(1., 1. - edgeFeather, av) * smoothstep(1., 1. - edgeFeather * 0.7, u) * smoothstep(0., 0.08, u);
  float edgeRim = exp(-pow((1. - av) / mix(0.045, 0.15, dof), 1.8)) * smoothstep(0., 0.12, u);
  float tipRim = exp(-pow((1. - u) / mix(0.048, 0.16, dof), 1.8));

  float midrib = 0., fineNet = 0.;
  float vMask = veins(vUv, vSeed, midrib, fineNet);
  float veinSharp = mix(0.24, 1.0, sharpMask);
  float tissue = 0.72 + 0.28 * noise(vec2(u * 14. + vSeed * 9., v * 11.));

  vec2 hFlow = heard(vBand, u * 0.56);
  float notePulse = smoothstep(0.08, 0.95, hFlow.y);
  float baseQuiet = 0.35 + 0.65 * hFlow.x;

  // Smoke-thin glass interior -> obsidian black around & inside petals, glowing veins & edges!
  float interior = (0.0028 + 0.0032 * baseQuiet) * tissue * (1. - u * 0.42);
  float vascular = (midrib * 0.072 + vMask * 0.068 * veinSharp + fineNet * 0.026 * sharpMask) * (0.45 + notePulse * 2.1 + vKickWave * 0.35);
  float contour = (fresnel * 0.13 + grazing * 0.30 + (edgeRim * 0.095 + tipRim * 0.08) * (0.55 + 0.9 * sharpMask)) * (0.68 + 0.35 * vHeardY + 0.28 * vKickWave);
  float baseGlow = exp(-u * 5.2) * (0.012 + 0.018 * vKickWave);

  float lum = (interior + vascular + contour + baseGlow) * margin * vFade * vDensity;
  // Tight bud layers overlap tightly -> dim slightly so bud folds read crisp & moody, never blown white!
  lum *= mix(1.0, 0.60, uTight);
  lum *= mix(1.0, 0.62, smoothstep(0.32, 1.25, dof));
  lum *= (0.95 + rest * 0.22);

  // Subtle vignette falloff keeps corners pure TV black.
  vec2 ndc = (gl_FragCoord.xy / size) * 2. - 1.;
  float screenEdge = smoothstep(1.38, 0.72, length(ndc * vec2(0.88, 1.0)));
  lum *= mix(0.28, 1.0, screenEdge);

  float colBand = clamp(vRing * 0.66 + u * 0.22 + fresnel * 0.16 + notePulse * 0.08, 0.02, 0.98);
  vec3 tint = hue(colBand);
  vec3 rimTint = mix(tint, hue(clamp(colBand + 0.18, 0., 1.)), 0.55);
  vec3 col = mix(tint, rimTint, clamp(fresnel * 0.78 + midrib * 0.45, 0., 1.));

  color = vec4(col * (lum * 1.5 + lum * lum * 5.), 1.);
}
