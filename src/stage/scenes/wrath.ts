// Wrath: a deeply carved temple guardian mask hanging in true black, unfolded from itself.
// Wet urushi lacquer relief carved deep: wide wrathful glaring eyes, flared lion nose,
// gleaming ivory tusks, wide curling tongue, carved sweeping flame eyebrows & temple wings,
// a crown of five small skulls, and a solid hinged clacking jaw. Behind it shoulders a larger
// looming mask; out of its pitch-black gaping mouth peers a smaller one. On a build-up every
// face seals its eyes, the lacquer plunges into dark shadow, and a razor fissure splits the wood.
// On the drop the front mask splits down the jagged seam, pushing you through into the awake
// one behind it while the broken halves linger asymmetrically around the edges until the next part.
import type { Kit, Scene } from '../engine';
import { COMMON, WALK } from '../glsl';

const FRAG = `#version 300 es
precision highp float;
in vec2 uv; out vec4 color;
${COMMON}${WALK}

uniform vec3 camPos, camAim;
uniform float camZoom, camRoll;
uniform float folding; // 0 as it is, 1 two halves grown together, 2 rings of them without end
uniform float spin;
uniform vec3 keyPos;
uniform float keyDim;
uniform float dropFlash;
uniform float skullBeat;
uniform float buildCrack;

uniform vec4 mPos0, mRot0, mAct0, mExt0, mSpl0;
uniform vec4 mPos1, mRot1, mAct1, mExt1, mSpl1;
uniform vec4 mPos2, mRot2, mAct2, mExt2, mSpl2;
uniform vec4 mPos3, mRot3, mAct3, mExt3, mSpl3;
uniform vec4 mPos4, mRot4, mAct4, mExt4, mSpl4;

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
float capsule(vec3 p, vec3 a, vec3 b, float ra, float rb) {
  vec3 pa = p - a, ba = b - a;
  float h = clamp(dot(pa, ba) / max(dot(ba, ba), 1e-5), 0., 1.);
  return length(pa - ba * h) - mix(ra, rb, h);
}
// Smooth Lipschitz-safe organic flame lick sweeping upward/outward (min radius .014 prevents detached specks!)
float flameLick(vec3 p, vec3 root, vec3 dir, float len, float r0, float bend, float waveFreq) {
  vec3 rel = p - root;
  float h = clamp(dot(rel, dir) / len, 0., 1.);
  vec3 side = normalize(cross(dir, vec3(0., 0., 1.) + vec3(.001, 0., 0.)));
  float curl = bend * h * h + .038 * sin(h * waveFreq) * h;
  vec3 spine = root + dir * (h * len) + side * curl + vec3(0., 0., -.08 * h * h);
  float r = max(r0 * (1. - .78 * h * h), .016);
  return (length(p - spine) - r) * .78;
}
float tuskArc(vec3 p, vec3 a, vec3 b, vec3 c, float r0, float r1) {
  return smin(capsule(p, a, b, r0, mix(r0, r1, .45)), capsule(p, b, c, mix(r0, r1, .45), r1), .028);
}

mat3 rotEuler(vec3 r) {
  float cy = cos(r.x), sy = sin(r.x);
  float cx = cos(r.y), sx = sin(r.y);
  float cz = cos(r.z), sz = sin(r.z);
  return mat3(cz, sz, 0., -sz, cz, 0., 0., 0., 1.)
       * mat3(1., 0., 0., 0., cx, -sx, 0., sx, cx)
       * mat3(cy, 0., -sy, 0., 1., 0., sy, 0., cy);
}

float splitCrack(float y, float seed) {
  return .048 * sin(y * 8.4 + seed * 3.1) + .022 * sin(y * 19.2 - seed * 5.7) + .010 * sin(y * 37. + seed * 1.9);
}

struct Traits {
  float faceW, faceH;
  float browArch, browFlare;
  float eyeSize, eyeSlant, eyeSpread;
  float noseW, noseTip;
  float tuskLen, finSpread;
  float skullTall, jawW, trimSeed;
  float jcs, jsn;
  float scs, ssn;
};
Traits getTraits(float seed, float jawOpen) {
  Traits t;
  float s1 = hash1(seed * 13.7 + 1.1);
  float s2 = hash1(seed * 29.3 + 4.7);
  float s3 = hash1(seed * 53.1 + 9.2);
  float s4 = hash1(seed * 89.7 + 2.5);
  float s5 = hash1(seed * 127.3 + 7.8);
  t.faceW = mix(.93, 1.09, s1);
  t.faceH = mix(.94, 1.08, s2);
  t.browArch = mix(.02, .12, s3);
  t.browFlare = mix(.92, 1.18, s4);
  t.eyeSize = mix(.170, .198, s2);
  t.eyeSlant = mix(.22, .40, s5);
  t.eyeSpread = mix(.325, .375, s1);
  t.noseW = mix(.175, .235, s4);
  t.noseTip = mix(.135, .190, s3);
  t.tuskLen = mix(.94, 1.20, s5);
  t.finSpread = mix(.90, 1.16, s3);
  t.skullTall = mix(.94, 1.18, s4);
  t.jawW = mix(.92, 1.08, s2);
  t.trimSeed = s5 * 10.;
  float ja = -jawOpen * .78;
  t.jcs = cos(ja); t.jsn = sin(ja);
  t.scs = cos(t.eyeSlant); t.ssn = sin(t.eyeSlant);
  return t;
}

struct MaskCfg {
  vec3 pos; float scale;
  vec3 rot; float seed;
  float jawOpen, eyeClose, tongueOut, browLift;
  float tuskFlare, thirdEye; vec2 eyeLook;
  float splitAmt, splitSide, fade, seamGlow;
};

// Materials:
// 0: deep blood/obsidian lacquered carved wood
// 1: hammered gold flame eyebrows, wings, diadem
// 2: bulging wrathful eyeballs / forehead third eye
// 3: aged glossy ivory bone (tusks, snarling teeth, skull crown)
// 4: wide glossy ribbed tongue
// 5: thin charred wood split shell edge
// 6: pitch-black recessed throat backing
float mapLocal(vec3 p, MaskCfg c, Traits tr, out float outMat, out float outAux) {
  vec3 q = vec3(p.x / tr.faceW, p.y / tr.faceH, p.z);
  vec3 m = vec3(abs(q.x), q.y, q.z);
  outMat = 0.;
  outAux = 0.;

  float boxD = length(max(abs(q - vec3(0., .04, .05)) - vec3(1.26, 1.10, .58), 0.));
  if (boxD > .22) return boxD + .12;

  // --- Thin hollow carved wooden mask shell ---
  float outerDome = ellip(q - vec3(0., .06, -.15), vec3(.84, .94, .48));
  float innerCavity = ellip(q - vec3(0., .04, -.26), vec3(.73, .84, .43));
  float mask = smax(outerDome, -innerCavity, .038);
  mask = smax(mask, -(q.z + .24), .028);

  // Broad carved cheekbones & gaunt lower cheek hollows
  mask = smin(mask, capsule(m, vec3(.20, -.02, .15), vec3(.70, .06, -.02), .20, .165), .10);
  mask = smax(mask, -ellip(m - vec3(.48, -.18, .24), vec3(.14, .10, .14)), .042);

  // Heavy wrathful furrowed brow dipping fiercely INWARD over the top inner corner of each eye!
  float browY = .31 + c.browLift * .07 + tr.browArch * .30;
  float brows = smin(
    capsule(m, vec3(.05, .22 + c.browLift * .04, .34), vec3(.34, browY + .09, .27), .102, .096),
    capsule(m, vec3(.34, browY + .09, .27), vec3(.66, browY - .02, .06), .092, .076),
    .05
  );
  mask = smin(mask, brows, .068);
  // Deep angry V-furrow between brows
  mask = smax(mask, -capsule(m, vec3(.038, .21, .41), vec3(.11, .46, .33), .036, .024), .016);

  // Broad flared lion/guardian nose with wide curved wing nostrils
  float nBridge = capsule(q, vec3(0., .22, .29), vec3(0., -.07, .44), .088, tr.noseTip * .78);
  float nWings = ellip(m - vec3(tr.noseW * .66, -.10, .35), vec3(.145, .102, .135));
  mask = smin(mask, smin(nBridge, nWings, .06), .055);
  mask = smax(mask, -ellip(m - vec3(tr.noseW * .56, -.15, .44), vec3(.054, .046, .10)), .014);

  // Deep fierce snarling nasolabial folds & heavy upper lip
  float snarlFold = capsule(m, vec3(tr.noseW * .92, -.07, .33), vec3(.50, -.28, .16), .052, .058);
  float uLip = capsule(m, vec3(0., -.21, .35), vec3(.43, -.25, .22), .074, .066);
  mask = smin(mask, smin(snarlFold, uLip, .048), .052);

  // Deep slanted orbital sockets (wrathful scowl shape, NOT googly circles!)
  vec3 eyeC = vec3(tr.eyeSpread, .135, .19);
  vec3 es = m - eyeC;
  es.xy = mat2(tr.scs, -tr.ssn, tr.ssn, tr.scs) * es.xy;
  mask = smax(mask, -ellip(es, vec3(tr.eyeSize * 1.18, tr.eyeSize * .96, .32)), .024);

  // Thick angry eyeliner rim pinching the inner-top eye edge when awake; shuts tightly on build-up/rest!
  float ec = clamp(c.eyeClose, 0., 1.);
  if (ec < .12) {
    // Angry slanted upper lid cutting slightly across the very top-inner edge of the bulging eye
    float scowlLid = capsule(m, vec3(tr.eyeSpread - tr.eyeSize * 1.05, .20, .30),
                                vec3(tr.eyeSpread + tr.eyeSize * .95, .285, .27), .046, .040);
    float lowerRim = capsule(m, vec3(tr.eyeSpread - tr.eyeSize * .90, .01, .28),
                                vec3(tr.eyeSpread + tr.eyeSize * .95, .025, .26), .036, .034);
    mask = smin(mask, min(scowlLid, lowerRim), .022);
  } else {
    float shut = smoothstep(.08, 1., ec);
    float upLid = ellip(m - vec3(tr.eyeSpread, .135 + (1. - shut) * tr.eyeSize * .50 - shut * .02, .25),
                        vec3(tr.eyeSize * 1.08, tr.eyeSize * (.34 + .68 * shut), tr.eyeSize * .78));
    float loLid = ellip(m - vec3(tr.eyeSpread, .135 - (1. - shut) * tr.eyeSize * .62 - shut * .02, .24),
                        vec3(tr.eyeSize * 1.06, tr.eyeSize * (.26 + .52 * shut), tr.eyeSize * .72));
    float slitCut = capsule(m, vec3(tr.eyeSpread - tr.eyeSize * .95, .17, .35),
                               vec3(tr.eyeSpread + tr.eyeSize * .95, .09, .33), .012, .010);
    mask = smin(mask, smax(min(upLid, loLid), -slitCut * shut, .008), .022);
  }

  // Deep mouth cavity carved cleanly beneath upper lip
  float mOpen = .14 + c.jawOpen * .32;
  float mouthCut = ellip(q - vec3(0., -.36 - c.jawOpen * .12, .22), vec3(.43, mOpen, .48));
  mask = smax(mask, -mouthCut, .026);

  // Forehead carved third eye diamond socket
  if (q.y > .26) {
    vec3 te = q - vec3(0., .47, .26);
    float teRim = ellip(vec3(te.x * 1.45, te.y, te.z), vec3(.085, .118, .062));
    float teCut = ellip(vec3(te.x * 2.0, te.y, te.z - .03), vec3(.052, .092 * (.2 + .8 * c.thirdEye), .06));
    mask = smax(smin(mask, teRim, .025), -teCut, .010);
  }

  float bestD = mask;

  // --- Solid, broad, angular Hinged Lower Jaw (connected right up to the cheekbones — NEVER floating!) ---
  vec3 hinge = vec3(0., -.24, -.04);
  vec3 jp = q - hinge;
  jp.yz = mat2(tr.jcs, -tr.jsn, tr.jsn, tr.jcs) * jp.yz;
  jp += hinge;
  vec3 jm = vec3(abs(jp.x), jp.y, jp.z);

  if (q.y < .08) {
    // Sweeps continuously from wide cheekbone hinge down across solid carved chin
    float ramus = capsule(jm, vec3(.52 * tr.jawW, -.14, .02), vec3(.42 * tr.jawW, -.46, .12), .110, .120);
    float front = capsule(jm, vec3(.42 * tr.jawW, -.46, .12), vec3(0., -.50, .25), .120, .132);
    float chin = ellip(jp - vec3(0., -.55, .21), vec3(.31 * tr.jawW, .14, .145));
    float jaw = smin(smin(ramus, front, .065), chin, .055);
    // Crisp snarling lower lip shelf
    jaw = smin(jaw, capsule(jm, vec3(0., -.40, .31), vec3(.36 * tr.jawW, -.37, .19), .052, .046), .03);
    // Trim inner top slightly so lower teeth sit cleanly inside mouth opening
    jaw = smax(jaw, -ellip(jp - vec3(0., -.30, .16), vec3(.34, .13, .34)), .02);
    jaw = smax(jaw, -(jp.z + .16), .024);
    if (jaw < bestD) { bestD = jaw; outMat = 0.; outAux = .5; }
  }

  // --- Pitch-black recessed throat backing inside the mouth so there is NEVER a background leak! ---
  if (q.y < -.10 && q.y > -.72 && c.splitSide == 0.) {
    float throat = ellip(q - vec3(0., -.40 - c.jawOpen * .09, -.02), vec3(.42, .22 + c.jawOpen * .14, .10));
    if (throat < bestD) { bestD = throat; outMat = 6.; outAux = 0.; }
  }

  // --- Sculptural, sweeping carved FLAME eyebrows & billowing ear FLAME-WINGS (no parallel sticks!) ---
  float fLift = c.browLift * .14;
  float trim = 1e4;
  float trimAux = 0.;
  if (m.y > .14) {
    // Organic curved licking eyebrow flames rising directly out of brow arch
    float fl1 = flameLick(m, vec3(.06, .30 + c.browLift * .04, .33), normalize(vec3(.62, .78 + fLift, -.22)), .68, .086, -.12, 5.2);
    float fl2 = flameLick(m, vec3(.22, .36 + fLift * .4, .29), normalize(vec3(.40, .90 + fLift, -.24)), .62, .072, .16, 4.6);
    float fl3 = flameLick(m, vec3(.42, .34 + fLift * .3, .22), normalize(vec3(.78, .60, -.28)), .54, .068, -.14, 5.8);
    // Thick carved diadem crest band holding the skulls
    float band = capsule(m, vec3(0., .60, .23), vec3(.64, .52, .03), .068, .056);
    float browFlames = smin(smin(fl1, fl2, .038), fl3, .035);
    trim = smin(browFlames, band, .038);
    trimAux = clamp((m.y - .30) * 1.4, 0., 1.);
  }
  if (m.x > .40) {
    // Bold sweeping carved ear flames rising straight from the cheekbones (NO puffy earmuff blob!)
    float fA = flameLick(m, vec3(.62, .24, .00), normalize(vec3(.54, .82, -.20)), .74, .110, -.18, 4.6);
    float fB = flameLick(m, vec3(.66, .00, -.02), normalize(vec3(.74, .64, -.18)), .78, .116, -.15, 5.2);
    float fC = flameLick(m, vec3(.60, -.22, -.02), normalize(vec3(.86, .46, -.16)), .62, .098, -.12, 4.8);
    // Upper crown temple curl hooking dramatically behind the outer brow
    float fTop = flameLick(m, vec3(.58, .42, .02), normalize(vec3(.34, .92, -.22)), .54, .082, -.16, 4.4);
    // Anchored sculpted cheek-beard scroll hugging tightly along the lower jawline
    float fD = flameLick(jm, vec3(.32, -.48, .16), normalize(vec3(.88, -.16, -.30)), .34, .068, .12, 4.0);
    float wings = smin(smin(fA, fB, .042), smin(fC, fTop, .042), .040);
    float tAll = smin(wings, fD, .055);
    if (tAll < trim) { trim = tAll; trimAux = clamp((m.x - .58) * 1.4 + max(0., m.y * .4), 0., 1.); }
  }
  if (trim < bestD) { bestD = trim; outMat = 1.; outAux = trimAux; }

  // --- Crown of 5 Small Carved Skulls ---
  if (m.y > .48) {
    float sBandX = clamp(q.x, -.56, .56);
    float sIdx = clamp(floor(sBandX / .25 + .5), -2., 2.);
    float sBob = skullBeat * .040 * (.5 + .5 * sin(sIdx * 2.7 + c.seed * 5. + time * 11.));
    vec3 skP = q - vec3(sIdx * .25, .76 - sIdx * sIdx * .030 + sBob, .14 - sIdx * sIdx * .04);
    float tall = tr.skullTall * (1. - abs(sIdx) * .08);
    float cr = ellip(skP - vec3(0., .045 * tall, -.01), vec3(.112, .122 * tall, .102));
    float sk = smin(cr, ellip(skP - vec3(0., -.062, .02), vec3(.076, .064, .070)), .042);
    vec3 sm = vec3(abs(skP.x), skP.yz);
    sk = smax(sk, -ellip(sm - vec3(.042, .026, .085), vec3(.036, .038, .060)), .010);
    sk = smax(sk, -ellip(skP - vec3(0., -.024, .096), vec3(.020, .028, .046)), .008);
    if (sk < bestD) { bestD = sk; outMat = 3.; outAux = 1.; }
  }

  // --- Bulging Spherical Eyeballs ---
  float eyeSphere = length(m - vec3(tr.eyeSpread, .135, .21)) - tr.eyeSize * .88;
  if (eyeSphere < bestD) { bestD = eyeSphere; outMat = 2.; outAux = q.x < 0. ? -1. : 1.; }

  // --- Third Eye Orb ---
  if (c.thirdEye > .08 && q.y > .30) {
    float teOrb = length(q - vec3(0., .47, .255)) - .054;
    if (teOrb < bestD) { bestD = teOrb; outMat = 2.; outAux = 0.; }
  }

  // --- Cleanly separated gleaming IVORY tusks (NO crossing grey X!) ---
  if (q.y < .04) {
    float fl = c.tuskFlare * .10;
    // Upper canine fangs curving DOWN right inside mouth corners
    float uTusk = tuskArc(m,
      vec3(.24, -.24, .31),
      vec3(.27 + fl * .3, -.38, .35),
      vec3(.28 + fl * .5, -.54 * tr.tuskLen, .32),
      .052, .009);
    // Lower boar tusks starting WIDER outside fangs, curving UP & OUT dramatically!
    float lTusk = tuskArc(jm,
      vec3(.38, -.40, .28),
      vec3(.50 + fl * .8, -.28, .36 + fl * .4),
      vec3(.58 + fl * 1.1, -.02 * tr.tuskLen + fl * .3, .34 + fl * .5),
      .058, .009);
    // Crisp gleaming row of carved incisors recessed cleanly inside lips
    float uRow = max(abs(q.x) - .20, length(vec2(q.y + .275, q.z - .30)) - .034) + .018 * abs(sin(q.x * 42.));
    float lRow = max(abs(jp.x) - .22, length(vec2(jp.y + .395, jp.z - .285)) - .032) + .017 * abs(sin(jp.x * 44.));
    float teethAll = min(min(uTusk, lTusk), min(uRow, lRow));
    if (teethAll < bestD) { bestD = teethAll; outMat = 3.; outAux = 0.; }
  }

  // --- Wide Sinuous Curled Temple Tongue (Rangda / Kali!) ---
  if (c.tongueOut > .04 && q.y < -.16) {
    float ext = c.tongueOut;
    float wag = sin(time * 2.5 + c.seed * 6.) * .08 * ext;
    vec3 tA = vec3(0., -.38 - c.jawOpen * .12, .19);
    vec3 tB = vec3(wag * .4, -.52 - ext * .24, .41 + ext * .16);
    vec3 tC = vec3(wag, -.74 - ext * .40, .33 + ext * .08);
    float t1 = capsule(q * vec3(.65, 1., 1.85), tA * vec3(.65, 1., 1.85), tB * vec3(.65, 1., 1.85), .105, .085);
    float t2 = capsule(q * vec3(.75, 1., 1.85), tB * vec3(.75, 1., 1.85), tC * vec3(.75, 1., 1.85), .085, .026);
    float tg = smin(t1, t2, .03) + .018 * exp(-q.x * q.x * 160.);
    if (tg < bestD) { bestD = tg; outMat = 4.; outAux = clamp((-q.y - .36) / max(.2, ext * .62), 0., 1.); }
  }

  // --- Jagged vertical split fissure (thin hollow shell cross-section!) ---
  if (c.splitSide != 0.) {
    float seam = q.x - splitCrack(q.y, c.seed);
    float plane = c.splitSide < 0. ? seam : -seam;
    if (plane > bestD) { bestD = plane; outMat = 5.; outAux = abs(seam); }
  }

  return bestD * min(tr.faceW, tr.faceH);
}

float mapLocalD(vec3 p, MaskCfg c, Traits tr) {
  float m, a; return mapLocal(p, c, tr, m, a);
}

bool hitLocalBox(vec3 lro, vec3 lrd, float room, out float t0, out float t1) {
  float b = dot(lro, lrd);
  if (dot(lro, lro) - b * b > (1.689 + room) * (1.689 + room)) return false;
  vec3 bMin = vec3(-1.48, -1.36, -.44) - room;
  vec3 bMax = vec3( 1.48,  1.24,  .78) + room;
  vec3 inv = 1. / (lrd + sign(lrd + 1e-6) * 1e-6);
  vec3 ta = (bMin - lro) * inv;
  vec3 tb = (bMax - lro) * inv;
  vec3 mn = min(ta, tb), mx = max(ta, tb);
  t0 = max(max(mn.x, mn.y), max(mn.z, 0.05));
  t1 = min(min(mx.x, mx.y), mx.z);
  return t1 > t0;
}

vec3 shadeLocal(vec3 lp, vec3 wp, vec3 rd, mat3 rMat, float mat, float aux, MaskCfg c, Traits tr, float wDist, bool isBack, bool isShard) {
  if (mat > 5.5) return vec3(0.); // pitch-black throat backing!

  float reach = .0040 + .0016 / max(c.scale, .2), ao = 1.;
  vec3 ln = vec3(0.);
  // Four times for the way the surface faces, once more for the room in front of it.
  for (int i = ZERO; i < 5; i++) {
    float d = mapLocalD(i < 4 ? lp + corner(i) * reach : lp + ln * .13, c, tr);
    if (i < 3) ln += corner(i) * d;
    else if (i == 3) ln = normalize(ln + corner(i) * d);
    else ao = .06 + .94 * clamp(d / .13, 0., 1.);
  }
  vec3 n = normalize(rMat * ln);
  vec3 v = -rd;

  vec3 lv = keyPos - wp;
  float lDist = length(lv);
  vec3 lDir = lv / max(lDist, 1e-4);
  float lAtt = 1. / (.30 + lDist * lDist * .26);
  vec3 hVec = normalize(lDir + v);
  float ndl = max(0., dot(n, lDir));
  float ndv = max(0., dot(n, v));
  float ndh = max(0., dot(n, hVec));
  float fres = pow(1. - ndv, 3.8);

  vec3 rimDir = normalize(vec3(-sign(keyPos.x + .01) * .90, .65, -.52));
  float rim = fres * (.18 + .82 * max(0., dot(n, rimDir)));


  float swirl = sin(abs(lp.x) * 20. + sin(lp.y * 16. + tr.trimSeed) * 1.5) * sin(lp.y * 18. - abs(lp.x) * 7.);
  float g1 = noise(lp.xy * 26. + lp.z * 14. + c.seed * 7.);
  float g2 = noise(lp.xy * 10. + lp.z * 6. + c.seed * 3.1);
  vec3 microN = normalize(n + vec3(g1 - .5 + swirl * .28, g2 - .5, (g1 + g2) * .5 - .5) * .20);
  float ndhM = max(0., dot(microN, hVec));
  float ndlM = max(0., dot(microN, lDir));

  float lacq = mix(1.0, .14, keyDim);
  float seedTint = fract(c.seed * .37) * .08;
  float roleDim = isBack ? .36 : isShard ? .66 : 1.0;

  vec3 col = vec3(0.);
  if (mat < .5) {
    // Deep wet urushi cinnabar/obsidian lacquered wood
    vec3 baseCol = hue(.03 + seedTint + .04 * smoothstep(-.3, .4, lp.y));
    float specRazor = pow(ndhM, 130.) * 2.8 * lacq;
    float specWet = pow(ndhM, 24.) * .42 * lacq;
    col = baseCol * (.025 + .46 * ndlM) * ao * lAtt * (.36 + .64 * lacq);
    float groove = smoothstep(.35, .92, abs(swirl)) * smoothstep(.08, .34, lp.z);
    col += hue(.46) * groove * .18 * ndlM * ao * lAtt * lacq;
    col += mix(baseCol, vec3(1.), .72) * (specRazor + specWet) * ao * lAtt;
    // Keep inner wood shell of split shards dark red-brown (no bright violet inner edge!)
    col += hue(.88) * rim * (isShard ? .08 * smoothstep(-.02, .16, lp.z) : .22) * ao;
    // Razor-thin jagged wooden fracture fissure forming during tension build-up!
    if (buildCrack > .01 && !isBack && !isShard && lp.z > .04) {
      float seamD = abs(lp.x - splitCrack(lp.y, c.seed));
      float darkGouge = smoothstep(.004, .022, seamD);
      float ember = exp(-seamD * 145.) * buildCrack;
      col = col * mix(.08, 1., darkGouge) + mix(hue(.22), vec3(1.), .45) * ember * 2.8;
    }
  } else if (mat < 1.5) {
    // Hammered gold-leaf flame eyebrows, temple wings & diadem with crisp carved flame striations!
    float hPitch = heard(clamp(.28 + .50 * (1. - aux), 0., 1.), .04).y;
    float ridge = sin(lp.y * 32. - abs(lp.x) * 24. + swirl * 1.1);
    vec3 fN = normalize(microN + vec3(ridge * .26, -ridge * .18, 0.));
    float fNdl = max(0., dot(fN, lDir));
    float fNdh = max(0., dot(fN, hVec));
    vec3 goldCol = hue(.46 + .10 * aux + seedTint * .2) * (.72 + .28 * smoothstep(-.6, .8, ridge));
    float spec = pow(fNdh, 72.) * 2.6 * lacq + pow(fNdh, 16.) * .46 * lacq;
    col = goldCol * (.03 + .74 * fNdl) * ao * lAtt * (.40 + .60 * lacq);
    col += mix(goldCol, vec3(1.), .64) * spec * ao * lAtt;
    col += mix(hue(.52), hue(.88), .35) * rim * (.28 + .55 * hPitch * aux) * ao;
  } else if (mat < 2.5) {
    // Menacing wide wrathful eyeballs: LARGE blazing radial iris, dark limbal ring, bloodshot corners!
    if (aux == 0.) {
      vec3 e = lp - vec3(0., .47, .255);
      float slit = smoothstep(.010, .022, abs(e.x - c.eyeLook.x * .014));
      vec3 teCol = mix(hue(.16), hue(.52), smoothstep(0., .042, length(e.xy)));
      col = teCol * slit * (.20 + 2.2 * c.thirdEye) * (.32 + .68 * lacq);
      col += vec3(1.) * pow(ndh, 160.) * 3.0 * lacq;
    } else {
      vec3 eyeC = vec3(aux * tr.eyeSpread, .135, .21);
      vec3 eDir = normalize(lp - eyeC);
      vec3 gaze = normalize(vec3(c.eyeLook.x * .62, c.eyeLook.y * .45, 1.));
      float gDot = dot(eDir, gaze);
      // Larger fierce fiery iris + crisp dark limbal ring + pinpoint black pupil!
      float pupil = smoothstep(.962, .982, gDot);
      float irisOuter = smoothstep(.74, .81, gDot);
      float limbal = smoothstep(.71, .76, gDot) * (1. - smoothstep(.76, .81, gDot));
      float ang = atan(eDir.y - gaze.y, eDir.x - gaze.x);
      float fiber = .65 + .35 * sin(ang * 24. + noise(eDir.xy * 16.) * 2.5);
      float vein = smoothstep(.56, .86, noise(eDir.xy * 24. + c.seed * 4.));
      // Warm slightly bloodshot wet sclera (dimmer around top brow shadow!)
      float topShadow = smoothstep(.52, -.12, eDir.y);
      vec3 sclera = mix(hue(.46), vec3(1.), .74) * (.22 + .58 * ndl) * mix(.45, 1., topShadow);
      sclera = mix(sclera, hue(.02) * .48, vein * .68 * (1. - irisOuter));
      vec3 iris = mix(hue(.08), hue(.50), fiber * smoothstep(.82, .95, gDot)) * (1.15 + .85 * (1. - c.eyeClose)) * (.45 + .55 * lacq);
      vec3 eCol = mix(sclera, iris, irisOuter);
      eCol *= mix(1., .16, limbal);
      eCol *= mix(1., .015, pupil);
      col = eCol * (.32 + .68 * lAtt) + vec3(1.) * pow(ndh, 220.) * 4.4 * lacq;
      col *= mix(1.0, .05, smoothstep(.52, .96, c.eyeClose));
      if (isBack) col *= 2.0;
    }
  } else if (mat < 3.5) {
    // Gleaming warm aged IVORY bone (bright enough to pop off dark lacquer — never dull grey!)
    vec3 boneCol = mix(hue(.46 + seedTint * .1), vec3(1.), .78);
    float spec = pow(ndhM, 58.) * 2.2 * lacq;
    col = boneCol * (.09 + .82 * ndlM) * ao * lAtt * (.50 + .50 * lacq);
    col += vec3(1.) * spec * ao * lAtt;
    col += mix(boneCol, hue(.52), .25) * rim * .34 * ao;
    if (aux > .5 && lp.y > .56) col += hue(.50) * skullBeat * .22 * rim;
  } else if (mat < 4.5) {
    // Wet ribbed demon tongue
    float rib = .62 + .38 * sin(aux * 32. - time * 2.4);
    vec3 tCol = hue(.02 + .04 * aux) * rib;
    float wet = pow(ndhM, 110.) * 2.8 * lacq + pow(ndhM, 20.) * .42 * lacq;
    col = tCol * (.04 + .62 * ndlM) * ao * lAtt + mix(tCol, vec3(1.), .74) * wet * ao * lAtt;
  } else {
    // Thin charred wooden split shell edge — dark splintered wood, razor molten rim on drop!
    vec3 charred = hue(.03) * (.025 + .14 * ndlM) * (.42 + .58 * g1) * lAtt;
    float frontRim = smoothstep(.10, .34, lp.z);
    float edgeGlow = exp(-aux * 95.) * frontRim * (dropFlash * 1.9 + c.seamGlow * .8);
    col = charred + mix(hue(.16), vec3(1.), .30) * edgeGlow;
  }

  float depthFade = exp(-max(0., wDist - 3.6) * .25);
  return col * c.fade * roleDim * depthFade;
}

MaskCfg unpackMask(vec4 pos, vec4 rot, vec4 act, vec4 ext, vec4 spl) {
  MaskCfg c;
  c.pos = pos.xyz; c.scale = max(pos.w, .001);
  c.rot = rot.xyz; c.seed = rot.w;
  c.jawOpen = act.x; c.eyeClose = act.y; c.tongueOut = act.z; c.browLift = act.w;
  c.tuskFlare = ext.x; c.thirdEye = ext.y; c.eyeLook = ext.zw;
  c.splitAmt = spl.x; c.splitSide = spl.y; c.fade = spl.z; c.seamGlow = spl.w;
  return c;
}

MaskCfg getSlot(int k) {
  if (k == 0) return unpackMask(mPos3, mRot3, mAct3, mExt3, mSpl3); // Left broken shard
  if (k == 1) return unpackMask(mPos4, mRot4, mAct4, mExt4, mSpl4); // Right broken shard
  if (k == 2) return unpackMask(mPos2, mRot2, mAct2, mExt2, mSpl2); // Emerging mouth mask
  if (k == 3) return unpackMask(mPos0, mRot0, mAct0, mExt0, mSpl0); // Hero front mask
  return unpackMask(mPos1, mRot1, mAct1, mExt1, mSpl1);             // Larger looming back mask
}

void main() {
  vec2 sp = (pixel() * 2. - size) / min(size.x, size.y * 1.18);
  float cr = cos(camRoll), sr = sin(camRoll);
  sp = mat2(cr, -sr, sr, cr) * sp;
  float edge = 1.;
  if (folding > 1.5) {
    // Every ring is the same picture, larger: falling into it never ends.
    float r = max(length(sp), 1e-3), a = atan(sp.x, sp.y) + spin * .35;
    float deep = log(r) - spin, ring = floor(deep / 1.1);
    a += ring * .7854;
    float wedge = 1.5708;
    a = abs(mod(a + wedge * .5, wedge) - wedge * .5);
    float near = exp(deep - ring * 1.1);
    sp = (vec2(sin(a), cos(a)) * near - vec2(0., 1.42)) * 1.12;
    edge = smoothstep(.02, .3, r);
  } else if (folding > .5) {
    sp.x = abs(sp.x) - .4 - .1 * sin(spin * 2.3);
  }

  vec3 fw = normalize(camAim - camPos);
  vec3 rt = normalize(cross(fw, vec3(0., 1., 0.)));
  vec3 up = cross(rt, fw);
  vec3 rd = normalize(sp.x * rt + sp.y * up + fw * camZoom);

  float bestT = 20., wide = beam(3. / min(size.x, size.y * 1.18) / camZoom);
  // How far this pixel can walk unharmed towards: the two halves, the mask that comes out, the one in front, the one behind.
  vec4 safe = scout > .5 ? vec4(60.) : ahead();
  vec3 col = vec3(0.);

  for (int k = ZERO; k < 5; k++) {
    MaskCfg c = getSlot(k);
    if (c.fade < .01 || c.scale < .01) continue;
    mat3 rMat = rotEuler(c.rot);
    mat3 invR = transpose(rMat);
    vec3 lro = invR * ((camPos - c.pos) / c.scale);
    vec3 lrd = invR * rd;
    float t0, t1;
    if (!hitLocalBox(lro, lrd, wide * (length(lro) + 1.7), t0, t1)) continue;
    int place = max(0, k - 1);
    float first = t0;
    t0 = max(t0, scout > .5 ? 0. : safe[place] / c.scale);
    if (t0 > t1) continue;
    float wStart = t0 * c.scale;
    if (scout < .5 && wStart >= bestT) continue;
    float ltMax = scout > .5 ? t1 : min(t1, bestT / c.scale);
    Traits tr = getTraits(c.seed, c.jawOpen);
    float lt = t0;
    float mat = 0., aux = 0.;
    bool hit = false;
    for (int i = ZERO; i < 30; i++) {
      vec3 lp = lro + lrd * lt;
      float d = mapLocal(lp, c, tr, mat, aux);
      if (d < max(.0036 + .0014 * lt, wide * lt)) {
        if (i == 0 && lt > first) { lt = first; continue; } // the ray ahead went too far
        hit = true; break;
      }
      lt += (d - wide * lt) * .90;
      if (lt > ltMax) break;
    }
    if (scout > .5) { safe[place] = min(safe[place], lt > t1 ? 60. : lt * c.scale * .995); continue; }
    if (hit) {
      vec3 lp = lro + lrd * lt;
      vec3 wp = c.pos + (rMat * lp) * c.scale;
      float wDist = lt * c.scale;
      bestT = wDist;
      col = shadeLocal(lp, wp, rd, rMat, mat, aux, c, tr, wDist, k == 4, k < 2);
    }
  }

  color = scout > .5 ? safe : vec4(max(col, 0.) * edge * 1.5, 1.);
}`;

