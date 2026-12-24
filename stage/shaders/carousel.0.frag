#version 300 es
precision highp float;
in vec2 uv; out vec4 color;

//: common

//: walk

uniform vec3 eye, aim, camUp;
uniform float fov;
uniform float wheelAngle, canopyAngle, poleLost, mirrorOn;
uniform float stareAll, bulbAlive, restMix;

// Per near horse (hExtra.w: 0 off, 1 real, 2 phantom-only-in-mirror)
uniform vec4 hPos[6];      // world xyz, yaw
uniform vec4 hAnim[6];     // gallopPhase, headThrow, jawOpen, headTurnToCam
uniform vec4 hMeta[6];     // pitchBand, played, riderAmt, pitchTilt
uniform vec4 hMut[6];      // stretch, extraLegs, twinHead, boneMix
uniform vec4 hExtra[6];    // scale, bank, who it is, 0 off / .5 to 1 lit / 2 only in the mirror
uniform vec4 hRider[6];    // riderBackYaw, riderHeadTwist, eyeLookX, eyeLookY

uniform vec4 bulbs[4];     // xyz, brightness
uniform float bulbBand[4];

// What the nearest part is made of, noted by the distance function as it goes:
// 0 paint, 1 mane, tail and saddle, 2 eye, 3 teeth, 5 bone, 6 brass and hooves, 7 cloth, 8 wet lips and gums, 9 skull, 9.6 its sockets
float made;
float smin(float a, float b, float k) {
  float h = clamp(.5 + .5 * (b - a) / k, 0., 1.);
  return mix(b, a, h) - k * h * (1. - h);
}
float smax(float a, float b, float k) { return -smin(-a, -b, k); }
float ellip(vec3 p, vec3 r) {
  return (length(p / r) - 1.) * min(r.x, min(r.y, r.z));
}
float coneSeg(vec3 p, vec3 a, vec3 b, float ra, float rb) {
  vec3 pa = p - a, ba = b - a;
  float h = clamp(dot(pa, ba) / max(dot(ba, ba), 1e-5), 0., 1.);
  return length(pa - ba * h) - mix(ra, rb, h);
}
mat2 rot2(float a) { float c = cos(a), s = sin(a); return mat2(c, -s, s, c); }

vec2 boxHit(vec3 ro, vec3 rd, vec3 lo, vec3 hi) {
  vec3 inv = 1. / (rd + vec3(1e-6) * sign(rd + 1e-9));
  vec3 t0 = (lo - ro) * inv;
  vec3 t1 = (hi - ro) * inv;
  vec3 tmin = min(t0, t1);
  vec3 tmax = max(t0, t1);
  return vec2(max(max(tmin.x, tmin.y), tmin.z), min(min(tmax.x, tmax.y), tmax.z));
}

// Sculpted horse head (distance only, for fast single-site raymarching!)
// Includes fleshy curled upper/lower lips pulled back over wet gums & taut cheek folds!
float horseHeadDist(vec3 p, float jawOpen, float twinSide) {
  float b = length(p - vec3(0., -.03, .12));
  if (b > .48) return b - .34;
  vec3 m = vec3(abs(p.x), p.y, p.z);
  float gape = clamp(jawOpen, 0., 1.);
  made = 0.;

  float skull = ellip(p - vec3(0., .018, -.01), vec3(.086, .105, .126));
  float jowl = ellip(m - vec3(.058, -.044, .006), vec3(.058, .086, .096));
  float d = smin(skull, jowl, .030);
  d = smax(d, abs(p.x) - (.100 - max(0., p.z) * .16), .035);

  d = smin(d, coneSeg(p, vec3(0., .024, .065), vec3(0., -.066, .208), .075, .055), .026);
  d = smin(d, coneSeg(p, vec3(0., -.066, .208), vec3(0., -.128, .318), .055, .045), .020);

  // Flared snarling nostrils
  d = smin(d, ellip(m - vec3(.034, -.096 + gape * .014, .295), vec3(.027, .024, .034)), .014);
  d = max(d, -(length(m - vec3(.039, -.100 + gape * .012, .323)) - .015));

  // Brow, eye sockets, cheekbone crest
  d = smin(d, coneSeg(m, vec3(.018, .086, .058), vec3(.094, .046, .010), .028, .023), .015);
  vec3 eyeC = vec3(.076, .016, .054);
  d = max(d, -(length(m - eyeC) - .036));
  d = smin(d, coneSeg(m, vec3(.080, -.016, .018), vec3(.052, -.074, .178), .019, .011), .013);

  // Pointed fairground ears
  float earBack = mix(.10, .01, stareAll);
  float ear = coneSeg(m, vec3(.048, .082, -.042), vec3(.074 + twinSide * .012, .232, -.044 - earBack), .035, .006);
  ear = max(ear, -(ellip(m - vec3(.064, .152, -.026 - earBack * .4), vec3(.014, .058, .020))));
  d = min(d, ear);

  // Hinged lower jaw
  vec3 jp = p - vec3(0., -.062, -.028);
  jp.yz = rot2(.10 + gape * .38) * jp.yz;
  jp += vec3(0., -.062, -.028);
  float jaw = min(
    coneSeg(jp, vec3(0., -.074, .012), vec3(0., -.142, .286), .050, .036),
    ellip(jp - vec3(0., -.150, .292), vec3(.040, .026, .036))
  );
  // Hollow snarling oral cavity
  float mouth = -ellip(p - vec3(0., -.128 - gape * .028, .212), vec3(.050, .034 + gape * .040, .132));
  if (mouth > d - .006) made = 8.;
  d = max(d, mouth);
  if (jaw < d) made = 0.;
  d = smin(d, jaw, .014);

  // Fleshy curled upper lip rolled UP off the gums + taut snarling nasolabial wrinkle folds!
  float lipLift = .012 + gape * .020;
  float uLipArc = min(
    coneSeg(m, vec3(0., -.118 + lipLift, .326), vec3(.040, -.106 + lipLift * .8, .265), .017, .015),
    coneSeg(m, vec3(.040, -.106 + lipLift * .8, .265), vec3(.056, -.096 + lipLift * .3, .178), .015, .013)
  );
  float snarlFold = coneSeg(m, vec3(.044, -.088 + lipLift * .7, .248), vec3(.062, -.058, .155), .013, .009);
  if (uLipArc < d + .003) made = 8.;
  d = smin(d, min(uLipArc, snarlFold), .011);

  // Fleshy curled lower lip rolled DOWN below lower incisors + taut cheek commissure connecting upper/lower lips!
  vec3 jm = vec3(abs(jp.x), jp.y, jp.z);
  float lLipArc = coneSeg(jm, vec3(0., -.144, .312), vec3(.036, -.136, .258), .016, .014);
  float commissure = coneSeg(m, vec3(.052, -.102 + lipLift * .2, .182), vec3(.046, -.138 - gape * .055, .174), .016, .014);
  if (min(lLipArc, commissure) < d + .003) made = 8.;
  d = smin(d, min(lLipArc, commissure), .012);

  // Forelock curl
  float lock = coneSeg(p, vec3(0., .112, -.005), vec3(.016 * sin(p.y * 16.), .026, .106), .031, .009);
  if (lock < d) { d = lock; made = 1.; }

  // Bridle straps & brass cheek rosette
  float tack = min(
    min(coneSeg(m, vec3(.078, -.032, .032), vec3(.054, -.084, .210), .0085, .0072),
        coneSeg(m, vec3(.052, -.084, .210), vec3(0., -.055, .224), .0075, .0075)),
    length(m - vec3(.081, -.028, .036)) - .021
  );
  if (tack < d) { d = tack; made = 6.; }

  // Glass eyeball tucked under heavy brow
  float ball = length(m - (eyeC + vec3(.002, -.002, .004))) - .0255;
  if (ball < d) { d = ball; made = 2.; }

  // Rounded wet gums + scalloped bared ivory incisors + curved upper/lower canine fangs
  float uGum = coneSeg(m, vec3(0., -.126 + gape * .006, .286), vec3(.036, -.124 + gape * .004, .248), .013, .011);
  float lGum = coneSeg(jm, vec3(0., -.136, .278), vec3(.031, -.134, .242), .012, .010);
  vec3 upT = p - vec3(0., -.140, .274);
  float rU = abs(fract(atan(upT.x, max(upT.z, .001)) * 5.2 + .5) - .5);
  float uRow = max(max(abs(length(upT.xz) - .036) - .011, abs(upT.y + rU * .014) - .027), upT.z < -.005 ? .1 : -1.);
  vec3 loT = jp - vec3(0., -.126, .268);
  float rL = abs(fract(atan(loT.x, max(loT.z, .001)) * 5.2 + .5) - .5);
  float lRow = max(max(abs(length(loT.xz) - .032) - .010, abs(loT.y - rL * .013) - .025), loT.z < -.005 ? .1 : -1.);
  float uFang = coneSeg(m, vec3(.032, -.126, .242), vec3(.034, -.166, .250), .010, .002);
  float lFang = coneSeg(jm, vec3(.027, -.140, .240), vec3(.029, -.104, .248), .0085, .002);

  float gums = min(uGum, lGum), teeth = min(min(uRow, lRow), min(uFang, lFang));
  if (gums < d) { d = gums; made = 8.; }
  if (teeth < d) { d = teeth; made = 3.; }
  return d;
}

