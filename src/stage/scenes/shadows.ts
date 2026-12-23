// Shadows: Javanese wayang kulit gone wrong. A swinging oil lamp throws pierced leather puppets onto a dark
// taut cloth. Coloured light pours through fine chiselled cut-outs (curls, diamond scales, rosettes, scallops,
// eyes), while the puppets stay ink-black lace on their rods. As the lamp drops in a build-up, shadows stretch
// upward until one swallows the cloth. On the drop, something real steps in front of the lamp: a hand with too
// many fingers, then a huge horned head in profile whose hinged jaw eats the puppets in time with the music,
// leaving a ragged tear with a watching eye behind it until the next chapter.
// Each chapter compiles its own lean shader from shared GLSL modules so compile is instant and 1080p flies.
import type { Kit, Scene } from '../engine';
import { COMMON } from '../glsl';

const HEADER = `#version 300 es
precision highp float;
in vec2 uv; out vec4 color;
${COMMON}
uniform vec3 lamp;
uniform float build, handIn, beastIn, tearOpen, beatJerk, lowPulse, midNote, highNote, rodSway, march, restRight, portrait;
uniform vec4 handPose, beastPose, demonPose, demonLimb, riderPose, riderLimb, manyPose, dragonPose;
uniform vec2 tearAt;
uniform float manyAng[6], manyBend[6];
uniform vec2 dragPt[7];

float smin(float a, float b, float k) { float h = clamp(.5 + .5 * (b - a) / k, 0., 1.); return mix(b, a, h) - k * h * (1. - h); }
float sdCap(vec2 p, vec2 a, vec2 b, float r) { vec2 pa = p - a, ba = b - a; return length(pa - ba * clamp(dot(pa, ba) / max(dot(ba, ba), 1e-6), 0., 1.)) - r; }
float sdTaper(vec2 p, vec2 a, vec2 b, float ra, float rb) { vec2 pa = p - a, ba = b - a; float h = clamp(dot(pa, ba) / max(dot(ba, ba), 1e-6), 0., 1.); return length(pa - ba * h) - mix(ra, rb, h); }
float sdBend(vec2 p, vec2 a, vec2 b, vec2 c, float ra, float rb) { float rm = (ra + rb) * .5; return min(sdTaper(p, a, b, ra, rm), sdTaper(p, b, c, rm, rb)); }
float sdEllipse(vec2 p, vec2 r) { return (length(p / r) - 1.) * min(r.x, r.y); }
float sdArc(vec2 p, vec2 sc, float ra, float rb) { p.x = abs(p.x); return ((sc.y * p.x > sc.x * p.y) ? length(p - sc * ra) : abs(length(p) - ra)) - rb; }
float sdTri(vec2 p, vec2 p0, vec2 p1, vec2 p2) {
  vec2 e0 = p1 - p0, e1 = p2 - p1, e2 = p0 - p2;
  vec2 v0 = p - p0, v1 = p - p1, v2 = p - p2;
  vec2 pq0 = v0 - e0 * clamp(dot(v0, e0) / max(dot(e0, e0), 1e-6), 0., 1.);
  vec2 pq1 = v1 - e1 * clamp(dot(v1, e1) / max(dot(e1, e1), 1e-6), 0., 1.);
  vec2 pq2 = v2 - e2 * clamp(dot(v2, e2) / max(dot(e2, e2), 1e-6), 0., 1.);
  float s = sign(e0.x * e2.y - e0.y * e2.x);
  vec2 d = min(min(vec2(dot(pq0, pq0), s * (v0.x * e0.y - v0.y * e0.x)),
                   vec2(dot(pq1, pq1), s * (v1.x * e1.y - v1.y * e1.x))),
                   vec2(dot(pq2, pq2), s * (v2.x * e2.y - v2.y * e2.x)));
  return -sqrt(d.x) * sign(d.y);
}
float smoke(vec2 p) {
  float s = .5 * noise(p); p = mat2(1.6, 1.2, -1.2, 1.6) * p;
  s += .25 * noise(p); p = mat2(1.6, 1.2, -1.2, 1.6) * p;
  return s + .125 * noise(p);
}
vec4 projOf(vec2 clothP, float pz) {
  float lz = max(lamp.z, .64), gap = max(lz - pz, .18), sc = min(lz / gap, 4.4);
  return vec4(lamp.xy + (clothP - lamp.xy) / sc, sc, clamp(pz / gap, 0., 2.2));
}
float pinHole(vec2 p, vec2 j, float r) { return smoothstep(r, r * .35, length(p - j)); }
float sdWayangHand(vec2 p, vec2 wr, float ang, float side) {
  vec2 hp = turn(-ang) * (p - wr); hp.x *= side;
  return min(min(sdTaper(hp, vec2(0.), vec2(.032, -.038), .017, .011),
                 sdTaper(hp, vec2(.026, -.030), vec2(.118, -.032), .0085, .0025)),
             min(sdTaper(hp, vec2(.026, -.036), vec2(.112, -.092), .0075, .0022),
                 sdTaper(hp, vec2(.012, -.032), vec2(.010, -.126), .0065, .0020)));
}
// style 5. = solid dark leather (for unmistakable crisp profile skull/jaw around the lone eye & tusks!)
struct Hit { float d; vec2 lp; float style, rod, pins, bandOff, scale, blur; };
Hit noHit() { return Hit(1e5, vec2(0.), 0., 1e5, 0., 0., 1., 0.); }
`;

