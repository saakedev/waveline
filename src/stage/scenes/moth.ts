// One hundred twenty thousand grains of glowing dust form a giant moth face to face in the dark.
// Four curved, veined wings flex along the span with each beat; pitch ripples outward from thorax to edge
// as bands of density and light. Two watching eyespots open and gaze with the music. Tension folds the
// wings shut to a glowing seam; drop snaps them wide and throws dust past the lens. Each chapter shifts
// into another species: Atlas, Luna with trailing tails, a Death's-head skull, and a Peacock with huge hind eyes.
import type { Kit, Scene } from '../engine';
import { COMMON } from '../glsl';

const GRAINS = 120000;

const VERT = `#version 300 es
precision highp float;
${COMMON}
out vec3 tone;
out float soft;

float sq(float x) { return x * x; }

// Smooth cyclic weights for the 4 species driven by chapter (never jumps abruptly).
vec4 speciesWeights(float ch) {
  float c = mod(ch, 4.);
  float w0 = max(0., 1. - min(abs(c - 0.), abs(c - 4.)));
  float w1 = max(0., 1. - abs(c - 1.));
  float w2 = max(0., 1. - abs(c - 2.));
  float w3 = max(0., 1. - abs(c - 3.));
  vec4 w = vec4(w0, w1, w2, w3);
  w = w * w * (3. - 2. * w);
  return w / max(.0001, w.x + w.y + w.z + w.w);
}

// Wing outline radii in polar coordinates around wing root. t in [0, 1]: 0 inner margin, 1 costal leading edge.
float foreOutline(float t, vec4 sp) {
  // Sp0 Atlas: gigantic horizontal sweeping falcate wing with hooked apex
  float hook0 = exp(-sq((t - .78) / .14)) * .36 - exp(-sq((t - .46) / .18)) * .08;
  float r0 = .86 + .32 * sin(pow(max(t, .0001), .78) * 3.14159) + hook0;
  r0 *= mix(.76, 1.0, smoothstep(.0, .20, t));
  float sc0 = .028 * (1. - abs(sin(t * 7. * 3.14159)));
  r0 -= sc0 * smoothstep(.06, .20, t) * smoothstep(.96, .80, t);

  // Sp1 Luna: broad graceful sweeping wing with curved sickle tip
  float hook1 = exp(-sq((t - .82) / .12)) * .38 - exp(-sq((t - .44) / .18)) * .07;
  float r1 = .82 + .30 * sin(pow(max(t, .0001), .74) * 3.14159) + hook1;
  r1 *= mix(.75, 1.0, smoothstep(.0, .20, t));
  r1 -= .022 * (1. - abs(sin(t * 6. * 3.14159))) * smoothstep(.06, .22, t) * smoothstep(.96, .82, t);

  // Sp2 Death's-head: heavy muscular wide hawk-moth blade
  float hook2 = exp(-sq((t - .74) / .16)) * .34;
  float r2 = .66 + .28 * pow(max(sin(t * 3.14159), .0001), .82) + hook2;
  r2 *= .86 + .18 * t;
  r2 -= .018 * (1. - abs(sin(t * 8. * 3.14159))) * smoothstep(.08, .20, t) * smoothstep(.95, .78, t);

  // Sp3 Peacock: broad imposing cathedral-arch wings
  float r3 = .92 + .30 * sin(pow(max(t, .0001), .84) * 3.14159) + exp(-sq((t - .68) / .22)) * .20;
  r3 *= mix(.78, 1.0, smoothstep(.0, .18, t));
  r3 -= .032 * (1. - abs(sin(t * 7. * 3.14159))) * smoothstep(.06, .20, t) * smoothstep(.97, .82, t);

  return dot(sp, vec4(r0, r1, r2, r3));
}

float hindOutline(float t, vec4 sp) {
  // Sp0 Atlas: broad cohesive scalloped fan tucked right beneath forewing
  float r0 = .56 + .34 * sin(pow(max(t, .0001), .78) * 3.14159);
  r0 -= .042 * (1. - abs(sin(t * 6. * 3.14159))) * smoothstep(.06, .16, t) * smoothstep(.96, .84, t);

  // Sp1 Luna: broad scalloped fan with long graceful twisted ribbon tail
  float tail = exp(-sq((t - .30) / .062)) * .64;
  float r1 = .50 + .30 * sin(pow(max(t, .0001), .80) * 3.14159) + tail;
  r1 -= .036 * (1. - abs(sin(t * 6. * 3.14159))) * smoothstep(.05, .14, t) * smoothstep(.96, .84, t) * (1. - clamp(tail * 1.4, 0., .82));

  // Sp2 Death's-head: compact tucked muscular hindwings
  float r2 = .44 + .22 * sin(pow(max(t, .0001), .86) * 3.14159);
  r2 -= .024 * (1. - abs(sin(t * 5. * 3.14159))) * smoothstep(.08, .20, t) * smoothstep(.95, .80, t);

  // Sp3 Peacock: colossal rounded hindwings framing giant lower eyespots
  float r3 = .62 + .38 * sin(pow(max(t, .0001), .84) * 3.14159);
  r3 -= .030 * (1. - abs(sin(t * 6. * 3.14159))) * smoothstep(.06, .18, t) * smoothstep(.96, .84, t);

  return dot(sp, vec4(r0, r1, r2, r3));
}

// Compute wing-local 3D rest position from (t, u), wing type, side, and species.
// Sweeping outward horizontally (not bunny-ear V-wings!).
vec3 wingLocal(float t, float u, float isFore, vec4 sp, out float ang, out float maxR) {
  float aMin = isFore > .5 ? mix(-.32, -.26, sp.z) : -1.42;
  float aMax = isFore > .5 ? mix(.46, .40, sp.z) : -.04;
  ang = mix(aMin, aMax, t);
  maxR = isFore > .5 ? foreOutline(t, sp) : hindOutline(t, sp);
  // Graceful S-curve curl on Luna hindwing ribbon tail
  float tailMask = (1. - isFore) * sp.y * exp(-sq((t - .30) / .075));
  float r = u * maxR;
  vec2 root = isFore > .5 ? vec2(.050, .065) : vec2(.036, -.035);
  float curveA = ang + tailMask * u * u * (.26 - .09 * sin(travel * .55));
  // Subtle arching leading edge curving gracefully outward then gently sweeping up at tip
  float costalBend = isFore > .5 ? (sin(t * 1.57) * u * .10 - u * u * .03) : -u * u * .03;
  float x = root.x + cos(curveA) * r;
  float y = root.y + sin(curveA) * r + costalBend;
  // Airfoil camber: gently bowed forward along mid-chord, leading edge taut, trailing softly back
  float camber = sin(t * 3.14159) * .085 * sin(u * 2.6);
  float zBase = isFore > .5 ? .030 : -.052;
  // Luna tail curls softly back into depth
  float z = zBase + camber - tailMask * u * u * .22;
  return vec3(x, y, z);
}

// Smooth continuous curve for a single branching vein index k in [0..nVeins].
// Veins emerge smoothly from the thorax root, curve around the discal cell, then branch toward scallop cusps.
float veinCurveT(float k, float nVeins, float u, float isFore) {
  float targetT = k / nVeins;
  // Smooth organic fan from 3 root trunks without harsh discrete jumps
  float trunkT = mix(.16, .84, targetT);
  float cellBow = sin(u * 3.14159) * (targetT - .5) * .28;
  float arch = .034 * sin(u * 3.8 + k * 1.45) * smoothstep(.12, .98, u);
  float split = pow(max(smoothstep(.04, .56, u), .0001), .85);
  return clamp(mix(trunkT - cellBow, targetT, split) + arch * (isFore > .5 ? 1. : .7), .01, .99);
}

// Nearest continuous vein distance (only used for lighting/pleating ridges, never discrete jumping).
float veinProximity(float t, float u, float isFore, vec4 sp) {
  float nV = isFore > .5 ? 7. : 6.;
  float best = 9.;
  for (int k = 0; k <= 7; k++) {
    if (float(k) > nV) break;
    float vt = veinCurveT(float(k), nV, u, isFore);
    best = min(best, abs(t - vt));
  }
  return exp(-best * best / .00038);
}

uniform vec2 wings; uniform vec3 bank, place;
// Shared wing kinematics (fold, asymmetric wingbeat with tip lag, tension close, drop snap).
vec3 transformWing(vec3 p, float s, float uSpan, float fold, float beatRoot, float beatTip, float dropSnap, float tensionEase) {
  float lagMix = smoothstep(0., 1., uSpan);
  float flap = mix(beatRoot, beatTip, lagMix * lagMix);
  // Air-drag camber whip bends outer wing tips smoothly behind the stroke
  float whip = (beatTip - beatRoot) * uSpan * uSpan * .42;

  // Subtle rhythmic chest-lunge toward viewer on each kick (unmistakable 3D beat without shrinking span!)
  float kickLunge = kick * .11 * (1. - tensionEase * .7);
  // Hinge along body vertical axis.
  // When open, wingAng centers near 0 so the giant moth stays monumental edge-to-edge even on loud kicks.
  // As tension builds, flapping stills and wings swing smoothly shut to ~1.48 rad (a razor-thin glowing seam!).
  float hingeX = .042;
  float dx = max(0., p.x - hingeX);
  float openAng = mix(wings.x, wings.y, lagMix * lagMix);
  float wingAng = mix(openAng, 1.49, tensionEase * tensionEase * (3. - 2. * tensionEase));
  float wingAngFinal = clamp(wingAng + fold, -.8, 1.50);
  float px = hingeX + dx * cos(wingAngFinal);
  // Scale forward projection modestly at peak tension so the closed blade stays sleek & sharp, never exploding past lens
  float zScale = mix(.96, .62, tensionEase);
  float pz = p.z + kickLunge + dx * sin(wingAngFinal) * zScale - whip * (1. - tensionEase * .75) * 1.25;

  // Subtle upward camber arch when wings beat down or close
  float py = p.y + dx * dx * (.052 * sin(wingAngFinal) + dropSnap * .06);

  // Drop recoil flex stretches outer tips wide and curves slightly back
  px += dropSnap * dx * .18;
  pz -= dropSnap * uSpan * uSpan * .12;

  return vec3(px * s, py, pz);
}

vec3 bodyPose(vec3 p, float tensionVal, float dropVal) {
  float pitch = .07 * sin(travel * .17) + tensionVal * .12 - dropVal * .10;
  float yaw = .11 * sin(travel * .113 + .7) * (1. - tensionVal * .65);
  float roll = .042 * sin(travel * .083 + 1.9);
  p.xy = turn(roll) * p.xy;
  p.yz = turn(pitch) * p.yz;
  p.xz = turn(yaw) * p.xz;
  // It flies: banks into its turns, and is somewhere else every moment.
  p.xy = turn(bank.z) * p.xy;
  p.yz = turn(bank.y) * p.yz;
  p.xz = turn(bank.x) * p.xz;
  return p + place;
}

void main() {
  float idx = float(gl_VertexID);
  vec4 sp = speciesWeights(chapter);

  // --- Shared motion & music state ---
  float idlePhase = travel * .52 + sin(travel * .21) * .45;
  float hover = pow(max(.5 + .5 * sin(idlePhase), .0001), 2.2) - .42;
  // Root kicks immediately forward/downward then recovers slowly; outer tips lag behind!
  float beatKickRoot = heard(.07, .0).y * .95 + kick * .85 - .22;
  float beatKickTip  = heard(.07, .24).y * .95 - .22;
  float beatRoot = clamp(beatKickRoot, -.45, 1.1) * .48 + hover * .28;
  float beatTip  = clamp(beatKickTip,  -.45, 1.1) * .48 + hover * .28 - (beatKickRoot - beatKickTip) * .36;

  // Tension rises strongly toward a razor-thin vertical glowing blade right before drop!
  float tensionEase = smoothstep(.02, .88, tension);
  float dropSnap = drop * drop;
  // Base resting dihedral kept very low so wings fill frame edge-to-edge; skull rests slightly cupped
  float fold = .04 * sin(travel * .14) + sp.z * .34 * (1. - dropSnap) * (1. - tensionEase);

  // Rest breathing shifts slightly up-right for bottom-left lyrics
  float restOffX = rest * .10;
  float restOffY = rest * .18;

  // Gaze shared by all eyespots (symmetric menacing stare with slow wandering)
  vec2 gaze = vec2(
    .19 * sin(travel * .27 + .4) + (centre - .4) * .20,
    .12 * sin(travel * .19 + 1.2) + (bass - .3) * .10
  ) * (1. - rest * .6);
  float eyeOpen = clamp(.58 + level * .52 + kick * .28 - tensionEase * .20 - rest * .18, .40, 1.22);

  vec3 pos = vec3(0.);
  vec3 col = vec3(0.);
  float lum = 0.;
  float extraSoft = 0.;
  float grainScale = 1.0;

  if (idx < 88000.) {
    // ================= FOREWINGS (0..51999) & HINDWINGS (52000..87999) =================
    float isFore = idx < 52000. ? 1. : 0.;
    float localIdx = isFore > .5 ? idx : (idx - 52000.);
    float pairIdx = floor(localIdx * .5);
    float s = mod(localIdx, 2.) < .5 ? -1. : 1.;
    float pHash  = hash1(pairIdx * 1.173 + isFore * 31.7);
    float pHash2 = hash1(pairIdx * 2.917 + 17.3 + isFore * 13.1);
    float pHash3 = hash1(pairIdx * 4.311 + 53.9 + isFore * 7.3);
    float role   = hash1(pairIdx * 7.131 + 3.1);

    float t = pHash;
    float u = pow(max(pHash2, .0001), .72);
    float isVein = 0.;
    float isEdge = 0.;
    float isBand = 0.;

    if (role < .40) {
      // Continuous unbroken branching veins with soft velvety scale skirts clinging alongside each rib
      if (pHash3 < .14 && isFore > .5) {
        // Discal cell loop near wing root
        float cellAng = pHash * 6.28318;
        t = clamp(.50 + cos(cellAng) * .20, .06, .94);
        u = clamp(.28 + sin(cellAng) * .085 + (pHash3 - .07) * .18, .08, .44);
      } else {
        float nV = isFore > .5 ? 7. : 6.;
        float k = floor(pHash * (nV + 1.));
        float vt = veinCurveT(k, nV, u, isFore);
        // Tight luminous core rib (60%) + softer powdery scale skirt (40%) so veins emerge organically from velvet
        float isCore = step(.40, fract(pHash3 * 7.13));
        float spread = isCore > .5 ? (.006 + .009 * (1. - u)) : (.028 + .034 * (1. - u));
        t = clamp(vt + (pHash3 - .5) * spread, 0., 1.);
      }
      isVein = 1.;
    } else if (role < .58) {
      // Thick luminous costal leading edge & scalloped outer margin fringe
      if (pHash3 < .34 && isFore > .5) {
        t = 1. - pow(max(pHash, .0001), 2.3) * .055;
        u = pow(max(pHash2, .0001), .76);
        isEdge = 1.5;
      } else {
        u = 1. - pow(max(pHash2, .0001), 2.2) * .085;
        isEdge = 1.0;
      }
    } else if (role < .78) {
      // Softly scalloped silk lunule crossbands curving organically between veins
      float nV = isFore > .5 ? 7. : 6.;
      float bandPick = pHash3 < .48 ? 0. : 1.;
      float lunule = abs(sin(t * nV * 3.14159));
      float wave = bandPick < .5
        ? (.50 + .038 * lunule + .024 * sin(t * 7.5 + isFore * 1.2))
        : (.77 + .030 * lunule + .018 * cos(t * 11. + isFore * .7));
      // Softer dusty band width (not thin hard laser stripes!)
      u = clamp(wave + (pHash2 - .5) * .082, .04, .98);
      isBand = 1.;
    } else {
      // Rich velvety dark membrane scales filling inter-vein windows with organic noise mottling
      u = clamp(pow(max(pHash2, .0001), .65), .04, .97);
    }

    float veinMask = max(isVein * .85, veinProximity(t, u, isFore, sp));
    float ang, maxR;
    vec3 lp = wingLocal(t, u, isFore, sp, ang, maxR);
    // Crisp chitin pleat ridges along veins catch grazing light
    lp.z += (veinMask - .2) * .026 * u;

    // --- Sound wave IS the wing pattern: pitch runs from body (0) outward (1) ---
    float band = clamp(u * .94 + (1. - isFore) * .06, 0., 1.);
    float age = u * .52 + abs(t - .5) * .07;
    vec2 h = heard(band, age);
    float played = h.y * h.y;
    float baseLoud = h.x * h.x;

    // Notes physically lift the wing surface in Z as they ripple outward
    float liftZ = h.y * .15 * (.45 + .75 * veinMask + .5 * isBand) + baseLoud * .03;
    lp.z += liftZ * (1. - tensionEase * .5);

    float uSpan = clamp((lp.x - .05) / 1.25, 0., 1.);
    vec3 wp = transformWing(lp, s, uSpan, fold, beatRoot, beatTip, dropSnap, tensionEase);

    // High hits shake loose scale dust cleanly off scalloped outer wing edges!
    float edgeDist = smoothstep(.82, 1., u);
    float shedSeed = hash1(pairIdx * 3.71 + s * 11.3 + isFore * 5.);
    float shedTrig = smoothstep(.16, .88, hits.z) * edgeDist * step(.48, shedSeed);
    float shedAge = fract(shedSeed * 3. + travel * .35);
    if (shedTrig > .01) {
      wp += vec3(s * (shedTrig * .20 + shedAge * .11), shedTrig * .14 * (pHash3 - .32), (pHash2 - .5) * .20 * shedTrig);
      extraSoft += shedTrig * 1.9;
    }

    // Carve deep dark velvet orbital sockets behind the main eyespots
    float eForeR = dot(sp, vec4(.50, .54, .46, .58));
    float eForeT = dot(sp, vec4(.54, .54, .48, .60));
    float eHindR = dot(sp, vec4(.51, .56, .51, .51));
    float eHindT = dot(sp, vec4(.46, .46, .46, .44));
    // Atlas (sp.x) has TWO unmistakable colossal forewing eyespots only (no competing hind dots!)
    float eyeWeight = isFore > .5 ? (sp.x + sp.y * .65 + sp.w * .0) : (sp.y * .92 + sp.w * 1.0);
    float eyeRad = isFore > .5 ? dot(sp, vec4(.215, .105, .09, .09)) : dot(sp, vec4(.00, .145, .00, .205));
    float dEye = length(vec2((t - (isFore > .5 ? eForeT : eHindT)) * .76, (u - (isFore > .5 ? eForeR : eHindR))));
    float eyeCut = smoothstep(eyeRad * .90, eyeRad * 1.38, dEye);
    float eyeMask = mix(1., eyeCut, clamp(eyeWeight, 0., 1.));

    // Carve cavernous skull eye sockets, nasal cavity & teeth gaps on Death's-head species (sp.z)
    float skullCarve = 1.;
    float skullGlow = 0.;
    if (sp.z > .02) {
      vec2 sk = vec2(lp.x, lp.y);
      float dSock = length((sk - vec2(.15, .10)) * vec2(1.0, .86));
      float dNose = length((sk - vec2(.04, -.04)) * vec2(1.6, 1.0));
      float dMouth = smoothstep(.18, .08, sk.x) * smoothstep(.07, .02, abs(sk.y + .18));
      // Subtle wing-edge bone frame flanking the skull
      float craniumRim = exp(-sq((length((sk - vec2(.08, .18)) * vec2(.80, .92)) - .24) / .045));
      float teeth = smoothstep(.70, .95, sin(sk.x * 78.)) * smoothstep(.18, .05, abs(sk.y + .18)) * smoothstep(.20, .03, sk.x);
      float cut = smoothstep(.085, .135, dSock) * smoothstep(.032, .062, dNose) * (1. - dMouth * .85);
      skullCarve = mix(1., cut, sp.z);
      skullGlow = (craniumRim * .22 + teeth * .42) * sp.z;
    }

    pos = bodyPose(wp, tensionEase, dropSnap);

    // Rich silky velvet contrast with organic scale mottling (like powdery moth wings, never wireframe!)
    float mottle = .62 + .55 * noise(vec2(t * 14. + isFore * 3.1, u * 11. + s * .2));
    // Soft oblique 3D camber & pleat shading gives wings sculptural volume
    float pleatLight = .72 + .42 * sin(t * (isFore > .5 ? 7. : 6.) * 6.28318 + .6);
    // Overhead chiaroscuro: sweeping upper costal edge catches light, deep lower folds fall into velvet shadow
    float topLight = .72 + .40 * smoothstep(-.55, .65, lp.y);
    // Real 3D cast shadow: forewing hovers forward in Z and shades the upper margin of the hindwing!
    float hindShadow = isFore < .5 ? mix(.42, 1.0, smoothstep(.98, .54, t)) : 1.0;
    float baseVelvet = (.016 + .046 * veinMask + .052 * isBand * (1. - isVein * .35) + .082 * isEdge) * mottle * pleatLight * topLight;
    // Outer scalloped margin and costal leading edge flare brightly into a razor seam during tension!
    float seamGlow = isEdge > 1.2 ? (tensionEase * 1.15 + .18) : (isEdge * tensionEase * .72);
    float edgeRim = smoothstep(.66, 1., u) * .18 * (1. + abs(sin(tensionEase * 1.45)) * 1.15);

    // Strongly quiet crossband grid bars at peak tension so only the molten glowing blade edge remains!
    float interiorMute = mix(1., .12 + .88 * clamp(isEdge, 0., 1.), tensionEase * tensionEase);
    float bandTensionMute = mix(1., .18, tensionEase * isBand * (1. - step(.5, isEdge)));
    lum = (baseVelvet * bandTensionMute + seamGlow + edgeRim + skullGlow) * interiorMute;
    lum += baseLoud * (.11 + .24 * veinMask + .17 * isBand * bandTensionMute) * mottle * topLight * interiorMute;
    lum += played * (.92 + 2.7 * veinMask + 2.6 * isEdge + 1.35 * isBand * bandTensionMute) * mix(1., .24 + .76 * clamp(isEdge, 0., 1.), tensionEase);
    lum += dropSnap * (.24 + .40 * isEdge);
    lum += rest * .045;
    // Plush shoulder fur fade blends wing roots smoothly into thorax
    lum *= mix(1.22, 1.0, smoothstep(.04, .24, u)) * hindShadow;
    // Dim interior strongly behind carved eye sockets and skull voids
    lum *= mix(.02, 1., eyeMask) * mix(.03, 1., skullCarve);
    // Keep organic grain brightness variation like silky dust (Planet style)
    lum = max(lum * (.36 + 1.28 * pHash3 * pHash3), .0025);
    if (isFore < .5) lum *= .84;

    // Fine crystalline grains on veins and edges; slightly softer scale dust on membrane
    grainScale = mix(1.12, .80, max(veinMask, step(.5, isEdge)));
    // Full dramatic spectrum: deep ember thorax -> tungsten mid-wing -> electric arc tips!
    col = hue(clamp(u * .94 + isEdge * .08 - (1. - isFore) * .06, 0., 1.));
    col = mix(col, hue(.38), clamp(skullGlow * 1.4, 0., .65));

  } else if (idx < 102000.) {
    // ================= DEDICATED 3D EYESPOTS — OR 3D SKULL ON SPECIES 2 (88000..101999) =================
    float eIdx = idx - 88000.;
    if (sp.z > .5) {
      // --- DEATH'S-HEAD RORSCHACH SKULL (14,000 weathered bone-dust grains integrated into wings & thorax!) ---
      float s = mod(eIdx, 2.) < .5 ? -1. : 1.;
      float kIdx = floor(eIdx * .5);
      float h1 = hash1(kIdx * 1.73 + 11.1);
      float h2 = hash1(kIdx * 3.11 + 27.7);
      float h3 = hash1(kIdx * 5.47 + 63.3);
      float part = hash1(kIdx * 8.19 + 3.9);

      // Skull emerges hauntingly when wings fold half closed, stays softly veiled when wide open
      float halfClosed = smoothstep(.02, .45, fold + tensionEase * .5);
      float wingHug = mix(1.06, .92, clamp(fold * 1.4, 0., 1.));
      float x = 0., y = 0., z = .10;
      float bandSk = .40;
      float boneLit = .36;

      if (part < .34) {
        // Weathered bone cranium mass (filled softly with dust mottling — NO hard cartoon wireframe outline!)
        float a = mix(.0, 1.57, h1);
        float r = pow(max(h2, .0001), .48) * .245;
        x = cos(a) * r * .92 * wingHug;
        y = .09 + sin(a) * r * .96;
        // Softly carve dark orbital recesses and gaunt temple shadows out of the cranium mass
        float dSock = length((vec2(x, y) - vec2(.118 * wingHug, .085)) * vec2(1.0, .86));
        float dTemple = exp(-sq((x - .22 * wingHug) / .055) - sq((y - .15) / .075));
        float dome = sqrt(max(0., 1. - sq(x / .24) - sq((y - .09) / .25)));
        float mottleBone = .50 + .72 * noise(vec2(x * 22. + s * .5, y * 22.));
        z = .085 + dome * .115 - dTemple * .045;
        boneLit = (.10 + .50 * dome) * mottleBone * smoothstep(.068, .105, dSock) * (1. - dTemple * .65);
        bandSk = mix(.34, .50, dome);
      } else if (part < .52) {
        // Fierce overhanging supraorbital brow & shadowed cheekbone ridge (NO crisp closed oval wire!)
        float isBrow = step(.35, h2);
        if (isBrow > .5) {
          float t = h1;
          x = mix(.028, .205, t) * wingHug;
          // Angry inward slope toward nose bridge
          y = .148 + sin(t * 3.14159) * .022 - (1. - t) * .026 + (h3 - .5) * .024;
          z = .165 + sin(t * 3.14159) * .042;
          boneLit = (.28 + .54 * sin(t * 3.14159)) * (.55 + .55 * h3);
          bandSk = .48;
        } else {
          // Soft dark-bordered lower rim under socket
          float t = h1;
          x = mix(.055, .185, t) * wingHug;
          y = .028 - sin(t * 3.14159) * .024 + (h3 - .5) * .018;
          z = .135 + sin(t * 3.14159) * .025;
          boneLit = (.14 + .28 * sin(t * 3.14159)) * (.5 + .5 * h3);
          bandSk = .32;
        }
      } else if (part < .68) {
        // Gaunt high zygomatic cheekbones curving outward into wing shadow
        float t = h1;
        float arch = sin(t * 3.14159);
        x = mix(.072, .255, t) * wingHug;
        y = .008 - arch * .058 + t * .042 + (h2 - .5) * .038;
        z = .118 + arch * .062 - t * .065;
        boneLit = (.18 + .46 * arch) * (.45 + .65 * h3) * (1. - .35 * t);
        bandSk = .38 + .12 * arch;
      } else if (part < .77) {
        // Subtle weathered nasal bridge & upper arch fading softly into dark cavity (no hard keyhole ring!)
        if (h3 < .38) {
          x = (h1 - .5) * .014;
          y = mix(-.055, .095, h2);
          z = .168 + smoothstep(-.055, .095, y) * .022;
          boneLit = .48 * smoothstep(-.055, .02, y) * (.5 + .5 * h3);
        } else {
          float t = h1;
          float noseArch = sin(t * 3.14159);
          x = noseArch * .040 * (1. - .38 * t) * wingHug;
          y = mix(.015, -.088, t) + (h2 - .5) * .014;
          z = .148 - t * .02;
          // Keep lower edge dim so nasal opening sinks into pitch shadow
          boneLit = (.12 + .34 * (1. - t)) * (.45 + .55 * h3);
        }
        bandSk = .30;
      } else if (part < .91) {
        // Narrow gaunt maxilla teeth (4 vertical ivory bars per side fused over black jaw void)
        float toothIdx = floor(h1 * 4.);
        float tx = (.014 + toothIdx * .028) * wingHug;
        float ty = mix(-.205, -.115, h2) - toothIdx * .004;
        x = tx + (h3 - .5) * .013;
        y = ty;
        z = .148 - toothIdx * .014;
        float enamel = sin(h2 * 3.14159);
        boneLit = (.24 + .58 * enamel) * (.55 + .45 * h3) * (1. - toothIdx * .12);
        bandSk = .42 + .14 * enamel;
      } else {
        // Subtle weathered jawbone edge curving down into abdomen shadow
        float t = h1;
        x = mix(.0, .175, t) * wingHug;
        y = mix(-.295, -.12, pow(max(t, .0001), 1.45)) + (h2 - .5) * .028;
        z = .105 - t * .04;
        boneLit = (.16 + .32 * (1. - t)) * (.45 + .55 * h3);
        bandSk = .34;
      }

      // Gently tuck skull into body space so feathered antennae rise clearly above it!
      float skScale = mix(1.00, .90, tensionEase);
      vec3 skPos = vec3(x * s * skScale, y * skScale - .01, z + .05 * tensionEase + kick * .11 * (1. - tensionEase * .7));
      pos = bodyPose(skPos, tensionEase, dropSnap);
      vec2 hs = heard(bandSk, .04);
      // Stronger presence as wings half-close, still eerily visible when open, softens at full closed blade
      float vis = smoothstep(.50, .82, sp.z) * mix(.72, 1.15, halfClosed) * mix(1., .32, tensionEase * tensionEase);
      lum = (boneLit + hs.y * 1.25 + kick * .22 + dropSnap * .20) * vis;
      grainScale = .78;
      col = hue(clamp(bandSk, 0., 1.));
    } else {
      // --- DEDICATED 3D WATCHING EYESPOTS (Atlas, Luna, Peacock) ---
      float slot = mod(eIdx, 4.);
      float isFore = slot < 2. ? 1. : 0.;
      float s = mod(slot, 2.) < .5 ? -1. : 1.;
      float pIdx = floor(eIdx / 4.);
      float h1 = hash1(pIdx * 1.91 + slot * 7.3);
      float h2 = hash1(pIdx * 3.17 + slot * 19.1);
      float h3 = hash1(pIdx * 5.23 + slot * 3.7);

      // Atlas (sp.x): TWO colossal forewing eyespots only. Luna (sp.y): 4. Peacock (sp.w): 2 giant hindwing eyespots.
      float eWeight = isFore > .5
        ? dot(sp, vec4(1.0, .68, .0, .0))
        : dot(sp, vec4(.0, .95, .0, 1.0));
      float eR = isFore > .5
        ? dot(sp, vec4(.50, .54, .46, .58))
        : dot(sp, vec4(.51, .56, .51, .51));
      float eT = isFore > .5
        ? dot(sp, vec4(.54, .54, .48, .60))
        : dot(sp, vec4(.46, .46, .46, .44));
      float radius = isFore > .5
        ? dot(sp, vec4(.215, .105, .09, .09))
        : dot(sp, vec4(.00, .145, .00, .205));
      radius *= .88 + .25 * eyeOpen;

      float ang0, maxR0;
      vec3 centerL = wingLocal(eT, eR, isFore, sp, ang0, maxR0);

      float theta = h1 * 6.28318;
      float er = 0.;
      float oz = 0.;
      float partType = h2;
      // Deep black pupil dilates with loudness
      float pupilSize = mix(.28, .48, clamp(level * .85 + kick * .40 - tensionEase * .22, 0., 1.));
      float glintMask = 0.;
      float bandEye = .40;

      if (partType < .065) {
        // Wet glass-like cornea specular glints: perched cleanly at 10-11 o'clock rim of the pupil!
        float isMain = step(.28, h3);
        float ga = isMain > .5 ? mix(1.55, 2.25, h1) : mix(-.85, -.62, h1);
        float gr = isMain > .5 ? mix(.26, .35, fract(h3 * 7.3)) : mix(.28, .32, fract(h3 * 5.1));
        vec2 gp = vec2(cos(ga), sin(ga)) * gr + gaze * .16;
        er = length(gp);
        theta = atan(gp.y, gp.x);
        oz = .090;
        glintMask = isMain > .5 ? 1.18 : .26;
        bandEye = .84;
      } else if (partType < .26) {
        // Sculpted overhanging orbital brow & dark velvet outer socket ring
        er = .97 + (h3 - .5) * .11;
        oz = .048 * sin(theta + .4) + .022;
        bandEye = .06 + .12 * h3;
      } else if (partType < .86) {
        // Rich organic fibrous radial iris curving deeply into the pitch-black pupil void!
        float spoke = round(theta / 6.28318 * 58.) / 58. * 6.28318;
        theta = mix(theta, spoke, .64) + (h3 - .5) * .055;
        float innerEdge = pupilSize + .02 + .028 * sin(theta * 13. + h1 * 1.5);
        er = mix(innerEdge, .84, pow(max(h3, .0001), .62));
        // Deep recessed concave ocular funnel
        oz = -.082 * pow(max(1. - (er - pupilSize) / max(.1, .84 - pupilSize), .0001), 1.6);
        // Warm amber/fire glowing gently near inner iris -> brooding deep ember outward
        bandEye = mix(.42, .08, clamp((er - pupilSize) / .50, 0., 1.));
      } else {
        // Feathered irregular inner iris edge — NO bright neon wireframe circle!
        float irregular = .025 * sin(theta * 9.) + (h3 - .5) * .055;
        er = pupilSize + .035 + irregular;
        oz = -.072;
        bandEye = .30 + .16 * h3;
      }

      float innerMask = smoothstep(.90, .42, er);
      vec2 eyeXY = vec2(cos(theta), sin(theta)) * er;
      float lidRatio = clamp(.66 + .28 * eyeOpen, .48, .96);
      eyeXY.y *= lidRatio;
      eyeXY.x *= 1.08;
      eyeXY += gaze * innerMask * .24;
      eyeXY *= radius;

      vec3 lp = centerL + vec3(eyeXY.x, eyeXY.y, oz + .018);
      float uSpan = clamp((lp.x - .05) / 1.25, 0., 1.);
      vec3 wp = transformWing(lp, s, uSpan, fold, beatRoot, beatTip, dropSnap, tensionEase);
      pos = bodyPose(wp, tensionEase, dropSnap);

      vec2 hEye = heard(bandEye, .05);
      if (glintMask > .1) {
        lum = glintMask * (2.3 + hEye.y * 2.0 + kick * .85) * (.62 + .38 * eyeOpen);
        grainScale = .78;
      } else if (partType < .26) {
        float brow = smoothstep(-.35, .85, sin(theta));
        lum = (.08 + .30 * brow + hEye.y * 1.15 + tensionEase * .22) * (.5 + .5 * h3);
        grainScale = .84;
      } else if (partType < .86) {
        float pupilFade = smoothstep(pupilSize, pupilSize + .14, er);
        float key = .35 + .65 * clamp(sin(theta + .55), -.1, 1.);
        float ring = .5 + .5 * sin(er * 22. + h1 * 1.8);
        lum = (.12 + .24 * ring + hEye.y * 1.15 + level * .20) * key * pupilFade * (.4 + .7 * h3);
        grainScale = .78;
      } else {
        float topArc = .12 + .88 * smoothstep(.05, .92, sin(theta));
        lum = (.14 + hEye.y * .9 + kick * .22) * topArc * (.45 + .55 * h3);
        grainScale = .76;
      }
      lum *= clamp(eWeight, 0., 1.);
      if (eWeight < .05) pos = vec3(99., 99., 99.);
      col = hue(clamp(bandEye, 0., 1.));
    }

  } else if (idx < 110000.) {
    // ================= BODY, THORAX, SKULL CREST, HEAD & ANTENNAE (102000..109999) =================
    float bIdx = idx - 102000.;
    float h1 = hash1(bIdx * 1.37 + 11.7);
    float h2 = hash1(bIdx * 2.71 + 43.3);
    float h3 = hash1(bIdx * 5.09 + 91.9);

    if (bIdx < 4800.) {
      // Compact furry thorax & segmented tapered abdomen
      float t = h1;
      float y = mix(-.44, .18, t);
      float thorax = exp(-sq((t - .76) / .20)) * .088;
      float abdomen = sin(pow(max(t, .0001), .82) * 3.14159) * .064 * (1. - .35 * smoothstep(.5, .95, t));
      float segRing = 1. + .12 * sin(t * 58.) * (1. - smoothstep(.55, .75, t));
      float rad = max(.014, (thorax + abdomen) * segRing);
      float fur = step(.60, h3) * pow(max(h2, .0001), 1.4) * .042;
      float a = h2 * 6.28318;
      rad *= 1. + bass * .10 + kick * .07;
      vec3 bp = vec3(cos(a) * (rad + fur), y + (h3 - .5) * .016, sin(a) * (rad * .85 + fur * .6) + .042 + kick * .11 * (1. - tensionEase * .7));
      pos = bodyPose(bp, tensionEase, dropSnap);
      float band = mix(.04, .38, t);
      vec2 hb = heard(band, (1. - t) * .16);
      float front = smoothstep(-.01, .06, bp.z);
      // Velvety dark banding between abdomen segments + soft dorsal highlight for macro-photo tactility!
      float segDark = mix(.48 + .52 * smoothstep(-.4, .5, sin(t * 58.)), 1.0, smoothstep(.56, .74, t));
      float sideRim = .65 + .45 * pow(abs(cos(a)), 1.6);
      // Mute thorax & abdomen strongly on skull species so grinning teeth pop out of pure black void!
      float skullThoraxDim = mix(1., .16, sp.z * smoothstep(-.36, .18, bp.y));
      lum = (.05 + .18 * front + .14 * step(.60, h3) + hb.y * 1.28) * (.40 + .90 * h3) * segDark * sideRim * skullThoraxDim;
      grainScale = mix(.86, 1.12, step(.60, h3));
      col = hue(clamp(band * .88, 0., 1.));

    } else if (bIdx < 5400.) {
      // Head & tiny gleaming dark compound eyes
      float hIdx = bIdx - 4800.;
      float s = mod(hIdx, 2.) < .5 ? -1. : 1.;
      float a = h1 * 6.28318;
      float phi = acos(clamp(1. - 2. * h2, -1., 1.));
      float isEye = step(.35, h3);
      vec3 ep = isEye > .5
        ? vec3(s * .040, .208, .076 + kick * .11 * (1. - tensionEase * .7)) + vec3(sin(phi) * cos(a), cos(phi), sin(phi) * sin(a)) * .024
        : vec3(0., .202, .058 + kick * .11 * (1. - tensionEase * .7)) + vec3(sin(phi) * cos(a), cos(phi), sin(phi) * sin(a)) * .036;
      pos = bodyPose(ep, tensionEase, dropSnap);
      vec2 hh = heard(.75, .02);
      // Hide bright compound eye dots on Death's-head skull species so sockets stay pitch-black!
      float eyeHide = mix(1., .04, sp.z);
      lum = (isEye > .5 ? (.68 + hh.y * 1.8 + kick * .40) : (.12 + hh.y * .75)) * eyeHide;
      col = hue(isEye > .5 ? .88 : .30);
      grainScale = .85;

    } else {
      // Graceful silk-moth fern-plume antennae with 36 tapering curled barbs & outward tips!
      float aIdx = bIdx - 5400.;
      float s = mod(aIdx, 2.) < .5 ? -1. : 1.;
      float t = h1;
      float isBarb = step(.22, h2);
      float qt = isBarb > .5 ? (floor(t * 36.) + .5) / 36. : t;
      // S-curve soaring up then curling gracefully outward at tips
      float cx = .020 + pow(max(qt, .0001), .96) * .45 + .058 * sin(qt * 3.4);
      float cy = .20 + pow(max(qt, .0001), .72) * .39 - .095 * qt * qt * qt;
      float cz = .072 + qt * .13 - .06 * qt * qt + kick * .11 * (1. - tensionEase * .7);
      float vib = sin(qt * 12. + travel * 6.) * (hits.z * .020 + treble * .008);
      cx += vib;
      if (isBarb > .5) {
        float q2 = min(1., qt + .015);
        vec2 p1 = vec2(cx - vib, cy);
        vec2 p2 = vec2(
          .020 + pow(max(q2, .0001), .96) * .45 + .058 * sin(q2 * 3.4),
          .20 + pow(max(q2, .0001), .72) * .39 - .095 * q2 * q2 * q2
        );
        vec2 tang = normalize(p2 - p1);
        vec2 norm = vec2(-tang.y, tang.x);
        float barbSide = h3 < .5 ? -1. : 1.;
        // Natural barb length variation + soft oval plume envelope
        float lenVar = .82 + .34 * hash1(qt * 137.3 + barbSide * 19.);
        float barbLen = sin(pow(max(qt, .0001), .62) * 3.14159) * .082 * lenVar * (barbSide > 0. ? .82 : 1.08);
        float bFrac = pow(max(fract(h2 * 19.3), .0001), .85);
        // Gentle droop curve along each barb (quadratic sweep backward!)
        vec2 offset = norm * barbSide * bFrac * barbLen - tang * (bFrac * bFrac * .46 * barbLen);
        cx += offset.x;
        cy += offset.y;
        cz += .018 * bFrac * barbSide;
      }
      pos = bodyPose(vec3(cx * s, cy, cz), tensionEase, dropSnap);
      vec2 ha = heard(clamp(.58 + qt * .40, 0., 1.), qt * .12);
      lum = (isBarb > .5 ? .24 : .62) + ha.y * 2.1 + hits.z * .55;
      col = hue(clamp(.60 + qt * .38, 0., 1.));
      grainScale = isBarb > .5 ? .72 : .88;
    }

  } else {
    // ================= LOCALIZED DRIFTING DUST & ORGANIC DROP SHOCK CLOUD (110000..119999) =================
    float dIdx = idx - 110000.;
    float h1 = hash1(dIdx * 1.43 + 7.1);
    float h2 = hash1(dIdx * 3.11 + 29.7);
    float h3 = hash1(dIdx * 6.07 + 61.3);
    float h4 = hash1(dIdx * 9.31 + 101.1);

    float isShock = step(.52, h4);
    if (isShock > .5 && drop > .01) {
      // Swirling turbulent cloud of dust blasted past the camera lens (no straight laser spokes!)
      float phase = 1. - drop;
      float swirl = h1 * 6.28318 + phase * (1.2 + h2 * 1.4) * (h4 > .76 ? 1. : -1.);
      float spread = .32 + pow(max(h2, .0001), .62) * 1.45;
      float zFly = -0.35 + phase * (2.6 + h3 * 2.1);
      pos = vec3(
        cos(swirl) * spread * (1. + max(0., zFly) * .55) + sin(h3 * 19. + phase * 4.) * .18,
        sin(swirl) * spread * .68 * (1. + max(0., zFly) * .55) + cos(h2 * 17. + phase * 3.) * .14,
        zFly
      );
      lum = drop * (.32 + 1.1 * h3 * h3) * smoothstep(2.3, .2, zFly);
      extraSoft = .6 + max(0., zFly - .4) * 2.2;
      col = hue(clamp(.18 + h1 * .78, 0., 1.));
      grainScale = 1.10;
    } else {
      // Truly organic turbulent scale dust flaking off the REAL wing outline (no parenthesis arcs!)
      float s = h4 < .26 ? -1. : 1.;
      float isForeD = step(.38, fract(h1 * 3.71));
      float dt = fract(h1 * 5.13);
      float angD, maxRD;
      vec3 edgePt = wingLocal(dt, mix(.82, 1.0, fract(h2 * 2.9)), isForeD, sp, angD, maxRD);
      float life = fract(h3 + travel * .026 * (.35 + h2));
      // Turbulent curling upward soot-like drift peeling away from wingtips & margins
      float n1 = noise(vec2(dt * 4.5 + h3 * 7., life * 2.8 + travel * .09)) - .5;
      float n2 = noise(vec2(h2 * 6.3, life * 3.2 - travel * .07)) - .5;
      float spread = pow(max(life, .0001), .82) * (.55 + hits.z * .30);
      vec3 dp = edgePt + vec3(
        spread * (.45 + n1 * 1.15) * (edgePt.x > .1 ? 1. : .3),
        spread * (.42 + n2 * 1.10) + life * .24,
        (h2 - .5) * (.55 + life * 1.15)
      );
      float uSpanD = clamp((edgePt.x - .05) / 1.25, 0., 1.);
      pos = bodyPose(transformWing(dp, s, uSpanD, fold, beatRoot, beatTip, dropSnap, tensionEase), tensionEase, dropSnap);
      float fade = sin(life * 3.14159);
      lum = (.035 + .16 * fade * (.30 + level + hits.z * 1.25)) * (.25 + 1.2 * h3 * h3) * (1. - life * .62);
      extraSoft = .75 + abs(pos.z - .34) * 1.8 + life * 1.4;
      col = hue(clamp(.18 + dt * .76, 0., 1.));
      grainScale = .96;
    }
  }

  // --- Perspective projection: giant moth fills viewport edge-to-edge! ---
  float camDist = 1.96 + tensionEase * .52;
  float near = 1. / max(.34, camDist - pos.z);
  vec2 at = pos.xy * near * 1.92;
  float aspect = size.x / size.y;
  if (size.x >= size.y) {
    at.x /= aspect;
  } else {
    // Portrait phone view: pull wingtips cleanly inside frame while keeping vertical presence imposing!
    float fitX = clamp(aspect * .73, .34, .76);
    at.x = at.x * fitX / aspect;
    at.y *= clamp(aspect * 1.12, .50, .88);
  }
  at.x += restOffX;
  at.y += restOffY + .03;
  gl_Position = vec4(at, 0., 1.);

  // --- Optical depth of field (razor sharp micro-grains like Planet, flat bokeh discs near/far) ---
  float focusZ = .34 + min(0., place.z);
  float focus = abs(pos.z - focusZ);
  float grain = 1.06 * max(unit, .58) * grainScale;
  soft = (focus * 4.8 + extraSoft) * unit;
  soft = min(soft, 24. * unit);
  gl_PointSize = grain * 2. + soft * 2.;

  float area = grain / (grain + soft);
  float depthDim = .42 + .58 * smoothstep(-1.1, .50, pos.z - place.z);
  tone = col * lum * area * area * 2.68 * depthDim;
  // Far off, the same grains fill less of the screen; they share the light, or it would glare.
  tone *= clamp(pow(near / .5, 1.7), .05, 1.);
}`;

