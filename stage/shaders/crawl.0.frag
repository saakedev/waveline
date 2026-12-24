#version 300 es
precision highp float;

//: common

uniform vec4 lamps;
in vec2 qUv;
in vec2 segMeta;
flat in int partId;
in vec4 state;
in vec2 worldPos;
in vec2 dirVec;
in float alive;
in float scaleOut;
in float pedSeed;
in float altPlate;
in float restT;
out vec4 color;

// Dark oiled obsidian chitin with razor wet clearcoat specular — NO glowing white stripes!
vec3 shadeChitin(vec3 n, float band, float hit, float depthZ, float rough, float seamGlow) {
  vec3 viewDir = vec3(0., 0., 1.);
  vec3 l0 = normalize(vec3(lamps.xy - worldPos, .76));
  vec3 l1 = normalize(vec3(lamps.zw - worldPos, .62));
  vec3 h0 = normalize(l0 + viewDir);
  vec3 h1 = normalize(l1 + viewDir);

  float ndl0 = max(0., dot(n, l0));
  float ndl1 = max(0., dot(n, l1));
  float ndv = max(0., dot(n, viewDir));
  float fres = pow(1. - ndv, 3.8);

  // Tight razor clearcoat specular that catches curved bevels and glides dynamically as plates move!
  float specPow = mix(138., 42., rough);
  float sp0 = min(2.4, pow(max(0., dot(n, h0)), specPow) * 2.8);
  float sp1 = min(.62, pow(max(0., dot(n, h1)), specPow * .95) * .60);
  float broad = pow(max(0., dot(n, h0)), 14.) * .18 + pow(max(0., dot(n, h1)), 12.) * .04;

  // Slip smoothly into pure black behind the TV glass
  float depthFade = exp(-max(0., depthZ) * 1.85) * smoothstep(1.32, .12, depthZ);
  float lensWet = smoothstep(.16, -.10, depthZ);

  // Deep obsidian chitin — almost black in the body core!
  vec3 baseHue = mix(hue(.04), hue(.22), clamp(band * .45 + pedSeed * .35, 0., 1.));
  vec3 col = baseHue * (.011 + .085 * ndl0 + .018 * ndl1 + broad * .44);

  // Oily wet highlight ribbon — calm smoked rim instead of loud magenta
  vec3 specCol0 = mix(hue(.18 + band * .26), vec3(1.), .52);
  vec3 specCol1 = mix(hue(.68), vec3(1.), .40);
  col += specCol0 * (sp0 * .72 + fres * .24 * (.28 + ndl0));
  col += specCol1 * (sp1 * .42 + fres * .11 * (.2 + ndl1));

  // Pitch reaction lives ONLY in the rolled armour seams, bevel lip & joint rings!
  col += hue(band) * seamGlow * (.10 + hit * .76 + lensWet * .08);
  // Subtle specular shift when segment physically lifts
  col += specCol0 * hit * pow(max(0., dot(n, h0)), 68.) * .38;

  return col * depthFade;
}