type V3 = [number, number, number];
const clamp = (v: number, lo: number, hi: number) => Math.max(lo, Math.min(hi, v));
const mix = (a: number, b: number, t: number) => a + (b - a) * t;
const rand = (n: number) => { const x = Math.sin(n * 127.1 + 311.7) * 43758.5453; return x - Math.floor(x); };
const smoothstep = (a: number, b: number, x: number) => {
  const t = clamp((x - a) / (b - a), 0, 1);
  return t * t * (3 - 2 * t);
};

interface MaskState {
  seed: number;
  jaw: number;
  jawVel: number;
  eyeClose: number;
  tongue: number;
  brow: number;
  tusk: number;
  thirdEye: number;
  lookX: number;
  lookY: number;
  sideX: number;
  sideY: number;
  yawOff: number;
  pitchOff: number;
}

const makeMask = (seed: number): MaskState => ({
  seed,
  jaw: 0.22, jawVel: 0,
  eyeClose: 0.0,
  tongue: 0,
  brow: 0.2,
  tusk: 0.15,
  thirdEye: 0.2,
  lookX: 0, lookY: 0,
  sideX: (rand(seed * 3.1) - 0.5) * 0.7,
  sideY: (rand(seed * 5.7) - 0.5) * 0.35 + 0.16,
  yawOff: (rand(seed * 7.9) - 0.5) * 0.55,
  pitchOff: (rand(seed * 11.3) - 0.5) * 0.18,
});

