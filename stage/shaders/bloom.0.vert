#version 300 es
precision highp float;

//: common

uniform float uFallFrac, uGenBase, uBreath, uDropBurst, uTight, uTear;

float uhash(uint x) {
  x = x * 747796405u + 2891336453u;
  uint w = ((x >> ((x >> 28u) + 4u)) ^ x) * 277803737u;
  return float((w >> 22u) ^ w) * (1. / 4294967296.);
}
float ghash(float a, float b) {
  uint x = uint(int(mod(a, 8192.) + 8192.)) * 374761393u + uint(int(mod(b, 8192.) + 8192.)) * 668265263u;
  return uhash(x);
}

struct Species {
  float rose;
  float lily;
  float dahlia;
  float passion;
  float orchid;
  float peony;
};

Species getSpecies(float ch) {
  float m = mod(ch, 6.);
  float d0 = min(abs(m - 0.), 6. - abs(m - 0.));
  float d1 = min(abs(m - 1.), 6. - abs(m - 1.));
  float d2 = min(abs(m - 2.), 6. - abs(m - 2.));
  float d3 = min(abs(m - 3.), 6. - abs(m - 3.));
  float d4 = min(abs(m - 4.), 6. - abs(m - 4.));
  float d5 = min(abs(m - 5.), 6. - abs(m - 5.));
  vec3 a = max(vec3(0.), 1. - vec3(d0, d1, d2));
  vec3 b = max(vec3(0.), 1. - vec3(d3, d4, d5));
  a = a * a * (3. - 2. * a);
  b = b * b * (3. - 2. * b);
  float s = max(1e-4, a.x + a.y + a.z + b.x + b.y + b.z);
  Species sp;
  sp.rose = a.x / s;
  sp.lily = a.y / s;
  sp.dahlia = a.z / s;
  sp.passion = b.x / s;
  sp.orchid = b.y / s;
  sp.peony = b.z / s;
  return sp;
}

struct GenPose {
  float genId;
  float age;
  float scale;
  float z;
  float roll;
  float tiltX;
  float tiltY;
  vec2 drift;
  float fade;
  float bloom;
  float focusZ;
  float densityNorm;
  Species sp;
};

GenPose getGenPose(int slot) {
  GenPose G;
  G.genId = mod(uGenBase + float(slot), 4096.);
  G.age = float(slot) - uFallFrac;
  float s1 = ghash(G.genId, 11.);
  float s2 = ghash(G.genId, 27.);
  float s3 = ghash(G.genId, 43.);

  // Exponential macro zoom: hero sharp layer at age ~1.0 sits cleanly surrounded by pure black.
  float breathScale = 1. - uBreath * 0.11 + uDropBurst * 0.16;
  G.scale = pow(2.22, 0.96 - G.age) * 0.64 * breathScale;
  G.z = 1.05 - G.age * 1.05;
  G.focusZ = 0.05;

  // Species evolves slowly with chapter; inner buds gently preview the incoming species.
  float chOff = max(0., G.age - 1.35) * 0.06;
  G.sp = getSpecies(chapter + chOff);

  float activeCount = 34. * G.sp.rose + 9. * G.sp.lily + 44. * G.sp.dahlia
                    + 20. * G.sp.passion + 12. * G.sp.orchid + 36. * G.sp.peony;
  // Normalize X-ray optical density so dense species (Dahlia, Peony, Rose) stay jewel-sharp on pure black.
  G.densityNorm = 1.0 / (0.48 + pow(activeCount / 10., 0.68) * 0.72);
  // Extra density trim on Dahlia's tightly stacked quills.
  G.densityNorm *= (1.0 - 0.28 * G.sp.dahlia - 0.16 * G.sp.rose - 0.18 * G.sp.peony);

  // Slow non-repeating drift & asymmetric tilt.
  float tSlow = travel * 0.13 + time * 0.06;
  G.roll = s1 * 6.283185 + tSlow * (0.42 + 0.28 * s2) * (s3 > 0.5 ? 1. : -1.) + G.age * 0.55;
  // Orchid prefers staying upright/watching so its bilateral face reads unmistakably!
  float upright = G.sp.orchid * 0.85;
  G.roll = mix(G.roll, sin(time * 0.11 + s1 * 6.28) * 0.26, upright);
  G.tiltX = (s2 - 0.5) * 0.34 + sin(time * 0.087 + s1 * 6.28) * 0.11 + 0.06;
  G.tiltY = (s3 - 0.5) * 0.34 + cos(time * 0.071 + s2 * 6.28) * 0.11;
  float align = smoothstep(0.6, 2.2, G.age) * 0.5 + uTight * 0.55 + upright * 0.45;
  G.tiltX *= (1. - align * 0.62);
  G.tiltY *= (1. - align * 0.62);

  G.drift = vec2(
    sin(time * 0.083 + s1 * 6.28) * 0.04,
    cos(time * 0.061 + s2 * 6.28) * 0.032
  ) * (1. - uTight * 0.65);

  // Clean fade in from deep heart, clean fade out well BEFORE camera clipping plane!
  float fadeIn = smoothstep(3.15, 1.95, G.age);
  float fadeOut = smoothstep(-0.35, 0.55, G.age);
  // Outer sweeping foreground petals keep faint ghostly rim presence only (never solid fog!).
  float foreGhost = mix(0.28, 1.0, smoothstep(-0.1, 0.72, G.age));
  G.fade = fadeIn * fadeOut * foreGhost;

  float naturalOpen = smoothstep(2.75, 0.35, G.age) * 1.16 + max(0., 0.45 - G.age) * 0.40;
  G.bloom = mix(naturalOpen, 0.15 + 0.05 * sin(time * 6. + G.genId), uTight * 0.88);
  G.bloom += uDropBurst * (0.48 + 0.22 * (1. - smoothstep(0., 2.2, G.age)));
  return G;
}