float horseLegDist(vec3 p, vec3 hip, float phase, float isHind, float side) {
  float sw = sin(phase);
  float lift = cos(phase);
  vec3 knee, fetlock, hoof;
  if (isHind < .5) {
    float a1 = .36 + .54 * sw;
    knee = hip + vec3(side * .02, -.23 * cos(a1), .24 * sin(a1) + .06);
    float a2 = a1 - (.65 + .55 * max(0., lift));
    fetlock = knee + vec3(0., -.24 * cos(a2), .22 * sin(a2));
    hoof = fetlock + vec3(0., -.065, .065 + .03 * sw);
  } else {
    float a1 = -.42 + .46 * sw;
    knee = hip + vec3(side * .02, -.21 * cos(a1), -.22 + .18 * sin(a1));
    float a2 = a1 + (.62 + .35 * max(0., -lift));
    fetlock = knee + vec3(0., -.26 * cos(a2), -.18 * sin(a2));
    hoof = fetlock + vec3(0., -.065, .025 + .04 * sw);
  }
  float d = coneSeg(p, hip, knee, isHind > .5 ? .086 : .074, .038);
  d = smin(d, coneSeg(p, knee, fetlock, .036, .025), .016);
  d = smin(d, length(p - knee) - .036, .014);
  if (length(p - hoof - vec3(0., -.018, .012)) < .058) made = 6.;
  vec3 toe = hoof + vec3(0., -.018, .012);
  float shoe = max(coneSeg(p, mix(fetlock, hoof, .45), toe, .027, .047), dot(p - toe, normalize(toe - fetlock)) - .012);
  return min(smin(d, coneSeg(p, fetlock, hoof, .026, .034), .012), shoe);
}