const CHAPTERS = [
  { cam: [0.08, -0.06, 3.05] as V3, aim: [-0.14, 0.04, 0.0] as V3, zoom: 2.05, roll: 0.0, folding: 0, backBias: [-1.42, 0.42] as [number, number], lightBias: -1.18 },
  { cam: [-0.08, -0.46, 2.92] as V3, aim: [0.12, 0.18, 0.0] as V3, zoom: 1.95, roll: 0, folding: 1, backBias: [1.38, 0.52] as [number, number], lightBias: 1.15 },
  { cam: [0.46, 0.10, 3.02] as V3, aim: [0.08, 0.04, 0.0] as V3, zoom: 1.76, roll: 0, folding: 2, backBias: [1.44, -0.18] as [number, number], lightBias: -1.12 },
  { cam: [-0.30, 0.02, 2.78] as V3, aim: [-0.02, 0.12, 0.0] as V3, zoom: 3.7, roll: -0.16, folding: 0, backBias: [-1.32, -0.14] as [number, number], lightBias: 1.24 },
  { cam: [0.22, 0.24, 3.12] as V3, aim: [0.10, -0.02, 0.0] as V3, zoom: 2.0, roll: 0.07, folding: 0, backBias: [1.35, 0.44] as [number, number], lightBias: -1.26 },
];