vec3 worldToCam(vec3 p) {
  // The eye drifts around it.
  p.xz = turn(.34 * sin(time * .13) + .1 * sin(time * .31)) * p.xz;
  p.yz = turn(.26 * sin(time * .097 + 1.)) * p.yz;
  p.xy = turn(travel * .045) * p.xy;
  p.x += rest * 0.13;
  p.y += rest * 0.15;
  return p;
}

vec2 projectP(vec3 p, out float depth) {
  float camZ = 2.95;
  depth = max(0.45, camZ - p.z);
  float near = 1. / depth;
  float zoom = (size.x < size.y ? 2.4 : 3.3) * (1. + uTight * .25);
  vec2 at = p.xy * near * zoom;
  at.x *= size.y / size.x;
  if (size.x < size.y) at *= mix(1., 1.16, 1. - size.x / size.y);
  return at;
}

vec3 applyGenPose(vec3 local, GenPose G) {
  vec3 p = local;
  p.xy = turn(G.roll) * p.xy;
  p.yz = turn(G.tiltX) * p.yz;
  p.xz = turn(G.tiltY) * p.xz;
  p *= G.scale;
  p.xy += G.drift;
  p.z += G.z;
  return worldToCam(p);
}

struct PetalInfo {
  float angle;
  float ringNorm;
  float band;
  float widthScale;
  float lenScale;
  float openBase;
  float bloom;
  float curl;
  float cup;
  float flute;
  float ruffleAmp;
  float ruffleFreq;
  float notch;
  float twist;
  float asymmetry;
  float seed;
  float seed2;
  float used;
  float orchidRole;
  float densityNorm;
  vec2 heardVal;
};