// Local-space horse + rider distance ONLY (called from EXACTLY ONE call site in main()!)
float headPitch(float toss) { return .22 - toss * (toss < 0. ? .06 : .42); }
float horseDist(vec3 p, vec4 anim, vec4 mut, vec4 riderCfg, float riderAmt, float hId) {
  float is = 0.;
  float gallop = anim.x, hThrow = anim.y, jawOpen = anim.z, hTurn = anim.w;
  float stretch = mut.x, extraLegs = mut.y, twinHead = mut.z, boneMix = mut.w;
  float sLen = 1. + stretch * .65;
  vec3 bp = vec3(p.x, p.y, p.z / sLen);

  float body = smin(
    smin(ellip(bp - vec3(0., .04, .25), vec3(.175, .215, .255)),
         ellip(bp - vec3(0., .08, -.03), vec3(.148, .178, .255)), .11),
    ellip(bp - vec3(0., .125, -.33), vec3(.182, .202, .245)), .11
  ) * min(1., sLen);
  body = smax(body, -(ellip(bp - vec3(0., .32, -.02), vec3(.22, .11, .21))), .05);

  if (boneMix > .15) {
    float ribZ = sin((bp.z + .04) * 34.) * .014 * boneMix;
    float sideMask = smoothstep(.07, .15, abs(bp.x)) * smoothstep(.24, -.18, abs(bp.z - .02)) * smoothstep(.20, -.04, abs(bp.y - .06));
    body -= ribZ * sideMask;
  }

  vec3 np = p - vec3(0., .14, .28 * sLen);
  np.yz = rot2(-hThrow * .32 + sin(gallop) * .06) * np.yz;
  float neck = smin(
    smin(coneSeg(np, vec3(0., -.03, -.01), vec3(0., .25, .14), .155, .122),
         coneSeg(np, vec3(0., .25, .14), vec3(0., .47, .13), .122, .086), .07),
    coneSeg(np, vec3(0., .06, -.09), vec3(0., .46, .03), .088, .062), .06
  );
  body = smin(body, smax(neck, (abs(np.x) - .108) * .85, .07), .085);

  if (np.y > -.02 && np.y < .56 && abs(np.x) < .16 && np.z < .14 && np.z > -.36) {
    float sideX = abs(np.x);
    float ridge = coneSeg(vec3(sideX * 1.4, np.y, np.z), vec3(.012, .48, .02), vec3(.025, .07, -.18), .058, .074);
    float locks = (ridge - .024 * sin(np.y * 19. - np.z * 14. + sideX * 6.) * smoothstep(.14, .02, sideX)) * .78;
    locks = max(locks, np.z - (.075 - np.y * .06));
    if (locks < body) is = 1.;
    body = smin(body, locks, .020);
  }

  if (abs(bp.x) < .24 && bp.y > .04 && bp.y < .42 && abs(bp.z + .02) < .30) {
    float blanket = max(ellip(bp - vec3(0., .16, -.02), vec3(.178, .148, .218)), -bp.y + .065);
    float sad = min(blanket, min(ellip(bp - vec3(0., .28, .125), vec3(.095, .054, .032)), ellip(bp - vec3(0., .29, -.165), vec3(.104, .060, .030))));
    if (sad < body) is = 1.;
    body = smin(body, sad, .022);
    float strap = coneSeg(vec3(abs(p.x), p.y, p.z), vec3(0., .06, .47 * sLen), vec3(.145, .14, .18 * sLen), .015, .014);
    if (strap < body) { body = strap; is = 6.; }
  }

  float d = body;

  // Single call site for horseHeadDist (loop starts at ZERO!)
  for (int hi = ZERO; hi < 2; hi++) {
    if (hi == 1 && twinHead <= .08) break;
    vec3 hp;
    float jawH = jawOpen, twinSide = 0.;
    if (hi == 0) {
      vec3 hPivot = np - vec3(0., .45, .165);
      if (length(hPivot) >= .52) { d = min(d, length(hPivot) - .47); continue; }
      hp = hPivot;
      hp.xz = rot2(-hTurn) * hp.xz;
      hp.yz = rot2(headPitch(hThrow)) * hp.yz;
    } else {
      vec3 forkTip = vec3(.28 * twinHead, .38, .09);
      vec3 tp = np - forkTip;
      if (length(tp) >= .52 && length(np - vec3(.07, .12, .03)) >= .38) { d = min(d, length(tp) - .47); continue; }
      d = smin(d, coneSeg(np, vec3(.07, .12, .03), forkTip, .088, .064), .048);
      tp.xz = rot2(-(hTurn * .65 + .68 * twinHead)) * tp.xz;
      tp.yz = rot2(.26 + sin(gallop * 1.3) * .18) * tp.yz;
      hp = tp;
      jawH = clamp(jawOpen + .28 * (.5 + .5 * sin(time * 3.1 + hId)), 0., 1.);
      twinSide = 1.;
    }
    float hd = horseHeadDist(hp, jawH, twinSide);
    if (hd < d) { d = hd; is = made; }
  }

  vec3 tp = bp - vec3(0., .16, -.52);
  if (tp.z < .15 && tp.z > -.55 && abs(tp.x) < .24) {
    float whip = sin(gallop * 1.2 + tp.z * 6.) * .035;
    float tail = smin(coneSeg(tp, vec3(0., .04, .05), vec3(whip * .5, -.08, -.22), .068, .054),
                      coneSeg(tp, vec3(whip * .5, -.08, -.22), vec3(whip, -.34, -.32), .054, .016), .045);
    if (tail < d - .012) is = 1.;
    d = smin(d, tail - sin(tp.x * 46. + tp.y * 12.) * .009, .038);
  }

  // Single call site for horseLegDist (loop starts at ZERO!)
  if (p.y < .16) {
    float legs = 9., hoofed = 0.;
    for (int li = ZERO; li < 6; li++) {
      if (li >= 4 && extraLegs <= .08) break;
      vec3 hip;
      float ph = gallop, isH = 0.;
      float sd = li % 2 == 0 ? -1. : 1.;
      if (li == 0) hip = vec3(-.105, -.04, .27 * sLen);
      else if (li == 1) { hip = vec3(.105, -.04, .27 * sLen); ph += .55; }
      else if (li == 2) { hip = vec3(-.115, .01, -.31 * sLen); ph += 2.8; isH = 1.; }
      else if (li == 3) { hip = vec3(.115, .01, -.31 * sLen); ph += 3.4; isH = 1.; }
      else if (li == 4) { hip = vec3(-.105 * extraLegs, -.02, -.02); ph += 1.45; isH = 1.; }
      else { hip = vec3(.105 * extraLegs, -.02, -.02); ph += 2.05; isH = 1.; }
      made = 0.;
      float leg = horseLegDist(p, hip, ph, isH, sd);
      if (leg < legs) { legs = leg; hoofed = made; }
    }
    if (legs < d) is = hoofed;
    d = smin(d, legs, .068);
  }

  // The rider: a cowl sunk between wide shoulders, and in it a skull. Turning round lifts it out on a neck of bone.
  vec3 seat = abs(p - vec3(0., .80, -.06)) - vec3(.40, .64, .40);
  float off = max(seat.x, max(seat.y, seat.z));
  if (riderAmt > .15 && off >= 0.) d = min(d, off + .06);
  if (riderAmt > .15 && off < 0.) {
    vec3 rp = p - vec3(0., .24, -.08);
    rp.xz = rot2(-riderCfg.x) * rp.xz;
    float shrink = mix(1.9, .92, smoothstep(.15, .85, riderAmt));
    vec3 q = rp * shrink, qm = vec3(abs(q.x), q.y, q.z);
    float around = atan(q.x, q.z), twist = riderCfg.y, out_ = smoothstep(1., 2.8, abs(twist));
    float cloth = smin(coneSeg(q, vec3(0., .02, -.03), vec3(0., .48, .02), .178, .118), coneSeg(qm, vec3(.02, .52, .0), vec3(.165, .45, -.01), .084, .052), .05);
    cloth += (sin(around * 11. + q.y * 4.) * .018 + sin(around * 17. - q.y * 7.) * .009) * smoothstep(.56, .02, q.y);
    vec3 h = q - vec3(0., .66 + out_ * .13, .02);
    float spine = coneSeg(q, vec3(0., .5, .0), vec3(0., .62 + out_ * .13, .02), .030, .026) - .006 * sin(q.y * 150.);
    h.xz = rot2(-twist) * h.xz;
    h.xy = rot2((.05 + .34 * out_) * sign(twist + .001)) * h.xy;
    vec3 hm = vec3(abs(h.x), h.y, h.z);
    float cowl = smin(coneSeg(h, vec3(0., -.02, -.012), vec3(0., .10, -.05), .128, .086), coneSeg(h, vec3(0., .04, -.07), vec3(0., -.16, -.15), .085, .030), .05);
    cowl = max(cowl, -ellip(h - vec3(0., -.03, .105), vec3(.090, .160, .100)));
    cloth = smin(cloth, cowl, .05 * (1. - out_) + .004);
    // A skull: a round brow, cheekbones standing off hollow cheeks, two rows of long teeth, and a jaw that opens as it looks at you.
    float drop = stareAll * .030;
    float bone = ellip(h - vec3(0., .034, .010), vec3(.080, .080, .090));
    bone = smin(bone, coneSeg(h, vec3(0., -.012, .058), vec3(0., -.046, .070), .036, .031), .020);
    bone = smin(bone, coneSeg(hm, vec3(.062, -.004, .040), vec3(.026, -.026, .092), .015, .012), .010);
    bone = smin(bone, coneSeg(hm, vec3(.030, .036, .092), vec3(.066, .030, .066), .012, .012), .010);
    float chin = smin(coneSeg(hm, vec3(.062, -.030, .010), vec3(.044, -.086 - drop, .036), .013, .013), coneSeg(hm, vec3(.044, -.086 - drop, .036), vec3(0., -.108 - drop, .082), .013, .016), .012);
    bone = min(bone, chin);
    float hollow = -min(length((hm - vec3(.032, .010, .100)) * vec3(.94, 1., .62)) - .0275, coneSeg(hm, vec3(.004, -.012, .110), vec3(.009, -.030, .110), .006, .009));
    float kind = hollow > bone - .0015 ? 9.6 : 9.;
    bone = max(bone, hollow);
    float arc = length(vec2(h.x, h.z - .048)), tooth = abs(fract(atan(h.x, h.z - .048) * 4.6) - .5);
    float teeth = max(abs(arc - .044) - .007 + tooth * tooth * .022, min(abs(h.y + .064) - .017, abs(h.y + .090 + drop) - .014));
    teeth = max(teeth, .046 - h.z);
    if (teeth < bone) { bone = teeth; kind = 9.; }
    bone = min(bone, max(spine, -q.y + .5));
    float spark = length(hm - vec3(.031, .010, .072)) - .0062;
    float who = 7.;
    if (bone < cloth) { cloth = bone; who = kind; }
    if (spark < cloth) { cloth = spark; who = 2.; }
    if (cloth / shrink < d) { d = cloth / shrink; is = who; }
  }
  made = is;
  return d;
}

