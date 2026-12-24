#version 300 es
precision highp float;

//: common

uniform vec3 bulbPos, bulbPos2, stalkBase, swingLag;
uniform float bulbPulse, stalkArc, chap0, chap1, chap2, chap3, chap4, twinMix, aspect, fov;
uniform float lampScale, lampSeed, insideMix, darkFade;
out vec3 tone; out float soft;

void main() {
  int id = gl_VertexID;
  vec3 p = vec3(0.);
  float lit = 0.;
  float band = .5;
  float grain = 1.05 * max(unit, .56);
  float hide = (1. - darkFade) * (1. - insideMix * .55);

  if (id < 25000) {
    vec3 center = bulbPos;
    float scale = mix(1., .74, twinMix) * lampScale;

    if (id < 11500) {
      // Uneven, breathing, veined biological membrane sac (NOT a Christmas bulb!)
      float fi = float(id);
      float other = hash1(fi * 2.83 + 31. + lampSeed);
      float useB2 = step(.5, fract(fi * .6180339)) * step(.05, twinMix);
      center = mix(bulbPos, bulbPos2, useB2);

      float v = (fi + .5) / 11500.;
      float lat = acos(1. - 2. * v);
      float lon = fi * 2.399963;
      float sy = cos(lat);
      float sr = sin(lat);

      // Asymmetric organic sac: lop-sided lobe + breathing peristaltic pulse waves!
      float breath = sin(travel * 1.1 + lampSeed) * .055 + sin(travel * 2.3 + sy * 4.5) * .038;
      float lopsided = 1. + .16 * sin(lon + lampSeed * 2.1 + sy * 1.4) + .09 * sin(lon * 2. - sy * 2.6 + lampSeed);
      float pinch = .86 + .24 * sin(sy * 2.2 - .4 + lampSeed * .5) - .14 * smoothstep(.55, 1., sy);
      // Slight dimple & crease across membrane
      float crease = 1. - .09 * pow(max(0., sin(lon * 3. + sy * 3.8 + travel * .45 + lampSeed)), 4.);
      float syScale = mix(1.16, 1.54, chap3) * mix(1., .90, chap1);
      float srScale = mix(1., .78, chap3) * mix(1., 1.15, chap1);
      float rBulb = .255 * lopsided * pinch * crease * (1. + breath + kick * .06);
      vec3 local = vec3(cos(lon) * sr * srScale, sy * syScale, sin(lon) * sr * srScale) * rBulb;

      // Branching organic veins coursing across the translucent membrane skin!
      float vWarp = sin(lon * 2.5 + sy * 4.2 + lampSeed) * .8 + sin(sy * 6. - lon * 1.7) * .45;
      float veinA = exp(-pow(abs(sin(lon * 3. + vWarp * 1.2)) * 9.5, 2.));
      float veinB = exp(-pow(abs(sin(sy * 4.2 + lon * 2. + vWarp)) * 11., 2.));
      float veins = clamp(veinA + veinB * .85, 0., 1.);

      band = clamp(.14 + (.5 - sy * .42) * .72 + veins * .18, 0., 1.);
      vec2 h = heard(band, abs(sy * .45));
      vec3 n = normalize(local + vec3(0., .001, 0.));
      float rim = pow(1. - abs(n.z), 2.1);
      float veinLit = veins * (.32 + h.y * 1.65 + h.x * .42);
      lit = (.012 + rim * .30 + veinLit + h.y * h.y * .32 * rim) * (.55 + .65 * other);
      p = center + local * scale;
      grain *= mix(.88, 1.22, other);
    } else {
      // Unidentifiable living things moving inside the sac fluid!
      int iid = id - 11500;
      float useB2 = step(.5, float(iid % 2)) * step(.05, twinMix);
      center = mix(bulbPos, bulbPos2, useB2);

      if (iid < 7800) {
        // 5 coiling, segmented, worm-like larval shapes writhing unpredictably inside!
        float kCount = 5.;
        float kId = float(iid % 5);
        float t = float(iid / 5) / (7800. / 5.);
        float ks = hash1(kId * 37.3 + lampSeed * 3.1 + 7.);
        float ks2 = hash1(kId * 71.1 + lampSeed + 19.);
        // Organic non-repeating coiling spine
        float ph = travel * (.52 + ks * .42) + kId * 2.1 + lampSeed;
        vec3 spine = vec3(
          sin(ph + t * 4.6) * (.08 + .06 * sin(t * 6. + ph * .7)),
          cos(ph * .71 + t * 3.8 + ks2 * 6.) * .135,
          sin(ph * .89 - t * 5.1 + ks * 5.) * .085
        );
        // Uneven segmented body thickness (fatter near head/middle, tapering unevenly!)
        float seg = .65 + .35 * sin(t * 28. - travel * 4. + kId * 3.);
        float thick = .018 * sin(t * 3.14159) * seg;
        float ca = float(iid) * 2.39996;
        vec3 off = vec3(cos(ca), sin(ca * .7), sin(ca)) * thick * hash1(float(iid) * 1.9);
        vec3 local = spine + off;
        band = clamp(.05 + kId / kCount * .85 + t * .1, 0., 1.);
        vec2 h = heard(band, t * .8);
        // Some larvae burn bright, some stay dim shadowy silhouettes!
        float pulse = .4 + .6 * sin(t * 10. - travel * 2.6 + kId * 2.);
        lit = (.06 + h.y * h.y * 1.25 * pulse + h.x * .16) * sin(t * 3.14159) * (.45 + .65 * ks);
        p = center + local * scale;
        grain = (.85 + .45 * h.y) * max(unit, .52);
      } else if (iid < 11600) {
        // Swarming cellular spores drifting slowly inside the dark fluid
        float fi = float(iid);
        float s1 = hash1(fi * 1.91 + lampSeed);
        float s2 = hash1(fi * 3.77 + 11.);
        float s3 = hash1(fi * 7.13 + 29.);
        float orbit = travel * (.18 + s1 * .35) + s2 * 6.28;
        float rad = (.03 + .135 * pow(s3, .7)) * (1. + sin(travel * 1.3 + s1 * 9.) * .15);
        vec3 local = vec3(cos(orbit) * rad, (fract(s2 + travel * .04 * (.4 + s1)) - .5) * .36, sin(orbit) * rad);
        band = clamp(.08 + s3 * .86, 0., 1.);
        vec2 h = heard(band, s1 * .9);
        lit = (.045 + h.y * h.y * 1.1 + h.x * .12) * (.4 + .6 * sin(orbit * 2.));
        p = center + local * scale;
        grain = (.78 + .6 * s1) * max(unit, .52);
      } else {
        // Off-center beating uneven organ-knot pulsing like a living heart inside the sac!
        float fi = float(iid);
        float s1 = hash1(fi * 1.71 + 3.);
        float s2 = hash1(fi * 3.17 + 19.);
        float s3 = hash1(fi * 5.91 + 47.);
        vec3 knotPos = vec3(sin(travel * .34 + lampSeed) * .045, cos(travel * .27 + lampSeed) * .055 - .02, 0.);
        float beat = 1. + kick * .28 + sin(travel * 3.2) * .08;
        float r = pow(s2, 1.8) * .068 * beat;
        float a1 = s1 * 6.28318 + travel * .25;
        float a2 = acos(1. - 2. * s3);
        vec3 local = knotPos + vec3(sin(a2) * cos(a1), cos(a2) * 1.15, sin(a2) * sin(a1)) * r;
        band = .12 + centre * .38;
        lit = (.09 + level * .18 + kick * .28) * (.45 + .9 * s1);
        p = center + local * scale;
        grain = 1.0 * max(unit, .52);
      }
    }
  } else if (id < 57400) {
    // Smooth silky hair-like threads drifting in slow deep water — ZERO sharp corners!
    int tid = id - 25000;
    float tIdx = float(tid / 900);
    float ptIdx = float(tid % 900);
    float u = ptIdx / 899.;
    float seed = hash1(tIdx * 31.7 + 4.2 + lampSeed);
    float seed2 = hash1(tIdx * 89.3 + 13.7 + lampSeed);
    float seed3 = hash1(tIdx * 17.9 + 51.1);

    float bandIdx = fract(tIdx / 36.);
    float age = u * 2.5;
    // Wide 5-tap temporal smoothing so snare rolls become silky hair swells — ZERO kinks or corners!
    vec2 h = heard(bandIdx, max(0., age - .32)) * .12
           + heard(bandIdx, max(0., age - .16)) * .22
           + heard(bandIdx, age) * .32
           + heard(bandIdx, min(3.8, age + .16)) * .22
           + heard(bandIdx, min(3.8, age + .32)) * .12;

    float ang = (tIdx / 36. - .5) * 6.28318;
    vec3 dirRad = normalize(vec3(cos(ang) * 1.32, sin(ang) * .90 - .22, (seed3 - .48) * 1.0));
    vec3 dirSide = normalize(vec3(-.95 - .25 * seed, (seed2 - .5) * 1.18, (seed3 - .5) * .68));
    vec3 dirWill = normalize(vec3((seed - .5) * 1.46, -.95 - .16 * seed2, (seed3 - .5) * .72));
    vec3 dir = normalize(mix(mix(dirRad, dirSide, chap1), dirWill, chap3));

    float len = mix(1.45, 2.95, seed2) * lampScale * (1. + .18 * (1. - insideMix) - tension * .12);
    float reach = pow(u, .92) * len;

    // Smoothstep drag lag prevents sharp bends behind the swinging sac
    float lagCurve = u * u * (3. - 2. * u);
    vec3 drag = -swingLag * (lagCurve * 1.45);
    // Lush sweeping hair-curves right from the sac collar (no rigid spoke lines!)
    float phase = travel * (.24 + seed * .14) - u * (2.2 + seed3 * 1.1);
    float bend = sin(u * 2.5 + seed * 6.28) * (.22 * u + .46 * u * u);
    float swayX = sin(phase + seed * 6.28) * (.08 + u * .52) + bend * (seed2 > .5 ? 1. : -1.);
    float swayY = cos(phase * .61 + seed2 * 6.28) * (.06 + u * .30) - u * u * .32 + sin(u * 2.9 + seed3 * 6.28) * (.14 * u);
    float swayZ = sin(phase * .49 + seed3 * 6.28) * (.08 + u * .38);

    if (chap4 > .05) {
      float sw = u * 2.4 * chap4;
      vec2 rotXZ = turn(sw) * vec2(dir.x, dir.z);
      dir.x = rotXZ.x; dir.z = rotXZ.y;
    }

    vec3 perp = normalize(cross(dir, vec3(0., 0., 1.) + vec3(.01, .02, 0.)));
    float smoothSwell = h.y * .09 * smoothstep(0., .28, u) * smoothstep(1., .32, u);

    float useB2 = step(.5, mod(tIdx, 2.)) * step(.05, twinMix);
    vec3 origin = mix(bulbPos, bulbPos2, useB2);
    vec3 anchor = origin + vec3(cos(ang) * .12, -.11 + sin(ang) * .04, sin(ang) * .12) * lampScale;
    p = anchor + dir * reach + vec3(swayX, swayY, swayZ) + drag + perp * (smoothSwell * sin(u * 3.1 - travel * 1.2 + seed * 4.));

    float primary = step(.66, seed2);
    float pearl = pow(max(0., sin(u * 12. - travel * 2.4 + seed * 10.)), 8.) * .55;
    float fade = smoothstep(0., .045, u) * smoothstep(1., .08, u);
    band = clamp(bandIdx * .80 + u * .20, 0., 1.);
    lit = fade * (.038 + h.x * h.x * .22 + h.y * h.y * 1.9 + pearl * (h.x * .6 + h.y * 1.7)) * mix(.58, 1.38, primary) * (.55 + .55 * seed3);
    grain = (mix(.74, 1.06, primary) + .42 * h.y * smoothstep(.04, .35, u)) * max(unit, .52);
  } else {
    int sid = id - 57400;
    float t = (float(sid) + .5) / 1300.;
    float seed = hash1(float(sid) * 3.71 + 11.);
    vec3 a = stalkBase;
    vec3 c = mix(stalkBase, bulbPos, .46) + vec3(0., stalkArc, .24);
    p = mix(mix(a, c, t), mix(c, bulbPos, t), t);
    vec2 h = heard(clamp(1. - t, 0., 1.), (1. - t) * .9);
    band = clamp(.2 + t * .6, 0., 1.);
    lit = (.016 + h.y * h.y * .85 + kick * .18 * t) * (.18 + .82 * t) * (.45 + .55 * seed);
    grain = .72 * max(unit, .52);
    hide *= (1. - smoothstep(.02, .22, insideMix));
  }

  vec3 rel = p - vec3(0., 0., 3.15);
  float zDist = max(.22, -rel.z);
  float near = fov / zDist;
  vec2 at = rel.xy * near;
  at.x /= aspect;
  gl_Position = vec4(at, 0., 1.);

  float focusDist = max(.3, 3.15 - bulbPos.z);
  float focus = abs(zDist - focusDist);
  soft = clamp(focus * 5.0 * unit, 0., 22. * unit);
  gl_PointSize = grain * 2. + soft * 2.;

  float area = grain / (grain + soft);
  tone = hue(band) * lit * area * area * 2.0 * (1. - rest * .35) * hide;
}