const DEMON_GLSL = `
Hit evalDemon(vec2 p, vec4 limb, float sc, float blur) {
  float armL = limb.x, armR = limb.y, jaw = limb.z, tilt = limb.w;
  float rod = min(sdCap(p, vec2(-.02, -.26), vec2(-.05, -1.7), .0075), sdCap(p, vec2(.02, -.26), vec2(.06, -1.7), .0075));
  float torso = smin(sdTaper(p, vec2(0., -.08), vec2(0., .20), .085, .175), sdEllipse(p - vec2(0., .19), vec2(.21, .095)), .045);
  torso = smin(torso, sdTri(p, vec2(-.08, .22), vec2(-.30, .28), vec2(-.20, .09)), .025);
  torso = smin(torso, sdTri(p, vec2(.08, .22), vec2(.30, .28), vec2(.20, .09)), .025);
  float d = torso, style = 1.; vec2 lp = p;

  vec2 pw = vec2(abs(p.x), p.y - .14);
  float wing = sdBend(pw, vec2(.11, -.04), vec2(.38, .12), vec2(.32, .48), .078, .016);
  wing = smin(wing, sdBend(pw, vec2(.12, -.12), vec2(.44, -.02), vec2(.47, .24), .062, .012), .035);
  wing = min(wing, min(sdTri(pw, vec2(.26, .24), vec2(.36, .34), vec2(.52, .42)),
                       sdTri(pw, vec2(.32, .08), vec2(.44, .10), vec2(.56, .22))));
  wing = min(wing, sdTri(pw, vec2(.28, -.06), vec2(.42, -.08), vec2(.51, .04)));
  if (wing < d) { d = wing; style = 3.; }

  float wag = sin(rodSway * 1.4 + p.y * 3.8) * .05 + midNote * .04;
  float skirt = smin(sdTaper(p, vec2(0., -.08), vec2(-.02, -.56), .115, .31), sdTaper(p, vec2(-.06, -.12), vec2(-.29, -.58), .105, .155), .045);
  skirt = smin(skirt, sdTaper(p, vec2(.06, -.12), vec2(.27, -.56), .105, .145), .045);
  skirt = max(skirt, -sdEllipse(p - vec2(0., -.72), vec2(.18, .15)));
  skirt = min(skirt, sdBend(p, vec2(-.13, -.10), vec2(-.40 + wag, -.16), vec2(-.56 + wag * 1.3, -.42), .046, .010));
  skirt = min(skirt, sdBend(p, vec2(.12, -.10), vec2(.38 - wag, -.18), vec2(.53 - wag * 1.2, -.44), .042, .010));
  skirt = smin(skirt, sdEllipse(p - vec2(0., -.09), vec2(.16, .052)), .025);
  skirt = min(skirt, min(sdTri(p, vec2(-.30, -.57), vec2(-.20, -.57), vec2(-.40, -.64)),
                         sdTri(p, vec2(.20, -.56), vec2(.30, -.56), vec2(.40, -.63))));
  if (skirt < d) { d = skirt; style = 0.; }

  // Crisp unmistakable profile demon head (solid mask around face so nose, fangs & ONE eye read instantly!)
  vec2 hp = turn(tilt) * (p - vec2(.02, .35));
  float head = smin(sdTaper(hp, vec2(-.04, -.09), vec2(.0, .06), .088, .078), sdEllipse(hp - vec2(-.01, .11), vec2(.150, .130)), .035);
  head = smin(head, sdCap(hp, vec2(-.02, .14), vec2(.16, .15), .058), .028);
  head = min(head, sdBend(hp, vec2(.06, .19), vec2(.18, .27), vec2(.26, .40), .030, .005));
  // THE FAMOUS LONG HOOKED DEMON NOSE
  head = smin(head, sdBend(hp, vec2(.12, .140), vec2(.36, .155), vec2(.50, -.010), .042, .009), .016);
  head = smin(head, length(hp - vec2(.49, -.010)) - .015, .008);
  // Towering makuta crown curving fiercely upward + garuda crest
  float crown = sdBend(hp, vec2(-.03, .20), vec2(-.10, .40), vec2(-.04, .65), .140, .016);
  crown = min(crown, sdArc(turn(1.05) * (hp - vec2(-.18, .27)), vec2(.90, .43), .182, .042));
  crown = min(crown, sdTri(hp, vec2(.01, .22), vec2(.12, .25), vec2(.24, .51)));
  crown = min(crown, sdTri(hp, vec2(-.09, .29), vec2(-.18, .31), vec2(-.30, .56)));
  crown = min(crown, sdBend(hp, vec2(-.10, .08), vec2(-.22, .15), vec2(-.19, .29), .032, .008));
  // Open hinged tusked jaw
  vec2 jp = turn(-jaw * .78 - .10) * (hp - vec2(-.01, .05));
  float jawD = sdBend(jp, vec2(-.02, .0), vec2(.14, -.048), vec2(.28, .005), .050, .015);
  jawD = min(jawD, min(sdTri(jp, vec2(.17, -.005), vec2(.23, -.005), vec2(.21, .105)),
                       sdTri(jp, vec2(.08, -.005), vec2(.13, -.005), vec2(.11, .068))));
  head = min(head, sdTri(hp, vec2(.15, .068), vec2(.20, .068), vec2(.175, -.060)));
  if (crown < head && hp.y > .22) { head = crown; if (head < d) { d = head; style = 2.; lp = hp; } }
  else {
    head = min(min(head, crown), jawD);
    if (head < d) { d = head; style = 5.; lp = hp; }
  }

  vec2 shL = vec2(-.19, .19), elL = shL + turn(armL) * vec2(-.21, -.18), wrL = elL + turn(armL * 1.4 - .65) * vec2(-.22, -.20);
  float armLD = min(sdBend(p, shL, elL, wrL, .048, .022), sdWayangHand(p, wrL, armL * 1.4 - .65, -1.));
  armLD = min(armLD, sdTri(p, elL, elL + vec2(-.04, .02), elL + vec2(-.08, -.06)));
  rod = min(rod, sdCap(p, wrL, wrL + vec2(-.08, -1.4), .0055));
  if (armLD < d) { d = armLD; style = 1.; lp = p; }

  vec2 shR = vec2(.19, .19), elR = shR + turn(armR) * vec2(.22, -.16), wrR = elR + turn(armR * 1.35 + .55) * vec2(.22, -.18);
  float armRD = min(sdBend(p, shR, elR, wrR, .048, .022), sdWayangHand(p, wrR, armR * 1.35 + .55, 1.));
  vec2 kDir = normalize(turn(armR * 1.35 + .9) * vec2(.30, .24)), kNrm = vec2(-kDir.y, kDir.x);
  armRD = min(armRD, sdBend(p, wrR, wrR + kDir * .16 + kNrm * .045, wrR + kDir * .34 - kNrm * .02, .024, .005));
  armRD = min(armRD, sdTaper(p, wrR + kDir * .30 - kNrm * .02, wrR + kDir * .48 + kNrm * .02, .014, .002));
  rod = min(rod, sdCap(p, wrR, wrR + vec2(.09, -1.4), .0055));
  if (armRD < d) { d = armRD; style = 2.; lp = p; }

  float pins = max(max(pinHole(p, shL, .018), pinHole(p, elL, .014)), max(pinHole(p, shR, .018), pinHole(p, elR, .014)));
  pins = max(pins, max(pinHole(p, wrL, .012), pinHole(p, wrR, .012)));
  // ONE unmistakable menacing glowing almond eye in the solid demon face!
  vec2 ep = hp - vec2(.062, .138);
  float eyeD = length(vec2(ep.x / .052, (abs(ep.y) + .24 * ep.x * ep.x) / (.026 + .013 * build + .009 * kick)));
  if (eyeD < 1.) pins = max(pins, smoothstep(1., .38, eyeD) * smoothstep(.008, .018, abs(ep.x - .014)));
  // Small glowing tooth fang glint
  pins = max(pins, pinHole(hp, vec2(.015, .04), .010));
  return Hit(d, lp, style, rod, pins, 0., sc, blur);
}`;

const RIDER_GLSL = `
Hit evalRider(vec2 p, vec4 limb, float sc, float blur) {
  float rear = limb.x, arm = limb.y, spear = limb.z, gallop = limb.w;
  vec2 rp = turn(rear * .26 + .08) * p;
  float rod = sdCap(rp, vec2(-.04, -.16), vec2(-.06, -1.6), .0065);
  float body = smin(sdEllipse(rp - vec2(-.02, -.02), vec2(.26, .118)), sdBend(rp, vec2(.14, .01), vec2(.27, .20), vec2(.35, .32), .105, .052), .045);
  body = smin(body, sdEllipse(rp - vec2(-.20, -.01), vec2(.135, .115)), .04);
  body = smin(body, sdTaper(rp, vec2(.33, .31), vec2(.52, .16), .058, .024), .022);
  body = min(body, sdBend(rp, vec2(.26, .34), vec2(.34, .47), vec2(.44, .42), .026, .005));
  body = min(body, min(sdTri(rp, vec2(.10, .09), vec2(.28, .32), vec2(.00, .28)), sdTri(rp, vec2(.06, .18), vec2(.22, .38), vec2(-.03, .34))));
  float tailW = sin(rodSway * 1.9 + gallop * 2.) * .04;
  body = smin(body, sdBend(rp, vec2(-.29, .01), vec2(-.48, .12 + tailW), vec2(-.56, -.22 + tailW), .062, .012), .025);
  float sg = sin(gallop), cg = cos(gallop);
  float legs = min(sdBend(rp, vec2(.16, -.09), vec2(.31 + sg * .08, -.20), vec2(.40 + cg * .10, -.37), .040, .014),
                   sdBend(rp, vec2(.11, -.09), vec2(.16 - sg * .07, -.24), vec2(.14 - cg * .09, -.42), .038, .014));
  legs = min(legs, min(sdBend(rp, vec2(-.21, -.09), vec2(-.35 - sg * .08, -.22), vec2(-.38 - cg * .09, -.42), .046, .014),
                       sdBend(rp, vec2(-.14, -.10), vec2(-.18 + sg * .07, -.26), vec2(-.12 + cg * .08, -.42), .042, .014)));
  float cloth = smin(sdTaper(rp, vec2(-.04, -.02), vec2(-.04, -.24), .16, .11), sdTri(rp, vec2(-.18, -.08), vec2(.12, -.08), vec2(-.03, -.28)), .02);
  float d = min(smin(body, cloth, .018), legs), style = 3.; vec2 lp = rp;

  vec2 rd = rp - vec2(-.02, .12);
  float rD = smin(sdTaper(rd, vec2(0., -.04), vec2(.03, .19), .072, .092), sdBend(rd, vec2(-.04, .17), vec2(-.26, .20 + tailW), vec2(-.40, -.04), .054, .010), .028);
  rD = min(rD, smin(sdEllipse(rd - vec2(.03, .28), vec2(.068, .076)), sdBend(rd, vec2(.01, .32), vec2(-.05, .44), vec2(-.01, .56), .055, .009), .018));
  rD = min(rD, sdTri(rd, vec2(.06, .27), vec2(.12, .30), vec2(.24, .24)));
  vec2 s1 = vec2(.05, .16), s2 = s1 + turn(arm * .7) * vec2(.13, -.04), s3 = s2 + turn(arm * 1.1) * vec2(.13, .06);
  rD = min(rD, sdBend(rd, s1, s2, s3, .028, .015));
  vec2 spDir = normalize(turn(spear * .42 - .10) * vec2(.88, .48)), spNrm = vec2(-spDir.y, spDir.x);
  rD = min(rD, sdCap(rd, s3 - spDir * .28, s3 + spDir * .48, .010));
  rD = min(rD, min(sdTri(rd, s3 + spDir * .44, s3 + spDir * .65, s3 + spDir * .45 + spNrm * .040),
                   sdTri(rd, s3 + spDir * .44, s3 + spDir * .65, s3 + spDir * .45 - spNrm * .040)));
  if (rD < d) { d = rD; style = 0.; lp = rd; }
  float pins = max(pinHole(rd, s1, .014), max(pinHole(rd, s2, .012), pinHole(rd, vec2(.05, .29), .013)));
  return Hit(d, lp, style, rod, pins, .28, sc, blur);
}`;

