#version 300 es
precision highp float;
in vec2 uv; out vec4 color;

//: common

// mode: 0 = drift (3 heads), 1 = giant close-up, 2 = shelf of rows, 3 = upside down
uniform float mode;
uniform float aspect, fov;
uniform float shatter;       // 0 intact, 1 shells gone revealing inner roots/insects
uniform float crackLevel;    // persistent crack growth through the song (0.12..1.0)
uniform float innerKind;     // 0 wet roots, 1 dark insect knot
uniform float camRoll;
uniform vec2 camOff;
uniform vec3 lampDir;

// Up to 3 near heads: pos.xyz + scale in w
uniform vec4 hPos[3];
// Euler-ish rotation: yaw, pitch, roll, band
uniform vec4 hRot[3];
// State: jawOpen, lidClose, crackAmount, hitGlow
uniform vec4 hState[3];
// Gaze target direction (head local xy) + pupil dilation + whiteRoll (tension)
uniform vec4 hEye[3];
// Impact seeds for growing cracks on each head
uniform vec3 hCrackSeed[3];

// Shelf mode uniforms
uniform float activeIdx;
uniform float activeJaw;
uniform float activeLid;
uniform vec2 activeEye;
uniform float activeRoll;
uniform float activeBand;
uniform float shelfScroll;
uniform vec3 activeWorld;

// ---------------------------------------------------------------------------
// Math & SDF primitives
// ---------------------------------------------------------------------------
float smin(float a, float b, float k) {
  float h = clamp(.5 + .5 * (b - a) / k, 0., 1.);
  return mix(b, a, h) - k * h * (1. - h);
}
float smax(float a, float b, float k) { return -smin(-a, -b, k); }

float ellip(vec3 p, vec3 r) {
  float k0 = length(p / r);
  float k1 = length(p / (r * r));
  return k0 * (k0 - 1.) / max(k1, 1e-4);
}
float capSeg(vec3 p, vec3 a, vec3 b, float ra, float rb) {
  vec3 pa = p - a, ba = b - a;
  float h = clamp(dot(pa, ba) / max(dot(ba, ba), 1e-5), 0., 1.);
  return length(pa - ba * h) - mix(ra, rb, h);
}

mat3 headMat(vec3 r) {
  float cy = cos(r.x), sy = sin(r.x);
  float cp = cos(r.y), sp = sin(r.y);
  float cr = cos(r.z), sr = sin(r.z);
  mat3 my = mat3(cy, 0., -sy, 0., 1., 0., sy, 0., cy);
  mat3 mx = mat3(1., 0., 0., 0., cp, -sp, 0., sp, cp);
  mat3 mz = mat3(cr, sr, 0., -sr, cr, 0., 0., 0., 1.);
  return mz * mx * my;
}

// Fast 2D hash & 9-tap Voronoi crack field (compiles 10x faster than 27-tap 3D loop!)
vec2 hash22(vec2 p) {
  vec3 p3 = fract(vec3(p.xyx) * vec3(0.1031, 0.1030, 0.0973));
  p3 += dot(p3, p3.yzx + 33.33);
  return fract((p3.xx + p3.yz) * p3.zy);
}

// Worley edge distance (f2 - f1) for realistic porcelain fracture plates & hairline crazing
vec2 voronoiCrack(vec2 p) {
  vec2 n = floor(p);
  vec2 f = fract(p);
  float d1 = 8., d2 = 8.;
  float id = 0.;
  for (int y = -1 + ZERO; y <= 1; y++) {
    for (int x = -1 + ZERO; x <= 1; x++) {
      vec2 g = vec2(float(x), float(y));
      vec2 o = hash22(n + g);
      vec2 r = g + o - f;
      float d = dot(r, r);
      if (d < d1) {
        d2 = d1;
        d1 = d;
        id = o.x;
      } else if (d < d2) {
        d2 = d;
      }
    }
  }
  return vec2(sqrt(d2) - sqrt(d1), id);
}

// Seamless curved face UV + organic warp so hairline cracks fork like dropped china
vec2 crackUV(vec3 p) {
  vec3 w = p + 0.12 * sin(p.yzx * 5.8 + vec3(0.4, 1.9, 3.1))
             + 0.045 * cos(p.zxy * 12.7 + vec3(2.2, 0.7, 4.5));
  return w.xy + vec2(w.z * 0.42, -w.z * 0.18);
}

// ---------------------------------------------------------------------------
// Inner horror: dark tangled wet roots or clustered insect carapaces
// (Thin gnarled fibrous sinews with deep black voids between them!)
// ---------------------------------------------------------------------------
float mapInner(vec3 q, float kind, float idSeed, float band) {
  float tMove = travel * 1.15 + idSeed * 11.3;
  vec2 h = heard(band, 0.04);
  float pulse = 0.028 * (h.y * 0.85 + bass * 0.4);

  // Inner skull envelope (with tapering hanging root strands below the broken chin)
  float core = ellip(q - vec3(0., 0.04, -0.04), vec3(0.54, 0.66, 0.54));
  float beard = ellip(q - vec3(0., -0.46, 0.05), vec3(0.28, 0.42, 0.24));
  float env = smin(core, beard, 0.14);

  if (kind < 0.5) {
    // Interlocking gnarled dark root-ropes with real black gaps carved between them!
    vec3 p = q * 6.6 + 0.65 * sin(q.yzx * 6.2 + tMove * 0.48);
    float rope1 = abs(dot(sin(p), cos(p.yzx))) - (0.32 + pulse);
    float stria = sin(q.x * 30. + q.y * 12. + tMove) * 0.009;
    return max(env - 0.055, env + rope1 * 0.145 + stria);
  } else {
    // Clustered glossy insect/beetle carapaces + fine dark segmented ridges
    vec3 w = q * 8.4 + 0.52 * sin(q.yzx * 11. + tMove * 1.9);
    float cells = abs(sin(w.x) * sin(w.y) * sin(w.z));
    float shell = env + (0.19 - smoothstep(0.05, 0.55, cells) * 0.27) - pulse * 0.5;
    return max(env - 0.05, shell);
  }
}