export default function create({ make, walk, solid, frame }: Kit): Scene {
  const prog = make(null, FRAG);

  let nextSeed = 1.7;
  let hero = makeMask(nextSeed);
  let back = makeMask(nextSeed += 3.17);
  let child = makeMask(nextSeed += 5.43);

  let shardSeed = 0;
  let shardAge = 99;
  let shardActive = false;

  let splitT = 99;
  let pushAmt = 0;
  let wasDrop = 0;
  let lastBeat = -1;
  let sustain = 0;
  let curChap = 0;

  const camNow: V3 = [0.24, -0.06, 3.05];
  const aimNow: V3 = [0.02, 0.04, 0.0];
  let rollNow = 0;
  let zoomNow = 1.78, spin = 0;
  let keyDim = 0.2;
  let eyeLockTimer = 0;

  const bandEnergy = (lo: number, hi: number) => {
    const a = Math.floor(lo * 63), b = Math.min(63, Math.ceil(hi * 63));
    let s = 0, n = 0;
    for (let i = a; i <= b; i++) { s += frame.lift[i]; n++; }
    return n ? s / n : 0;
  };

  return {
    draw() {
      const { dt, time, travel, kick, tension, drop, energy, bass, mid, treble, level, rest, chapters } = frame;
      const tall = frame.width < frame.height;
      const ch = CHAPTERS[chapters % CHAPTERS.length];

      if (chapters !== curChap) {
        curChap = chapters;
        if (shardActive && shardAge > 2.0) shardActive = false;
      }

      splitT += dt;
      if (shardActive) shardAge += dt;
      const dropHit = drop > wasDrop + 0.25 && splitT > 1.8;
      wasDrop = drop;
      if (dropHit) {
        shardSeed = hero.seed;
        shardActive = true;
        shardAge = 0;
        splitT = 0;
        pushAmt = 1.0;

        hero = { ...back, jaw: 0.96, jawVel: 3.4, eyeClose: 0.0, thirdEye: 0.95 };
        back = makeMask(nextSeed += 4.31);
        child = makeMask(nextSeed += 2.71);
        eyeLockTimer = 2.8;
      }
      // Fast explosive push-through so the newly awake hero fills center cleanly within ~0.75 s!
      pushAmt = Math.max(0, pushAmt - dt * 1.35);

      const sustainTarget = (level > 0.28 || bass > 0.30) && rest < 0.4 ? 1 : 0;
      sustain += (sustainTarget - sustain) * (1 - Math.exp(-dt / (sustainTarget ? 0.55 : 0.35)));
      const tongueAim = rest > 0.5 ? 0 : clamp((sustain - 0.18) * 1.45 * (0.45 + 0.55 * mid + 0.45 * energy), 0, 1);

      if (frame.beat && frame.beats !== lastBeat) {
        lastBeat = frame.beats;
        if (kick > 0.30 || rand(frame.beats * 7.1) > 0.55) eyeLockTimer = 0.72;
        hero.jawVel += 4.6 * kick + 1.4;
        back.jawVel += 2.4 * kick;
        child.jawVel += 3.4 * kick;
      }
      eyeLockTimer = Math.max(0, eyeLockTimer - dt);

      const lowLift = bandEnergy(0.04, 0.26);
      const midLift = bandEnergy(0.28, 0.60);
      const highLift = bandEnergy(0.64, 0.94);

      const jawAim = rest > 0.5
        ? 0.06 + 0.05 * Math.sin(time * 0.95)
        : clamp(0.26 + bass * 0.42 + energy * 0.26 + (tension > 0.45 ? tension * 0.16 : 0) + pushAmt * 0.48, 0, 1.0);
      const updateJaw = (m: MaskState, target: number, stiff: number) => {
        const steps = Math.max(1, Math.ceil(dt / 0.016));
        const h = dt / steps;
        for (let i = 0; i < steps; i++) {
          m.jawVel += ((target - m.jaw) * stiff - m.jawVel * 8.2) * h;
          m.jaw = clamp(m.jaw + m.jawVel * h, 0, 1.05);
        }
      };
      updateJaw(hero, jawAim, 68);
      updateJaw(back, clamp(jawAim * 0.75 + 0.14 * Math.sin(travel * 0.9), 0, 1), 44);
      updateJaw(child, clamp(0.32 + midLift * 0.8 + pushAmt * 0.4, 0, 1), 54);

      const closeAim = rest > 0.5 ? 1.0 : clamp(tension > 0.22 ? smoothstep(0.20, 0.76, tension) : 0.0, 0, 1.0);
      hero.eyeClose += (closeAim - hero.eyeClose) * (1 - Math.exp(-dt / (closeAim > hero.eyeClose ? 0.36 : 0.12)));
      back.eyeClose += (closeAim - back.eyeClose) * (1 - Math.exp(-dt / 0.40));
      child.eyeClose += (closeAim - child.eyeClose) * (1 - Math.exp(-dt / 0.30));

      hero.tongue += (tongueAim - hero.tongue) * (1 - Math.exp(-dt / (tongueAim > hero.tongue ? 0.32 : 0.26)));
      back.tongue += (tongueAim * 0.35 - back.tongue) * (1 - Math.exp(-dt / 0.45));
      child.tongue = 0;

      hero.brow += (clamp(0.18 + midLift * 1.45 + treble * 0.35 + tension * 0.45, 0, 1.2) - hero.brow) * (1 - Math.exp(-dt / 0.09));
      back.brow += (clamp(0.22 + midLift * 1.1, 0, 1.2) - back.brow) * (1 - Math.exp(-dt / 0.14));
      child.brow += (clamp(0.35 + highLift * 1.2, 0, 1.2) - child.brow) * (1 - Math.exp(-dt / 0.12));

      hero.tusk += (clamp(lowLift * 1.6 + bass * 0.5, 0, 1.2) - hero.tusk) * (1 - Math.exp(-dt / 0.08));
      back.tusk += (clamp(lowLift * 1.3 + bass * 0.4, 0, 1.2) - back.tusk) * (1 - Math.exp(-dt / 0.12));
      child.tusk = clamp(lowLift * 1.1, 0, 1);

      const teAim = clamp((chapters % 3 === 2 ? 0.90 : 0.32) + midLift * 0.9 + drop * 0.85, 0, 1) * (1 - closeAim);
      hero.thirdEye += (teAim - hero.thirdEye) * (1 - Math.exp(-dt / 0.22));
      back.thirdEye += (teAim * 0.9 - back.thirdEye) * (1 - Math.exp(-dt / 0.25));
      child.thirdEye = 0;

      // Glare straight at viewer on locks/beats/drop, roll wildly between!
      const lock = eyeLockTimer > 0 || tension > 0.35 || drop > 0.15 ? 1.0 : 0.0;
      const rollEye = (m: MaskState, speed: number, phase: number, lockAmt: number) => {
        const tx = mix(Math.sin(travel * speed + phase) * 0.58 + 0.18 * Math.sin(travel * speed * 2.13), 0.0, lockAmt);
        const ty = mix(Math.cos(travel * speed * 0.83 + phase * 1.7) * 0.38, 0.0, lockAmt);
        const k = 1 - Math.exp(-dt / (lockAmt > 0.5 ? 0.06 : 0.22));
        m.lookX += (tx - m.lookX) * k;
        m.lookY += (ty - m.lookY) * k;
      };
      rollEye(hero, 1.15, 0.3, lock);
      rollEye(back, 0.78, 2.4, Math.max(lock, 0.45));
      rollEye(child, 1.65, 4.9, lock * 0.9);

      const dimAim = rest > 0.5 ? 0.58 : clamp(tension * 0.88, 0, 0.92);
      keyDim += (dimAim - keyDim) * (1 - Math.exp(-dt / (dimAim > keyDim ? 0.34 : 0.16)));

      const breatheX = rest * -0.45;
      const breatheY = rest * -0.14;
      const targetCam: V3 = [
        ch.cam[0] + breatheX + Math.sin(travel * 0.17) * 0.18 * (1 - rest * 0.7),
        ch.cam[1] + breatheY + Math.cos(travel * 0.13) * 0.10 * (1 - rest * 0.7),
        (ch.cam[2] + (tall ? 0.18 : 0.0) - tension * 0.48 - kick * 0.16 + pushAmt * 0.24) * (1 + rest * 0.14),
      ];
      const targetAim: V3 = [ch.aim[0] + breatheX * 0.65, ch.aim[1] + breatheY * 0.55, ch.aim[2]];
      const cLerp = 1 - Math.exp(-dt / (pushAmt > 0.3 ? 0.16 : 1.1));
      for (let i = 0; i < 3; i++) {
        camNow[i] += (targetCam[i] - camNow[i]) * cLerp;
        aimNow[i] += (targetAim[i] - aimNow[i]) * cLerp;
      }
      rollNow += (ch.roll + Math.sin(travel * 0.11) * 0.045 * (1 - rest) - rollNow) * (1 - Math.exp(-dt / 1.2));
      zoomNow += (ch.zoom - zoomNow) * (1 - Math.exp(-dt / 0.35));

      const lSweep = ch.lightBias + Math.sin(travel * 0.21) * 0.42 + Math.sin(travel * 0.087) * 0.18;
      const keyPos: V3 = [
        Math.sin(lSweep) * 2.85,
        -1.28 + Math.cos(travel * 0.19) * 0.24 - tension * 0.25,
        1.64 + 0.22 * Math.sin(travel * 0.14),
      ];

      const emerge = smoothstep(0.0, 1.0, 1.0 - pushAmt);
      const heroZ = mix(-0.62, 0.0, emerge) + kick * 0.09 + Math.sin(time * 0.85) * 0.04 * rest;
      const heroScale = mix(0.76, 1.05, emerge) * (1.0 + 0.03 * Math.sin(time * 0.9) * rest);
      const heroX = Math.sin(travel * 0.29) * 0.06 * (1 - rest * 0.8) + (rest > 0.5 ? 0.12 : 0);
      const heroY = Math.cos(travel * 0.23) * 0.05 * (1 - rest * 0.8) + (rest > 0.5 ? 0.06 : 0) - kick * 0.03;
      const heroYaw = Math.sin(travel * 0.21) * 0.16 * (1 - rest * 0.6) + (rest > 0.5 ? -0.18 : 0.14 * Math.sign(ch.lightBias));
      const heroPitch = Math.sin(travel * 0.17) * 0.07 + (rest > 0.5 ? 0.08 : -0.04) + kick * 0.06;
      const heroRoll = Math.sin(travel * 0.14) * 0.05;

      const backActive = rest < 0.72;
      const backFade = smoothstep(0.85, 0.15, rest) * (0.76 + 0.24 * energy);
      const backX = ch.backBias[0] + back.sideX * 0.22 + Math.sin(travel * 0.18 + 1.2) * 0.18;
      const backY = ch.backBias[1] + back.sideY * 0.16 + Math.cos(travel * 0.15 + 2.1) * 0.16;
      const backScale = 1.72 + 0.18 * Math.sin(travel * 0.13);
      const backYaw = -Math.sign(backX) * 0.42 + back.yawOff * 0.4 + Math.sin(travel * 0.16 + 1.7) * 0.12;

      const childOut = clamp((hero.jaw - 0.10) * 1.25, 0, 1) * (1 - smoothstep(0.3, 0.85, rest));
      const childFade = smoothstep(0.05, 0.22, childOut);
      const childZ = mix(-0.04, 0.30, childOut) + kick * 0.07;
      const childScale = mix(0.22, 0.36, childOut);
      const childY = -0.32 - hero.jaw * 0.08;
      const childYaw = Math.sin(travel * 0.41 + 3.0) * 0.22;

      // Split shell halves hang visibly framing BOTH left and right edges until next chapter!
      const sOpen = shardActive ? smoothstep(0.0, 0.55, shardAge) : 0;
      const shardFade = shardActive ? smoothstep(0.0, 0.06, shardAge) * (1.0 - smoothstep(0.3, 0.9, rest)) : 0;
      const dropFlash = Math.exp(-splitT * 5.0) * (splitT < 1.2 ? 1 : 0);
      const buildCrack = clamp(smoothstep(0.55, 0.95, tension), 0, 1) * (1 - drop);

      const set = prog.use();
      set.camPos(camNow);
      set.camAim(aimNow);
      set.camZoom(zoomNow);
      set.camRoll(rollNow);
      set.folding(rest > 0.6 ? 0 : ch.folding);
      spin += dt * (0.05 + energy * 0.16 + kick * 0.22 + drop * 0.3 - tension * 0.22);
      set.spin(spin);
      set.keyPos(keyPos);
      set.keyDim(keyDim);
      set.dropFlash(dropFlash);
      set.skullBeat(highLift * 0.9 + treble * 0.4);
      set.buildCrack(buildCrack);

      set.mPos0([heroX, heroY, heroZ, heroScale]);
      set.mRot0([heroYaw, heroPitch, heroRoll, hero.seed]);
      set.mAct0([hero.jaw, hero.eyeClose, hero.tongue, hero.brow]);
      set.mExt0([hero.tusk, hero.thirdEye, hero.lookX, hero.lookY]);
      set.mSpl0([0, 0, 1.0, dropFlash * 0.25]);

      set.mPos1([backX, backY, -2.05, backScale]);
      set.mRot1([backYaw, 0.08 + back.pitchOff, Math.sin(travel * 0.12 + 1.) * 0.08, back.seed]);
      set.mAct1([back.jaw, back.eyeClose, back.tongue, back.brow]);
      set.mExt1([back.tusk, back.thirdEye, back.lookX, back.lookY]);
      set.mSpl1([0, 0, backActive ? backFade : 0, 0]);

      set.mPos2([heroX + Math.sin(travel * 0.33) * 0.03, heroY + childY, heroZ + childZ, childScale]);
      set.mRot2([childYaw, -0.08, Math.sin(travel * 0.27) * 0.10, child.seed]);
      set.mAct2([child.jaw, child.eyeClose, child.tongue, child.brow]);
      set.mExt2([child.tusk, 0, child.lookX, child.lookY]);
      set.mSpl2([0, 0, childFade, 0]);

      // Visible lingering broken halves hanging asymmetrically on left & right of frame (in front of looming back mask!)
      const lX = -0.68 - sOpen * 0.62 + Math.sin(time * 0.38) * 0.04;
      const lY = -0.18 - sOpen * 0.12 + Math.cos(time * 0.34) * 0.05;
      const lZ = 0.28 + sOpen * 0.44;
      set.mPos3([lX, lY, lZ, 0.86]);
      set.mRot3([-0.40 - sOpen * 0.26, 0.10 + sOpen * 0.12, 0.14 + sOpen * 0.16, shardSeed]);
      set.mAct3([0.45, 0.18, 0, 0.5]);
      set.mExt3([0.4, 0.4, -0.35, 0.2]);
      set.mSpl3([sOpen, -1, shardFade * 0.92, dropFlash]);

      const rX = 0.84 + sOpen * 0.62 + Math.sin(time * 0.35 + 1.4) * 0.04;
      const rY = 0.20 + sOpen * 0.14 + Math.cos(time * 0.39 + 2.1) * 0.05;
      const rZ = 0.36 + sOpen * 0.50;
      set.mPos4([rX, rY, rZ, 0.84]);
      set.mRot4([0.46 + sOpen * 0.26, -0.08 - sOpen * 0.12, -0.16 - sOpen * 0.18, shardSeed]);
      set.mAct4([0.45, 0.18, 0, 0.5]);
      set.mExt4([0.4, 0.4, 0.45, -0.1]);
      set.mSpl4([sOpen, 1, shardFade * 0.92, dropFlash]);

      solid();
      // Rings of masks look every way at once, so there each pixel walks by itself.
      walk(set, { alone: rest <= 0.6 && ch.folding === 2 });
    },
    dispose() { prog.dispose(); },
  };
}