PetalInfo getPetalInfo(int pIdx, GenPose G, out float kickWave) {
  PetalInfo P;
  Species sp = G.sp;
  float fi = float(pIdx);
  P.seed = ghash(G.genId * 13.7 + fi, 53.);
  P.seed2 = ghash(G.genId * 7.3 + fi, 97.);
  P.densityNorm = G.densityNorm;
  float golden = fi * 2.3999632;

  float countRose = 34.;
  float countLily = 9.;     // 2 dramatic whorls of 3 + 1 inner whorl of 3
  float countDahlia = 44.;  // Dense hypnotic tubular quills
  float countPass = 20.;    // 2 tiers of 5 wide + inner accent whorl
  float countOrchid = 12.;  // 2 nested bilateral faces
  float countPeony = 36.;   // Lush irregular tissue tiers
  float activeCount = countRose * sp.rose + countLily * sp.lily + countDahlia * sp.dahlia
                    + countPass * sp.passion + countOrchid * sp.orchid + countPeony * sp.peony;
  P.used = smoothstep(activeCount + 1.0, activeCount - 1.0, fi);

  P.ringNorm = pow(clamp(fi / max(1., activeCount - 1.), 0., 1.), mix(0.88, 1.08, sp.rose + sp.peony));
  P.band = clamp(P.ringNorm * 0.86 + 0.06 + (P.seed - 0.5) * 0.08, 0.02, 0.98);
  P.heardVal = heard(P.band, 0.06 + P.ringNorm * 0.28);

  // Kick breathing wave travelling outward from the center!
  float wavePos = clamp(1. - kick * 0.9, 0., 1.2);
  float ringRipple = exp(-pow((P.ringNorm - (1. - wavePos)) / 0.28, 2.)) * kick;
  kickWave = clamp(uBreath * 0.7 + ringRipple * 1.1, 0., 1.6);

  // --- Angles per species ---
  float aRose = golden + (P.seed - 0.5) * 0.22;
  float lilyWhorl = floor(fi / 3.);
  float lilyIdx = mod(fi, 3.);
  float aLily = (lilyIdx / 3.) * 6.283185 + lilyWhorl * 1.047198 + (P.seed - 0.5) * 0.09;
  float aDahlia = golden + (P.seed - 0.5) * 0.05;
  float passTier = floor(fi / 5.);
  float passIdx = mod(fi, 5.);
  float aPass = (passIdx / 5.) * 6.283185 + passTier * 0.628318 + (P.seed - 0.5) * 0.05;

  float orchFace = floor(fi / 6.);
  float orchPart = mod(fi, 6.);
  P.orchidRole = orchPart;
  float aOrch = 1.5708;
  if (orchPart > 0.5 && orchPart < 1.5) aOrch = 0.22;
  else if (orchPart > 1.5 && orchPart < 2.5) aOrch = 2.92;
  else if (orchPart > 2.5 && orchPart < 3.5) aOrch = -0.66;
  else if (orchPart > 3.5 && orchPart < 4.5) aOrch = -2.48;
  else if (orchPart >= 4.5) aOrch = -1.5708;
  aOrch += orchFace * 0.16 + (P.seed - 0.5) * 0.09;
  float aPeony = golden + sin(fi * 0.85) * 0.32 + (P.seed - 0.5) * 0.24;

  P.angle = aRose * sp.rose + aLily * sp.lily + aDahlia * sp.dahlia
          + aPass * sp.passion + aOrch * sp.orchid + aPeony * sp.peony;

  // --- Proportions ---
  float rGrow = 0.38 + 0.68 * P.ringNorm;
  float wRose = 0.42 * (0.62 + 0.52 * P.ringNorm);
  float lRose = 0.68 * rGrow;
  float wLily = 0.22 * (0.85 + 0.22 * P.ringNorm);
  float lLily = 1.18 * (0.84 + 0.24 * (1. - step(6., fi)));
  float wDahlia = 0.125 * (0.72 + 0.42 * P.ringNorm);
  float lDahlia = 0.88 * (0.38 + 0.72 * P.ringNorm);
  float wPass = 0.25 * (0.80 + 0.25 * smoothstep(5., 15., fi));
  float lPass = 0.96 * (0.82 + 0.20 * (1. - passTier * 0.20));
  float isLip = step(4.5, orchPart);
  float isWing = step(0.5, orchPart) * step(orchPart, 2.5);
  float wOrch = mix(0.28, mix(0.46, 0.40, isLip), max(isWing, isLip));
  float lOrch = mix(0.92, mix(1.02, 0.68, isLip), max(isWing, isLip)) * (1. - orchFace * 0.22);
  float wPeony = 0.50 * (0.62 + 0.52 * P.ringNorm);
  float lPeony = 0.84 * (0.46 + 0.62 * P.ringNorm);

  P.widthScale = (wRose * sp.rose + wLily * sp.lily + wDahlia * sp.dahlia
                + wPass * sp.passion + wOrch * sp.orchid + wPeony * sp.peony) * (0.84 + 0.32 * P.seed);
  P.lenScale = (lRose * sp.rose + lLily * sp.lily + lDahlia * sp.dahlia
              + lPass * sp.passion + lOrch * sp.orchid + lPeony * sp.peony) * (0.84 + 0.30 * P.seed2);

  // Polar opening angle (0 = tight bud forward, PI/2 = flat, >PI/2 = eerily over-opened!)
  float openBase = mix(0.26, 1.54, pow(P.ringNorm, 0.74)) * G.bloom;
  float spOpenMul = 1.02 * sp.rose + 1.24 * sp.lily + 0.94 * sp.dahlia + 1.22 * sp.passion + 1.04 * sp.orchid + 1.06 * sp.peony;
  openBase *= spOpenMul;
  // Strong kick inhale / exhale breathing shape change!
  openBase += P.heardVal.y * 0.36 + P.heardVal.x * 0.08 - kickWave * 0.42 * (1. - P.ringNorm * 0.4);
  openBase = clamp(openBase, 0.08, 2.32);
  openBase = mix(openBase, max(0.32, openBase * 0.68), sp.orchid * isLip);
  // Tremble during build-up tension.
  openBase += sin(time * 43. + fi * 2.1 + G.genId * 3.1) * uTight * uTight * 0.05;
  P.openBase = openBase;
  P.bloom = G.bloom;

  P.curl = (0.78 * sp.rose + 0.95 * sp.lily + 0.10 * sp.dahlia + 0.38 * sp.passion + (0.48 + 0.55 * isLip) * sp.orchid + 0.45 * sp.peony);
  P.curl *= (0.75 + 0.52 * P.seed2) * (0.32 + 0.78 * smoothstep(0.15, 1.15, G.bloom));
  P.cup = (0.34 * sp.rose + 0.10 * sp.lily + 0.58 * sp.dahlia + 0.08 * sp.passion + (0.18 + 0.45 * isLip) * sp.orchid + 0.28 * sp.peony);
  P.flute = (0.06 * sp.rose + 0.18 * sp.lily + 0.52 * sp.dahlia + 0.08 * sp.passion + 0.12 * sp.orchid + 0.14 * sp.peony);
  P.ruffleAmp = (0.055 * sp.rose + 0.058 * sp.lily + 0.012 * sp.dahlia + 0.032 * sp.passion + (0.03 + 0.09 * isLip) * sp.orchid + 0.12 * sp.peony);
  P.ruffleFreq = (3.8 * sp.rose + 5.2 * sp.lily + 2.0 * sp.dahlia + 4.2 * sp.passion + 6.5 * sp.orchid + 7.8 * sp.peony) * (0.85 + 0.35 * P.seed);
  P.notch = 0.09 * sp.rose + 0.0 * sp.lily + 0.02 * sp.dahlia + 0.0 * sp.passion + 0.06 * isLip * sp.orchid + 0.16 * sp.peony;
  P.twist = (P.seed - 0.5) * (0.34 * sp.rose + 0.26 * sp.lily + 0.16 * sp.dahlia + 0.20 * sp.passion + 0.28 * sp.orchid + 0.45 * sp.peony);
  P.asymmetry = (P.seed2 - 0.5) * 0.28;
  return P;
}