const MANY_GLSL = `
Hit evalManyArmed(vec2 p, float sc, float blur) {
  float rod = sdCap(p, vec2(0., -.24), vec2(-.03, -1.7), .008);
  vec2 hp0 = p - vec2(0., .24);
  float halo = max(abs(length(hp0) - .30) - .044, -(p.y - .02)) - .022 * max(0., cos(atan(hp0.y, hp0.x) * 12.)) * step(.04, hp0.y);
  float torso = smin(sdTaper(p, vec2(0., -.06), vec2(0., .22), .088, .175), sdEllipse(p - vec2(0., .20), vec2(.20, .09)), .045);
  float skirt = max(smin(sdTaper(p, vec2(0., -.08), vec2(0., -.54), .12, .32), sdTri(p, vec2(-.36, -.54), vec2(.36, -.54), vec2(0., -.18)), .04), -sdEllipse(p - vec2(0., -.70), vec2(.16, .12)));
  float head = smin(sdEllipse(p - vec2(0., .31), vec2(.118, .128)), sdBend(p, vec2(0., .38), vec2(0., .54), vec2(0., .68), .092, .012), .022);
  head = min(head, sdTri(p, vec2(-.18, .34), vec2(.18, .34), vec2(0., .66)));
  head = min(head, min(sdBend(p, vec2(-.09, .30), vec2(-.25, .42), vec2(-.16, .58), .030, .007), sdBend(p, vec2(.09, .30), vec2(.25, .42), vec2(.16, .58), .030, .007)));
  float d = min(min(smin(torso, skirt, .035), head), halo);
  // Keep deity skull solid leather so the 3 burning pierced eyes read crisply!
  float style = head < torso && head < halo ? 5. : (halo < torso ? 4. : (p.y < -.08 ? 0. : 2.));
  vec2 lp = p; float pins = 0.;
  for (int i = ZERO; i < 6; i++) {
    float side = i < 3 ? -1. : 1., idx = float(i % 3);
    vec2 sh = vec2(side * .15, .21 - idx * .06);
    float bA = (idx - 1.) * .72;
    vec2 el = sh + turn(manyAng[i] * .65 + bA * side) * vec2(side * .28, .08 * (1. - idx));
    vec2 wr = el + turn(manyBend[i] * .55 + bA * side * 1.15) * vec2(side * .28, .12 * (1. - idx));
    float armD = sdBend(p, sh, el, wr, .042, .020);
    if (idx < .5) armD = min(armD, sdBend(p, wr, wr + vec2(side * .12, .12), wr + vec2(side * .04, .28), .020, .004));
    else if (idx < 1.5) armD = min(armD, abs(length(p - (wr + vec2(side * .09, .02))) - .072) - .015);
    else armD = min(armD, sdTri(p, wr, wr + vec2(side * .18, -.03), wr + vec2(side * .12, -.20)));
    if (i == 2 || i == 5) rod = min(rod, sdCap(p, wr, wr + vec2(side * .08, -1.3), .005));
    if (armD < d) { d = armD; style = (i % 2 == 0) ? 1. : 3.; lp = p; }
    pins = max(pins, max(pinHole(p, el, .013), pinHole(p, sh, .015)));
  }
  pins = max(pins, max(pinHole(p, vec2(-.042, .32), .020), max(pinHole(p, vec2(.042, .32), .020), pinHole(p, vec2(0., .385), .016))));
  return Hit(d, lp, style, rod, pins, .52, sc, blur);
}`;

const DRAGON_GLSL = `
Hit evalDragon(vec2 p, float sc, float blur) {
  float d = 1e5, style = 1., pins = 0., rod = 1e5; vec2 lp = p;
  for (int i = ZERO; i < 6; i++) {
    float t = float(i) / 5.;
    vec2 a = dragPt[i], b = dragPt[i + 1];
    float r0 = mix(.105, .028, t), r1 = mix(.088, .016, t);
    float seg = sdTaper(p, a, b, r0, r1);
    vec2 dir = normalize(b - a + 1e-5), nrm = vec2(-dir.y, dir.x), mid = (a + b) * .5;
    seg = min(seg, sdBend(p, mid + nrm * r0 * .55, mid + dir * .04 + nrm * (r0 + .07), mid + dir * .13 + nrm * (r0 + .11 + .03 * highNote), .030, .005));
    if (i == 1 || i == 4) rod = min(rod, sdCap(p, b, b + vec2(0., -1.45), .005));
    if (seg < d) { d = seg; style = (i % 2 == 0) ? 1. : 3.; lp = p - b; }
    pins = max(pins, pinHole(p, b, mix(.016, .009, t)));
  }
  vec2 hP = turn(sin(rodSway * .9) * .16) * (p - dragPt[0]);
  float head = smin(sdEllipse(hP - vec2(-.02, .02), vec2(.135, .092)), sdBend(hP, vec2(-.08, .04), vec2(-.28, .06), vec2(-.44, .14), .058, .018), .024);
  head = min(head, sdBend(hP, vec2(-.38, .12), vec2(-.45, .22), vec2(-.37, .26), .022, .006));
  head = min(head, min(sdBend(hP, vec2(.04, .08), vec2(.24, .22), vec2(.44, .18), .036, .006), sdBend(hP, vec2(.0, .09), vec2(.12, .26), vec2(.26, .34), .026, .005)));
  head = min(head, min(sdBend(hP, vec2(-.02, -.05), vec2(.16, -.10), vec2(.26, -.20), .024, .005), sdBend(hP, vec2(-.32, .06), vec2(-.46, -.03), vec2(-.38, -.16), .012, .003)));
  vec2 jp = turn(.26 + midNote * .68 + kick * .32) * (hP - vec2(.02, -.03));
  float jawD = sdBend(jp, vec2(0., 0.), vec2(-.22, -.045), vec2(-.37, .02), .040, .012);
  jawD = min(jawD, min(sdTri(jp, vec2(-.26, -.01), vec2(-.32, -.01), vec2(-.29, .068)), sdTri(jp, vec2(-.14, -.01), vec2(-.19, -.01), vec2(-.17, .048))));
  head = min(min(head, sdTri(hP, vec2(-.24, .04), vec2(-.30, .04), vec2(-.27, -.045))), jawD);
  if (head < d) { d = head; style = 5.; lp = hP; }
  vec2 ep = hP - vec2(-.065, .055);
  float eyeD = length(vec2(ep.x / .042, (abs(ep.y) + .3 * ep.x * ep.x) / .020));
  if (eyeD < 1.) pins = max(pins, smoothstep(1., .42, eyeD) * step(.28, abs(ep.x) / .030));
  return Hit(d, lp, style, rod, pins, .72, sc, blur);
}`;