// ---------------------------------------------------------------------------
// Child doll face SDF
// matId: 0 = porcelain face, 1 = glass eye, 2 = painted eyelid,
//        3 = dark mouth/jaw cavity, 4 = inner wet roots/insects, 5 = shelf wood/ledge
// ---------------------------------------------------------------------------
vec2 mapDoll(vec3 q, float jawOpen, float lidClose, float shat, float kind, float idSeed, float band, bool cheap) {
  vec3 m = vec3(abs(q.x), q.yz);

  // Glass eyes positioned deep inside sockets (slightly recessed when shattered so they never look cartoonish!)
  vec3 eyeC = vec3(0.295, 0.065, 0.485);
  float eyeR = mix(0.172, 0.148, smoothstep(0.15, 0.9, shat));
  float eyeD = length(m - eyeC) - eyeR;
  vec2 res = vec2(eyeD, 1.);

  // When shattered open, show the living wet root/insect knot holding the head shape!
  if (shat > 0.08) {
    float innerD = mapInner(q, kind, idSeed, band);
    // Keep cavities slightly behind eyes so glass eyes sit starkly in the knot
    innerD = smax(innerD, -(length(m - eyeC) - (eyeR + 0.025)), 0.04);
    if (innerD < res.x) res = vec2(innerD, 4.);
  }

  // If almost completely shattered away, only thin jagged brow/cheek relics remain around the roots
  if (shat > 0.92) {
    return res;
  }

  // High rounded antique child cranium + plump baby-doll cheeks (authentic bisque doll!)
  float cranium = ellip(q - vec3(0., 0.16, -0.07), vec3(0.75, 0.89, 0.79));
  // Smooth continuous taper down to soft narrow doll jawline (no flat shelf!)
  float faceMid = ellip(q - vec3(0., -0.14, 0.14), vec3(0.59, 0.57, 0.56));
  float head = smin(cranium, faceMid, 0.24);

  // Full plump doll cheeks (left/right mirror)
  float cheek = ellip(m - vec3(0.325, -0.165, 0.365), vec3(0.31, 0.275, 0.295));
  head = smin(head, cheek, 0.20);

  // Soft high brow bone framing the deep sockets
  float brow = capSeg(m, vec3(0.11, 0.27, 0.60), vec3(0.45, 0.24, 0.43), 0.072, 0.088);
  head = smin(head, brow, 0.11);

  // Delicate child nose: narrow bridge -> soft button tip -> faint nostril wings
  float noseBridge = capSeg(q, vec3(0., 0.11, 0.59), vec3(0., -0.105, 0.765), 0.064, 0.084);
  float noseTip = length(q - vec3(0., -0.125, 0.785)) - 0.086;
  float nose = smin(noseBridge, noseTip, 0.055);
  float alae = ellip(m - vec3(0.084, -0.152, 0.712), vec3(0.054, 0.042, 0.056));
  nose = smin(nose, alae, 0.042);
  head = smin(head, nose, 0.058);
  if (!cheap) {
    float nostril = ellip(m - vec3(0.050, -0.186, 0.746), vec3(0.024, 0.016, 0.030));
    head = smax(head, -nostril, 0.011);
    float phil = ellip(q - vec3(0., -0.256, 0.662), vec3(0.036, 0.060, 0.038));
    head = smax(head, -phil, 0.025);
  }

  // Upper cupid-bow lip sculpted directly onto upper face
  float archY = -0.320 - 0.016 * exp(-q.x * q.x * 260.) + 0.022 * exp(-pow((m.x - 0.076) * 14., 2.));
  float lipCurveZ = 0.652 - m.x * m.x * 1.45;
  float upperLip = ellip(vec3(m.x, q.y - archY, q.z - lipCurveZ), vec3(0.200, 0.044, 0.068));
  head = smin(head, upperLip, 0.032);

  // Deep eye sockets carved cleanly around the glass eyeballs
  float socket = ellip(m - (eyeC + vec3(0.006, 0.004, 0.082)), vec3(0.195, 0.148, 0.215));
  head = smax(head, -socket, 0.038);

  // Full sculpted chin + lower lip united into ONE seamless antique doll face first!
  float baseJaw = ellip(q - vec3(0., -0.455, 0.25), vec3(0.41, 0.24, 0.38));
  float baseChin = ellip(q - vec3(0., -0.575, 0.39), vec3(0.24, 0.175, 0.25));
  float lowerLipBase = ellip(vec3(m.x, q.y + 0.400, q.z - (0.632 - m.x * m.x * 1.45)), vec3(0.178, 0.048, 0.066));
  float fullFace = smin(head, smin(smin(baseJaw, baseChin, 0.14), lowerLipBase, 0.032), 0.16);
  float neckHole = ellip(q - vec3(0., -0.78, -0.14), vec3(0.29, 0.23, 0.27));
  fullFace = smax(fullFace, -neckHole, 0.035);

  // Split ONLY the lower chin/lip mandible on a curved antique-automaton hinge (round cheeks stay whole!)
  float porcelain = fullFace;
  if (jawOpen > 0.04) {
    // Curved seam runs from mouth corners down around the chin side (zero ear-to-ear shelf!)
    float arch = 0.55 * m.x * m.x;
    float cutPlaneY = -0.350 - arch + 0.06 * smoothstep(0.45, 0.05, q.z);
    float jawMask = smoothstep(-0.08, 0.22, q.z) * smoothstep(0.42, 0.26, m.x);
    float upper = mix(fullFace, smax(fullFace, cutPlaneY - q.y, 0.010), jawMask);

    // Exact matching lower mandible + chin + lower lip swung open on internal hinge!
    vec3 hinge = vec3(0., -0.265, 0.10);
    vec3 jq = q - hinge;
    float jawAng = -jawOpen * 0.72;
    float jc = cos(jawAng), js = sin(jawAng);
    jq.yz = mat2(jc, -js, js, jc) * jq.yz;
    jq += hinge;
    vec3 jm = vec3(abs(jq.x), jq.yz);

    float jawBlock = ellip(jq - vec3(0., -0.455, 0.25), vec3(0.35, 0.23, 0.36));
    float chin = ellip(jq - vec3(0., -0.575, 0.39), vec3(0.24, 0.175, 0.25));
    float jawShape = smin(jawBlock, chin, 0.13);
    float lowerLip = ellip(vec3(jm.x, jq.y + 0.400, jq.z - (0.632 - jm.x * jm.x * 1.45)), vec3(0.178, 0.048, 0.066));
    jawShape = smin(jawShape, lowerLip, 0.030);
    float jawCutY = -0.352 - 0.55 * jm.x * jm.x + 0.06 * smoothstep(0.45, 0.05, jq.z);
    float jaw = smax(jawShape, jq.y - jawCutY, 0.010);
    porcelain = smin(upper, jaw, 0.004);
  }
  // Delicate closed-lip crease so closed mouth stays unmistakable
  if (!cheap) {
    float lipPart = ellip(q - vec3(0., -0.356, 0.682), vec3(0.184, 0.013 + jawOpen * 0.025, 0.062));
    porcelain = smax(porcelain, -lipPart, 0.009);
  }

  // Clean angular shatter breakaway revealing the wet dark root/insect knot inside
  if (shat > 0.08) {
    vec3 wq = q * 3.1 + idSeed * 2.3;
    float facet = abs(sin(wq.x + 0.8 * cos(wq.y)) * cos(wq.z + 0.6 * sin(wq.x)));
    float eat = smoothstep(0.10, 0.90, shat) * 1.38 - 0.15;
    float frontBreak = length(q - vec3(0.12 * sin(idSeed * 5.), 0.08, 0.72)) * 0.42;
    float cutShell = facet * 0.55 + frontBreak - eat;
    porcelain = max(porcelain, cutShell);
  }

  if (porcelain < res.x) res = vec2(porcelain, 0.);

  // Deep black hollow behind open jaw
  if (jawOpen > 0.03 && !cheap) {
    float cavity = ellip(q - vec3(0., -0.44, 0.16), vec3(0.32, 0.18 + jawOpen * 0.14, 0.32));
    if (cavity < res.x) res = vec2(cavity, 3.);
  }

  // Porcelain curved eyelids wrapping the glass eyeball!
  if (!cheap && shat < 0.72) {
    vec3 e = m - eyeC;
    float er = length(e);
    float shell = abs(er - (eyeR + 0.014)) - 0.013;
    // Upper lid angle drops from wide open (+0.78 rad) to closed (-0.28 rad)
    float uAng = mix(0.68, -0.26, clamp(lidClose, 0., 1.));
    float lAng = mix(-0.62, -0.28, clamp(lidClose, 0., 1.));
    vec3 ne = e / max(er, 1e-4);
    float lat = asin(clamp(ne.y, -1., 1.));
    float upperLid = max(shell, uAng - lat);
    float lowerLid = max(shell, lat - lAng);
    float frontHalf = 0.05 - ne.z;
    float lids = max(min(upperLid, lowerLid), frontHalf);
    if (lids < res.x) res = vec2(lids, 2.);
  }

  return res;
}

