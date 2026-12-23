// Mushrooms: ant-sized at night beneath a forest of solid, wet, fleshy mushrooms.
// Hundreds of deep, knife-thin gills fan out beneath each cap and carry the song's spectrum from stalk
// to rim; bass makes the caps breathe like lungs, droplets hang from the rims, and spores drift past
// the lens. A build-up clamps the gills shut, leans every stalk inward, and drains the light down into
// the stalks. The drop flips the caps inside out overhead, flooding the sky with gills and bursting
// spores down; afterwards the gills spiral, and wet eyes and small mouths look back from between the
// parted folds.
// Chapters: (0) one giant cap filling the sky, (1) tall thin dancers swaying, (2) looking down on
// caps growing through each other in rings, (3) inside the hollow ribbed stalk looking up.
import type { Kit, Scene } from '../engine';
import { COMMON, WALK } from '../glsl';

const SPORES = 76;

const FRAG = `#version 300 es
precision highp float;
in vec2 uv;
out vec4 color;
${COMMON}${WALK}

uniform float chapId;       // integer 0..3 as float
uniform float invert;       // 0 normal cupped cap -> 1 turned inside out overhead
uniform float mutated;      // stays ~1 after drop until next chapter: spiral gills + eyes & mouths
uniform float closeIn;      // build-up 0..1: gills pinch shut, stalks lean in, light sinks into stalks
uniform float breath;       // slow + bass lung swell
uniform float burst;        // 0..1 drop shockwave / rim spread
uniform float swayPhase;    // driven by travel
uniform float dropLock;     // keeps chapter steady through drop so viewer sees the cap invert!

const float PI = 3.14159265;
const float TAU = 6.28318530;

// Smooth min/max for wet organic joins
float smin(float a, float b, float k) {
  float h = max(k - abs(a - b), 0.) / k;
  return min(a, b) - h * h * k * .25;
}
float smax(float a, float b, float k) {
  return -smin(-a, -b, k);
}

// Fast 1D/2D hash-free organic wobble
float orgWave(float a, float seed) {
  return sin(a * 5.0 + seed * 19.0) * 0.55 + sin(a * 9.0 - seed * 11.0 + swayPhase * 0.35) * 0.30 + sin(a * 13.0 + seed * 7.0) * 0.15;
}

// --- Lean, fast, artifact-free mushroom SDF (clean Lipschitz bounds!) ---
// matOut: 1 stalk, 2 cap top, 3 cap underside/gills, 4 torn ring/annulus, 5 rim droplet
float mushroomDist(vec3 p, vec3 base, float h, float stalkR, float capR, vec2 lean, float id, float ringT, out int matOut) {
  matOut = 1;
  vec3 q = p - base;
  float y = q.y;

  // Coarse bounding sphere early exit
  float boundR = capR * 1.48 + h * 0.62;
  vec3 mid = q - vec3(lean * h * 0.45, h * 0.54);
  float d2 = dot(mid, mid);
  if (d2 > boundR * boundR * 1.45) return sqrt(d2) - boundR + 0.08;

  float yNorm = clamp(y / h, -0.2, 1.25);
  vec2 curve = lean * (h * yNorm * yNorm);
  curve.x += sin(y * 1.15 + id * 17. + swayPhase * 0.62) * stalkR * 0.28 * max(0., yNorm);
  curve.y += cos(y * 0.98 + id * 11. + swayPhase * 0.48) * stalkR * 0.24 * max(0., yNorm);

  vec2 sxz = q.xz - curve;
  float sr = length(sxz);
  float sAng = atan(sxz.y, sxz.x);

  // 1. Thick fleshy stalk with bulbous base, collar swell & smooth fibrous ribs
  float flare = 1.0 + 0.46 * exp(-max(0., yNorm) * 4.4) + 0.24 * exp(-(yNorm - 0.96) * (yNorm - 0.96) * 22.0);
  float rib = 0.042 * sin(sAng * 7.0 + y * (0.85 + 0.65 * id) + id * 9.0) + 0.018 * sin(sAng * 14.0 - y * 3.8);
  float swell = 1.0 + 0.045 * sin(y * 4.2 + id * 13.0) + 0.06 * breath * (1.0 - max(0., yNorm) * 0.5);
  float rStalk = stalkR * (0.88 + 0.18 * (1.0 - max(0., yNorm))) * flare * swell * (1.0 + rib);
  float dBest = smax(sr - rStalk, y - (h + capR * 0.10), stalkR * 0.22) * 0.85;

  // 2. Solid sculpted torn veil skirt (annulus collar)
  float ry = y - h * ringT;
  if (ringT > 0.05 && ry < stalkR * 0.45 && ry > -stalkR * 2.8 && sr < stalkR * 3.6) {
    float tear = sin(sAng * 5.0 + id * 23.0) * 0.45 + sin(sAng * 9.0 - id * 13.0) * 0.30;
    float skirtLen = stalkR * (1.35 + 0.68 * tear);
    float dropT = clamp(-ry / max(skirtLen, 0.05), 0.0, 1.0);
    float ruffle = 1.0 + 0.26 * sin(sAng * 8.0 + id * 5.0 + dropT * 2.4) * dropT;
    float skirtR = rStalk * 0.98 + stalkR * (0.36 + 0.86 * dropT) * ruffle;
    skirtR += stalkR * 0.12 * breath * dropT * sin(sAng * 3.0 + swayPhase);
    float sThick = stalkR * mix(0.20, 0.065, dropT);
    // Smooth capped shell so it never shreds into paper-thin artifacts
    float dShell = abs(sr - skirtR) - sThick;
    float dVert = max(ry - stalkR * 0.10, -ry - skirtLen);
    float dSkirt = smax(dShell, dVert, stalkR * 0.06) * 0.72;
    if (dSkirt < dBest) { dBest = dSkirt; matOut = 4; }
  }

  // 3. Vaulted fleshy cap — closes tight on build-up, INVERTS inside out like an umbrella on drop!
  vec3 cp = vec3(sxz.x, y - h, sxz.y);
  cp.xy = turn(clamp(lean.x * 0.55, -0.48, 0.48)) * cp.xy;
  cp.zy = turn(clamp(lean.y * 0.55, -0.48, 0.48)) * cp.zy;

  float cr = length(cp.xz);
  if (abs(cp.y) < capR * 1.15 && cr < capR * 1.95) {
    float cAng = atan(cp.z, cp.x);
    float rimWave = 0.072 * orgWave(cAng, id);
    float spread = (1.0 + 0.36 * invert + 0.08 * breath - 0.26 * closeIn) * (1.0 + rimWave);
    float effR = capR * spread;
    float rN = min(cr / max(effR, 0.01), 1.35);

    // Normal vaulted bell curves downward; drop inversion curls it dramatically UP & OUT!
    float domeDrop = mix(0.45, 0.63, closeIn) * capR * rN * sqrt(max(rN, 0.001));
    float invLift = 0.56 * capR * rN * (0.55 + 0.45 * rN);
    float rimCurl = 0.065 * capR * sin(cAng * 6.0 + id * 13.0) * smoothstep(0.45, 1.0, rN);
    float midY = mix(-domeDrop, invLift, invert) + rimCurl + 0.05 * capR * breath * sin(min(rN, 1.0) * PI);

    float capThick = capR * mix(0.18, 0.054, min(rN, 1.0));
    // Smooth silky cap underside with zero high-freq raymarch shredding
    float scallop = cos(cAng * 9.0) * capR * 0.004 * smoothstep(0.55, 0.96, rN);
    float underY = midY - capThick * 0.46 + scallop;
    float topY = midY + capThick * 0.78;

    float dRad = cr - effR;
    float dY = max(cp.y - topY, underY - cp.y);
    float dCap = ((dRad < 0. && dY < 0.) ? max(dRad, dY) : length(max(vec2(dRad, dY), 0.))) * 0.70;

    if (dCap < dBest) {
      dBest = dCap;
      matOut = (cp.y < (topY + underY) * 0.5 + capThick * 0.14) ? 3 : 2;
    }

    // 4. Delicate glistening wet teardrop pearls pinned right to the cap rim edge
    if (invert < 0.45 && abs(cr - effR * 0.96) < capR * 0.085 && cp.y < midY && cp.y > midY - capR * 0.18) {
      float nDrops = 18.0;
      float slot = floor((cAng + PI) / TAU * nDrops + 0.5);
      float slotAng = slot / nDrops * TAU - PI;
      float dSeed = 0.5 + 0.5 * sin(slot * 17.3 + id * 41.7);
      if (dSeed > 0.64) {
        float dr = effR * 0.98;
        float hang = capR * (0.016 + 0.024 * dSeed + 0.014 * breath * (0.5 + 0.5 * sin(swayPhase * 1.5 + slot * 2.1)));
        vec3 dp = cp - vec3(cos(slotAng) * dr, midY - capThick * 0.44 - hang, sin(slotAng) * dr);
        float bulb = 1.0 - clamp(dp.y / (capR * 0.025), -0.35, 0.7) * 0.48;
        float dDrop = (length(vec3(dp.x, dp.y * 0.82, dp.z)) - capR * (0.0075 + 0.0045 * dSeed) * bulb) * 0.85;
        if (dDrop < dBest) { dBest = dDrop; matOut = 5; }
      }
    }
  } else {
    // Out here the cap itself was not looked at, only how far away it must be: a ray that forgets it walks right through.
    dBest = min(dBest, length(max(vec2(cr - capR * 1.95, abs(cp.y) - capR * 1.15), 0.)) + capR * .06);
  }
  return dBest;
}

// Chapter 2: surreal top-down telescoping caps growing through each other in wet concentric rings
float concentricDist(vec3 p, out int matOut, out float idOut, out float rNormOut, out float angOut) {
  vec2 c = p.xz - vec2(sin(swayPhase * 0.21) * 0.16, cos(swayPhase * 0.17 + 1.1) * 0.16);
  float ang = atan(c.y, c.x);
  float r = length(c) * (1.0 + 0.065 * sin(ang * 4.0 + swayPhase * 0.25) + 0.035 * sin(ang * 7.0 - swayPhase * 0.19));

  float phase = travel * 0.18 + invert * 0.88 + burst * 0.45;
  float logR = log(max(r, 0.04)) * 1.38 - phase;
  float ringIdx = floor(logR);

  // Only the nearest rings are looked at, so never step further than to where another could begin.
  float dBest = max(0.15, max(p.y - 2.2, -2.6 - p.y));
  matOut = 3; idOut = 0.; rNormOut = 0.; angOut = ang;
  for (int i = ZERO; i < 4; i++) {
    float idx = ringIdx + float(i - 1);
    float seed = fract(sin(idx * 91.34) * 4745.3);
    float rOut = exp((idx + phase) / 1.38);
    // In the middle there is a hole with nothing in it, and every new ring comes up out of that.
    float born = smoothstep(0.17, 0.5, rOut);
    if (born <= 0.0) continue;
    float rIn = rOut * (0.30 + 0.18 * closeIn);
    float u = clamp((r - rIn) / max(rOut - rIn, 0.02), 0.0, 1.0);
    float wave = 0.065 * sin(ang * 6.0 + idx * 3.1 + swayPhase * 0.28);
    float lipLift = (0.32 + 0.52 * invert) * rOut * u * sqrt(max(u, 0.001)) + breath * 0.07 * rOut * sin(u * PI);
    // Rings rise towards the middle by where they are now, or they would climb into the lens as the song goes on.
    float rise = 0.75 - 0.32 * (idx + phase);
    rise = rise < 0.75 ? rise : 0.75 + 0.9 * (1.0 - exp((0.75 - rise) / 0.9));
    rise -= (1.0 - born) * 1.3;
    float height = rise + lipLift + wave * rOut - 0.16 * sin(u * PI) * (1.0 - invert * 1.35);
    float edgeBevel = smoothstep(0.0, 0.12, u) * smoothstep(1.0, 0.84, u);
    float thick = rOut * mix(0.025, 0.095, edgeBevel);
    float dRing = (length(max(vec2(abs(p.y - height) - thick, max(rIn - r, r - rOut)), 0.0)) + min(max(abs(p.y - height) - thick, max(rIn - r, r - rOut)), 0.0)) * 0.72;
    if (dRing < dBest) {
      dBest = dRing;
      matOut = (u > 0.85 || (abs(p.y - height) > thick * 0.62 && u < 0.16)) ? 2 : 3;
      idOut = seed;
      rNormOut = u;
      angOut = ang;
    }
  }
  return dBest;
}

// Chapter 3: INSIDE the hollow ribbed stalk looking straight up into the spiraling opening
float hollowDist(vec3 p, out int matOut, out float idOut, out float rNormOut, out float angOut) {
  float y = p.y;
  float cx = sin(y * 0.24 + swayPhase * 0.30) * 0.32;
  float cz = cos(y * 0.20 + swayPhase * 0.24) * 0.26;
  vec2 q = p.xz - vec2(cx, cz);
  float r = length(q);
  float ang = atan(q.y, q.x);
  float tw = ang + y * (0.14 + 0.48 * mutated);

  // Clean tubular shaft flaring wide at the top mouth (y > 3.4)
  float baseR = 1.62 - 0.38 * closeIn + 0.26 * invert + 0.12 * breath * sin(y * 0.65 - swayPhase);
  float flare = max(0.0, (y - 3.3) / 2.8);
  baseR += 1.85 * flare * flare;

  // Organic uneven fleshy ribs (broken symmetry — never a star cookie-cutter!)
  float ribA = (0.5 + 0.5 * cos(tw * 7.0 + sin(y * 0.45) * 0.6)) * 0.24;
  float ribB = sin(tw * 11.0 - y * 0.35) * 0.12 + sin(tw * 3.0 + 0.8) * 0.16;
  float ribC = cos(tw * 19.0 + sin(y * 1.1) * 0.4) * 0.055;
  float wallR = baseR - ribA - ribB - ribC;
  float dBest = (wallR - r) * 0.72;
  matOut = 6; idOut = 0.42; rNormOut = clamp((y + 1.0) / 6.5, 0.0, 1.0); angOut = tw;

  // Vast vaulted dark gill canopy opening far overhead
  float capY = 5.85 + 0.45 * invert - 0.42 * closeIn - 0.36 * r * (1.0 - invert * 1.35);
  float dCap = (capY - y) * 0.80;
  if (y > 2.0 && dCap < dBest) {
    dBest = dCap;
    matOut = 3;
    idOut = 0.73;
    rNormOut = clamp(r / 3.8, 0.0, 1.0);
    angOut = ang;
  }

  // Torn fleshy collar rings clinging horizontally around the inner cavern wall
  float shelfY = floor(y * 0.36 + 0.5) / 0.36;
  float dy = y - shelfY;
  if (abs(dy) < 0.55 && shelfY > 0.3 && shelfY < 4.2) {
    float sSeed = fract(sin(shelfY * 31.7) * 437.3);
    float tear = 0.5 + 0.5 * sin(ang * 5.0 + sSeed * 20.0);
    float shelfR = wallR - (0.14 + 0.28 * tear);
    float dShelf = smax(max(r - (wallR + 0.06), shelfR - r), abs(dy) - (0.04 + 0.04 * tear), 0.04) * 0.78;
    if (dShelf < dBest) {
      dBest = dShelf; matOut = 4; idOut = sSeed; rNormOut = clamp((wallR - r) / 0.45, 0.0, 1.0); angOut = ang;
    }
  }
  return dBest;
}

// Everything there is, in one place, so that the shader stays short enough to compile quickly
float sceneQuery(vec3 p, out int matOut, out float idOut, out float rNormOut, out float angOut) {
  int ch = int(chapId + 0.5);
  if (ch == 2) return concentricDist(p, matOut, idOut, rNormOut, angOut);
  if (ch == 3) return hollowDist(p, matOut, idOut, rNormOut, angOut);

  float leanAmt = 0.07 + 0.14 * energy + 0.28 * closeIn;
  float swX = sin(swayPhase * 0.62) * leanAmt;
  float swZ = cos(swayPhase * 0.49 + 1.3) * leanAmt;

  float dBest = 99.;
  matOut = 1; idOut = 0.17; rNormOut = 0.; angOut = 0.;

  // Chapter 0: a giant hero cathedral cap filling overhead + two dark flanking stalks.
  // Chapter 1: 5 tall thin sinuous dancers leaning together over the viewer.
  for (int i = ZERO; i < (ch == 0 ? 3 : 5); i++) {
    vec3 base; vec2 lean; float hh, stalk, cpR, s, ringT = 0.70;
    if (ch == 0) {
      if (i == 0) { base = vec3(-0.98, -1.35, -1.85); hh = 3.65; stalk = 0.44; cpR = 3.65; s = 0.17; ringT = 0.66; lean = vec2(0.14 + swX * 0.48, min(0.14, 0.10 + swZ * 0.35 + closeIn * 0.08)); }
      else if (i == 1) { base = vec3(2.45, -1.55, -3.25); hh = 2.75; stalk = 0.25; cpR = 1.72; s = 0.53; ringT = 0.60; lean = vec2(-0.18 + swX * 0.78, 0.14 + swZ * 0.58); }
      else { base = vec3(-2.75, -1.45, -4.15); hh = 2.95; stalk = 0.24; cpR = 1.65; s = 0.81; lean = vec2(0.14 - swX * 0.45, 0.16 + swZ * 0.35); }
    } else {
      float fi = float(i);
      s = hash1(fi * 7.3 + 1.9);
      float ang = fi / 5.0 * TAU + 0.42 + sin(swayPhase * 0.12) * 0.14;
      float dist = (i < 3) ? (1.55 + s * 0.55) : (2.75 + s * 0.85);
      base = vec3(cos(ang) * dist, -1.55, sin(ang) * dist - 1.45);
      hh = 3.25 + s * 1.35;
      stalk = 0.092 + 0.045 * s;
      cpR = 1.05 + 0.52 * s;
      float ph = swayPhase * (0.62 + s * 0.42) + fi * 1.7;
      lean = vec2(sin(ph), cos(ph * 0.87)) * (0.18 + 0.12 * energy) - normalize(base.xz + 0.01) * (0.24 * closeIn);
    }
    int m;
    float d = mushroomDist(p, base, hh, stalk, cpR, lean, s, ringT, m);
    if (d < dBest) {
      dBest = d; matOut = m; idOut = s;
      vec3 q = p - base; float yN = clamp(q.y / hh, 0., 1.);
      vec2 rxz = q.xz - lean * (hh * yN * yN);
      angOut = atan(rxz.y, rxz.x);
      rNormOut = (m == 2 || m == 3 || m == 5) ? clamp(length(rxz) / (cpR * (1. + 0.36 * invert - 0.26 * closeIn)), 0., 1.) : yN;
    }
  }
  return dBest;
}

// Primary + alternating shorter secondary & tertiary gills (lamellulae)
// Returns vec3(bladeHeight 0 deep black valley..1 razor crest, creviceOpen 0..1, sideSlope -1..1)
vec3 gillSample(float rN, float theta, float id, float tight, float mut) {
  // Post-drop mutation curves gills into gorgeous sweeping pinwheel spirals (NOT tightly wrapped rings!)
  float spiral = mut * (0.48 + 0.14 * sin(id * 9.0)) * rN * sqrt(max(rN, 0.001));
  float wob = 0.022 * sin(rN * 14.0 + id * 19.0) * (0.25 + 0.75 * mut);
  float a = theta + spiral + wob;

  // 56 knife-thin primary blades fanning from stalk to rim!
  float nPri = 52.0 + floor(id * 10.0);
  // Crisp narrow blade crest with deep black valley between every pair!
  float edgeLo = mix(-0.18, 0.38, tight);
  float p1 = cos(a * nPri);
  float g1 = smoothstep(edgeLo, 0.94, p1);
  // Secondary shorter gills (lamellulae) start partway toward rim
  float show2 = smoothstep(0.28, 0.44, rN);
  float p2 = cos(a * nPri * 2.0 + PI);
  float g2 = smoothstep(edgeLo + 0.08, 0.95, p2) * show2 * 0.90;
  // Tertiary razor edges near outer margin
  float show3 = smoothstep(0.60, 0.76, rN);
  float p3 = cos(a * nPri * 4.0 + PI);
  float g3 = smoothstep(0.08, 0.96, p3) * show3 * 0.72;

  float blade = max(g1, max(g2, g3));
  float grad = sin(a * nPri) * 1.15 + 0.68 * show2 * sin(a * nPri * 2.0 + PI) + 0.38 * show3 * sin(a * nPri * 4.0 + PI);
  // Narrow black slots deepen dramatically during build-up!
  float slot = pow(clamp(1.0 - blade, 0.0, 1.0), mix(1.35, 2.6, tight));
  return vec3(blade, slot, clamp(grad, -1.0, 1.0));
}

// Wet oiled obsidian/flesh lighting (crawl.ts style):
// deep pitch-black flesh core, tight razor clearcoat highlight, dramatic lamp falloff so half the picture stays black!
vec3 shadeWet(vec3 p, vec3 n, vec3 v, vec3 lamp0, vec3 lamp1, float rough, float band, float seamGlow, float hitVal, float distFade, vec3 baseTint) {
  vec3 to0 = lamp0 - p;
  vec3 to1 = lamp1 - p;
  float d0 = length(to0);
  float d1 = length(to1);
  vec3 l0 = to0 / max(d0, 0.01);
  vec3 l1 = to1 / max(d1, 0.01);
  vec3 h0 = normalize(l0 + v);
  vec3 h1 = normalize(l1 + v);

  // Localized moving spotlight falloff so dark night shadows swallow half the cap & stalks!
  float att0 = 1.0 / (1.0 + d0 * d0 * 0.16);
  float att1 = 1.0 / (1.0 + d1 * d1 * 0.11);

  float ndl0 = max(0., dot(n, l0)) * att0;
  float ndl1 = max(0., dot(n, l1)) * att1;
  float ndv = max(0., dot(n, v));
  float fres = 1. - ndv; fres = fres * fres * fres * sqrt(max(fres, 0.001));

  float spPow = mix(145., 40., rough);
  float sp0 = min(2.2, pow(max(0., dot(n, h0)), spPow) * 2.5) * att0;
  float sp1 = min(.68, pow(max(0., dot(n, h1)), spPow * 0.9) * .68) * att1;
  float broad = pow(max(0., dot(n, h0)), 16.) * .13 * att0;

  // Almost pure black body core
  vec3 col = baseTint * (.006 + .078 * ndl0 + .018 * ndl1 + broad * .35);
  vec3 specCol0 = mix(hue(band * 0.6 + 0.12), vec3(1.), .2);
  vec3 specCol1 = mix(hue(0.72), vec3(1.), .2);
  col += specCol0 * (sp0 * .82 + fres * .24 * (.18 + ndl0 * 1.4));
  col += specCol1 * (sp1 * .44 + fres * .12 * (.12 + ndl1 * 1.2));

  // Spectrum light lives strictly in gill blades, torn rims & veins!
  col += hue(band) * seamGlow * (.08 + hitVal * .52);
  return col * distFade;
}

void main() {
  vec2 at = (pixel() * 2. - size) / min(size.x, size.y * 1.18);
  int ch = int(chapId + 0.5);

  vec3 eye, aim;
  float zoom;
  if (ch == 0) {
    float creep = sin(swayPhase * 0.19) * 0.28;
    float bob = sin(swayPhase * 0.85) * 0.032 + kick * 0.045;
    // Stay cleanly beneath the looming giant cap even when closeIn pulls it down!
    eye = vec3(0.28 + creep, -1.06 + bob + rest * 0.14, 1.68 - burst * 0.18);
    aim = vec3(-0.34 - rest * 0.24, 1.56 + invert * 0.42 - closeIn * 0.16, -1.72);
    zoom = 1.24 - invert * 0.16;
  } else if (ch == 1) {
    float drift = swayPhase * 0.15;
    eye = vec3(sin(drift) * 0.62, -0.86 + kick * 0.04, 0.72 + cos(drift * 0.7) * 0.48);
    aim = vec3(sin(drift + 0.6) * 0.26, 1.55 + invert * 0.35, -1.55);
    zoom = 1.16;
  } else if (ch == 2) {
    eye = vec3(sin(swayPhase * 0.13) * 0.16, 2.38 - burst * 0.26 - kick * 0.08, 0.26 + cos(swayPhase * 0.11) * 0.15);
    aim = vec3(0.0, 0.0, -0.02);
    zoom = 1.14 - invert * 0.12;
  } else {
    float climb = sin(swayPhase * 0.18) * 0.22;
    eye = vec3(0.46 + sin(swayPhase * 0.31) * 0.18, -0.35 + climb + kick * 0.05, 0.28 + cos(swayPhase * 0.27) * 0.16);
    aim = vec3(-0.24 + sin(swayPhase * 0.19) * 0.30, 4.35, -0.18 + cos(swayPhase * 0.17) * 0.25);
    zoom = 1.04 - invert * 0.14;
  }

  vec3 fwd = normalize(aim - eye);
  vec3 rgt = normalize(cross(fwd, ch == 2 ? vec3(sin(swayPhase * 0.09), 0., cos(swayPhase * 0.09)) : vec3(0., 1., 0.)));
  vec3 upv = cross(rgt, fwd);
  vec3 rd = normalize(at.x * rgt + at.y * upv + fwd * zoom);

  float rScreen = length(at);
  rd = normalize(rd + (rgt * at.x + upv * at.y) * (burst * 0.15 * rScreen + kick * 0.032 * rScreen * rScreen));

  // Dramatic asymmetric moving lamps: sweeps across one wet side while leaving the rest in black!
  vec3 lamp0 = eye + vec3(sin(time * 0.21) * 2.1 + 0.85, 0.45 + cos(time * 0.16) * 0.9, -1.25 + sin(time * 0.13) * 0.9);
  vec3 lamp1 = vec3(-sin(time * 0.17 + 2.1) * 3.0 - 0.9, 2.7 + cos(time * 0.14) * 1.1, -2.9);
  if (ch == 3) {
    lamp0 = vec3(sin(time * 0.27) * 0.85, 1.8 + sin(time * 0.17) * 1.1, cos(time * 0.21) * 0.85);
    lamp1 = vec3(0.0, 5.4, 0.0);
  }

  // 72-step raymarch with conservative step factor (silky silhouettes even on far thin dancers)
  // The drop bends the picture outwards, and with it the rays away from each other; and thin gills lie about how far they
  // are, so the ray that goes ahead takes shorter steps.
  float t = max(0.08, ahead().x), wide = beam(2. / min(size.x, size.y * 1.18) / zoom * (1. + burst + kick * .3) * 1.3);
  bool hitOk = false;
  int mat = 0; float id = 0., rNorm = 0., ang = 0.;
  for (int i = ZERO; i < 72 && t < 11.4; i++) {
    vec3 p = eye + rd * t;
    float d = sceneQuery(p, mat, id, rNorm, ang);
    if (d < max(0.0024 * t + 0.0014, wide * t)) {
      if (i == 0 && t > 0.08) { t = 0.08; continue; } // the ray ahead went too far
      hitOk = true; break;
    }
    t += (d - wide * t) * (scout > .5 ? 0.6 : 0.76);
  }
  if (scout > .5) { color = vec4(t * .995, 0., 0., 1.); return; }

  vec3 col = vec3(0.);
  if (hitOk) {
    vec3 p = eye + rd * t;
    // Four times for the way the surface faces, once more for the room in front of it.
    vec3 n = vec3(0.);
    float ao = 1.;
    for (int i = ZERO; i < 5; i++) {
      int m_; float id_, rn_, an_;
      float d = sceneQuery(i < 4 ? p + corner(i) * (0.0028 * t + 0.0014) : p + n * 0.14, m_, id_, rn_, an_);
      if (i < 3) n += corner(i) * d;
      else if (i == 3) n = normalize(n + corner(i) * d);
      else ao = clamp(d / 0.14, 0.14, 1.0);
    }
    vec3 v = -rd;
    float distFade = exp(-max(0., t - 1.35) * 0.34) * smoothstep(11.0, 5.2, t);
    if (ch < 2) distFade *= smoothstep(-1.40, -0.25, p.y);

    // Build-up drains light OUT of gills and INTO the thick stalk veins!
    float gillPower = mix(1.0, 0.05, closeIn);
    float stalkPower = mix(0.22, 1.95, closeIn);

    if (mat == 1 || mat == 6) {
      bool inner = mat == 6;
      float band = fract(ang / TAU * 2.0 + id * 0.7 + rNorm * 0.15);
      float veinAge = closeIn > 0.2 ? (rNorm * 0.85 + closeIn * 0.35) : ((1.0 - rNorm) * 0.85);
      vec2 snd = heard(band, veinAge);
      float fibrous = sin(ang * (inner ? 20.0 : 16.0) + noise(vec2(ang * 5.0, p.y * 4.0)) * 2.0);
      float micro = (noise(vec2(ang * 13.0, p.y * 18.0)) - 0.5) * 0.14;
      vec3 tang = normalize(cross(n, vec3(0., 1., 0.)) + vec3(1e-4, 0., 0.));
      vec3 nWet = normalize(n + tang * (fibrous * (inner ? 0.34 : 0.18) + micro));

      float veinMask = smoothstep(0.45, 0.96, inner ? cos(ang * 10.0 + PI) : fibrous);
      float pulse = (snd.x * snd.x * 0.24 + snd.y * snd.y * 0.95) * veinMask * stalkPower;
      pulse = pulse / (1.0 + pulse * 0.65);
      vec3 baseTint = mix(hue(0.05 + id * 0.16), hue(0.26), inner ? 0.32 : 0.12);
      col = shadeWet(p, nWet, v, lamp0, lamp1, inner ? 0.20 : 0.26, band, pulse * (inner ? 1.1 : 0.82), snd.y * stalkPower, distFade * ao, baseTint);

      // Tiny crisp wet dew beads on dark stalk
      float dropN = noise(vec2(ang * 12.0 + id * 17.0, p.y * 10.0));
      float bead = smoothstep(0.90, 0.975, dropN) * max(0., dot(nWet, normalize(lamp0 - p)));
      col += mix(hue(0.42), vec3(1.), 0.68) * bead * 0.85 * distFade;
      if (inner) {
        // Dark dramatic asymmetric shadow inside hollow stalk so bright ribs carve out of night black!
        float sideLight = smoothstep(-0.75, 0.95, dot(normalize(vec2(cos(ang), sin(ang))), normalize(vec2(cos(time * 0.17), sin(time * 0.13)))));
        col *= mix(0.14, 0.85, sideLight);
        // Distant top aperture bleeds soft gill hue down the upper throat
        col += hue(fract(ang / TAU + 0.18 + travel * 0.04)) * smoothstep(1.8, 5.4, p.y) * (0.20 + 0.26 * bass + 0.24 * invert) * 0.26 * distFade;
      }
    } else if (mat == 2) {
      float band = fract(ang / TAU + id);
      vec2 snd = heard(band, 0.55);
      // Rich wet organic micro-grain & slime dimples (never flat molded plastic!)
      float grain = (noise(p.xz * 15.0 + id * 13.0) * 0.6 + noise(p.xz * 31.0 - id * 7.0) * 0.4 - 0.5) * 0.28;
      float wart = smoothstep(0.76, 0.92, noise(p.xz * 12.0 + id * 43.0));
      vec3 nWet = normalize(n + vec3(grain, 0.0, -grain));
      vec3 baseTint = mix(hue(0.06 + id * 0.20), hue(0.84), 0.18) * 0.58;
      float rimGlow = smoothstep(0.82, 1.0, rNorm) * (0.14 + snd.y * 0.36) * gillPower;
      col = shadeWet(p, nWet, v, lamp0, lamp1, mix(0.14, 0.36, wart), band, rimGlow, snd.y * gillPower, distFade * ao, baseTint);
      col += mix(hue(band + 0.15), vec3(1.), 0.58) * wart * max(0., dot(nWet, normalize(lamp0 - p))) * 0.28 * distFade;
    } else if (mat == 3) {
      // --- CAP UNDERSIDE: 58+ RAZOR-DEEP FANNING GILLS (THE VISUALIZER) ---
      float parAmt = 0.068 * (1.0 - closeIn * 0.45);
      vec3 tangR = normalize(vec3(cos(ang), 0., sin(ang)));
      vec3 tangA = vec3(-tangR.z, 0., tangR.x);
      float vt = dot(v, tangA);
      vec3 g = gillSample(rNorm, ang, id, closeIn, mutated);
      float bestBlade = g.x;
      float crevice = g.y;
      float shiftA = 0.;
      for (int s = 1 + ZERO; s <= 3; s++) {
        float fs = float(s) / 3.0;
        float testA = ang - vt * parAmt * fs / max(0.16, rNorm);
        vec3 gs = gillSample(rNorm, testA, id, closeIn, mutated);
        if (gs.x > bestBlade + fs * 0.16) {
          bestBlade = gs.x; crevice = gs.y; shiftA = testA - ang;
        }
      }

      float spirAng = ang + shiftA + mutated * (0.48 + 0.14 * sin(id * 9.0)) * rNorm * sqrt(max(rNorm, 0.001));
      float specBand = abs(fract(spirAng / TAU * 2.0 + id * 0.65) * 2.0 - 1.0);
      vec2 snd = heard(specBand, rNorm * 1.45);
      // Outward rolling spectrum waves travelling cleanly from stalk to rim!
      float ripple = 0.42 + 0.58 * pow(0.5 + 0.5 * sin(rNorm * 18.0 - travel * 3.6 + snd.x * 2.2), 1.6);
      float waveSig = (snd.x * snd.x * 0.22 + snd.y * snd.y * 1.05) * ripple * gillPower;
      waveSig = waveSig / (1.0 + waveSig * 0.85);

      // Sharp blade side normal so wet highlights slice cleanly down every individual gill!
      vec3 nGill = normalize(n + tangA * g.z * 0.85 + tangR * (0.10 * sin(rNorm * 24.0)));
      // True black shadow deep inside the gill valleys!
      float valleyDark = mix(0.06, 1.05, smoothstep(0.08, 0.86, bestBlade));
      // Glowing spectrum crest rides the thin razor blade edge!
      float crestGlow = smoothstep(0.32, 0.96, bestBlade) * waveSig * 1.9;
      float rimRead = smoothstep(0.18, 0.95, rNorm) * 0.09 * smoothstep(0.45, 0.95, bestBlade) * gillPower;
      // Rich spectral shift from stalk root (low hues) to outer rim teeth (high hues)
      vec3 gillHue = hue(fract(specBand * 0.55 + rNorm * 0.48 - travel * 0.04));
      col = shadeWet(p, nGill, v, lamp0, lamp1, 0.16, specBand, crestGlow + rimRead, snd.y * gillPower, distFade * ao, gillHue * 0.05);
      col *= valleyDark;

      // Subtle glowing ember deep around the stalk root — flares during build-up as light drains down!
      float rootHeat = exp(-rNorm * 4.6) * (0.10 + 0.18 * bass + 0.42 * closeIn);
      col += hue(0.05 + rNorm * 0.16) * rootHeat * (0.28 + 0.72 * crevice) * distFade;

      // Asymmetric dark night sweep across far side of the giant cap so >= 50% of screen stays dark!
      if (ch == 0) {
        float nightSide = smoothstep(-0.65, 1.35, dot(normalize(vec2(cos(ang), sin(ang))), normalize(vec2(cos(time * 0.14), sin(time * 0.11)))));
        col *= mix(0.18, 1.15, nightSide);
      }

      // --- POST-DROP MUTATION: REALISTIC WET ALMOND EYES & NARROW PARTED MOUTHS BETWEEN GILLS ---
      if (mutated > 0.08 && rNorm > 0.26 && rNorm < 0.85) {
        float nSlots = 11.0;
        float slotAng = (floor((spirAng + PI) / TAU * nSlots) + 0.5) / nSlots * TAU - PI;
        float slotR = 0.52 + 0.11 * sin(slotAng * 5.0 + id * 17.0);
        float eSeed = hash1(slotAng * 19.3 + id * 37.1);
        float dAng = mod(spirAng - slotAng + PI, TAU) - PI;
        vec2 ep = vec2(dAng * max(0.32, rNorm) * 3.3, (rNorm - slotR) * 3.4);
        float ed = length(ep * vec2(0.88, 1.45));
        if (ed < 0.34 && eSeed > 0.24) {
          float peek = smoothstep(0.08, 0.34, mutated) * smoothstep(0.33, 0.08, ed);
          if (eSeed > 0.48) {
            // Wet almond eye: dark shadowed socket -> glossy pale sclera -> hue() iris -> sharp black pupil -> pinpoint glint!
            float blink = smoothstep(0.03, 0.14, abs(fract(time * (0.14 + eSeed * 0.11) + eSeed) - 0.5));
            vec2 look = ep + vec2(sin(time * 0.65 + eSeed * 13.0), cos(time * 0.48 + eSeed * 7.0)) * 0.024;
            float lidMask = smoothstep(0.24, 0.15, length(ep * vec2(0.82, 1.95 / max(0.14, blink))));
            float irisR = length(look);
            float sclera = smoothstep(0.22, 0.15, length(ep * vec2(0.85, 1.85)));
            float irisMask = smoothstep(0.115, 0.082, irisR);
            float fibers = 0.62 + 0.38 * sin(atan(look.y, look.x) * 18.0);
            float pupil = smoothstep(0.022, 0.044, length(look * vec2(1.45, 0.82)));
            vec3 scleraCol = mix(hue(0.08), vec3(0.75), 0.55) * (0.42 + 0.35 * (1.0 - smoothstep(0.0, 0.22, irisR)));
            vec3 irisCol = hue(fract(eSeed + 0.32)) * fibers * (1.35 + 0.4 * snd.y);
            vec3 eyeCol = mix(scleraCol, irisCol, irisMask) * pupil;
            // Razor wet corneal pinpoint glints
            eyeCol += vec3(3.0) * smoothstep(0.026, 0.005, length(look - vec2(0.032, 0.036)));
            eyeCol += vec3(0.9) * smoothstep(0.016, 0.004, length(look + vec2(0.038, 0.028)));
            // Soft dark eyelid socket framing the eye
            col *= 1.0 - smoothstep(0.34, 0.16, ed) * peek * 0.92;
            col = mix(col, eyeCol * distFade, lidMask * sclera * peek * 0.98);
          } else {
            // Narrow glistening horizontal parted flesh mouth (NO glowing white donut!)
            float gape = 0.028 + 0.042 * bass + 0.026 * snd.y;
            float mouthW = 0.24;
            float halfCurve = (1.0 - clamp((ep.x * ep.x) / (mouthW * mouthW), 0.0, 1.0));
            float lipDist = abs(ep.y) - gape * halfCurve;
            float inside = smoothstep(0.012, -0.018, lipDist) * step(abs(ep.x), mouthW);
            float lipRim = exp(-lipDist * lipDist * 1800.0) * halfCurve;
            float wetSheen = lipRim * (0.45 + 0.55 * max(0., dot(n, normalize(lamp0 - p))));
            vec3 mouthCol = hue(0.02) * wetSheen * 0.85 + vec3(0.95) * wetSheen * 0.35;
            // Dark recessed throat hollow
            col *= 1.0 - smoothstep(0.30, 0.14, ed) * peek * 0.72;
            col = mix(col, mouthCol * distFade, clamp(inside * 0.95 + lipRim * 0.65, 0.0, 1.0) * peek);
          }
        }
      }
    } else if (mat == 4) {
      float band = fract(ang / TAU + 0.12 + id);
      vec2 snd = heard(band, 0.35);
      float ruffle = sin(ang * 14.0 + rNorm * 5.0);
      vec3 tang = normalize(cross(n, vec3(0., 1., 0.)) + vec3(1e-4, 0., 0.));
      vec3 nWet = normalize(n + tang * ruffle * 0.30);
      float tornEdge = smoothstep(0.50, 0.98, rNorm);
      float glow = tornEdge * (0.22 + snd.y * 0.52) * mix(0.55, 1.1, closeIn);
      col = shadeWet(p, nWet, v, lamp0, lamp1, 0.22, band, glow, snd.y, distFade * ao, hue(band) * 0.10);
      col += hue(band + 0.1) * pow(1.0 - max(0., dot(n, v)), 2.5) * tornEdge * 0.28 * distFade;
    } else if (mat == 5) {
      // Crystal glossy hanging rim droplet
      float ndv = max(0., dot(n, v));
      float fres = pow(1.0 - ndv, 2.2);
      float spec = pow(max(0., dot(reflect(-normalize(lamp0 - p), n), v)), 68.0);
      float band = fract(ang / TAU + rNorm);
      vec2 snd = heard(band, 1.15);
      // Solid translucent glossy pearl (never a hollow orange ring!)
      vec3 dCol = hue(band) * (0.14 + snd.x * 0.28 + snd.y * 0.34) * (0.35 + 0.65 * fres);
      dCol += mix(hue(band + 0.15), vec3(1.), 0.86) * spec * 2.8;
      col = dCol * distFade;
    }
  } else {
    // True black night sky
    col = vec3(0.);
  }

  // Deep night vignette
  float vig = smoothstep(1.52 + burst * 0.35, 0.38, rScreen);
  col *= mix(0.32, 1.0, vig);

  // Subtle out-of-focus foreground dark cap edge silhouettes at bottom corners when ant-sized
  if (ch < 2 && rest < 0.4) {
    float fgLeft = smoothstep(0.28, -0.05, length((at - vec2(-1.22, -0.94)) * vec2(0.85, 1.35)));
    float fgRight = smoothstep(0.25, -0.05, length((at - vec2(1.24, -0.90)) * vec2(0.95, 1.45)));
    col *= 1.0 - max(fgLeft, fgRight) * 0.85;
  }

  color = vec4(max(col, 0.) * (1. - rest * 0.42) * 2.6, 1.);
}`;