const FOREST_GLSL = `
// Evaluate one tree cell centered at x=0 (strictly seamless when evaluated over 2 neighbor cells!)
Hit evalOneTree(vec2 lp, float id, float sc, float blur) {
  float lean = (id - .5) * .30 + sin(rodSway * .7 + id * 6.28) * .04;
  float d = sdBend(lp, vec2(-.05, -1.2), vec2(lean * .5, -.15), vec2(lean, .52 + id * .20), .13 + .05 * id, .040);
  d = min(d, min(sdBend(lp, vec2(-.26, -1.1), vec2(-.07, -.78), vec2(lean * .3, -.45), .070, .032),
                 sdBend(lp, vec2(.22, -1.1), vec2(.07, -.76), vec2(lean * .3, -.42), .066, .030)));
  d = min(d, min(sdBend(lp, vec2(lean * .5, .12), vec2(lean - .34, .44), vec2(lean - .64, .26), .045, .012),
                 sdBend(lp, vec2(lean * .6, .26), vec2(lean + .36, .56), vec2(lean + .66, .32), .040, .010)));
  vec2 cp1 = lp - vec2(lean, .68 + id * .12);
  float c1 = sdEllipse(cp1, vec2(.42 + .09 * id, .24 + .05 * id)) + .040 * sin(cp1.x * 16. + id * 9.) + .026 * cos(cp1.y * 19. - id * 5.);
  vec2 cp2 = lp - vec2(lean - .40, .38);
  float c2 = sdEllipse(cp2, vec2(.28 + .06 * id, .16)) + .032 * sin(cp2.x * 15. + id * 4.);
  vec2 cp3 = lp - vec2(lean + .42, .42);
  float c3 = sdEllipse(cp3, vec2(.27 + .05 * id, .15)) + .030 * sin(cp3.x * 15. - id * 3.);
  d = smin(d, min(c1, min(c2, c3)), .06);
  float sway = sin(rodSway * 1.6 + id * 10.) * .06 * (1. + highNote);
  d = min(d, sdBend(lp, vec2(lean - .30, .28), vec2(lean - .32 + sway * .6, -.10), vec2(lean - .26 + sway, -.54), .014, .004));
  d = min(d, sdBend(lp, vec2(lean + .32, .30), vec2(lean + .30 - sway * .5, -.05), vec2(lean + .34 - sway, -.42), .012, .004));
  return Hit(d, lp, lp.y > .18 ? 3. : 0., 1e5, 0., .18 + id * .5, sc, blur);
}
Hit evalForest(vec2 p, float layerIdx, float scroll, float sc, float blur) {
  float sp = layerIdx < .5 ? 1.55 : 2.15;
  float xWrap = p.x + scroll * (layerIdx * .38 + .25);
  float cell0 = floor(xWrap / sp);
  float lx0 = mod(xWrap, sp) - sp * .5;
  Hit h0 = evalOneTree(vec2(lx0, p.y), hash1(cell0 * 17.3 + layerIdx * 9.7), sc, blur);
  float stepDir = lx0 < 0. ? -1. : 1.;
  Hit h1 = evalOneTree(vec2(lx0 - stepDir * sp, p.y), hash1((cell0 + stepDir) * 17.3 + layerIdx * 9.7), sc, blur);
  if (h1.d < h0.d) return h1;
  return h0;
}
Hit evalWalker(vec2 p, float phase, float sc, float blur) {
  float bob = abs(sin(phase)) * .05 + kick * .03;
  vec2 hp = p - vec2(0., bob);
  // Hunched gaunt ribcage + shoulder hump + ragged trailing cloak strip
  float torso = smin(sdTaper(hp, vec2(-.07, -.08), vec2(.06, .26), .068, .086),
                     sdTaper(hp, vec2(.02, .26), vec2(.18, .32), .078, .052), .03);
  float d = smin(torso, sdEllipse(hp - vec2(.24, .31), vec2(.076, .058)), .022);
  d = min(d, sdTri(hp, vec2(-.10, .18), vec2(-.02, .24), vec2(-.22, -.22))); // tattered back cloak
  // Sweeping jagged stag antlers soaring up from the bowed skull
  d = min(d, min(sdBend(hp, vec2(.19, .36), vec2(.05, .58), vec2(-.12, .70), .024, .005), sdTri(hp, vec2(.09, .52), vec2(.02, .56), vec2(-.03, .70))));
  d = min(d, min(sdBend(hp, vec2(.25, .36), vec2(.32, .58), vec2(.46, .66), .022, .005), sdTri(hp, vec2(.31, .54), vec2(.37, .56), vec2(.42, .72))));
  // Too-long jointed spindly legs with knobby knees & dragging double-jointed arms
  float s1 = sin(phase), s2 = sin(phase + 3.1416);
  vec2 k1 = vec2(-.04 + s1 * .16, -.36), k2 = vec2(.03 + s2 * .16, -.36);
  d = min(d, min(sdBend(hp, vec2(-.04, -.08), k1, vec2(-.09 + s1 * .32, -.68), .028, .010),
                 sdBend(hp, vec2(.02, -.08), k2, vec2(-.02 + s2 * .32, -.68), .028, .010)));
  d = min(d, min(length(hp - k1) - .022, length(hp - k2) - .022));
  d = min(d, sdBend(hp, vec2(.11, .26), vec2(.14 + s2 * .12, -.06), vec2(.22 + s2 * .18, -.42), .022, .007));
  // Eerie lone eye + pierced spine rib slits
  float pins = smoothstep(.026, .009, length(hp - vec2(.28, .32)));
  pins = max(pins, pinHole(hp, vec2(.02, .18), .012));
  pins = max(pins, pinHole(hp, vec2(-.01, .11), .011));
  pins = max(pins, pinHole(hp, vec2(-.03, .04), .010));
  return Hit(d, hp, 5., 1e5, pins, .05, sc, blur);
}`;

const ARMY_GLSL = `
Hit evalOneSoldier(vec2 lp, float id, float sc, float blur) {
  float stepP = march * 5.2 + id * 6.28;
  vec2 q = vec2(lp.x, lp.y - (abs(sin(stepP)) * .038 + kick * .028));
  // Broad armoured warrior torso + flared short tunic skirt
  float torso = smin(sdTaper(q, vec2(0., -.08), vec2(.01, .14), .068, .105),
                     sdEllipse(q - vec2(.01, .12), vec2(.125, .048)), .025);
  float skirt = sdTaper(q, vec2(0., -.08), vec2(-.01, -.26), .088, .145);
  // Distinct narrow neck + solid carved profile skull + visor-nose + tall curved helm spire
  float head = smin(sdCap(q, vec2(.01, .15), vec2(.02, .22), .032),
                    sdEllipse(q - vec2(.03, .26), vec2(.062, .056)), .018);
  head = min(head, sdBend(q, vec2(.01, .29), vec2(-.04, .41), vec2(.03, .53), .050, .007));
  head = min(head, sdTri(q, vec2(.06, .26), vec2(.11, .29), vec2(.18, .22))); // sharp wayang nose
  // Striding armoured legs
  float s1 = sin(stepP);
  float legs = min(sdBend(q, vec2(-.04, -.20), vec2(-.04 + s1 * .09, -.36), vec2(-.06 + s1 * .17, -.50), .028, .013),
                   sdBend(q, vec2(.04, -.20), vec2(.04 - s1 * .09, -.36), vec2(.02 - s1 * .17, -.50), .028, .013));
  // Forward spear arm + tall angled spear + waving pennant
  vec2 spB = vec2(.15, -.16), spT = spB + turn(-.20 + sin(stepP + .5) * .08 + highNote * .10) * vec2(.02, .98);
  float spear = min(sdCap(q, spB, spT, .010), sdTri(q, spT, spT + vec2(-.030, -.10), spT + vec2(.030, -.10)));
  if (id > .35) spear = min(spear, sdTri(q, spT - vec2(0., .10), spT - vec2(0., .32), spT + vec2(-.28, -.16 + sin(rodSway * 3. + id * 9.) * .06)));
  float arm = sdBend(q, vec2(.09, .11), vec2(.16, .02), vec2(.14, -.02), .028, .015);
  // Carved round-crescent shield on back/left shoulder
  float shield = id > .48 ? sdEllipse(q - vec2(-.13, .02), vec2(.072, .125)) : 1e5;
  float body = min(min(smin(torso, skirt, .02), legs), min(arm, min(spear, shield)));
  float d = min(body, head);
  float style = head < body ? 5. : (shield < body + .001 ? 0. : (mod(id * 3., 2.) < 1. ? 1. : 3.));
  float pins = head < body ? pinHole(q, vec2(.06, .27), .012) : 0.;
  return Hit(d, q, style, sdCap(q, vec2(0., -.24), vec2(0., -1.4), .005), pins, id * .8, sc, blur);
}
Hit evalArmyRow(vec2 p, float rowIdx, float scroll, float sc, float blur) {
  float sp = .82, xWrap = p.x + scroll * (.55 + rowIdx * .25);
  float cell0 = floor(xWrap / sp), lx0 = mod(xWrap, sp) - sp * .5;
  Hit h0 = evalOneSoldier(vec2(lx0, p.y), hash1(cell0 * 29.1 + rowIdx * 13.7), sc, blur);
  float stepDir = lx0 < 0. ? -1. : 1.;
  Hit h1 = evalOneSoldier(vec2(lx0 - stepDir * sp, p.y), hash1((cell0 + stepDir) * 29.1 + rowIdx * 13.7), sc, blur);
  if (h1.d < h0.d) return h1;
  return h0;
}`;