vec3 toHorseLocal(vec3 p, vec4 pos, float tilt, float bank, float sc) {
  vec3 q = p - pos.xyz;
  q.xz = rot2(-pos.w) * q.xz;
  q.yz = rot2(-tilt) * q.yz;
  q.xy = rot2(-bank) * q.xy;
  return q / max(sc, .01);
}
vec3 dirToHorseLocal(vec3 v, float yaw, float tilt, float bank, float sc) {
  vec3 q = v;
  q.xz = rot2(-yaw) * q.xz;
  q.yz = rot2(-tilt) * q.yz;
  q.xy = rot2(-bank) * q.xy;
  return q / max(sc, .01);
}

// The painted canopy: the roof by how far out it is, and below it on the same sheet the skirt by its height.
uniform sampler2D canopy;
vec3 shadeCanopy(vec3 p, float r, float isValance, float tHit) {
  float v = isValance > .5 ? (p.y - 1.38) / .5 * .19 : .21 + r / 3.3 * .79;
  return textureLod(canopy, vec2((atan(p.z, p.x) - canopyAngle) / 6.2831853, v), 0.).rgb * exp(-max(0., tHit - 2.0) * .13);
}

uniform sampler2D tentSharp, tentSoft, tentLight; uniform vec3 shadows; // z: how loose everything is
// The light it throws back on the ride.
vec3 bounce(vec3 n) { return textureLod(tentLight, vec2(atan(n.z, n.x) / 6.2831853 + .5, max(n.y, 0.)), 0.).rgb * (.62 + .38 * n.y); }
// The painted tent, seen from ro. sharp 1 is the cloth itself, 0 the soft picture of it.
const float TENT = 6.2;
vec3 tent(vec3 ro, vec3 rd, float sharp) {
  float b = dot(ro, rd) + .82 * rd.y, c = dot(ro, ro) + 1.64 * ro.y + .6724 - TENT * TENT, t = -b + sqrt(max(0., b * b - c));
  vec3 p = ro + rd * t; p.y += .82;
  vec2 at = vec2(atan(p.z, p.x) / 6.2831853 + .5, asin(clamp(p.y / TENT, 0., 1.)) / 1.5707963);
  return mix(textureLod(tentSoft, at, 0.).rgb, textureLod(tentSharp, at, 0.).rgb, sharp);
}