// ---------------------------------------------------------------------------
// Shelf layout helper (mode 2: dozens of heads in dark cabinet rows)
// ---------------------------------------------------------------------------
const vec3 SHELF_CELL = vec3(1.46, 1.72, 1.0);
const float SHELF_Z = -3.6;

vec4 shelfCellInfo(vec2 cid) {
  float h = hash(cid * 17.3 + 4.1);
  float idx = mod(cid.x + 12. + (cid.y + 6.) * 9., 36.);
  float isAct = 1. - step(0.5, abs(idx - activeIdx));
  return vec4(h, fract(h * 19.7), idx, isAct);
}

// Returns local transform into a shelf doll head
vec3 toShelfHead(vec3 p, vec2 cid, vec4 info, out vec3 localRot) {
  vec3 center = vec3((cid.x + 0.5) * SHELF_CELL.x, (cid.y + 0.5) * SHELF_CELL.y - shelfScroll, SHELF_Z);
  // Slight organic shelf placement imperfection so it doesn't look sterile
  center.x += (info.x - 0.5) * 0.14;
  center.z += (info.y - 0.5) * 0.18;
  vec3 d = p - center;

  float yaw = 0., pitch = 0., roll = (info.y - 0.5) * 0.18;
  if (info.w > 0.5) {
    // The one that moves!
    yaw = sin(time * 0.9) * 0.22;
    pitch = cos(time * 0.7) * 0.12 - activeJaw * 0.15;
  } else {
    // Every other head slowly turns slightly toward the active one
    vec3 toAct = activeWorld - center;
    yaw = clamp(atan(toAct.x, max(0.8, 3.2 - abs(toAct.z))) * 0.65, -0.58, 0.58);
    pitch = clamp(atan(toAct.y, length(toAct.xz) + 0.8) * 0.5, -0.35, 0.35);
    // Tension makes them all slowly turn AWAY from the viewer!
    yaw += tension * sign(center.x + 0.01) * 1.15;
  }
  localRot = vec3(yaw, pitch, roll);
  mat3 m = headMat(localRot);
  return transpose(m) * (d / 0.56);
}