const FOOTER_GLSL = `
// REAL human hand with SEVEN creepy articulated fingers (narrow wrist, thumb bulge, knuckle bends!)
float evalRealHand(vec2 p, vec4 pose) {
  vec2 hp = turn(pose.z) * (p - pose.xy) / max(pose.w, .2);
  if (length(hp) > 1.5) return 1e5;
  float d = smin(sdTaper(hp, vec2(0., -1.1), vec2(0., -.24), .120, .225), sdEllipse(hp - vec2(-.02, -.02), vec2(.24, .21)), .070);
  d = smin(d, sdEllipse(hp - vec2(-.18, -.09), vec2(.11, .14)), .045); // thenar thumb pad
  for (int i = ZERO; i < 7; i++) {
    float fi = float(i);
    float thumb = (i == 0 || i == 1) ? 1. : 0.;
    float fan = -.96 + fi * .28 + (i == 0 ? -.22 : 0.) + sin(time * 2.1 + fi * 1.7) * .04 + kick * .03 * (fi - 3.);
    float len = thumb > .5 ? (.44 + fi * .08) : (.58 + .15 * sin((fi - 1.5) * .95));
    vec2 base = vec2(-.26 + fi * .082, .06 - abs(fi - 3.2) * .038 - (i == 0 ? .10 : 0.));
    vec2 d1 = vec2(sin(fan), cos(fan));
    float curl = fan + (fi - 3.0) * .12 + sin(rodSway * 2.2 + fi) * .08;
    vec2 kn = base + d1 * len * .52;
    vec2 tip = kn + vec2(sin(curl), cos(curl)) * len * .48;
    float rb = i == 6 ? .026 : (i == 0 ? .034 : .032);
    d = smin(d, sdBend(hp, base, kn, tip, rb, .011), .015);
    d = min(d, length(hp - kn) - rb * .94); // subtle knuckle bump!
  }
  return d * pose.w;
}
float evalBeastHead(vec2 p, vec4 pose, out float eyeMask) {
  eyeMask = 0.; vec2 bp = p - pose.xy; if (length(bp) > 1.6) return 1e5;
  float d = smin(sdEllipse(bp - vec2(-.22, .12), vec2(.44, .39)), sdTaper(bp, vec2(-.10, .14), vec2(.56, .06), .31, .14), .10);
  d = smin(d, sdTaper(bp, vec2(-1.05, -.10), vec2(-.30, .06), .44, .35), .12);
  d = smin(d, sdBend(bp, vec2(.06, .34), vec2(.44, .36), vec2(.66, .12), .098, .042), .05);
  // Sweeping huge ridged horns angled so BOTH clearly silhouette inside the glowing lamp pool!
  d = min(d, min(sdBend(bp, vec2(-.22, .38), vec2(-.56, .74), vec2(.08, .80), .108, .016),
                 sdBend(bp, vec2(-.04, .40), vec2(-.18, .78), vec2(.44, .68), .084, .014)));
  vec2 jp = turn(-pose.z * .98 - .10) * (bp - vec2(-.12, -.02));
  float jawD = smin(sdTaper(jp, vec2(0., -.06), vec2(.64, -.10), .19, .09), sdTri(jp, vec2(.52, -.10), vec2(.70, -.08), vec2(.62, .14)), .03);
  for (int i = ZERO; i < 4; i++) {
    float tx = .09 + float(i) * .135, th = .118 + .038 * mod(float(i), 2.);
    jawD = min(jawD, sdTri(jp, vec2(tx - .038, -.01), vec2(tx + .038, -.01), vec2(tx + .01, th)));
    d = min(d, sdTri(bp, vec2(tx - .11, -.04), vec2(tx - .035, -.04), vec2(tx - .072, -.04 - th)));
  }
  d = min(d, jawD);
  vec2 ep = bp - vec2(.06, .19);
  eyeMask = smoothstep(1.1, .65, length(vec2(ep.x / .10, ep.y / .050)));
  return d;
}
vec2 ornamentCut(vec2 lp, float d, float style, float scale, float blur, float px, float seed) {
  if (style > 4.5) return vec2(0.); // solid carved face leather for crisp iconic readability
  float border = .013 / max(scale, .3);
  if (d > -border) return vec2(0.);
  float aa = max(px / max(scale, .35) * .85, .0014 + blur * .034);
  float hole = 0., band = fract(seed * .37 + lp.y * .65 + lp.x * .42);
  float beadRow = abs(d + border * 1.85);
  if (beadRow < border * .95) {
    float bp = lp.x * 50. + lp.y * 50. + sin(lp.y * 26. - lp.x * 20.);
    float bm = smoothstep(.29 + aa * 9., .13, length(vec2(fract(bp) - .5, beadRow * 44. / max(scale, .4))));
    hole = bm * .92; band = mix(band, fract(seed + .55 + floor(bp) * .13), bm);
  }
  float inField = smoothstep(-border * 2.1, -border * 3.1 - aa, d);
  if (inField <= .01) return vec2(hole, band);
  vec2 q = lp * 22.5;
  if (style < .5) {
    vec2 cell = floor(q), f = fract(q) - .5;
    float flip = mod(cell.x + cell.y, 2.) * 2. - 1.; f.x *= flip;
    float r = length(f), a = atan(f.y, f.x);
    float c1 = smoothstep(.38, .78 + aa * 8., sin(r * 19. - a * 2. + seed * 2.7)) * smoothstep(.52, .30, r) * smoothstep(.07, .15, r);
    hole = max(hole, inField * max(max(c1, smoothstep(.095 + aa * 5., .04, r)), smoothstep(.15 + aa * 5., .06, length(abs(f) - .46)) * .82));
    band = fract(.05 + .68 * r + .25 * flip + seed * .19);
  } else if (style < 1.5) {
    vec2 dq = vec2(q.x + q.y, q.x - q.y) * .92, df = fract(dq) - .5;
    float manh = abs(df.x) + abs(df.y);
    float pin = max(smoothstep(.075 + aa * 5., .030, length(abs(df) - vec2(.39, 0.))), smoothstep(.075 + aa * 5., .030, length(abs(df) - vec2(0., .39))));
    hole = max(hole, inField * max(max(smoothstep(.29 + aa * 8., .20, manh) * smoothstep(.08, .14, manh), smoothstep(.082 + aa * 5., .036, length(df))), pin * .85));
    band = fract(hash(floor(dq)) * .88 + .05 + lp.y * .18);
  } else if (style < 2.5) {
    vec2 rq = q * .86; rq.x += mod(floor(rq.y), 2.) * .5;
    vec2 rf = fract(rq) - .5; float r = length(rf), a = atan(rf.y, rf.x);
    float pet = .25 + .10 * cos(a * 6. + seed * 1.4);
    hole = max(hole, inField * max(smoothstep(pet + aa * 6., pet - .06, r) * smoothstep(.10, .15, r) * smoothstep(.38, .66, abs(sin(a * 3. + seed * .8))), smoothstep(.08 + aa * 5., .035, r)));
    band = fract(.52 + .42 * sin(hash(floor(rq)) * 6.28) + r * .55);
  } else if (style < 3.5) {
    vec2 sq = q * vec2(.96, 1.24); sq.x += mod(floor(sq.y), 2.) * .5;
    vec2 sf = fract(sq) - vec2(.5, .2); float r = length(sf * vec2(1., .84));
    hole = max(hole, inField * max(max(smoothstep(.055 + aa * 5., .012, abs(r - .38)) * step(-.04, sf.y), smoothstep(.048 + aa * 5., .012, abs(r - .22)) * step(.0, sf.y) * .9), smoothstep(.095 + aa * 5., .040, length(sf - vec2(0., .16)))));
    band = fract(.14 + .62 * (sf.y + .4) + hash(floor(sq)) * .34);
  } else {
    vec2 eq = q * vec2(.52, .72); eq.x += mod(floor(eq.y), 2.) * .5;
    vec2 ef = fract(eq) - .5, eid = floor(eq);
    float openH = .17 + .08 * build + .06 * kick;
    float almond = length(vec2(ef.x * 1.18, (abs(ef.y) + .24 * ef.x * ef.x) / max(openH * 3.8, .2)));
    hole = max(hole, inField * smoothstep(.40 + aa * 6., .26, almond) * (1. - smoothstep(.095, .048, length(ef - vec2(sin(time * .6 + hash(eid) * 5.) * .06, 0.))) * .92));
    band = fract(.06 + .36 * hash(eid) + .42 * build + .18 * kick);
  }
  return vec2(clamp(hole * mix(.40, 1., exp(-blur * 1.7)), 0., 1.), band);
}
vec3 finishStage(vec2 p, vec2 clothP, float pool, float px, Hit top, float backOcc, vec3 lightCol) {
  float soft = max(px / max(top.scale, .25) * 1.1, .0018 + top.blur * .085);
  float solid = smoothstep(soft, -soft, top.d);
  float rodSolid = smoothstep(soft * .85, -soft * .85, top.rod) * (1. - restRight * .85);
  float mask = max(solid, rodSolid);
  if (mask > .001) {
    vec2 orn = solid > .01 ? ornamentCut(top.lp, top.d, top.style, top.scale, top.blur, px, top.bandOff * 13.7) : vec2(0.);
    float hole = max(orn.x, top.pins), band = clamp(fract(orn.y + top.bandOff), 0., 1.);
    vec2 hv = heard(band, clamp(top.blur * .45 + .05, 0., 2.2));
    vec3 jewel = hue(band) * (.52 + hv.x * .44 + hv.y * 1.35);
    float lightFalloff = smoothstep(.0, .26, pool) * 1.25 + .04 * pool;
    lightCol = mix(lightCol, mix(vec3(0.), jewel * lightFalloff * (1. - backOcc * .35), hole * solid), mask);
  } else if (backOcc > .01) lightCol *= (1. - backOcc * .70);

  if (handIn > .01) {
    vec4 pH = projOf(clothP, mix(.78, .28, smoothstep(0., 1., handIn)));
    float dH = evalRealHand(pH.xy, handPose), hb = .008 + pH.w * .055;
    lightCol = mix(lightCol, vec3(0.), smoothstep(hb, -hb, dH) * handIn * .98);
  }
  if (beastIn > .01) {
    vec4 pB = projOf(clothP, mix(.82, .22, clamp(beastIn, 0., 1.)));
    float bEye = 0., dB = evalBeastHead(pB.xy, beastPose, bEye), bb = .006 + pB.w * .045;
    vec2 ep = pB.xy - (beastPose.xy + vec2(.06, .19));
    vec3 beastCol = hue(.06) * bEye * (1. - smoothstep(.016, .004, abs(ep.x - .015)) * .90) * 2.1 * beastIn;
    lightCol = mix(lightCol, beastCol, smoothstep(bb, -bb, dB) * clamp(beastIn * 1.4, 0., 1.));
  }
  // Ragged diagonal torn rip in the cotton cloth with a horizontal almond eye peering from the dark behind!
  if (tearOpen > .01) {
    vec2 tp = turn(-0.34) * (clothP - tearAt);
    float zig = (noise(vec2(tp.y * 15., 4.1)) - .5) * .09 + (noise(vec2(tp.y * 38., 9.3)) - .5) * .042;
    float bend = sin(tp.y * 5.2) * .035;
    float halfW = tearOpen * .17 * smoothstep(.42, .05, abs(tp.y)) + zig * tearOpen;
    float dTear = abs(tp.x - bend) - max(halfW, 0.);
    dTear = max(dTear, abs(tp.y) - tearOpen * .40);
    // Dark curled shadow lip around the rip + frayed white/amber cotton threads
    lightCol *= (1. - smoothstep(.055, .0, dTear) * step(0., dTear) * .65 * tearOpen);
    float thread = step(.62, noise(vec2(tp.y * 110., tp.x * 26.)));
    lightCol += hue(.10) * smoothstep(.024, .001, abs(dTear)) * thread * .52 * tearOpen;
    if (dTear < 0.) {
      // Un-rotate slightly so the peeking eye looks horizontally straight at the viewer!
      vec2 ep0 = turn(0.34) * tp;
      vec2 ep = ep0 - (vec2(sin(time * .85) * .030, cos(time * .53) * .014) + vec2(beatJerk * .020, 0.));
      // Almond eyelids framing the eye inside the black gap (no floating round sticker!)
      float lid = length(vec2(ep.x / .16, (abs(ep.y) + 2.2 * ep.x * ep.x) / .085));
      float openEye = smoothstep(1.0, .72, lid);
      float er = length(ep);
      float veins = pow(abs(sin(atan(ep.y, ep.x) * 14. + noise(ep * 20.) * 3.)), 6.);
      vec3 sclera = hue(.03) * (.18 + veins * .30);
      float irisMask = smoothstep(.076, .062, er) * smoothstep(.024, .034, er);
      vec3 irisCol = hue(.06 + .20 * build + .24 * kick) * (.65 + .35 * noise(vec2(atan(ep.y, ep.x) * 20., er * 28.))) * (1.45 + kick * .7);
      float glint = smoothstep(.014, .004, length(ep - vec2(.022, .020))) * 2.4;
      vec3 voidEye = (sclera + irisCol * irisMask + vec3(glint)) * openEye;
      lightCol = mix(lightCol, voidEye * smoothstep(0., -.032, dTear), smoothstep(0., -.008, dTear));
    }
  }
  return max(lightCol * smoothstep(1.95, .62, length(p * vec2(.88, 1.05))), 0.);
}
`;