bool hitCanopyGeom(vec3 ro, vec3 rd, float maxT, out float tOut, out vec3 pOut, out float rOut, out float valOut) {
  tOut = maxT; pOut = vec3(0.); rOut = 0.; valOut = 0.;
  bool hit = false;
  float yApex = 3.011, slope = .3745;
  float oy = yApex - ro.y, dy = -rd.y;
  float A = dot(rd.xz, rd.xz) - (dy * dy) / (slope * slope);
  float B = 2. * (dot(ro.xz, rd.xz) - (oy * dy) / (slope * slope));
  float C = dot(ro.xz, ro.xz) - (oy * oy) / (slope * slope);
  if (abs(A) > 1e-6) {
    float disc = B * B - 4. * A * C;
    if (disc >= 0.) {
      float sq = sqrt(disc);
      float t0 = (-B - sq) / (2. * A), t1 = (-B + sq) / (2. * A);
      vec3 p0 = ro + rd * t0; float r0 = length(p0.xz);
      if (t0 > .15 && t0 < tOut && r0 >= .35 && r0 <= 3.22 && p0.y <= 2.90 && p0.y >= 1.78) {
        tOut = t0; pOut = p0; rOut = r0; valOut = 0.; hit = true;
      } else {
        vec3 p1 = ro + rd * t1; float r1 = length(p1.xz);
        if (t1 > .15 && t1 < tOut && r1 >= .35 && r1 <= 3.22 && p1.y <= 2.90 && p1.y >= 1.78) {
          tOut = t1; pOut = p1; rOut = r1; valOut = 0.; hit = true;
        }
      }
    }
  }
  float vr = 3.18, ca = dot(rd.xz, rd.xz);
  if (ca > 1e-6) {
    float cb = dot(ro.xz, rd.xz), cc = dot(ro.xz, ro.xz) - vr * vr;
    float disc = cb * cb - ca * cc;
    if (disc >= 0.) {
      float sq = sqrt(disc);
      float t0 = (-cb - sq) / ca, t1 = (-cb + sq) / ca;
      vec3 p0 = ro + rd * t0;
      float sc0 = 1.42 + .14 * abs(sin(fract((atan(p0.z, p0.x) - canopyAngle) / 6.2831853) * 16. * 3.14159265));
      if (t0 > .15 && t0 < tOut && p0.y >= sc0 && p0.y <= 1.86) {
        tOut = t0; pOut = p0; rOut = vr; valOut = 1.; hit = true;
      } else {
        vec3 p1 = ro + rd * t1;
        float sc1 = 1.42 + .14 * abs(sin(fract((atan(p1.z, p1.x) - canopyAngle) / 6.2831853) * 16. * 3.14159265));
        if (t1 > .15 && t1 < tOut && p1.y >= sc1 && p1.y <= 1.86) {
          tOut = t1; pOut = p1; rOut = vr; valOut = 1.; hit = true;
        }
      }
    }
  }
  return hit;
}

bool hitMirrorDrum(vec3 ro, vec3 rd, float maxT, out float tOut, out vec3 hp, out vec3 nOut, out float frameMask, out float tarnishOut) {
  tOut = maxT; hp = vec3(0.); nOut = vec3(0., 0., 1.); frameMask = 0.; tarnishOut = 0.;
  if (mirrorOn < .5) return false;
  float mr = 1.24, a = dot(rd.xz, rd.xz);
  if (a < 1e-6) return false;
  float b = dot(ro.xz, rd.xz), c = dot(ro.xz, ro.xz) - mr * mr;
  float disc = b * b - a * c;
  if (disc < 0.) return false;
  float t = (-b - sqrt(disc)) / a;
  if (t <= .12 || t >= maxT) return false;
  vec3 p = ro + rd * t;
  if (p.y < -.82 || p.y > 1.78) return false;
  float ang = atan(p.z, p.x) - wheelAngle;
  float pFrac = fract(ang / 6.2831853 * 10.);
  float pilaster = smoothstep(.075, .025, min(pFrac, 1. - pFrac));
  float rail = smoothstep(.12, .04, min(p.y + .82, 1.78 - p.y));
  float crack = smoothstep(.026, .003, abs(noise(vec2(ang * 8., p.y * 5.)) - .5));
  float tarn = smoothstep(.46, .88, noise(vec2(ang * 6. + 1.4, p.y * 3.8)));
  float edgeTarn = smoothstep(.14, .04, min(pFrac, 1. - pFrac)) * .45;
  tOut = t; hp = p;
  vec2 rad = normalize(p.xz);
  float rip = (noise(vec2(ang * 14., p.y * 9.)) - .5) * .025;
  nOut = normalize(vec3(rad.x + rip * -rad.y, rip * .4, rad.y + rip * rad.x));
  frameMask = max(pilaster, rail);
  tarnishOut = clamp(tarn * .42 + edgeTarn + crack * .48, 0., 1.);
  return true;
}