vec3 petalLocal(float u, float v, PetalInfo P, Species sp) {
  float uSafe = clamp(u, 0.001, 0.999);
  float wRose = sin(pow(uSafe, 0.54) * 3.14159) * (0.72 + 0.44 * smoothstep(0.32, 0.84, uSafe));
  float wLily = pow(sin(pow(uSafe, 0.72) * 3.14159), 0.78) * (1. - 0.22 * uSafe * uSafe);
  float wDahlia = pow(sin(pow(uSafe, 0.65) * 3.14159), 0.56) * (0.74 + 0.36 * uSafe);
  float wPass = pow(sin(pow(uSafe, 0.62) * 3.14159), 0.64);
  float isLip = step(4.5, P.orchidRole);
  float wOrch = mix(pow(sin(pow(uSafe, 0.60) * 3.14159), 0.66), sin(pow(uSafe, 0.46) * 3.14159) * (0.70 + 0.55 * sin(uSafe * 3.14159)), isLip);
  float wPeony = sin(pow(uSafe, 0.52) * 3.14159) * (0.82 + 0.30 * sin(uSafe * 6.283 + P.seed * 6.28) * 0.28);

  float w = wRose * sp.rose + wLily * sp.lily + wDahlia * sp.dahlia
          + wPass * sp.passion + wOrch * sp.orchid + wPeony * sp.peony;
  // Taper cleanly to stem base so no boxy rectangle edges appear near center.
  w *= smoothstep(0., 0.14, uSafe);
  float x = (v + P.asymmetry * uSafe * uSafe) * w * P.widthScale;

  float tipRuffle = P.notch * smoothstep(0.72, 1., uSafe) * (sin(v * 9.5 + P.seed * 12.) * 0.48 - 0.55 * exp(-v * v * 12.));
  float len = P.lenScale * (uSafe + tipRuffle * 0.35);

  float theta = P.openBase * (0.42 + 0.58 * uSafe) + P.curl * pow(uSafe, 2.2);
  float noteBend = heard(P.band, uSafe * 0.36).y * 0.26 * uSafe * uSafe;
  theta += noteBend;

  // Keep slight gap around moist dark eye/mouth center.
  float rBase = 0.115 + 0.16 * P.ringNorm;
  rBase = mix(rBase, 0.065, sp.orchid * isLip);
  float radial = rBase + len * sin(theta * 0.92);
  float zSpine = len * cos(theta * 0.92);

  float absV = abs(v);
  float cup = P.cup * (v * v) * sin(uSafe * 2.8) * (1. - 0.45 * smoothstep(0.70, 1., uSafe) * sp.rose);
  float keel = -P.flute * (1. - exp(-v * v * 16.)) * (0.5 + 0.5 * sin(uSafe * 3.14159));
  // Signature rose rolled glass edge!
  float roseRoll = sp.rose * smoothstep(0.52, 1., uSafe) * pow(absV, 2.1) * 0.22 * (0.45 + 0.55 * P.bloom);
  float marginMask = pow(absV, 1.35) * smoothstep(0.16, 0.92, uSafe);
  float ruffle = sin(uSafe * P.ruffleFreq * 3.14159 + v * 2.4 + P.seed * 6.28 + time * 0.55) * P.ruffleAmp * marginMask;
  ruffle += sin(uSafe * P.ruffleFreq * 6.4 + P.seed2 * 18. - time * 0.4) * P.ruffleAmp * 0.40 * marginMask;
  float tw = P.twist * uSafe * v * 0.26;

  float bendOut = cup + keel + roseRoll + ruffle + tw;
  radial += bendOut * cos(theta);
  zSpine -= bendOut * sin(theta);

  float ca = cos(P.angle), sa = sin(P.angle);
  return vec3(radial * ca - x * sa, radial * sa + x * ca, zSpine);
}