const makeFrag = (modules: string, body: string) => `${HEADER}${modules}${FOOTER_GLSL}
void main() {
  vec2 p = (gl_FragCoord.xy * 2. - size) / min(size.x, size.y) * mix(1.0, 1.32, portrait);
  float px = 2.0 / min(size.x, size.y);
  vec2 rVec = p - vec2(lamp.x * .45, -.52);
  float rd = length(rVec), wEnv = exp(-rd * .74) * (.14 + lowPulse * 1.15), wPh = rd * 17. - travel * 6.8 - time * 2.2;
  vec2 clothP = p + (rVec / max(rd, 1e-4)) * (sin(wPh) * wEnv * .022);
  vec2 fromLamp = clothP - vec2(lamp.x * .82, lamp.y * .52 + .06);
  float warp = smoke(fromLamp * 1.55 + vec2(travel * .08, -time * .06));
  float poolR = .82 + .08 * level - .05 * build + .06 * drop;
  float pool = smoothstep(poolR + .28, poolR - .36, length(fromLamp / mix(vec2(portrait > .5 ? 1.02 : 1.36, .92), vec2(.58, .52), restRight)) + (warp - .5) * .54);
  float weave = .88 + .12 * (.5 + .5 * sin(clothP.x * size.y * .58) * sin(clothP.y * size.y * .58));
  vec3 lightCol = mix(hue(.08), hue(.26), clamp(warp, 0., 1.)) * (pool * .30 * (.93 + .07 * noise(vec2(time * 2.3, travel * .5))) * weave * (.90 + .10 * sin(clothP.x * 11. + warp * 2.2)) + max(0., cos(wPh) * wEnv) * .145 * pool);
  Hit top = noHit(); float backOcc = 0.;
  ${body}
  color = vec4(finishStage(p, clothP, pool, px, top, backOcc, lightCol), 1.);
}`;