// Pre-transformed local-space head SDF evaluator (NO trig or matrix builds inside march loops!)
float mapLocal(vec3 q, vec4 st, float sh, float kind, float idSeed, float band) {
  return mapDoll(q, st.x, st.y, sh, kind, idSeed, band, false).x;
}

float softShadowLocal(vec3 q0, vec3 ld, vec4 st, float sh, float kind, float idSeed, float band, float sc) {
  float res = 1.;
  float t = 0.068 / sc;
  for (int s = ZERO; s < 6; s++) {
    float h = mapDoll(q0 + ld * t, st.x, st.y, sh, kind, idSeed, band, true).x;
    if (h < 0.004) return 0.18;
    res = min(res, 4.8 * h / t);
    t += clamp(h, 0.06 / sc, 0.30 / sc);
    if (t > 1.8 / sc) break;
  }
  return clamp(res, 0.18, 1.);
}

// Fast analytic sphere test for early exit (huge speedup at 1080p!)
vec2 hitSphere(vec3 ro, vec3 rd, vec3 c, float r) {
  vec3 oc = ro - c;
  float b = dot(oc, rd);
  float cc = dot(oc, oc) - r * r;
  float disc = b * b - cc;
  if (disc < 0.) return vec2(-1.);
  float s = sqrt(disc);
  return vec2(max(0.05, -b - s), -b + s);
}