const SPORE_VERT = `#version 300 es
precision highp float;
${COMMON}
uniform float sporeTime;
uniform float burst;
uniform float mutated;
uniform float chapId;
out vec2 qUv;
out float alpha;
out float band;
out float blurAmt;

void main() {
  int vid = gl_VertexID;
  vec2 corner = vec2(vid == 1 || vid == 3 ? 1. : -1., vid >= 2 ? 1. : -1.);
  qUv = corner;

  float id = float(gl_InstanceID);
  float s0 = hash1(id * 17.3 + 1.1);
  float s1 = hash1(id * 31.7 + 4.3);
  float s2 = hash1(id * 53.1 + 9.7);
  float s3 = hash1(id * 11.9 + 7.2);

  // Mostly tiny shimmering distant spores; only a sparse handful close to lens!
  float z = mix(0.22, 1.0, pow(s2, 2.2));
  float near = 1.0 - z;

  float fallSpeed = (0.042 + s1 * 0.082) * (1.0 + burst * 5.0 + energy * 0.7) * (1.0 - tension * 0.72);
  float y = fract(s0 - sporeTime * fallSpeed * (0.45 + near * 0.9)) * 2.5 - 1.25;
  float driftX = sin(sporeTime * (0.35 + s3 * 0.45) + id * 3.1) * (0.14 + 0.16 * near);
  float x = (s1 * 2.4 - 1.2) + driftX;
  if (chapId > 1.5 && chapId < 2.5) {
    float r = fract(s0 + sporeTime * (0.05 + burst * 0.35));
    float a = s1 * 6.28318 + mutated * r * 1.4;
    x = cos(a) * r * 1.45;
    y = sin(a) * r * 1.45;
  }

  y -= kick * 0.035 * (0.4 + near);
  vec2 aspect = vec2(size.y / size.x, 1.0);
  float rad = mix(0.0055, 0.085, pow(near, 2.6)) * (0.65 + s3 * 0.65);
  vec2 pos = vec2(x, y) + corner * rad * aspect;
  gl_Position = vec4(pos, 0., 1.);

  band = fract(s3 + y * 0.25 + travel * 0.04);
  blurAmt = near;
  float snd = heard(band, s2 * 0.8).y;
  float baseVis = mix(0.16, 0.028, near) * (0.4 + 0.6 * sin(sporeTime * 1.8 + id * 5.7));
  alpha = (baseVis + snd * 0.16 * (1.0 - near * 0.6) + burst * 0.16 * near) * (1.0 - rest * 0.65);
}`;