const FRAGS = [
  makeFrag(DEMON_GLSL + RIDER_GLSL + DRAGON_GLSL, `
    if (restRight > .55) {
      vec4 pr = projOf(clothP, .12); vec2 rp = (pr.xy - vec2(.64, -.04 + sin(time * .85) * .018)) / .58;
      if (length(rp) < 1.35) { top = evalDemon(rp, vec4(-.18, .18, .08, -.05), pr.z * .58, pr.w); top.rod = sdCap(rp, vec2(0., .45), vec2(0., 2.2), .006); }
    } else {
      // Demon faces LEFT into the bright open pool so his hooked nose & fangs read cleanly!
      vec4 pDe = projOf(clothP, demonPose.w); vec2 dep = (pDe.xy - demonPose.xy) / demonPose.z; dep.x = -dep.x;
      if (abs(dep.x) < 1.15 && dep.y < 1.15) { Hit h = evalDemon(dep, demonLimb, pDe.z * demonPose.z, pDe.w); if (min(h.d, h.rod) < .10) top = h; }
      vec4 pRi = projOf(clothP, riderPose.w); vec2 rip = (pRi.xy - riderPose.xy) / riderPose.z;
      if (length(rip) < 1.10) { Hit h = evalRider(rip, riderLimb, pRi.z * riderPose.z, pRi.w); float s = max(px / max(h.scale, .25) * 1.1, .002 + h.blur * .09); backOcc = max(backOcc, smoothstep(s, -s, min(h.d, h.rod)) * .65); if (min(top.d, top.rod) > .010 && min(h.d, h.rod) < .10) top = h; }
      vec4 pDr = projOf(clothP, dragonPose.w); vec2 drp = (pDr.xy - dragonPose.xy) / dragonPose.z;
      if (length(drp) < 1.28) { Hit h = evalDragon(drp, pDr.z * dragonPose.z, pDr.w); float s = max(px / max(h.scale, .25) * 1.1, .002 + h.blur * .09); backOcc = max(backOcc, smoothstep(s, -s, min(h.d, h.rod)) * .45); if (min(top.d, top.rod) > .010 && min(h.d, h.rod) < .14) top = h; }
    }`),
  makeFrag(MANY_GLSL + DRAGON_GLSL, `
    vec4 pMa = projOf(clothP, manyPose.w); vec2 map = (pMa.xy - manyPose.xy) / manyPose.z;
    if (length(map) < 1.20) { Hit h = evalManyArmed(map, pMa.z * manyPose.z, pMa.w); if (min(h.d, h.rod) < .10) top = h; }
    vec4 pDr = projOf(clothP, dragonPose.w); vec2 drp = (pDr.xy - dragonPose.xy) / dragonPose.z;
    if (length(drp) < 1.28) { Hit h = evalDragon(drp, pDr.z * dragonPose.z, pDr.w); float s = max(px / max(h.scale, .25) * 1.1, .002 + h.blur * .09); backOcc = max(backOcc, smoothstep(s, -s, min(h.d, h.rod)) * .5); if (min(top.d, top.rod) > .010 && min(h.d, h.rod) < .14) top = h; }`),
  makeFrag(FOREST_GLSL, `
    vec4 pF = projOf(clothP, .09); Hit hF = evalForest(pF.xy, 1., march * .72, pF.z, pF.w); if (hF.d < .06) top = hF;
    float walkX = mod(march * .38, 2.8) - 1.4; vec4 pW = projOf(clothP, .40); vec2 wp = (pW.xy - vec2(walkX, -.06)) / .92;
    if (top.d > .012 && length(wp) < 1.05) { Hit hW = evalWalker(wp, march * 4.5, pW.z * .92, pW.w); if (hW.d < .08) top = hW; }
    vec4 pB = projOf(clothP, .92); Hit hB = evalForest(pB.xy, 0., march * .45, pB.z, pB.w);
    float sb = max(px / max(hB.scale, .25) * 1.1, .002 + hB.blur * .09); backOcc = max(backOcc, smoothstep(sb, -sb, hB.d) * .55); if (top.d > .012 && hB.d < .14) top = hB;`),
  makeFrag(DEMON_GLSL + RIDER_GLSL + MANY_GLSL, `
    float clash = beatJerk * .22;
    vec4 pDe = projOf(clothP, .12); vec2 dep = (pDe.xy - vec2(.44 - clash, -.04)) / .92; dep.x = -dep.x;
    if (abs(dep.x) < 1.15 && dep.y < 1.15) { Hit h = evalDemon(dep, vec4(demonLimb.x, demonLimb.y + .4, demonLimb.z, demonLimb.w), pDe.z * .92, pDe.w); if (min(h.d, h.rod) < .10) top = h; }
    vec4 pRi = projOf(clothP, .18); vec2 rip = (pRi.xy - vec2(-.46 + clash, -.04)) / .86;
    if (min(top.d, top.rod) > .010 && length(rip) < 1.10) { Hit h = evalRider(rip, vec4(.35 + beatJerk * .5, -.35 - midNote * .5, .45 + highNote * .5, march * 5.), pRi.z * .86, pRi.w); if (min(h.d, h.rod) < .10) top = h; }
    vec4 pMa = projOf(clothP, .98); vec2 map = (pMa.xy - vec2(.02, .12)) / .92;
    if (length(map) < 1.20) { Hit h = evalManyArmed(map, pMa.z * .92, pMa.w); float sm = max(px / max(h.scale, .25) * 1.1, .002 + h.blur * .09); backOcc = max(backOcc, smoothstep(sm, -sm, min(h.d, h.rod)) * .45); if (min(top.d, top.rod) > .010 && min(h.d, h.rod) < .14) top = h; }`),
  makeFrag(ARMY_GLSL, `
    vec4 pNear = projOf(clothP, .04); Hit hN = evalArmyRow((pNear.xy - vec2(0., -.42)) / 1.15, 2., march * 1.18, pNear.z * 1.15, pNear.w); if (min(hN.d, hN.rod) < .06) top = hN;
    vec4 pMid = projOf(clothP, .24); if (min(top.d, top.rod) > .010) { Hit hM = evalArmyRow((pMid.xy - vec2(0., -.08)) / .88, 1., march * .72, pMid.z * .88, pMid.w); if (min(hM.d, hM.rod) < .08) top = hM; }
    vec4 pFar = projOf(clothP, .88); Hit hF = evalArmyRow(pFar.xy - vec2(0., .16), 0., march * .45, pFar.z, pFar.w);
    float sf = max(px / max(hF.scale, .25) * 1.1, .002 + hF.blur * .09); backOcc = max(backOcc, smoothstep(sf, -sf, hF.d) * .45); if (min(top.d, top.rod) > .010 && hF.d < .14) top = hF;`),
];

const clamp = (v: number, lo: number, hi: number) => Math.min(hi, Math.max(lo, v));
const mix = (a: number, b: number, t: number) => a + (b - a) * t;

