#version 300 es
precision highp float;
in vec2 uv;
out vec4 color;

//: common

uniform vec2 viewSize;
uniform vec4 lamps;
uniform float bellyMix;
uniform float dropSlam;
uniform float scrabble;
uniform vec2 bellyJolt;

// Exact smooth tapered capsule (vec3: dist, h01, radiusAtH)
vec3 capsule(vec2 p, vec2 a, vec2 b, float ra, float rb) {
  vec2 pa = p - a, ba = b - a;
  float h = clamp(dot(pa, ba) / max(dot(ba, ba), 1e-5), 0., 1.);
  float r = mix(ra, rb, h);
  return vec3(length(pa - ba * h) - r, h, r);
}

// Fast 2-segment quadratic bone returning vec3(dist, t, radius) — zero out-params for instant shader compile!
vec3 curvedBone(vec2 p, vec2 a, vec2 c, vec2 b, float ra, float rb) {
  vec2 m = (a + c + c + b) * .25;
  float rm = (ra + rb) * .5;
  vec3 s0 = capsule(p, a, m, ra, rm);
  vec3 s1 = capsule(p, m, b, rm, rb);
  return s0.x <= s1.x ? vec3(s0.x, s0.y * .5, s0.z) : vec3(s1.x, .5 + s1.y * .5, s1.z);
}

// The big jaws are close enough to show corners, so they are followed in six steps.
vec3 smoothBone(vec2 p, vec2 a, vec2 c, vec2 b, float ra, float rb) {
  vec3 best = vec3(9.);
  vec2 last = a;
  for (int i = 1; i <= 6; i++) {
    float u = float(i) / 6., v = u - 1. / 6.;
    vec2 next = mix(mix(a, c, u), mix(c, b, u), u);
    vec3 s = capsule(p, last, next, mix(ra, rb, v), mix(ra, rb, u));
    if (s.x < best.x) best = vec3(s.x, v + s.y / 6., s.z);
    last = next;
  }
  return best;
}

vec3 shadeChitinMacro(vec2 p, vec2 nxy, float nz, float band, float depthZ, float hit, float rough, float seamGlow) {
  vec3 n = normalize(vec3(nxy, max(.05, nz)));
  vec3 l0 = normalize(vec3(lamps.xy - p, .54));
  vec3 l1 = normalize(vec3(lamps.zw - p, .46));
  vec3 v = vec3(0., 0., 1.);
  float ndl0 = max(0., dot(n, l0));
  float ndl1 = max(0., dot(n, l1));
  float fres = pow(1. - max(0., n.z), 3.4);
  float spPow = mix(128., 38., rough);
  float sp0 = min(2.4, pow(max(0., dot(n, normalize(l0 + v))), spPow) * 2.5);
  float sp1 = min(.68, pow(max(0., dot(n, normalize(l1 + v))), spPow * .9) * .66);

  vec3 dark = mix(hue(.03), hue(.20), band * .45);
  vec3 col = dark * (.007 + .062 * ndl0 + .018 * ndl1);
  col += mix(hue(.18 + band * .30), vec3(1.), .52) * (sp0 * .74 + fres * .22 * (.3 + ndl0));
  col += mix(hue(.68), vec3(1.), .36) * (sp1 * .40 + fres * .12);
  col += hue(band) * seamGlow * (.08 + hit * .48);
  return col * exp(-max(0., depthZ) * 1.35);
}

vec3 shadeBone(vec2 p, vec2 a, vec2 c, vec2 b, float ra, float rb, vec3 hitRes, float band, float depthZ, float hit, float rough) {
  float u = hitRes.y;
  float r = hitRes.z;
  vec2 tan_ = normalize(mix(c - a, b - c, u) + vec2(1e-5));
  vec2 perp = vec2(-tan_.y, tan_.x);
  vec2 pt = mix(mix(a, c, u), mix(c, b, u), u);
  float ny = clamp(dot(p - pt, perp) / max(r, 1e-4), -1., 1.);
  float nz = sqrt(max(.04, 1. - ny * ny));
  float knuckle = exp(-u * u * 24.) * .5 + exp(-pow((1. - u) * 7., 2.)) * .35;
  vec3 col = shadeChitinMacro(p, perp * ny, nz, band, depthZ, hit, rough, knuckle * .48);
  col *= .44 + .56 * smoothstep(-.05, .85, sin(u * 3.14159));
  return col;
}