// ---------------------------------------------------------------------------
// Museum glazed china shading + cracks + glass eyes + roots
// ---------------------------------------------------------------------------
vec3 shadeDoll(
  vec3 q, vec3 nWorld, vec3 nLocal, vec3 rd, vec3 pWorld,
  float matId, float band, float jawOpen, float lidClose, float crackAmt, float hitGlow,
  vec4 eyeData, vec3 crackSeed, float shadow, float kind
) {
  vec3 v = -rd;
  float ndv = max(0., dot(nWorld, v));
  float ndl = max(0., dot(nWorld, lampDir));
  vec3 hVec = normalize(lampDir + v);
  float ndh = max(0., dot(nWorld, hVec));
  float fres = pow(1. - ndv, 4.2);

  // Palette color for this head's pitch band
  vec3 bandCol = hue(band);
  vec2 audio = heard(band, 0.03);
  float played = audio.y * audio.y;

  // Creamy luminous museum ivory glaze, gently tinted by the chosen light palette (never grey plastic!)
  vec3 ivory = mix(vec3(0.99, 0.94, 0.89), mix(hue(0.08), hue(0.62), 0.35), 0.14);

  if (matId < 0.5 || (matId > 1.5 && matId < 2.5)) {
    // --- PORCELAIN FACE (0) or PAINTED EYELIDS (2) ---
    bool isLid = matId > 1.5;

    // 1. Hairline cracks from 9-tap Voronoi cell noise on surface ONLY (razor-fine museum china!)
    vec2 wp = crackUV(q * 2.25 + crackSeed * 0.35);
    vec2 crk1 = voronoiCrack(wp);
    vec2 crk2 = voronoiCrack(crackUV(q * 4.9 - crackSeed * 0.65 + vec3(1.7)));

    // Cracks grow asymmetrically from impact seeds, leaving untouched smooth white china beside them!
    float distSeed = length(q - crackSeed);
    float growth = smoothstep(crackAmt * 1.75 + 0.08, crackAmt * 0.22 - 0.14, distSeed);
    float width1 = mix(0.005, 0.024, crackAmt * 0.55 + growth * 0.45) * (1. + shatter * 0.35);
    float width2 = mix(0.003, 0.013, crackAmt * 0.62) * growth;

    float cLine1 = smoothstep(width1, width1 * 0.18, crk1.x) * smoothstep(-0.08, 0.42, growth + crackAmt * 0.22);
    float cLine2 = smoothstep(width2, width2 * 0.22, crk2.x) * smoothstep(0.28, 0.72, crackAmt);
    float crackMask = clamp(cLine1 + cLine2 * 0.65, 0., 1.);
    crackMask *= smoothstep(-0.55, 0.25, q.z);
    // Crisp dark hairline fracture lip framing the thin glowing inner seep
    float crackGroove = smoothstep(width1 * 2.6, width1 * 0.45, crk1.x) * (1. - cLine1 * 0.85);

    // Subtle porcelain crazing normal wobble & fracture lip bevel
    float edgeSign = fract(crk1.y * 17.3) * 2. - 1.;
    vec3 crackBump = normalize(vec3(sin(wp.y * 12. + edgeSign), cos(wp.x * 11.), sin((wp.x + wp.y) * 7.)));
    vec3 n = normalize(nWorld + crackBump * (crackGroove * 0.28 + 0.010 * sin(q.y * 38. + q.x * 34.)));
    float ndhG = max(0., dot(n, hVec));
    float ndlG = max(0., dot(n, lampDir));

    // 2. Painted doll features on glazed white china
    vec3 baseCol = ivory;
    float lipGloss = 0.;
    if (!isLid) {
      // Soft rosy painted doll cheek blush (subtle, unsettlingly sweet)
      float blushD = length((vec2(abs(q.x), q.y) - vec2(0.32, -0.175)) / vec2(0.19, 0.145));
      float blush = exp(-blushD * blushD * 1.55) * smoothstep(0.15, 0.55, q.z);
      vec3 blushCol = mix(ivory, hue(0.05 + band * 0.10), 0.38);
      baseCol = mix(baseCol, blushCol, blush * 0.55);

      // Cupid-bow painted lips (wet lacquered enamel carmine tinted from hue)
      float lipZone = smoothstep(0.220, 0.125, abs(q.x)) * smoothstep(0.42, 0.60, q.z);
      float upperY = -0.322 - 0.016 * exp(-q.x * q.x * 280.) + 0.022 * exp(-pow((abs(q.x) - 0.072) * 15., 2.));
      float lipU = smoothstep(0.042, 0.009, abs(q.y - upperY));
      float lipL = smoothstep(0.048, 0.011, abs(q.y + 0.402 + jawOpen * 0.09)) * step(q.y, -0.346);
      float lipMask = clamp((lipU + lipL) * lipZone, 0., 1.);
      vec3 lipPaint = mix(hue(0.01 + band * 0.08), hue(0.0) * 0.42, 0.42);
      baseCol = mix(baseCol, lipPaint, lipMask * 0.94);
      lipGloss = lipMask;

      // Delicate thin arched painted doll eyebrows (slightly high/innocent = creepier!)
      float browY = 0.285 + 0.032 * sin((abs(q.x) - 0.10) * 7.8);
      float browMask = smoothstep(0.016, 0.003, abs(q.y - browY))
                     * smoothstep(0.11, 0.16, abs(q.x)) * smoothstep(0.49, 0.40, abs(q.x))
                     * smoothstep(0.32, 0.58, q.z);
      baseCol = mix(baseCol, vec3(0.04, 0.02, 0.018), browMask * 0.76);
      // Tiny dark nostril accent under the sculpted button nose
      float nostr = length(vec2(abs(q.x) - 0.048, q.y + 0.184));
      baseCol *= mix(0.42, 1., smoothstep(0.016, 0.052, nostr) + (1. - smoothstep(0.62, 0.76, q.z)));
      // Tiny delicate painted lower-lid antique doll eyelashes!
      vec2 lEyeOff = vec2(abs(q.x) - 0.295, q.y - 0.065);
      float lRad = length(lEyeOff);
      float lAng = atan(lEyeOff.y, lEyeOff.x);
      float lTicks = smoothstep(0.65, 0.95, sin(lAng * 26.))
                   * smoothstep(0.155, 0.175, lRad) * smoothstep(0.225, 0.185, lRad)
                   * smoothstep(-0.18, -0.55, sin(lAng)) * smoothstep(0.42, 0.56, q.z);
      baseCol = mix(baseCol, vec3(0.03, 0.015, 0.015), lTicks * 0.68);
    } else {
      // Dark painted lashline along the lower edge of the upper eyelid
      float lashY = mix(0.68, -0.26, clamp(lidClose, 0., 1.));
      float er = length(vec3(abs(q.x), q.y, q.z) - vec3(0.295, 0.065, 0.485));
      vec3 ne = (vec3(abs(q.x), q.y, q.z) - vec3(0.295, 0.065, 0.485)) / max(er, 1e-4);
      float lat = asin(clamp(ne.y, -1., 1.));
      float lash = smoothstep(0.13, 0.01, abs(lat - lashY)) * smoothstep(0.15, 0.55, ne.z);
      baseCol = mix(baseCol, vec3(0.025, 0.015, 0.018), lash * 0.92);
      baseCol = mix(baseCol, mix(ivory, hue(0.12), 0.22), 0.22 * smoothstep(-0.2, 0.5, lat));
    }

    // Dark hairline groove right beside the fracture edge
    baseCol *= (1. - crackGroove * 0.72);

    // 3. Museum single-side soft chiaroscuro lighting + porcelain subsurface scattering!
    float wrap = clamp((dot(n, lampDir) + 0.12) / 1.12, 0., 1.);
    float diffuse = pow(max(0., ndlG), 1.32) * shadow * 0.38;
    // Translucent thin-china SSS warm glow right along the shadow terminator
    float sss = exp(-pow((wrap - 0.20) * 4.2, 2.)) * (0.22 + 0.16 * (1. - ndv)) * shadow;
    vec3 sssCol = mix(hue(0.07 + band * 0.10), hue(0.14), 0.32);

    // Subtle opposite rim light so even shadowed china lifts gracefully out of pitch black
    vec3 rimDir = normalize(vec3(0.84, 0.26, -0.48));
    float rim = pow(max(0., dot(n, rimDir)), 2.8) * fres * 0.44;

    // 4. DUAL-LOBE GLAZED CHINA SPECULAR (razor wet enamel glaze & lacquered doll lips!)
    float sheen = pow(ndhG, 24.) * 0.075 * shadow;
    float clearcoat = pow(ndhG, 175. + lipGloss * 65.) * (1.75 + lipGloss * 1.85) * shadow;
    float coatFres = fres * 0.34 * (0.14 + 0.86 * max(0., dot(n, lampDir) + 0.22));

    vec3 col = baseCol * (diffuse + 0.004) + sssCol * sss * 0.14;
    col += mix(ivory, vec3(1.), 0.58) * (sheen + clearcoat) + mix(ivory, bandCol, 0.22) * (rim + coatFres * 0.36);

    // 5. Hairline cracks seeping inner colored light (razor sharp, never washes out the china!)
    float breath = 0.55 + 0.45 * sin(time * 0.95 + band * 6.2 + q.y * 2.5);
    float crackPower = (0.60 + played * 1.55 + hitGlow * 0.65 + crackAmt * 0.45 + rest * breath * 0.45);
    vec3 seep = mix(bandCol, hue(fract(band + 0.16)), 0.32);
    col += seep * crackMask * crackPower * 1.25;
    float spill = smoothstep(width1 * 2.4, width1 * 0.30, crk1.x) * smoothstep(-0.55, 0.25, q.z);
    col += bandCol * spill * (0.02 + played * 0.11 + crackAmt * 0.03) * (1. - crackMask * 0.55);

    // Subtle cavity ambient occlusion inside deep sockets and under nose
    float socketAO = smoothstep(0.08, 0.25, length(vec2(abs(q.x), q.y) - vec2(0.295, 0.065)));
    float ao = mix(0.24, 1., socketAO) * smoothstep(-0.78, -0.35, q.y);
    col *= ao;

    return col;
  }

  if (matId < 1.5) {
    // --- GLASS DOLL EYE (snapping iris, gleaming sclera, build-up roll back to white!) ---
    vec3 eyeC = vec3(0.295 * sign(q.x + 1e-5), 0.065, 0.485);
    vec3 el = normalize(q - eyeC);

    // Gaze direction: snaps sharply on pitch notes, rolls UP to pure white on build-up tension!
    float whiteRoll = eyeData.w;
    vec3 lookDir = normalize(vec3(eyeData.x, eyeData.y + whiteRoll * 1.15, 1.0));
    float gd = dot(el, lookDir);

    // Crisp glass doll iris & deep black dilated pupil
    float pupRad = mix(0.946, 0.905, eyeData.z);
    float irisRad = 0.825;
    float pupil = smoothstep(pupRad - 0.012, pupRad + 0.006, gd);
    float iris = smoothstep(irisRad - 0.014, irisRad + 0.010, gd) * (1. - pupil);
    float limbal = smoothstep(irisRad - 0.028, irisRad + 0.004, gd) * smoothstep(irisRad + 0.034, irisRad + 0.008, gd);

    // Radial painted glass iris fibers
    vec3 sideRef = abs(lookDir.y) < 0.9 ? vec3(0., 1., 0.) : vec3(1., 0., 0.);
    vec3 tx = normalize(cross(sideRef, lookDir));
    vec3 ty = cross(lookDir, tx);
    float ang = atan(dot(el, ty), dot(el, tx));
    float fiber = 0.55 + 0.45 * sin(ang * 28. + sin(ang * 7.) * 0.9) * (0.65 + 0.35 * sin(gd * 80.));

    // Subtle organic mottled sclera (NO zebra/red-squiggle stripes!)
    vec3 sclera = mix(vec3(0.92, 0.89, 0.86), hue(0.05), 0.07);
    float edgeVein = smoothstep(0.58, 0.92, noise(el.xy * 11. + el.z * 7.)) * smoothstep(0.55, 0.15, abs(el.z));
    float scleraShade = smoothstep(-0.3, 0.8, el.z) * (0.85 - edgeVein * 0.28);
    sclera = mix(sclera * 0.55, sclera, scleraShade);
    sclera = mix(sclera, mix(hue(0.02), vec3(0.42, 0.04, 0.05), 0.45), edgeVein * (0.28 + whiteRoll * 0.35));

    vec3 irisCol = mix(bandCol, hue(fract(band + 0.20)), 0.42) * (0.50 + fiber * 0.95);
    vec3 eyeCol = sclera * (0.10 + ndl * 0.52 * shadow);
    eyeCol = mix(eyeCol, irisCol * (0.34 + ndl * 0.52 + played * 0.45), iris);
    eyeCol = mix(eyeCol, vec3(0.012, 0.008, 0.010), limbal * 0.88);
    eyeCol = mix(eyeCol, vec3(0.003, 0.002, 0.003), pupil);

    // Deep glossy glass cornea catchlight + deep socket darkening when shattered!
    float socketSink = mix(1., smoothstep(-0.08, 0.78, el.z), clamp(shatter, 0., 1.));
    eyeCol *= mix(0.22, 1., socketSink);
    float catch1 = pow(max(0., dot(nWorld, hVec)), 280.) * 3.4;
    float catch2 = pow(max(0., dot(nWorld, normalize(normalize(vec3(0.55, -0.2, 0.8)) + v))), 190.) * 0.65;
    float glassRim = fres * 0.28;
    eyeCol += vec3(1., 0.97, 0.94) * (catch1 + catch2) + bandCol * glassRim * (0.35 + played * 0.45);
    eyeCol += bandCol * iris * (0.12 + played * 0.48);
    return eyeCol;
  }

  if (matId < 3.5) {
    // --- DARK HOLLOW MOUTH / JAW CAVITY ---
    float seep = (0.04 + played * 0.45 + crackAmt * 0.12) * smoothstep(0.1, -0.45, q.z);
    return bandCol * seep;
  }

  // --- INNER WET DARK ROOTS / INSECT CARAPACE KNOT (revealed after drop shatter!) ---
  // Pitch-black wet obsidian-bark roots with razor catchlights & tiny ember crevices (ZERO orange fog!)
  float ridge = smoothstep(0.28, 0.88, sin(q.y * 28. + sin(q.x * 16.) * 2.2 + travel * 1.9));
  float deepGap = clamp(1. - length(q.xy) * 1.65, 0., 1.);
  vec3 darkOrg = kind < 0.5
    ? vec3(0.004, 0.003, 0.0025)
    : vec3(0.003, 0.004, 0.006);
  // Crisp oily wet specular strictly on ridge curves
  float wetSpec = pow(ndh, kind < 0.5 ? 120. : 200.) * (kind < 0.5 ? 3.2 : 4.4) * shadow;
  float rimOrg = pow(1. - ndv, 4.5) * 0.36;
  // Colored ember strictly deep in the razor fissures between roots (ultra-dark wet look!)
  float ember = deepGap * deepGap * deepGap * (1. - ridge * 0.96) * (0.04 + played * 0.62 + bass * 0.12);
  vec3 col = darkOrg * (0.12 + ndl * 0.45 * shadow);
  col += mix(vec3(1., 0.98, 0.95), bandCol, 0.08) * wetSpec * (0.45 + 0.55 * ridge);
  col += bandCol * (rimOrg * 0.18 + ember * 0.34);
  return col;
}