const SPORE_FRAG = `#version 300 es
precision highp float;
${COMMON}
in vec2 qUv;
in float alpha;
in float band;
in float blurAmt;
out vec4 color;

void main() {
  float r = length(qUv);
  if (r > 1.0) discard;
  float sharp = exp(-r * r * 12.0);
  float bokeh = smoothstep(1.0, 0.62, r) * (0.35 + 0.65 * smoothstep(0.32, 0.82, r)) * 0.65;
  float mask = mix(sharp, bokeh, smoothstep(0.30, 0.88, blurAmt));
  vec3 c = mix(hue(band), vec3(1.0), (1.0 - blurAmt) * 0.45);
  color = vec4(c * mask * alpha * 1.15, 1.0);
}`;

export default function create({ gl, make, walk, add, solid, frame }: Kit): Scene {
  const march = make(null, FRAG);
  const spores = make(SPORE_VERT, SPORE_FRAG);
  const empty = gl.createVertexArray();

  let chapId = 0;
  let lastChap = -1;
  let wasDrop = 0;
  let invert = 0;
  let mutated = 0;
  let closeIn = 0;
  let burst = 0;
  let breath = 0;
  let sporeTime = 0;
  let sporeBurst = 0;
  let swayPhase = 0;
  let dropLock = 0;

  return {
    draw() {
      const { dt, tension, drop, kick, bass, energy, rest, chapters, travel } = frame;

      // Detect drop FIRST so dropLock holds the current cap steady while it inverts!
      if (drop > wasDrop + 0.25) {
        burst = 0.72;
        sporeBurst = 0.82;
        mutated = 1.0;
        dropLock = 4.2;
      }
      wasDrop = drop;
      dropLock = Math.max(0, dropLock - dt);

      // Wait to switch chapter until after the drop inversion climax finishes!
      if (lastChap < 0) {
        lastChap = chapters;
        chapId = ((chapters % 4) + 4) % 4;
      } else if (chapters !== lastChap && dropLock <= 0.05) {
        lastChap = chapters;
        chapId = ((chapters % 4) + 4) % 4;
        if (drop < 0.25) {
          mutated *= 0.18;
          invert *= 0.12;
        }
      }

      const targetClose = (drop < 0.2 && rest < 0.5) ? Math.max(0, (tension - 0.08) / 0.75) : 0;
      closeIn += (targetClose - closeIn) * (1 - Math.exp(-dt / (targetClose > closeIn ? 0.45 : 0.35)));

      const targetInvert = Math.max(drop * 0.95, mutated * 0.64);
      invert += (targetInvert - invert) * (1 - Math.exp(-dt / (targetInvert > invert ? 0.16 : 1.15)));

      burst *= Math.exp(-dt / 0.82);
      sporeBurst *= Math.exp(-dt / 1.35);

      const targetBreath = bass * 0.68 + kick * 0.46 + Math.sin(travel * 0.55) * 0.12;
      breath += (targetBreath - breath) * (1 - Math.exp(-dt / (targetBreath > breath ? 0.09 : 0.40)));

      swayPhase += dt * (0.42 + energy * 0.65) * (1.0 - closeIn * 0.68);
      sporeTime += dt * (1.0 + sporeBurst * 3.5);

      solid();
      const set = march.use();
      set.chapId(chapId);
      set.invert(invert);
      set.mutated(mutated);
      set.closeIn(closeIn);
      set.breath(breath);
      set.burst(burst);
      set.swayPhase(swayPhase);
      set.dropLock(dropLock);
      walk(set);

      add();
      const sSet = spores.use();
      sSet.sporeTime(sporeTime);
      sSet.burst(sporeBurst);
      sSet.mutated(mutated);
      sSet.chapId(chapId);
      gl.bindVertexArray(empty);
      gl.drawArraysInstanced(gl.TRIANGLE_STRIP, 0, 4, SPORES);
      solid();
    },
    dispose() {
      march.dispose();
      spores.dispose();
      gl.deleteVertexArray(empty);
    },
  };
}