export default function create({ make, full, solid, frame }: Kit): Scene {
  const passes = FRAGS.map(frag => make(null, frag));

  let lastChapter = -1;
  let lastDrop = 0;
  let dropAge = 99;
  let tearOpen = 0;
  let tearAt: [number, number] = [0.42, 0.16];
  let beatJerk = 0;
  let lowPulse = 0;
  let midNote = 0;
  let highNote = 0;
  let rodSway = 0;
  let march = 0;
  let demonX = 0.44, demonY = -0.05;
  let riderX = -0.58, riderY = -0.06;
  let lampX = 0.0, lampY = 0.18, lampZ = 2.0;

  const manyAng = new Float32Array(6);
  const manyBend = new Float32Array(6);
  const dragPt = new Float32Array(14);

  return {
    draw() {
      const { dt, time, travel, tension, drop, kick, bass, mid, treble, energy, rest, chapters, spectrum, lift } = frame;
      const portrait = frame.width < frame.height ? 1 : 0;

      if (lastChapter < 0) lastChapter = chapters;
      if (chapters !== lastChapter) {
        lastChapter = chapters;
        tearOpen *= 0.25;
      }

      if (drop > lastDrop + 0.22) {
        dropAge = 0;
        tearAt = [
          0.38 + Math.sin(chapters * 2.17 + time * 1.3) * 0.10,
          0.16 + Math.cos(chapters * 1.73 + time * 0.9) * 0.08,
        ];
      }
      lastDrop = drop;
      dropAge += dt;

      beatJerk += ((frame.beat ? Math.max(kick, 0.85) : 0) - beatJerk) * (1 - Math.exp(-dt / (frame.beat ? 0.028 : 0.14)));
      lowPulse += (Math.max(bass, kick * 0.9) - lowPulse) * (1 - Math.exp(-dt / 0.13));
      midNote += (Math.max(mid, frame.hits.mid) - midNote) * (1 - Math.exp(-dt / 0.085));
      highNote += (Math.max(treble, frame.hits.high) - highNote) * (1 - Math.exp(-dt / 0.075));

      const quietScale = clamp((energy - 0.08) / 0.45, 0.12, 1);
      rodSway += dt * (0.14 + energy * 1.45 * quietScale) * (1 - rest * 0.8);
      march += dt * (0.14 + energy * 0.92 + drop * 0.65) * (1 - tension * 0.45) * (1 - rest * 0.9);

      for (let i = 0; i < 6; i++) {
        const side = i < 3 ? -1 : 1;
        const idx = i % 3;
        const bin = Math.min(63, Math.floor((0.08 + i * 0.16) * 63));
        manyAng[i] = side * (0.32 + idx * 0.22) + Math.sin(rodSway * (0.85 + idx * 0.35) + i * 1.9) * 0.25 + lift[bin] * 0.65 * side + beatJerk * 0.28 * side;
        manyBend[i] = manyAng[i] + side * (0.32 + spectrum[bin] * 0.68 + lift[bin] * 0.45);
      }

      for (let i = 0; i < 7; i++) {
        const t = i / 6;
        const bin = Math.min(63, Math.floor((0.08 + t * 0.8) * 63));
        dragPt[i * 2] = -0.58 + i * 0.20;
        dragPt[i * 2 + 1] = 0.06 + Math.sin(rodSway * 1.25 - i * 0.95) * 0.16 + lift[bin] * 0.18 * Math.sin(i * 2.1 + time * 3.2);
      }

      const swingX = Math.sin(travel * 0.23) * 0.30 + Math.sin(travel * 0.11 + 1.4) * 0.14 + beatJerk * 0.12 * Math.sin(time * 7.3);
      const swingY = 0.22 + Math.sin(travel * 0.17 + 0.7) * 0.08;
      const targetLampX = rest > 0.5 ? 0.52 : swingX * (1 - tension * 0.72);
      const targetLampY = rest > 0.5 ? 0.02 : mix(swingY, -0.82, tension * tension);
      const targetLampZ = rest > 0.5 ? 2.15 : mix(2.0 + 0.20 * Math.sin(travel * 0.13), 0.96, tension * 0.92);
      lampX += (targetLampX - lampX) * (1 - Math.exp(-dt / 0.6));
      lampY += (targetLampY - lampY) * (1 - Math.exp(-dt / 0.6));
      lampZ += (targetLampZ - lampZ) * (1 - Math.exp(-dt / 0.6));

      const handIn = dropAge < 1.9 ? clamp(dropAge / 0.14, 0, 1) * clamp((1.9 - dropAge) / 0.6, 0, 1) : 0;
      const handX = 0.04 + Math.sin(dropAge * 2.4) * 0.16;
      const handY = -0.02 + clamp(dropAge / 0.6, 0, 1) * 0.16;
      const handAng = -0.20 + Math.sin(dropAge * 1.9) * 0.24 + beatJerk * 0.22;
      const handSc = mix(1.08, 1.44, clamp(dropAge / 1.0, 0, 1));

      const beastIn = dropAge > 0.85 && dropAge < 6.4 ? clamp((dropAge - 0.85) / 0.42, 0, 1) * clamp((6.4 - dropAge) / 1.3, 0, 1) : 0;
      const eatPhase = clamp((dropAge - 1.2) / 2.2, 0, 1);
      const beastJaw = clamp(0.24 + Math.abs(Math.sin(dropAge * 3.8)) * 0.58 + kick * 0.55 + midNote * 0.35, 0, 1);
      const beastX = mix(-1.28, -0.50, beastIn);
      const beastY = -0.08 + Math.sin(time * 1.5) * 0.05;

      if (dropAge > 1.15 && dropAge < 1.8) {
        tearOpen += (1.0 - tearOpen) * (1 - Math.exp(-dt / 0.16));
      } else if (tearOpen > 0.001 && chapters === lastChapter && dropAge < 90) {
        tearOpen = Math.max(tearOpen, 0.96);
      } else {
        tearOpen = Math.max(0, tearOpen - dt * 0.45);
      }

      const pull = beastIn * 0.55;
      const targetDX = mix(0.46 + Math.sin(rodSway * 0.65) * 0.07 + beatJerk * 0.09, 0.0, Math.max(pull, tension * 0.75));
      const targetDY = -0.04 + beatJerk * 0.22 + Math.sin(rodSway * 1.1) * 0.03;
      demonX += (targetDX - demonX) * (1 - Math.exp(-dt / 0.12));
      demonY += (targetDY - demonY) * (1 - Math.exp(-dt / 0.10));

      const targetRX = mix(-0.68 + Math.cos(rodSway * 0.55) * 0.08 - beatJerk * 0.08, -0.18, pull);
      const targetRY = -0.06 + beatJerk * 0.18;
      riderX += (targetRX - riderX) * (1 - Math.exp(-dt / 0.14));
      riderY += (targetRY - riderY) * (1 - Math.exp(-dt / 0.11));

      const demonZ = clamp(0.14 + Math.sin(travel * 0.29) * 0.10 + tension * 0.48 + beatJerk * 0.12, 0.04, 0.85);
      const riderZ = clamp(0.32 + Math.cos(travel * 0.21 + 1.2) * 0.14 + tension * 0.22, 0.08, 0.92);
      const manyZ = clamp(0.16 + Math.sin(travel * 0.19 + 0.5) * 0.10 + tension * 0.44 + beatJerk * 0.10, 0.05, 0.88);
      const dragonZ = clamp(0.72 + Math.sin(travel * 0.15 + 2.1) * 0.20, 0.28, 1.05);

      const demonScale = mix(0.96, 1.24, beatJerk * 0.45 + tension * 0.52) * (1 - beastIn * 0.35 * eatPhase);
      const riderScale = 0.74 * (1 - beastIn * 0.42 * eatPhase);
      const manyX = mix(-0.08, 0.0, tension * 0.85);

      const pass = rest > 0.55 ? passes[0] : passes[chapters % 5];
      const set = pass.use();
      set.lamp([lampX, lampY, lampZ]);
      set.build(tension);
      set.handIn(handIn);
      set.handPose([handX, handY, handAng, handSc]);
      set.beastIn(beastIn);
      set.beastPose([beastX, beastY, beastJaw, eatPhase]);
      set.tearOpen(tearOpen);
      set.tearAt(tearAt);
      set.beatJerk(beatJerk);
      set.lowPulse(lowPulse);
      set.midNote(midNote);
      set.highNote(highNote);
      set.rodSway(rodSway);
      set.march(march);
      set.restRight(rest);
      set.demonPose([demonX, demonY, demonScale, demonZ]);
      set.demonLimb([
        -0.18 + Math.sin(rodSway * 1.15) * 0.22 - midNote * 0.7 - beatJerk * 0.62,
        0.16 + Math.cos(rodSway * 0.95) * 0.22 + highNote * 0.66 + beatJerk * 0.58,
        clamp(bass * 0.45 + midNote * 0.55 + tension * 0.35, 0, 1),
        Math.sin(rodSway * 0.75) * 0.12 - beatJerk * 0.16,
      ]);
      set.riderPose([riderX, riderY, riderScale, riderZ]);
      set.riderLimb([0.18 + beatJerk * 0.55, -0.15 + midNote * 0.58, 0.12 + highNote * 0.68, march * 5.2]);
      set.manyPose([manyX, -0.04 + beatJerk * 0.08, 0.98 + tension * 0.28, manyZ]);
      set.manyAng(manyAng);
      set.manyBend(manyBend);
      set.dragonPose([0.18 + Math.sin(travel * 0.14) * 0.18, 0.38, 0.98, dragonZ]);
      set.dragPt(dragPt);
      set.portrait(portrait);

      solid();
      full();
    },
    dispose() { for (const p of passes) p.dispose(); },
  };
}