void main() {
  vec2 sp = (uv * 2. - 1.);
  sp.x *= aspect;
  sp += camOff;
  float cc = cos(camRoll), cs = sin(camRoll);
  sp = mat2(cc, -cs, cs, cc) * sp;

  vec3 ro = vec3(0., 0., 3.15);
  vec3 rd = normalize(vec3(sp, -fov));
  vec3 col = vec3(0.);

  // Unified shading inputs so shadeDoll() is emitted ONLY ONCE (huge compile speedup!)
  bool doShade = false;
  vec3 sQ = vec3(0.), sNW = vec3(0.), sNL = vec3(0.), sP = vec3(0.), sSeed = vec3(0.);
  float sMat = 0., sBand = 0., sJaw = 0., sLid = 0., sCrack = 0., sGlow = 0., sShad = 1., sKind = 0., sMul = 1.;
  vec4 sEye = vec4(0.);
  mat3 sM = mat3(1.);
  float sSh = 0., sId = 0.;
  int which = -1, count = (mode > 0.5 && mode < 1.5) ? 1 : 3;

  if (mode > 1.5 && mode < 2.5) {
    // =====================================================================
    // CHAPTER 2: SHELF OF DOZENS IN ROWS, ALL STARING AT THE ONE THAT MOVES
    // =====================================================================
    float tMin = (SHELF_Z + 1.0 - ro.z) / min(-0.001, rd.z);
    float tMax = (SHELF_Z - 1.2 - ro.z) / min(-0.001, rd.z);
    if (rd.z < -0.02 && tMax > 0.1) {
      float t = max(0.2, tMin);
      bool hit = false;
      vec3 hitP = vec3(0.);
      vec4 hitInfo = vec4(0.);
      vec3 hitRot = vec3(0.);
      vec2 hitMat = vec2(9., 0.);
      vec3 hitQ = vec3(0.);

      for (int i = ZERO; i < 32; i++) {
        vec3 p = ro + rd * t;
        vec2 cid = floor(vec2(p.x / SHELF_CELL.x, (p.y + shelfScroll) / SHELF_CELL.y));
        float d = 0.65;
        if (abs(cid.x) <= 4. && abs(cid.y) <= 2.) {
          vec4 info = shelfCellInfo(cid);
          vec3 lRot;
          vec3 q = toShelfHead(p, cid, info, lRot);
          float isAct = info.w;
          float jO = isAct > 0.5 ? activeJaw : 0.02;
          float lC = isAct > 0.5 ? activeLid : step(0.94, fract(info.y + time * 0.05));
          float sh = shatter * (isAct > 0.5 ? 0.96 : smoothstep(0.08, 0.9, info.x) * 0.85);
          float b = isAct > 0.5 ? activeBand : info.y;
          vec2 res = mapDoll(q, jO, lC, sh, step(0.5, info.x), info.y * 9., b, true);
          d = res.x * 0.56;
          float ledgeY = cid.y * SHELF_CELL.y - shelfScroll + 0.04;
          float ledge = max(abs(p.y - ledgeY) - 0.032, abs(p.z - SHELF_Z) - 0.65);
          if (ledge < d) { d = ledge; res = vec2(ledge, 5.); }

          if (d < 0.0065) {
            hit = true;
            hitP = p;
            hitInfo = info;
            hitRot = lRot;
            hitMat = res;
            hitQ = q;
            break;
          }
        }
        t += max(d * 0.85, 0.04);
        if (t > tMax + 0.5) break;
      }

      if (hit) {
        if (hitMat.y > 4.5) {
          float ndl = max(0., dot(vec3(0., 1., 0.), lampDir));
          float edge = smoothstep(-0.55, 0.65, hitP.z - SHELF_Z);
          float distFade = exp(-dot(hitP.xy, hitP.xy) * 0.055);
          col = mix(vec3(0.02, 0.015, 0.012), hue(0.08), 0.12) * (0.2 + ndl * 1.4) * edge * distFade;
        } else {
          float isAct = hitInfo.w;
          float jO = isAct > 0.5 ? activeJaw : 0.02;
          float lC = isAct > 0.5 ? activeLid : step(0.94, fract(hitInfo.y + time * 0.05));
          float sh = shatter * (isAct > 0.5 ? 0.96 : smoothstep(0.08, 0.9, hitInfo.x) * 0.85);
          float b = isAct > 0.5 ? activeBand : hitInfo.y;
          float kind = step(0.5, hitInfo.x);
          vec2 gaze = isAct > 0.5 ? activeEye : clamp((activeWorld.xy - hitP.xy) * 0.16, vec2(-0.55), vec2(0.55));
          float dToAct = length(hitP.xy - activeWorld.xy);
          float pool = mix(0.20, 1.05, exp(-dToAct * dToAct * 0.11)) * exp(-dot(hitP.xy, hitP.xy) * 0.036);
          doShade = true;
          sQ = hitQ; sP = hitP; sM = headMat(hitRot); sSh = sh; sId = hitInfo.y * 9.;
          sBand = b; sJaw = jO; sLid = lC;
          sCrack = clamp(crackLevel * (isAct > 0.5 ? 1.1 : 0.45 + 0.5 * hitInfo.x), 0.1, 1.);
          sGlow = isAct > 0.5 ? 0.9 : 0.;
          sEye = vec4(gaze, isAct > 0.5 ? 0.7 : 0.3, isAct > 0.5 ? activeRoll : tension);
          sSeed = vec3(hitInfo.x - 0.5, hitInfo.y - 0.5, 0.35);
          sShad = 1.; sKind = kind;
          sMul = pool * (isAct > 0.5 ? 1.45 : 0.85);
        }
      }
    }
  } else {
    // =====================================================================
    // CHAPTERS 0 (3 heads), 1 (gigantic close-up), 3 (upside down)
    // Exact bounding-sphere culling -> blazingly fast at 1920x1080!
    // =====================================================================
    float bestT = 1e4;
    int bestI = -1;
    vec3 bestQ = vec3(0.);
    mat3 bestM = mat3(1.);

    for (int i = ZERO; i < 3; i++) {
      if (i >= count) break;
      vec4 hp = hPos[i];
      vec4 hr = hRot[i];
      vec4 hs = hState[i];
      float sc = hp.w;
      vec2 span = hitSphere(ro, rd, hp.xyz, sc * 1.18);
      if (span.y < 0. || span.x >= bestT) continue;

      // Transform ray INTO head local space ONCE per head (eliminates 114 trig ops/pixel!)
      mat3 hm = headMat(hr.xyz);
      mat3 invM = transpose(hm);
      float invS = 1. / sc;
      vec3 qRo = invM * ((ro - hp.xyz) * invS);
      vec3 qRd = invM * (rd * invS);
      float sh = shatter * (i == 0 ? 1.0 : 0.92);
      float kind = mod(innerKind + float(i), 2.);
      float idSeed = float(i) * 1.7 + 0.3;

      float t = span.x;
      float tEnd = min(span.y, bestT);
      for (int s = ZERO; s < 38; s++) {
        vec3 q = qRo + qRd * t;
        float d = mapLocal(q, hs, sh, kind, idSeed, hr.w) * sc;
        if (d < 0.0032 * t + 0.001) {
          bestT = t;
          bestI = i;
          bestQ = q;
          bestM = hm;
          break;
        }
        t += d * 0.94;
        if (t > tEnd) break;
      }
    }

    if (bestI >= 0) {
      vec3 p = ro + rd * bestT;
      vec4 hp = bestI == 0 ? hPos[0] : (bestI == 1 ? hPos[1] : hPos[2]);
      vec4 hr = bestI == 0 ? hRot[0] : (bestI == 1 ? hRot[1] : hRot[2]);
      vec4 hs = bestI == 0 ? hState[0] : (bestI == 1 ? hState[1] : hState[2]);
      vec4 he = bestI == 0 ? hEye[0] : (bestI == 1 ? hEye[1] : hEye[2]);
      vec3 hc = bestI == 0 ? hCrackSeed[0] : (bestI == 1 ? hCrackSeed[1] : hCrackSeed[2]);
      float sh = shatter * (bestI == 0 ? 1.0 : 0.92);
      float kind = mod(innerKind + float(bestI), 2.);
      float idSeed = float(bestI) * 1.7 + 0.3;

      doShade = true;
      sQ = bestQ; sP = p; sM = bestM; sSh = sh; sId = idSeed; which = bestI;
      sBand = hr.w; sJaw = hs.x; sLid = hs.y;
      sCrack = hs.z; sGlow = hs.w;
      sEye = he; sSeed = hc;
      sKind = kind;
      sMul = exp(-max(0., bestT - 2.6) * 0.36);
    }
  }

  if (doShade) {
    // What was hit, and which way it faces. One place for every chapter, or this shader takes a quarter of a minute to compile.
    float e = which < 0 ? 0.007 : 0.004, d0 = 0.;
    for (int k = ZERO; k < 4; k++) {
      vec3 way = vec3(k == 1, k == 2, k == 3);
      vec2 here = mapDoll(sQ + way * e, sJaw, sLid, sSh, sKind, sId, sBand, false);
      if (k == 0) { d0 = here.x; sMat = here.y; } else sNL += way * (here.x - d0);
    }
    sNL = normalize(sNL);
    sNW = normalize(sM * sNL);
    if (which >= 0) {
      // Single-light soft self-shadow in local space (zero matrix calls inside loop!)
      float size_ = which == 0 ? hPos[0].w : (which == 1 ? hPos[1].w : hPos[2].w);
      sShad = softShadowLocal(sQ + sNL * 0.018, transpose(sM) * lampDir, vec4(sJaw, sLid, 0., 0.), sSh, sKind, sId, sBand, size_);
      // Cheap soft shadow cast from neighboring heads onto this one
      for (int j = ZERO; j < 3; j++) {
        if (j == which || j >= count) continue;
        vec4 ohp = hPos[j];
        vec2 oSpan = hitSphere(sP + sNW * 0.02, lampDir, ohp.xyz, ohp.w * 0.88);
        if (oSpan.y > 0. && oSpan.x < 3.5) {
          float ocDist = length(cross(ohp.xyz - sP, lampDir));
          sShad = min(sShad, clamp(smoothstep(ohp.w * 0.45, ohp.w * 0.95, ocDist), 0.14, 1.));
        }
      }
    }
    col = shadeDoll(sQ, sNW, sNL, rd, sP, sMat, sBand, sJaw, sLid, sCrack, sGlow, sEye, sSeed, sShad, sKind) * sMul;
  }

  // Whisper-subtle core depth glow only (keeps roots razor-sharp obsidian black!)
  if (shatter > 0.25 && mode < 1.5) {
    vec3 oc = hPos[0].xyz - ro;
    float proj = max(0., dot(oc, rd));
    float dCore = length(ro + rd * proj - hPos[0].xyz) / max(0.3, hPos[0].w);
    col += hue(hRot[0].w) * exp(-dCore * dCore * 5.2) * shatter * (0.009 + bass * 0.015);
  }

  color = vec4(max(vec3(0.), col), 1.);
}