const FRAG = `#version 300 es
precision highp float;
in vec3 tone;
in float soft;
out vec4 color;
void main() {
  float d = length(gl_PointCoord - .5) * 2.;
  if (d > 1.) discard;
  float shape = mix(exp(-d * d * 3.2), smoothstep(1., .80, d) * .72, clamp(soft / 6., 0., 1.));
  color = vec4(tone * shape, 1.);
}`;

export default function create({ gl, make, add, frame }: Kit): Scene {
  const grains = make(VERT, FRAG);
  const empty = gl.createVertexArray();
  let since = 9, long = .55, power = .4, strong = .4, was = 0, rush = 99, last = 0;
  const at = [0, 0, 0], speed = [0, 0, 0];
  // One wingbeat: forward quickly, back past the middle, and open again.
  const stroke = (t: number) => {
    const x = t / long;
    if (x <= 0 || x >= 1) return 0;
    return x < .42 ? Math.sin(x / .42 * Math.PI) ** 1.4 : -.42 * Math.sin((x - .42) / .58 * Math.PI);
  };
  return {
    draw() {
      const { dt, time, travel, energy, drop, tension, rest } = frame;
      since += dt; rush += dt;
      if (drop > was + .3) rush = 0;
      was = drop;
      if (frame.beat && since > .2) {
        long = Math.min(.8, Math.max(.3, (time - last) * .96));
        last = time; since = 0; strong = .3 + energy * .75;
        speed[1] += .45 * strong; speed[2] += .5 * strong;
      } else if (since > 1.4) { long = 1.3; since = 0; strong = .26; speed[1] += .12; }
      power += (strong - power) * (1 - Math.exp(-dt / .08));
      // On the drop it comes straight over whoever watches, and is found again far off, turning back.
      const over = rush < .55 ? (rush / .55) ** 2 : 0;
      const away = rush >= .55 && rush < 9 ? Math.exp(-(rush - .55) / 1.5) : 0;
      const calm = 1 - tension * .92, wide = (.12 + energy * .4) * calm * (1 - rest * .8);
      const goal = [wide * 1.1 * Math.sin(travel * .37) + .2 * wide * Math.sin(travel * .91), wide * .5 * Math.sin(travel * .53 + 1), -.25 - wide * .9 * (.5 + .5 * Math.sin(travel * .29 + 2)) + tension * .5];
      for (let i = 0; i < 3; i++) { speed[i] += ((goal[i] - at[i]) * 7 - speed[i] * 3.6) * dt; at[i] += speed[i] * dt; }
      const set = grains.use();
      const flap = stroke(since) * power * 1.35 * calm, tip = stroke(since - .055) * power * 1.6 * calm;
      set.wings([flap - over * .45 + away * .2, tip - over * .7 + away * .2]);
      set.bank([.62 * wide * Math.sin(travel * .37 + 1.2) + away * .9 * Math.sin(rush * 1.7), -.35 * flap - .3 * wide * Math.sin(travel * .53) - over * .5 + away * .25, -speed[0] * .55 - away * .5 * Math.cos(rush * 1.7)]);
      set.place([at[0], at[1] - over * .25 + away * .1, at[2] + over * 1.75 - away * 2.6]);
      add();
      gl.bindVertexArray(empty);
      gl.drawArrays(gl.POINTS, 0, GRAINS);
    },
    dispose() {
      grains.dispose();
      gl.deleteVertexArray(empty);
    },
  };
}
