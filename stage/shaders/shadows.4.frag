#version 300 es
precision highp float;
in vec2 uv; out vec4 color;

//: common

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
}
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
  
    vec4 pNear = projOf(clothP, .04); Hit hN = evalArmyRow((pNear.xy - vec2(0., -.42)) / 1.15, 2., march * 1.18, pNear.z * 1.15, pNear.w); if (min(hN.d, hN.rod) < .06) top = hN;
    vec4 pMid = projOf(clothP, .24); if (min(top.d, top.rod) > .010) { Hit hM = evalArmyRow((pMid.xy - vec2(0., -.08)) / .88, 1., march * .72, pMid.z * .88, pMid.w); if (min(hM.d, hM.rod) < .08) top = hM; }
    vec4 pFar = projOf(clothP, .88); Hit hF = evalArmyRow(pFar.xy - vec2(0., .16), 0., march * .45, pFar.z, pFar.w);
    float sf = max(px / max(hF.scale, .25) * 1.1, .002 + hF.blur * .09); backOcc = max(backOcc, smoothstep(sf, -sf, hF.d) * .45); if (min(top.d, top.rod) > .010 && hF.d < .14) top = hF;
  color = vec4(finishStage(p, clothP, pool, px, top, backOcc, lightCol), 1.);
}