vec3 filamentLocal(int fIdx, float s, GenPose G, out float band, out float isCorona, out float seedOut) {
  Species sp = G.sp;
  float fi = float(fIdx);
  float seed1 = ghash(G.genId * 19.3 + fi, 131.);
  float seed2 = ghash(G.genId * 31.7 + fi, 173.);
  seedOut = seed1;

  isCorona = smoothstep(0.25, 0.75, sp.passion);
  float activeF = 16. * sp.rose + 6. * sp.lily + 20. * sp.dahlia + 48. * sp.passion + 5. * sp.orchid + 28. * sp.peony;
  if (fi > activeF) return vec3(0.);

  float phi = fi / max(1., activeF) * 6.283185 + ghash(G.genId, 211.) * 6.28 + (seed1 - 0.5) * 0.20;
  phi += sp.lily * 0.5236;
  band = clamp(fract(fi * 0.173 + seed2 * 0.4) * 0.85 + 0.12, 0.08, 0.98);
  vec2 h = heard(band, s * 0.35);

  float baseR = 0.11 * sp.rose + 0.095 * sp.lily + 0.18 * sp.dahlia + 0.19 * sp.passion + 0.055 * sp.orchid + 0.14 * sp.peony;
  float len = (0.40 * sp.rose + 1.08 * sp.lily + 0.32 * sp.dahlia + 0.76 * sp.passion + 0.38 * sp.orchid + 0.42 * sp.peony) * (0.78 + 0.44 * seed2);
  len *= mix(1., 0.52, uTight) * (1. + uDropBurst * 0.42);

  // Two distinct creepy insect-leg joints curling asynchronously.
  float slowA = time * (0.52 + 0.48 * seed1) + seed2 * 6.28 + G.genId * 1.7;
  float slowB = time * (0.87 + 0.60 * seed2) + seed1 * 6.28;
  float joint1 = smoothstep(0.28, 0.40, s) * (0.28 * sin(slowA) + h.y * 0.34);
  float joint2 = smoothstep(0.66, 0.80, s) * (0.38 * cos(slowB) - 0.22 + h.y * 0.28);

  float flare = mix(0.32 + 0.46 * isCorona, 0.09, uTight) + uDropBurst * 0.62;
  flare += uBreath * 0.16 * sin(s * 3.14159);
  float tremble = sin(time * 49. + fi * 2.7) * uTight * uTight * 0.05;
  float ciliaWave = isCorona * sin(s * 11.5 - travel * 2.6 + phi * 3. + seed1 * 6.28) * 0.095 * s;

  float radial = baseR + len * pow(s, 0.82) * flare + joint1 * 0.14 - joint2 * 0.10 + tremble;
  float z = len * s * (1. - 0.38 * isCorona) * mix(0.95, 0.62, flare * 0.55) + sin(s * 2.6) * 0.06;
  float az = phi + ciliaWave + (joint1 - joint2) * 0.28 * (seed1 > 0.5 ? 1. : -1.);
  return vec3(cos(az) * radial, sin(az) * radial, z);
}