void main() {
  if (bellyMix < .01) discard;
  vec2 sp = (uv * 2. - 1.) * viewSize;
  float fit = min(1., viewSize.x / .95);
  vec2 p = (sp - bellyJolt) / mix(.74, 1.0, fit);
  // Slam zoom into the face!
  p *= mix(1.30, .92, smoothstep(0., 1., bellyMix)) * (1. - dropSlam * .10);
  // Subtle eerie diagonal tilt so it never looks like a symmetrical diagram!
  float tilt = -.08 + sin(time * .7) * .04 + sin(scrabble * .18) * .03;
  float ct = cos(tilt), st = sin(tilt);
  p = mat2(ct, -st, st, ct) * p;

  vec3 outCol = vec3(0.);
  float outA = 0.;

  // --- LAYER 1: Ventral body sternite plates marching DOWN from top edge (stops cleanly behind the head!) ---
  float sway = sin(p.y * 1.45 + time * .85) * .06 + sin(scrabble * .26) * .025;
  float bx = p.x + sway;
  float breath = 1. + .035 * sin(time * 2.2 + p.y * 2.5) + dropSlam * .05;
  float headStop = smoothstep(-.36, -.02, p.y); // Body terminates at the broad head / mouthparts!
  float bodyW = mix(.54, .44, smoothstep(-.05, .95, p.y)) * breath;
  float xN = abs(bx) / bodyW;

  if (xN < 1.32 && p.y > -.38) {
    float segF = 3.5;
    float sy = p.y * segF + scrabble * .20;
    float segId = floor(sy);
    float sf = fract(sy) - .5;
    float sBand = clamp(.05 + fract(segId * .19) * .85, 0., 1.);
    float sHit = heard(sBand, 0.).y;

    float bodyMask = smoothstep(1.24, .82, xN) * headStop;
    // Wide, flatter armoured ventral sternite plates (NOT round sausage pillows!)
    float plateEdge = abs(sf);
    float plateMask = smoothstep(.49, .36, plateEdge) * smoothstep(.98, .70, xN);
    // Curved rear lip
    float archY = sf + .08 * (bx * bx) / (bodyW * bodyW);
    float nx = clamp(bx / bodyW, -1., 1.);
    // Subtle flattened bevel normal across each plate
    float nFlatX = nx * (0.28 + 0.68 * smoothstep(.45, .98, abs(nx)));
    float nFlatY = archY * 1.15 * smoothstep(.24, .48, abs(archY)) - .28 * smoothstep(.2, .48, -archY);
    float micro = (noise(vec2(bx * 18., p.y * 14.)) - .5) * .08;
    // Pleural dark creases & oval breathing spiracles
    float crease = sin(sf * 34.) * .10 * (1. - plateMask);
    float spiracle = exp(-pow((abs(bx) - bodyW * .80) * 14., 2.)) * exp(-pow(sf * 5.8, 2.));
    float nz = sqrt(max(.08, 1. - nFlatX * nFlatX * .72 - nFlatY * nFlatY * .45));

    vec3 bCol = shadeChitinMacro(p, vec2(nFlatX + micro, nFlatY + crease), nz, sBand, .08, sHit, .28, (1. - plateMask) * .35 + smoothstep(.62, .92, abs(nx)) * .22);
    // Fine wet micro-grain breaks up flat shiny bands on the belly sternites!
    float plateGrain = (noise(vec2(bx * 26., p.y * 22.)) - .5) * .26;
    bCol *= .84 + plateGrain;
    // Deep recessed intersegmental gap & black spiracle vents
    bCol *= .28 + .72 * plateMask;
    bCol *= 1. - spiracle * .94;
    // Shadow cast upward across the neck right behind the mouthparts
    bCol *= .58 + .42 * smoothstep(-.16, .28, p.y);
    bCol *= .70 + .30 * smoothstep(.0, .6, abs(nx));

    outCol = bCol * bodyMask;
    outA = bodyMask;
  }

  // --- LAYER 2: Dense overlapping curved articulated legs scrabbling wildly across BOTH flanks! ---
  if (abs(p.x) > bodyW * .56) {
    for (int layer = 0; layer < 2; layer++) {
      float rowStep = layer == 0 ? .20 : .26;
      float offY = layer == 0 ? .09 : .0;
      float rowBase = floor((p.y + offY) / rowStep);
      for (int ro = -2; ro <= 4; ro++) {
        float row = rowBase + float(ro);
        float rowY = (row + .5) * rowStep - offY;
        if (rowY >= -.18) {
          float side = p.x < 0. ? -1. : 1.;
          float seed = hash1(row * 19.7 + float(layer) * 43. + side * 13.7);
          float seed2 = hash1(row * 7.3 + float(layer) * 29. - side * 5.1);
          float lBand = clamp(fract(row * .17 + seed * .35), 0., 1.);
          float lHit = heard(lBand, 0.).y;
          // Asymmetric left/right stride phase & angle so the flanks never look mirrored!
          float ph = scrabble * (layer == 0 ? 4.2 : 5.8) + row * 1.24 + side * 2.15 + seed2 * 2.4 + float(layer) * 2.1;

          float swing = sin(ph) * (.21 + kick * .16 + lHit * .12);
          float curl = cos(ph) * (.14 + lHit * .11);
          float sweep = mix(-.42, .36, clamp((rowY + .2) / 1.1, 0., 1.)) + (seed - .5) * .38;
          float reach = (layer == 0 ? .94 : 1.20) * (.80 + .38 * seed2);

          vec2 root = vec2(side * (bodyW * .78), rowY + (seed2 - .5) * .04);
          vec2 knee = root + vec2(side * (.36 * reach), sweep * .25 + swing * .68 + .15);
          vec2 mid1 = mix(root, knee, .5) + vec2(0., .09 + curl * .05);
          vec2 ankle = knee + vec2(side * (.38 * reach), sweep * .48 + swing * 1.08 - .09);
          vec2 mid2 = mix(knee, ankle, .5) + vec2(side * .06, .07 - curl * .06);
          vec2 tip = ankle + vec2(side * (.32 * reach), sweep * .55 + swing * 1.38 - .24);
          vec2 mid3 = mix(ankle, tip, .5) + vec2(side * .05, -.05);

          float thick = layer == 0 ? .038 : .050;
          float blur = layer == 0 ? .028 : .013;
          vec3 d0 = curvedBone(p, root, mid1, knee, thick, thick * .70);
          vec3 d1 = curvedBone(p, knee, mid2, ankle, thick * .70, thick * .48);
          vec3 d2 = curvedBone(p, ankle, mid3, tip, thick * .48, .011);
          float ld = min(min(d0.x, d1.x), d2.x);
          float la = smoothstep(blur, -blur * .4 - .004, ld);
          if (la > .005) {
            float depthZ = layer == 0 ? .38 : .02;
            vec3 lc;
            if (d0.x <= d1.x && d0.x <= d2.x) lc = shadeBone(p, root, mid1, knee, thick, thick * .70, d0, lBand, depthZ, lHit, .24);
            else if (d1.x <= d2.x) lc = shadeBone(p, knee, mid2, ankle, thick * .70, thick * .48, d1, lBand, depthZ, lHit, .22);
            else {
              lc = shadeBone(p, ankle, mid3, tip, thick * .48, .011, d2, lBand, depthZ, lHit, .20);
              lc *= mix(1., .26, smoothstep(.58, .98, d2.y));
              if (layer == 1) {
                float press = exp(-pow(length(p - tip) * 18., 2.));
                lc += mix(hue(.52), vec3(1.), .52) * press * (.18 + lHit * .45);
              }
            }
            float sh = smoothstep(.07, -.005, ld) * .48;
            outCol = outCol * (1. - sh) * (1. - la) + lc * la;
            outA = max(outA, la);
          }
        }
      }
    }
  }

  // --- LAYER 3: Broad dark ventral head plate (coxosternum) + huge curved beaded antennae sweeping DOWN ---
  if (p.y < -.12) {
    for (int s = 0; s < 2; s++) {
      float side = s == 0 ? -1. : 1.;
      float aSwing = sin(scrabble * 2.1 + side * 1.4) * .09 + sin(time * 2.8 + side) * .07;
      vec2 a0 = vec2(side * .28, -.26);
      vec2 a1 = vec2(side * (.74 + aSwing), -.52);
      vec2 a2 = vec2(side * (.96 - aSwing * .9), -1.04);
      vec3 ad = smoothBone(p, a0, a1, a2, .054, .014);
      float aa = smoothstep(.026, -.005, ad.x);
      if (aa > .005) {
        vec3 ac = shadeBone(p, a0, a1, a2, .054, .014, ad, .18 + ad.y * .5, .10, kick * .5, .18);
        // Crisp chitin bead joints along the giant sweeping antennae!
        float bead = .42 + .58 * smoothstep(-.15, .65, sin(ad.y * 68.));
        ac *= bead;
        outCol = outCol * (1. - aa) + ac * aa;
        outA = max(outA, aa);
      }
    }
  }

  // Sculpted coxosternum plate with central suture crease, pitted chitin micro-relief & paired dental tooth-plates!
  vec2 headPt = (p - vec2(0., .02)) / vec2(.52, .30);
  float hd = length(headPt) - 1.0;
  float ha = smoothstep(.06, -.03, hd);
  if (ha > .005) {
    float suture = exp(-p.x * p.x * 240.);
    float coxPlate = exp(-pow((abs(p.x) - .19) * 14., 2.)) * exp(-pow((p.y + .10) * 18., 2.));
    float micro = (noise(p * 18.) * .6 + noise(p * 39.) * .4 - .5) * .22;
    float ridge = sin(p.x * 46.) * exp(-pow((p.y + .16) * 26., 2.)) * smoothstep(.24, .06, abs(p.x));
    float nz = sqrt(max(.08, 1. - min(1., dot(headPt, headPt) * .82)));
    vec2 hNorm = headPt * .76 + vec2(sign(p.x) * suture * -.55 + micro, coxPlate * -.4 + ridge * .3 + micro);
    vec3 hc = shadeChitinMacro(p, hNorm, nz, .06, -.02, kick * .4, .34, smoothstep(.65, .95, length(headPt)) * .30 + abs(ridge) * .35);
    hc *= .62 * (1. - suture * .68);
    hc *= 1. - smoothstep(.02, -.02, p.y + .15) * smoothstep(.18, .02, abs(p.x)) * (.35 + .45 * max(0., -ridge));
    float sh = smoothstep(.18, -.02, hd) * .55;
    outCol = outCol * (1. - sh) * (1. - ha) + hc * ha;
    outA = max(outA, ha);
  }

  // --- LAYER 4: Cavernous pitch-black gullet mouth at the FRONT of the head! ---
  vec2 mouthC = vec2(0., -.24);
  vec2 mp = p - mouthC;
  float mouthR = length(mp / vec2(.28 + kick * .05, .20 + dropSlam * .06));
  if (mouthR < 1.25) {
    float rim = smoothstep(.98, .62, mouthR);
    outCol = mix(outCol, vec3(0.), rim * .98);
    outA = max(outA, rim * .98);
    float wetRim = exp(-pow((mouthR - .90) * 12., 2.)) * (.22 + kick * .25);
    outCol += hue(.06) * wetRim * .20;
    // Tiny wet saliva specular beads catching the light at the dark mouth rim
    float bead = smoothstep(.86, .97, noise(vec2(atan(mp.y, mp.x) * 9. + scrabble * .3, mouthR * 12.))) * exp(-pow((mouthR - .88) * 16., 2.));
    outCol += mix(hue(.42), vec3(1.), .65) * bead * .55;
  }

  // Massive curved obsidian venom forcipules sweeping DOWN & IN like deadly scythes across the black throat!
  float gape = .14 + kick * .44 + dropSlam * .24 + heard(.08, 0.).y * .18;
  if (abs(p.x) < .82 && p.y < .25 && p.y > -.66) {
    for (int s = 0; s < 2; s++) {
      float side = s == 0 ? -1. : 1.;
      vec2 r0 = vec2(side * .34, .06);
      vec2 c0 = vec2(side * (.52 + gape * .22), -.18);
      vec2 r1 = vec2(side * (.36 + gape * .28), -.36);
      vec2 c1 = vec2(side * (.20 + gape * .24), -.44 - gape * .05);
      vec2 r2 = vec2(side * (.06 + gape * .18), -.32 + gape * .03);

      vec3 b0 = smoothBone(p, r0, c0, r1, .112, .076);
      vec3 b1 = smoothBone(p, r1, c1, r2, .076, .013);
      float fd = min(b0.x, b1.x);
      float fa = smoothstep(.016, -.004, fd);
      if (fa > .005) {
        vec3 fc = b0.x <= b1.x
          ? shadeBone(p, r0, c0, r1, .112, .076, b0, .05, -.05, kick, .16)
          : shadeBone(p, r1, c1, r2, .076, .013, b1, .02, -.07, kick, .14) * mix(1., .24, smoothstep(.42, .95, b1.y));
        float sh = smoothstep(.09, -.01, fd) * .72;
        outCol = outCol * (1. - sh) * (1. - fa) + fc * fa;
        outA = max(outA, fa);
      }

      float pt = sin(time * 24. + side * 2.1 + scrabble * 3.8) * .06;
      vec2 pA = vec2(side * .18, -.06);
      vec2 pC = vec2(side * (.14 + gape * .14), -.22 + pt);
      vec2 pB = vec2(side * (.05 + gape * .16), -.34 - pt);
      vec3 pd = curvedBone(p, pA, pC, pB, .034, .010);
      float pa = smoothstep(.014, -.003, pd.x);
      if (pa > .005) {
        vec3 pc = shadeBone(p, pA, pC, pB, .034, .010, pd, .14, -.06, heard(.25, 0.).y, .22);
        outCol = outCol * (1. - pa) + pc * pa;
        outA = max(outA, pa);
      }
    }
  }

  // --- LAYER 5: Giant out-of-focus dark foreground legs sweeping past the lens corners! ---
  if (p.y < .1) {
    float side = p.x < 0. ? -1. : 1.;
    float ph = scrabble * 3.0 + side * 1.9;
    vec2 a = vec2(side * 1.44, -.86 + sin(ph) * .16);
    vec2 m = vec2(side * .96, -.48 + cos(ph) * .12);
    vec2 b = vec2(side * (.58 + cos(ph) * .10), -.74 + sin(ph * 1.2) * .14);
    vec3 d = smoothBone(p, a, m, b, .15, .08);
    float fa = smoothstep(.1, -.09, d.x) * .82;
    if (fa > .01) {
      vec3 fg = shadeBone(p, a, m, b, .15, .08, d, .05, .42, kick * .3, .36);
      outCol = outCol * (1. - fa) + fg * .32 * fa;
      outA = max(outA, fa);
    }
  }

  float vig = smoothstep(1.42, .45, length(uv * 2. - 1.));
  float a = outA * bellyMix * vig;
  color = vec4(outCol * bellyMix * vig * 1.5, a);
}