void main() {
  vec2 sp = (pixel() * 2. - size) / min(size.x, size.y);
  vec3 fwd = normalize(aim - eye);
  vec3 right = normalize(cross(fwd, camUp));
  vec3 up = cross(right, fwd);
  vec3 rd = normalize(right * sp.x + up * sp.y + fwd * fov);
  vec3 ro = eye;

  vec3 totalCol = vec3(0.);
  vec3 throughput = vec3(1.);
  bool inMirror = false;

  float mirT = 22.;
  vec3 mirHP = vec3(0.), mirN = vec3(0., 0., 1.);
  float mirFrame = 0., mirTarn = 0.;
  bool hitMir = scout < .5 && hitMirrorDrum(ro, rd, 22., mirT, mirHP, mirN, mirFrame, mirTarn);

  // SINGLE ZERO-based state-machine loop calling horseDist from LITERALLY ONE CALL SITE!
  // phase 0: raymarch horses m=0..5 (0..2 direct, 3..5 inside mirror reflection if hitMir && miss)
  // phase 1: compute 4 tetrahedron corner(i) normal samples + 1 AO sample for best hit!
  float bestT = hitMir ? mirT : 22.;
  int bestIdx = -1;
  vec3 bestLP = vec3(0.), bestWP = vec3(0.);
  vec4 bestPos = vec4(0.), bestAnim = vec4(0.), bestMeta = vec4(0.), bestMut = vec4(0.), bestExtra = vec4(1., 0., 0., 0.), bestRider = vec4(0.);
  float bestMat = 0.;

  int phase = 0;       // 0 = march, 1 = normal+AO, 2 = done
  int m = -1;          // current horse slot, the second round is the reflection
  int sLeft = 0;       // remaining march steps for current horse
  int ni = 0;          // 0..4 normal/AO sample index
  float tCur = 0., tExit = 0., rdLen = 1., curSc = 1.;
  vec3 lro = vec3(0.), lrd = vec3(0., 0., 1.);
  vec4 cAnim = vec4(0.), cMut = vec4(0.), cRider = vec4(0.);
  float cRAmt = 0., cId = 0.;
  vec3 ln = vec3(0.);
  float ao = 1.;
  float nReach = .003;
  // One ray for a group of pixels finds out how far each of the three nearest horses, and any of the others, lets it go.
  float wide = beam(2. / min(size.x, size.y) / fov) * 1.35;
  vec4 safe = scout > .5 ? vec4(60.) : ahead();
  bool first = false;

  for (int iter = ZERO; iter < 260; iter++) {
    if (phase == 0) {
      while (sLeft <= 0) {
        m++;
        if (m == 6) {
          if (hitMir && bestIdx < 0) {
            float ndv = max(0., dot(mirN, -rd));
            vec3 frameCol = hue(.48) * (.03 + .22 * pow(1. - ndv, 2.6));
            vec3 glassTint = mix(hue(.76), vec3(.86, .92, .98), .45);
            float reflPow = mix(.98, .22, mirTarn) * (1. - mirFrame);
            totalCol += frameCol * mirFrame + mix(hue(.08), hue(.88), mirTarn) * .022 * mirTarn * (1. - mirFrame);
            if (mirFrame > .85) { bestIdx = -99; phase = 2; break; }
            throughput = glassTint * reflPow * exp(-max(0., mirT - 2.2) * .12);
            ro = mirHP + mirN * .015;
            rd = normalize(reflect(rd, mirN));
            inMirror = true;
            bestT = 22.;
            bestIdx = -1;
          } else {
            m = 12;
          }
        }
        if (m >= 12) {
          if (bestIdx >= 0) {
            phase = 1;
            ni = 0;
            cAnim = bestAnim; cMut = bestMut; cRider = bestRider; cRAmt = bestMeta.z; cId = bestExtra.z;
            nReach = .0024 * bestT / max(bestExtra.x, .1) + .0008;
          } else {
            phase = 2;
          }
          break;
        }
        int i = m < 6 ? m : m - 6;
        vec4 extra = hExtra[i];
        if (extra.w < .5 || (!inMirror && extra.w > 1.5)) continue;
        vec4 pos = hPos[i], meta = hMeta[i], mut = hMut[i];
        float sLen = 1. + mut.x * .65;
        curSc = extra.x;
        lro = toHorseLocal(ro, pos, meta.w, extra.y, curSc);
        vec3 rawRd = dirToHorseLocal(rd, pos.w, meta.w, extra.y, curSc);
        rdLen = length(rawRd);
        lrd = rawRd / rdLen;
        float more = wide * 4.5 / curSc;
        vec2 box = boxHit(lro, lrd, vec3(-.46, -.70, -1.06 * sLen) - more, vec3(.46 + mut.z * .28, meta.z > .15 ? 1.46 : .98, 1.06 * sLen) + more);
        if (box.y < max(box.x, .14)) continue;
        tCur = max(box.x, .14) / rdLen;
        tExit = min(box.y / rdLen, bestT);
        first = false;
        if (scout < .5 && !inMirror && safe[min(m, 3)] > tCur) { tCur = safe[min(m, 3)]; first = true; }
        if (tCur >= tExit) continue;
        cAnim = hAnim[i]; cMut = mut; cRider = hRider[i]; cRAmt = meta.z; cId = extra.z;
        sLeft = 44;
        break;
      }
    }
    if (phase == 2) break;

    vec3 evalP = phase == 0 ? (lro + lrd * (tCur * rdLen)) : (ni < 4 ? bestLP + corner(ni) * nReach : bestLP + ln * .08);
    // SINGLE CALL SITE for horseDist in the entire shader!
    float d = horseDist(evalP, cAnim, cMut, cRider, cRAmt, cId);

    if (phase == 0) {
      float dw = d * curSc;
      if (scout > .5) {
        tCur += max(dw, 0.) * .88;
        sLeft--;
        if (dw < wide * tCur + .001 || (sLeft <= 0 && tCur < tExit)) { safe[min(m, 3)] = min(safe[min(m, 3)], tCur - max(dw, 0.) * .88 - .004); sLeft = 0; }
        else if (tCur > tExit) sLeft = 0;
      } else if (first && dw < 0.) {
        tCur = .14; first = false; // set down inside something: walk all the way after all
      } else if (dw < .0022 * tCur + .0007) {
        int i = m < 6 ? m : m - 6;
        bestT = tCur; bestIdx = i; bestMat = made; bestLP = evalP; bestWP = ro + rd * tCur;
        bestPos = hPos[i]; bestAnim = hAnim[i]; bestMeta = hMeta[i]; bestMut = hMut[i]; bestExtra = hExtra[i]; bestRider = hRider[i];
        sLeft = 0;
      } else {
        tCur += dw * .88;
        first = false;
        sLeft--;
        if (tCur > tExit) sLeft = 0;
      }
    } else {
      if (ni < 3) ln += corner(ni) * d;
      else if (ni == 3) ln = normalize(ln + corner(ni) * d + 1e-6);
      else ao = .10 + .90 * clamp(d / .08, 0., 1.);
      ni++;
      if (ni >= 5) break;
    }
  }

  if (scout > .5) { color = safe; return; }

  vec3 canPos = vec3(0.);
  float canT = bestT, canR = 0., canVal = 0.;
  bool hitCan = (bestIdx != -99) && hitCanopyGeom(ro, rd, bestT, canT, canPos, canR, canVal);

  bool hitPole = false;
  float poleLit = 1.;
  vec3 poleWP = vec3(0.), poleN = vec3(0., 1., 0.);
  if (bestIdx != -99 && poleLost < .98) {
    float poleLim = hitCan ? canT : bestT;
    for (int i = ZERO; i < 6; i++) {
      if (hExtra[i].w < .5 || hExtra[i].w > 1.5) continue;
      float pr = .034 * hExtra[i].x;
      vec2 oc = ro.xz - hPos[i].xz;
      float a = dot(rd.xz, rd.xz);
      if (a < 1e-6) continue;
      float b = dot(oc, rd.xz), c = dot(oc, oc) - pr * pr;
      float disc = b * b - a * c;
      if (disc < 0.) continue;
      float tP = (-b - sqrt(disc)) / a;
      if (tP > .08 && tP < poleLim) {
        vec3 wp = ro + rd * tP;
        if (wp.y > -.85 + poleLost * 3.2 && wp.y < 2.25) {
          poleLim = tP; bestT = tP; hitPole = true; poleLit = hExtra[i].w * 2. - 1.; hitCan = false; poleWP = wp;
          vec2 rad = normalize(wp.xz - hPos[i].xz);
          float spiral = cos(atan(rad.x, rad.y) * 2. + wp.y * 15.);
          vec2 tang = vec2(-rad.y, rad.x);
          poleN = normalize(vec3(rad.x + tang.x * spiral * .28, spiral * .32, rad.y + tang.y * spiral * .28));
        }
      }
    }
  }

  vec3 passCol = vec3(0.), askFrom = ro, askTo = rd, askGain = vec3(0.); float askBulbs = 1.;
  if (bestIdx == -99) {
    passCol = vec3(0.);
  } else if (hitCan) {
    passCol = shadeCanopy(canPos, canR, canVal, canT);
  } else if (hitPole) {
    vec3 v = -rd;
    float flute = .50 + .50 * sin(atan(poleN.x, poleN.z) * 2. + poleWP.y * 15.);
    vec3 baseCol = mix(hue(.46), vec3(.95, .90, .78), .44) * (.26 + .48 * flute);
    float fres = pow(1. - max(0., dot(poleN, v)), 3.2);
    for (int b = ZERO; b < 4; b++) {
      vec3 lv = bulbs[b].xyz - poleWP;
      float ld = length(lv);
      vec3 lDir = lv / max(ld, .001);
      float att = bulbs[b].w / (.48 + ld * ld * .38);
      passCol += hue(bulbBand[b]) * (baseCol * max(0., dot(poleN, lDir)) * .52 + mix(vec3(1.), baseCol, .45) * pow(max(0., dot(poleN, normalize(lDir + v))), 84.) * 1.25 * flute + fres * .12) * att;
    }
    passCol *= exp(-max(0., bestT - 2.3) * .16) * mix(.35, 1., poleLit);
  } else if (bestIdx >= 0) {
    float along = bestLP.z / (1. + bestMut.x * .65);
    if (bestMat < .5 && bestMut.w > .15 && sin((along + .04) * 34.) * smoothstep(.07, .15, abs(bestLP.x)) * smoothstep(.24, -.18, abs(along - .02)) * smoothstep(.20, -.04, abs(bestLP.y - .06)) * bestMut.w > .42) bestMat = 5.;
    vec3 wn = ln;
    wn.xy = rot2(bestExtra.y) * wn.xy;
    wn.yz = rot2(bestMeta.w) * wn.yz;
    wn.xz = rot2(bestPos.w) * wn.xz;
    wn = normalize(wn);
    vec3 grain = bestLP * 21. + bestExtra.z * 3.7;
    float worn = noise(grain.xy + grain.z * .7), dent = noise(grain.zy * 1.3 - grain.x);
    if (bestMat < 1.5) wn = normalize(wn + (vec3(worn, dent, noise(grain.xz * 1.7 + 9.)) - .5) * .34);
    worn = smoothstep(.34, .72, worn * .6 + noise(grain.yz * .31) * .5);
    vec3 v = -rd;
    float ndv = max(0., dot(wn, v));
    float fres = pow(1. - ndv, 3.6);

    float band = bestMeta.x, played = bestMeta.y, boneMix = bestMut.w;
    bool isPhantom = inMirror && bestExtra.w > 1.5;

    float hId = bestExtra.z;
    float crackA = noise(bestLP.xy * 62. + bestLP.z * 54. + hId * 3.1);
    float crazing = smoothstep(.036, .003, abs(noise(bestLP.yz * 96. + bestLP.x * 52. + hId * 5.7) - .5));
    float chipField = noise(bestLP.xy * 34. + bestLP.z * 28. + hId * 7.3) * .65 + noise(bestLP.yz * 68. + bestLP.x * 52.) * .35 + smoothstep(.28, .54, bestLP.y) * smoothstep(.30, .66, bestLP.z) * .11 + boneMix * .06;
    float flake = clamp(max(smoothstep(.74, .79, chipField), smoothstep(.06, .16, abs(bestLP.x)) * smoothstep(.32, .06, abs(bestLP.z)) * smoothstep(.18, -.06, abs(bestLP.y - .06)) * smoothstep(.42, .88, sin(bestLP.z * 38.)) * smoothstep(.32, .80, boneMix)), 0., 1.);
    float chipRim = smoothstep(.70, .74, chipField) * smoothstep(.80, .75, chipField);

    vec3 baseCol = hue(band) * .36;
    float rough = 76., metal = 0., eyeGlint = 0., coatGain = 1.25;

    if (bestMat < .5) {
      vec3 paintCol = hue(band) * (.38 + .14 * sin(bestLP.z * 38. + crackA * 3.)) * (1. - crazing * .68) * (1. - chipRim * .65);
      baseCol = mix(paintCol, mix(hue(fract(band + .42)), vec3(.84, .80, .72), .68) * .26, flake * .88);
      if (isPhantom) baseCol = mix(hue(.86), vec3(.90, .94, 1.), .60) * (.56 + .38 * flake);
      rough = mix(98., 16., max(flake, crazing * .6));
      coatGain = mix(1.42, .06, flake) * mix(.12, 1., worn);
      baseCol *= .30 + .55 * worn;
    } else if (bestMat < 1.5) {
      baseCol = hue(fract(band + .62)) * .30 * (.74 + .30 * sin(bestLP.y * 30. + bestLP.z * 24.));
      rough = 52.; coatGain = .95;
    } else if (bestMat < 2.5) {
      float lookD = max(0., dot(normalize(wn + vec3(bestRider.z * .26, bestRider.w * .22, 0.)), v));
      float pupil = smoothstep(.62, .72, lookD);
      float iris = smoothstep(.34, .62, lookD) * (1. - pupil);
      vec3 sclera = mix(hue(.48), vec3(.96, .93, .88), .80) * .92 - hue(.02) * smoothstep(.50, .80, noise(bestLP.xy * 80. + bestLP.z * 80.)) * .52;
      baseCol = mix(mix(sclera, hue(fract(band + .52)) * .78, iris), vec3(.003), pupil);
      rough = 280.; eyeGlint = 3.2; coatGain = 2.4;
    } else if (bestMat < 3.5) {
      baseCol = mix(hue(.48), vec3(.96, .92, .84), .82) * .96;
      rough = 120.; coatGain = 1.05;
    } else if (bestMat < 5.5) {
      baseCol = mix(hue(.50), vec3(.90, .85, .76), .76) * .48;
      rough = 24.; coatGain = .18;
    } else if (bestMat < 6.5) {
      baseCol = mix(hue(.46), vec3(.18, .15, .14), .46) * (bestLP.y < -.3 ? .35 : 1.);
      rough = 84.; metal = .70; coatGain = .75;
    } else if (bestMat < 7.5) {
      // Faded harlequins: diamonds in two colours, worn through at the folds. Fourteen halves go round, so they meet at the back.
      vec2 dq = vec2(atan(bestLP.x, bestLP.z + .08) * 2.2281692, bestLP.y * 6.4); vec2 dd = abs(fract(vec2(dq.x + dq.y, dq.x - dq.y) * .5) - .5);
      float which = mod(floor((dq.x + dq.y) * .5) + floor((dq.x - dq.y) * .5), 2.), line_ = smoothstep(.49, .45, max(dd.x, dd.y));
      baseCol = (hue(fract(band + (which > .5 ? .72 : .3))) * (which > .5 ? .34 : .06) + (which > .5 ? 0. : .0072)) * line_ * (.45 + .55 * worn);
      rough = 6.; coatGain = 0.;
    } else if (bestMat < 8.5) {
      // Wet glossy curled lips & dark crimson gums!
      baseCol = mix(hue(.02), hue(.92), .18) * .28;
      rough = 110.; coatGain = 1.25;
    } else {
      // Rider's gaunt ash-pale hollowed skull face (slightly lifted so >180 deg twist pops clearly!)
      baseCol = mix(hue(.58), vec3(.90, .88, .92), .72) * .56;
      rough = 28.; coatGain = .20;
      if (bestMat > 9.5) { baseCol *= .05; coatGain = 0.; }
    }

    bool isRiderCloak = bestMat > 6.5 && bestMat < 7.5;
    bool isRiderFace = bestMat > 8.5 && bestMat < 9.5;
    float specGain = isRiderCloak ? 0. : (1.05 + metal * 1.4 + eyeGlint) * (bestMat < 1.5 ? mix(.10, .85, worn) : 1.);
    for (int b = ZERO; b < 4; b++) {
      vec3 lv = bulbs[b].xyz - bestWP;
      float ld = length(lv);
      vec3 lDir = lv / max(ld, .001);
      vec3 hv = normalize(lDir + v);
      float att = bulbs[b].w / (.54 + ld * ld * .54);
      float ndl = max(0., dot(wn, lDir));
      vec3 lCol = hue(bulbBand[b]);
      passCol += lCol * (baseCol * ndl * (isRiderCloak ? .62 : .92) + mix(vec3(1.), baseCol, metal) * (pow(max(0., dot(wn, hv)), rough) * specGain + pow(max(0., dot(wn, hv)), 155.) * coatGain)) * att * ao;
      passCol += lCol * fres * (isRiderCloak ? .20 * (.2 + ndl) : (.09 + .30 * ndl)) * att;
    }

    // The tent lights them from all around, and every edge in the colour that is behind you.
    for (int i = ZERO; i < 2; i++) {
      vec3 much = i == 0 ? baseCol * (isRiderCloak ? 1.4 : .75 + 2.2 * shadows.z) : vec3((isRiderCloak ? .26 : .30 + .35 * shadows.z) * pow(1. - ndv, 2.6));
      passCol += much * bounce(i == 0 ? wn : reflect(-v, wn)) * ao * (1. - restMix * .5);
    }
    if (bestMat < 1.5 || metal > .5) { askFrom = bestWP; askTo = reflect(-v, wn); askGain = vec3(coatGain * (.07 + .60 * fres) * ao); askBulbs = 0.; }
    float rimCatch = pow(1. - ndv, 3.6) * max(0., dot(wn, normalize(vec3(-.38, .58, -.70))) * .65 + .35);
    passCol += hue(fract(band + .58)) * rimCatch * (.20 + .10 * played) * ao * (1. - restMix * .45);

    if (bestMat > 1.8 && bestMat < 2.2) passCol += mix(hue(.50), vec3(1.), .72) * (.18 + stareAll * .80) * pow(ndv, .9);
    else if (bestMat > 2.8 && bestMat < 3.2) passCol += mix(hue(.48), vec3(1.), .82) * (.08 + stareAll * .22) * ao;
    else if (isRiderFace) passCol += mix(hue(.78), vec3(.92, .92, .98), .62) * (.05 + stareAll * .20 + shadows.z * .22) * (.35 + .65 * max(fres, ndv * shadows.z)) * ao;

    if (isPhantom) passCol = passCol * 1.85 + mix(hue(.86), vec3(.92, .96, 1.), .48) * (fres * 1.35 + .09) * ao;

    passCol *= smoothstep(.08, .26, bestT) * exp(-max(0., bestT - 2.65) * .15) * (isPhantom ? 1. : mix(.45, 1., clamp(bestExtra.w * 2. - 1., 0., 1.)));
  } else if (rd.y >= -.015) {
    askGain = vec3(1.);
  } else {
    float tFloor = (-.82 - ro.y) / rd.y;
    if (dot((ro + rd * tFloor).xz, (ro + rd * tFloor).xz) > TENT * TENT || tFloor < 0.) askGain = vec3(1.);
    else {
      vec3 fp = ro + rd * tFloor;
      float fr = length(fp.xz);
      // Wet boards, and wet ground beyond them: the tent stands on its head in both.
      float wet = noise(fp.xz * 3.1) * .6 + noise(fp.xz * 9.) * .4, low = pow(1. + rd.y, 2.);
      vec3 down = normalize(vec3(rd.x, -rd.y, rd.z) + vec3(wet - .5, 0., noise(fp.xz * 3.7 + 5.) - .5) * .07);
      askFrom = fp; askTo = down; askBulbs = .35; askGain = vec3((.42 + .5 * low) * mix(.55, 1., wet));
      if (fr < 3.28 && fr > .92) {
        float fa = atan(fp.z, fp.x) - wheelAngle;
        float plank = .45 + .55 * smoothstep(.0, .14, abs(fract(fa * 5.0929) - .5));
        float ringEdge = smoothstep(3.28, 2.82, fr) * smoothstep(.92, 1.35, fr);
        vec3 deckLit = vec3(0.);
        for (int b = ZERO; b < 4; b++) {
          vec3 lv = bulbs[b].xyz - fp;
          float ld = length(lv);
          deckLit += hue(bulbBand[b]) * (bulbs[b].w / (2.4 + ld * ld * .75)) * max(0., lv.y / max(ld, .01));
        }
        passCol += deckLit * hue(.78) * .12 * plank * ringEdge * (.40 + .60 * noise(fp.xz * 2.6 + vec2(wheelAngle * .2, 0.))) * exp(-tFloor * .28) * (1. - restMix * .8);
      }
    }
  }

  if (askGain.x > .004) passCol += tent(askFrom, askTo, askBulbs) * askGain;
  totalCol += throughput * passCol;
  if (restMix > .01) totalCol *= mix(1., smoothstep(-.35, .45, sp.x), restMix * .62);
  // Brighter when loose, but the brightest parts less so: a trail that keeps light would burn out to white.
  totalCol = max(totalCol, vec3(0.));
  color = vec4(totalCol * (1. + .8 * shadows.z) / (1. + 2.4 * shadows.z * max(totalCol.r, max(totalCol.g, totalCol.b))), 1.);
}