out vec2 vUv;
out vec3 vNormal;
out vec3 vWorld;
out float vRing;
out float vBand;
out float vSeed;
out float vFade;
out float vFocusZ;
out float vKickWave;
out float vHeardY;
out float vOrchidLip;
out float vLoose;
out float vDensity;
out vec4 vSp1;
out vec2 vSp2;

void main() {
  int inst = gl_InstanceID;
  int vi = gl_VertexID;
  int iu = vi % (32 + 1);
  int iv = vi / (32 + 1);
  float u = float(iu) / 32.;
  float v = (float(iv) / 20.) * 2. - 1.;

  bool isLoose = inst >= 192;
  int slot = isLoose ? 0 : inst / 48;
  int pIdx = isLoose ? (inst - 192) : (inst % 48);

  GenPose G = getGenPose(isLoose ? 1 : slot);
  float kickWave = 0.;
  PetalInfo P;
  vec3 worldPos;
  vec3 nWorld;
  float fade;

  if (!isLoose) {
    P = getPetalInfo(pIdx, G, kickWave);
    fade = G.fade * P.used;
    if (fade < 0.004) {
      gl_Position = vec4(2., 2., 2., 1.);
      vFade = 0.;
      return;
    }
    vec3 lp = petalLocal(u, v, P, G.sp);
    float eps = 0.025;
    vec3 lu = petalLocal(min(1., u + eps), v, P, G.sp) - petalLocal(max(0., u - eps), v, P, G.sp);
    vec3 lv = petalLocal(u, min(1., v + eps), P, G.sp) - petalLocal(u, max(-1., v - eps), P, G.sp);
    vec3 ln = cross(lu, lv);
    float nLen = length(ln);
    ln = nLen > 1e-6 ? ln / nLen : vec3(0., 0., 1.);

    worldPos = applyGenPose(lp, G);
    nWorld = ln;
    nWorld.xy = turn(G.roll) * nWorld.xy;
    nWorld.yz = turn(G.tiltX) * nWorld.yz;
    nWorld.xz = turn(G.tiltY) * nWorld.xz;
  } else {
    float fi = float(pIdx);
    float s1 = uhash(uint(pIdx) * 747796405u + 101u);
    float s2 = uhash(uint(pIdx) * 2891336453u + 211u);
    float s3 = uhash(uint(pIdx) * 1013904223u + 307u);
    float stray = step(0.82, s1);
    float burst = max(uTear, stray * 0.42);
    if (burst < 0.02) {
      gl_Position = vec4(2., 2., 2., 1.);
      vFade = 0.;
      return;
    }
    float life = fract(s2 + time * (0.038 + 0.055 * s3) * stray + (1. - uTear) * 0.14 * (1. - stray));
    float flight = (1. - uTear) * (1. - stray) + life * stray;
    G.scale = 0.42 + 0.42 * s1;
    P = getPetalInfo(int(mod(fi * 3., 16.)), G, kickWave);
    P.widthScale *= 0.80;
    P.lenScale *= 0.88;
    P.used = 1.;
    P.densityNorm = 0.58;
    vec3 lp = petalLocal(u, v, P, G.sp);
    float eps = 0.03;
    vec3 lu = petalLocal(min(1., u + eps), v, P, G.sp) - lp;
    vec3 lv = petalLocal(u, min(1., v + eps), P, G.sp) - lp;
    vec3 ln = cross(lu, lv);
    float nLen = length(ln);
    ln = nLen > 1e-6 ? ln / nLen : vec3(0., 0., 1.);

    float rx = s1 * 6.28 + flight * (2.2 + 3.5 * s2);
    float ry = s2 * 6.28 + flight * (1.8 + 2.9 * s3);
    float rz = s3 * 6.28 + flight * (2.5 + 3.1 * s1);
    lp.yz = turn(rx) * lp.yz; ln.yz = turn(rx) * ln.yz;
    lp.xz = turn(ry) * lp.xz; ln.xz = turn(ry) * ln.xz;
    lp.xy = turn(rz) * lp.xy; ln.xy = turn(rz) * ln.xy;

    float ang = s1 * 6.283185 + s2 * 1.4;
    float spreadR = (0.45 + 1.85 * pow(flight, 0.72)) * (0.65 + 0.65 * s3);
    vec3 center = vec3(
      cos(ang) * spreadR,
      sin(ang) * spreadR * 0.78,
      mix(-0.4, 1.85, pow(flight, 0.68))
    );
    worldPos = worldToCam(center + lp * G.scale);
    nWorld = ln;
    fade = smoothstep(0., 0.16, burst) * smoothstep(2.15, 1.15, worldPos.z) * (stray > 0.5 ? sin(life * 3.14159) * 0.45 : smoothstep(0.95, 0.18, flight));
  }

  float depth;
  gl_Position = vec4(projectP(worldPos, depth), 0., 1.);

  vUv = vec2(u, v);
  vNormal = nWorld;
  vWorld = worldPos;
  vRing = P.ringNorm;
  vBand = P.band;
  vSeed = P.seed;
  // Whole-petal smooth fade well before camera near plane prevents sharp clipped edges!
  vFade = fade * smoothstep(2.25, 1.15, worldPos.z);
  vFocusZ = G.focusZ;
  vKickWave = kickWave;
  vHeardY = P.heardVal.y;
  vOrchidLip = G.sp.orchid * step(4.5, P.orchidRole);
  vLoose = isLoose ? 1. : 0.;
  vDensity = P.densityNorm;
  vSp1 = vec4(G.sp.rose, G.sp.lily, G.sp.dahlia, G.sp.passion);
  vSp2 = vec2(G.sp.orchid, G.sp.peony);
}