void main() {
  float z = state.x;
  float hit = state.y;
  float band = segMeta.y;
  float blur = clamp(abs(z) * .38, .025, .42);

  // 0: Soft dark contact shadow under body & legs
  if (partId == 0) {
    float r = length(qUv * vec2(.88, 1.0));
    float a = smoothstep(1., .15, r) * .62 * alive * smoothstep(1.1, .02, z);
    color = vec4(0., 0., 0., a);
    return;
  }

  // 1: Dark pleated wet intersegmental membrane
  if (partId == 1) {
    float edge = smoothstep(1., .82 - blur, abs(qUv.y)) * smoothstep(1., .62, abs(qUv.x));
    float pleat = sin(qUv.x * 18. + pedSeed * 9.);
    vec3 n = normalize(vec3(qUv.x * .30, qUv.y * .92, sqrt(max(.06, 1. - qUv.y * qUv.y * .86))) + vec3(pleat * .26, 0., 0.));
    vec3 c = shadeChitin(n, band, hit, z + .10, .62, (.28 + .28 * pleat) * smoothstep(.08, .85, hit));
    c *= .45 + .55 * smoothstep(-.2, .9, pleat);
    float a = edge * alive;
    color = vec4(c * a * 1.5, a);
    return;
  }

  // 2..7: Smooth 3D cylindrical chitinous legs with rounded knuckles and razor dark claw
  if (partId >= 2 && partId <= 7) {
    int bone = partId <= 4 ? (partId - 2) : (partId - 5);
    float u = qUv.x * .5 + .5;
    float arch = (bone == 2 ? .22 : .09) * sin(u * 3.14159);
    float cy = qUv.y - arch;
    float taper = bone == 0 ? mix(.62, .42, u)
                : bone == 1 ? mix(.48, .32, u)
                : mix(.40, .06, pow(u, .86));
    float knuckle = .08 * exp(-u * u * 30.);
    float halfR = taper + knuckle;

    float endDist = max(0., abs(qUv.x) - .78) * 1.45;
    float d = length(vec2(endDist, cy)) - halfR;
    float a = smoothstep(blur * .46 + .055, -.05, d) * alive;
    if (a < .002) discard;

    float ny = clamp(cy / max(halfR, .02), -1., 1.);
    float nz = sqrt(max(.03, 1. - ny * ny));
    float nx = (qUv.x > .75 ? (qUv.x - .75) * 2. : qUv.x < -.75 ? (qUv.x + .75) * 2. : 0.) * .42;
    vec3 n = normalize(vec3(dirVec.x * nx - dirVec.y * ny, dirVec.y * nx + dirVec.x * ny, nz));

    float tipHook = bone == 2 ? smoothstep(.70, 1., u) : 0.;
    float jointRing = exp(-u * u * 22.) * .65 + exp(-pow((1. - u) * 7., 2.)) * .45;
    float legBand = clamp(band + (bone == 2 ? .14 : .0), 0., 1.);
    vec3 c = shadeChitin(n, legBand, hit, z + (bone == 0 ? .04 : 0.), .24, jointRing * .42 * smoothstep(.05, .8, hit));
    // Dim inner legs tucked inside tight bends so coils stay ominous
    c *= 1. - state.w * .75;
    c *= mix(1., .28, tipHook);
    if (bone == 2 && z < .18) {
      float tipGlint = exp(-dot(vec2(u - .92, cy) * vec2(14., 20.), vec2(u - .92, cy) * vec2(14., 20.)));
      c += mix(hue(.48), vec3(1.), .48) * tipGlint * (.18 + hit * .55) * smoothstep(.18, -.05, z);
    }
    color = vec4(c * a * 1.5, a);
    return;
  }

  // 8: Heavy wide rounded obsidian dorsal tergite armour shield!
  if (partId == 8) {
    vec2 p = qUv;
    float sx = p.x * (1. - .06 * p.y * p.y);
    float sy = p.y / max(.74, sqrt(max(.12, 1. - .22 * p.x * p.x * p.x * p.x)));
    float notch = smoothstep(.72, 1., p.x) * .05 * (1. - smoothstep(0., .55, abs(p.y)));
    float boxD = max(abs(sx) - (.90 - notch), abs(sy) - .86);
    float cornerR = .26;
    vec2 q = max(abs(vec2(sx, sy)) - vec2(.90 - cornerR, .86 - cornerR), 0.);
    float d = length(q) - cornerR + min(boxD, 0.) * .08;
    float a = smoothstep(blur * .42 + .045, -.045, d) * alive;
    if (a < .002) discard;

    // Rounded convex dome with twin lateral grooves, subtle median ridge (NO bright white center bar!) & thick rolled rim
    float ay = abs(sy);
    float dome = sqrt(max(.02, 1. - ay * ay * .72));
    float keel = .055 * exp(-ay * ay * 28.);
    float groove = -.10 * exp(-pow((ay - .42) * 9.5, 2.)) - .06 * exp(-pow((ay - .70) * 13., 2.));
    float rim = .14 * exp(-pow((ay - .81) * 10., 2.)) * smoothstep(1., .62, abs(sx));
    float lip = .13 * exp(-pow((p.x - .74) * 7.5, 2.)) - .18 * smoothstep(.54, 1., -p.x);
    float micro = (noise(vec2(worldPos * 24. + pedSeed * 17.)) - .5) * .06
                + (noise(vec2(p.x * 9., p.y * 26. + pedSeed * 5.)) - .5) * .05;

    float dHdY = -sy * .72 / max(.14, dome)
               - .055 * 56. * sy * exp(-ay * ay * 28.)
               + .20 * 9.5 * sign(sy) * (ay - .42) * exp(-pow((ay - .42) * 9.5, 2.))
               + .22 * 10. * sign(sy) * (ay - .81) * -1. * exp(-pow((ay - .81) * 10., 2.))
               + micro * 2.1;
    float dHdX = -p.x * .42 + .13 * 7.5 * (p.x - .74) * -1. * exp(-pow((p.x - .74) * 7.5, 2.)) + micro * 1.5;
    vec3 nLoc = normalize(vec3(-dHdX * .62, -dHdY * .78, 1.0));
    vec3 n = normalize(vec3(dirVec.x * nLoc.x - dirVec.y * nLoc.y, dirVec.y * nLoc.x + dirVec.x * nLoc.y, nLoc.z));

    // Deep under-lip occlusion shadow where this plate overlaps the next segment behind it
    float underShadow = smoothstep(-1., -.38, p.x) * .78 + .22;
    float seam = smoothstep(.64, .85, ay) * smoothstep(.98, .80, ay) * .92
               + exp(-pow((p.x - .75) * 7.5, 2.)) * .62
               + exp(-pow((ay - .42) * 12., 2.)) * .28;
    vec3 c = shadeChitin(n, band, hit, z, mix(.18, .28, altPlate), seam) * underShadow;

    // Tiny wet droplet catch-lights on dark carapace
    float dropN = noise(vec2(p.x * 16. + segMeta.x * 41., p.y * 12. + pedSeed * 31.));
    float wetBead = smoothstep(.89, .97, dropN) * dome * max(0., dot(n, normalize(vec3(lamps.xy - worldPos, .8))));
    c += mix(hue(.55), vec3(1.), .68) * wetBead * 1.15 * exp(-max(0., z) * 1.7);

    // Dark sculpted margin between overlapping armour tiles
    float borderDark = smoothstep(.05, -.15, d);
    c *= .38 + .62 * borderDark;
    color = vec4(c * a * 1.5, a);
    return;
  }

  // 9: Broad dark sculpted cephalic head shield with glossy ocelli eye clusters (NO forehead glow!)
  if (partId == 9) {
    vec2 p = qUv;
    float widen = mix(1.06, .76, smoothstep(-.2, .95, p.x));
    float d = length(vec2(p.x * .95, p.y / widen)) - .84;
    float a = smoothstep(blur * .4 + .04, -.04, d) * alive;
    if (a < .002) discard;

    float dome = sqrt(max(.05, 1. - dot(p, p) * .75));
    float brow = .14 * exp(-pow((abs(p.y) - .58) * 8., 2.)) * smoothstep(-.1, .6, p.x);
    float cleft = -.08 * exp(-p.y * p.y * 24.) * smoothstep(-.2, .8, p.x);
    vec3 nLoc = normalize(vec3(-p.x * .82, -p.y * .98 - sign(p.y) * brow * 2.2 - cleft * 2., dome));
    vec3 n = normalize(vec3(dirVec.x * nLoc.x - dirVec.y * nLoc.y, dirVec.y * nLoc.x + dirVec.x * nLoc.y, nLoc.z));
    // Slightly higher roughness on head dome to avoid a round white forehead sticker
    vec3 c = shadeChitin(n, band, hit, z, .34, smoothstep(.62, .86, length(p)) * .52);
    // Darker sinister skull tone
    c *= .68;

    // 4 tiny dark glossy ocelli per side
    float ey = abs(p.y) - .58;
    float ex = p.x - .22;
    float eyeD = min(
      min(length(vec2(ex - .07, ey - .05)), length(vec2(ex + .05, ey - .07))),
      min(length(vec2(ex - .06, ey + .06)), length(vec2(ex + .06, ey + .05)))
    );
    float eyeSpec = smoothstep(.048, .010, eyeD);
    c = mix(c, hue(.04) * .03 + mix(hue(.35), vec3(1.), .76) * (1.1 + hit * 1.1), eyeSpec * exp(-max(0., z) * 1.5));
    color = vec4(c * a * 1.5, a);
    return;
  }

  // 10: Curved glossy obsidian venomous forcipules (scythe fangs)
  if (partId == 10) {
    float u = qUv.x * .5 + .5;
    float bone = state.w;
    float arch = (bone > .5 ? .28 : .12) * sin(u * 3.14159);
    float cy = qUv.y - arch;
    float halfR = bone > .5 ? mix(.58, .05, pow(u, .8)) : mix(.70, .48, u);
    float endDist = max(0., abs(qUv.x) - .78) * 1.4;
    float d = length(vec2(endDist, cy)) - halfR;
    float a = smoothstep(blur * .35 + .04, -.04, d) * alive;
    if (a < .002) discard;

    float ny = clamp(cy / max(halfR, .02), -1., 1.);
    vec3 n = normalize(vec3(-dirVec.y * ny, dirVec.x * ny, sqrt(max(.04, 1. - ny * ny))));
    vec3 c = shadeChitin(n, .04, hit, z, .16, smoothstep(.2, .85, u) * bone * .38);
    if (bone > .5) c *= mix(1., .24, smoothstep(.55, .96, u));
    color = vec4(c * a * 1.5, a);
    return;
  }

  // 11, 12, 13: Beaded Antennae, Terminal Legs, and Dedicated Rest Feeler
  if (partId == 11 || partId == 12 || partId == 13) {
    float u = qUv.x * .5 + .5;
    bool isAntenna = partId == 11 || partId == 13;
    float bead = isAntenna ? (1. + .22 * sin(u * 3.14159) - .14 * exp(-pow((u - .02) * 10., 2.))) : 1.;
    float halfR = (isAntenna ? mix(.46, .34, u) : mix(.56, .12, pow(u, .9))) * bead;
    float endDist = max(0., abs(qUv.x) - .76) * 1.4;
    float d = length(vec2(endDist, qUv.y)) - halfR;
    float restBlur = partId == 13 ? .04 : blur * .42;
    float a = smoothstep(restBlur + .05, -.04, d) * alive;
    if (a < .002) discard;

    float ny = clamp(qUv.y / max(halfR, .02), -1., 1.);
    vec3 n = normalize(vec3(-dirVec.y * ny, dirVec.x * ny, sqrt(max(.05, 1. - ny * ny))));
    float rim = pow(1. - n.z, 2.6);
    float segBand = partId == 13 ? (.14 + restT * .65) : band;
    float fade = partId == 13 ? smoothstep(1.0, .06, restT) * .78 + .22 : 1.;
    vec3 c = shadeChitin(n, segBand, hit, z, partId == 13 ? .22 : .24, (isAntenna ? .32 : .24) * rim * (partId == 13 ? 1.35 : 1.));
    if (partId == 13) {
      float pulse = .45 + .55 * sin(time * .85 - restT * 5.2);
      c += mix(hue(.2 + restT * .5), vec3(1.), .30) * rim * (.18 + .16 * pulse) * fade;
      c *= .85 + .3 * fade;
    }
    color = vec4(c * a * 1.5, a);
    return;
  }

  discard;
}
