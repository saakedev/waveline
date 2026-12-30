#version 300 es
precision highp float;
in vec2 uv; out vec4 color;

//: common

const float PI = 3.14159265;
const float TAU = 6.28318530;
// `pow` of a number below zero is nothing at all on some graphics cards.
float sq(float x) { return x * x; }

// Spec-compliant falling step (avoids undefined behavior of smoothstep(hi, lo, x) in GLSL ES 3.00).
float fall(float hi, float lo, float x) {
  return 1. - smoothstep(lo, hi, x);
}
float fbm2(vec2 p) {
  return .62 * noise(p) + .38 * noise(mat2(1.65, 1.15, -1.15, 1.65) * p + 7.3);
}

// How far the bands and the eyes have run. Added up picture by picture: time multiplied by something that changes
// would race the faster the longer it has been on.
uniform vec2 gone;

// Compute psychedelic blacklight contour bands, counter-rotating eye spirals, and throat echoes from baked surf data.
vec3 evalBands(vec2 p, vec4 surf, vec2 eyeC, float flowT, float bandFreq, float pull, float burst, float blink, float restVal, float dripExtra, float isTwins, out float ridgeOut) {
  float h = surf.r;
  float ao = surf.g;
  float eyeMask = surf.b;
  float mouthMask = surf.a;
  ridgeOut = 0.;
  // Strict true-black mask: nothing renders outside the sculpted face & drips.
  float edgeMask = smoothstep(.018, .062, h);
  if (edgeMask < .002 && eyeMask < .02) return vec3(0.);

  // Slow marbled oil warp that never loops — stronger on forehead/cheeks, tighter near eyes/lips so face stays crisp.
  float featKeep = clamp(eyeMask + mouthMask + fall(.14, .02, length(p - vec2(0., -.11))) * .8, 0., 1.);
  float marbleAmt = mix(1.0, .34, featKeep);
  vec2 w = vec2(
    fbm2(p * 2.15 + vec2(flowT * .14, -flowT * .10)),
    fbm2(p * 2.15 + vec2(4.7 - flowT * .09, 2.3 + flowT * .12))
  ) - .5;
  w *= marbleAmt;

  // Build-up pulls bands inward and straight toward the two eyes.
  float eDistL = length(p - vec2(-eyeC.x, eyeC.y));
  float eDistR = length(p - vec2(eyeC.x, eyeC.y));
  float eDist = min(eDistL, eDistR);
  float dripZone = fall(-.22, -.88, p.y) * fall(.62, .05, abs(p.x)) * edgeMask;

  // Contour coordinate = 3D relief height + flowing lava phase + marbled warp + eye suction during build-up.
  float lavaFlow = -gone.x + p.y * (.50 + dripZone * 1.15);
  float phase = h * bandFreq + lavaFlow + (w.x * 1.25 + w.y * .95) * mix(1.0, .28, pull) + pull * eDist * 6.8;

  float fBand = fract(phase);
  // Crisp silk-screened 1960s blacklight bands with WIDE pure-black valleys between them (>= 58% black!).
  float duty = mix(.33, .19, pull);
  float edge = .042;
  float halfD = duty * .5;
  float bandMask = smoothstep(.5 - halfD - edge, .5 - halfD + edge, fBand)
                 * fall(.5 + halfD + edge, .5 + halfD - edge, fBand);
  float bevel = sin(clamp((fBand - (.5 - halfD)) / max(duty, .05), 0., 1.) * PI);
  bandMask *= .48 + .52 * bevel;

  // Low notes live low/outer near hue(0.); high notes shimmer high/near eyes near hue(1.).
  float bandId = fract(floor(phase) * .231 + h * .76 + clamp((p.y + .72) * .62, 0., 1.) * .42);
  // Music visibly travels along the bands downward off the chin and outward across the face.
  float age = clamp(max(0., .68 - p.y) * 1.15 + length(p) * .42 + abs(w.x) * .45, 0., 3.2);
  vec2 hd = heard(bandId, age);
  float played = hd.y * hd.y * 1.95 + hd.x * .35;
  played = played / (1. + played * .60);

  vec3 col = hue(fract(bandId * .95 + w.y * .22));
  // Subtle iridescent marbled ribbon highlight inside bright bands.
  float fine = smoothstep(.72, .96, sin(phase * TAU * 2. + w.x * 5.2));
  col = mix(col, hue(fract(bandId + .42)), fine * .32 * (1. - restVal * .7));

  // Steady base light keeps flash guard quiet while notes race vividly along every band.
  vec3 outCol = col * bandMask * (.44 + .58 * played);

  // Drop bursts dark cracks open right along the contour band seams!
  if (burst > .01) {
    float crack = fall(.18, .02, abs(fBand - .05)) * burst;
    outCol *= 1. - crack * .95;
    outCol += hue(fract(bandId + .5)) * fall(.042, .0, abs(fBand - .09)) * burst * .78;
  }

  // Hypnotic counter-rotating spiral irises inside deep shadowed eye sockets.
  if (eyeMask > .02) {
    float eyeSide = p.x < 0. ? -1. : 1.;
    vec2 eUV = (p - vec2(eyeSide * eyeC.x, eyeC.y)) / (isTwins > .5 ? .105 : .120);
    float r = max(length(eUV), .02);
    float ang = atan(eUV.y, eUV.x);
    float spin = gone.y * eyeSide;
    float sPhase = log(r) * 3.1 + (ang * 3. + spin) / TAU;
    float sBand = smoothstep(.05, .42, sin(sPhase * TAU));
    // Crisp dilated black pupil staring dead at the viewer.
    float pupil = smoothstep(.23 - pull * .07, .35 - pull * .07, r);
    // Dark sclera edge keeps the eye reading as an ominous almond eye.
    float scleraFade = fall(1.10, .72, r);
    vec2 eh = heard(clamp(.62 + .34 * fract(sPhase), 0., 1.), clamp(r * 1.4, 0., 2.5));
    vec3 eyeCol = hue(fract(.66 + .38 * fract(sPhase * 1.3) + w.x * .14));
    float irisRing = exp(-sq((r - .44) / .09)) * (.65 + .85 * eh.y);
    vec3 iris = (eyeCol * sBand * (.85 + .95 * eh.y) + hue(fract(.88 + .12 * eh.x)) * irisRing) * pupil * scleraFade;
    // Deep black border right under upper eyelid.
    float lidShadow = fall(.52, -.30, eUV.y);
    outCol = mix(outCol * .08, iris * (1.38 - restVal * .7) * (.42 + .58 * lidShadow), eyeMask * (1. - blink * .92));
  }

  // Singing mouth cavity: pitch-black throat with faint receding echoes of the mids.
  if (mouthMask > .04) {
    vec2 mh = heard(.48 + .15 * sin(p.x * 7.), clamp((1. - mouthMask) * .8, 0., 2.));
    float throat = fall(.82, .18, fract(length(p - vec2(0., -.37)) * 12. + flowT * 1.1));
    vec3 echo = hue(.08 + .24 * mh.x) * throat * (.03 + .24 * mh.y * mh.y) * mouthMask;
    outCol = mix(outCol * .04, echo, mouthMask * .96);
  }

  // Glossy vertical lava bands running down the dripping stalactites off the chin.
  if (dripZone > .05) {
    float dBand = fract(p.y * 4.4 - flowT * .72 + sin(p.x * 14.) * .85);
    float dLine = smoothstep(.30, .62, dBand) * fall(.95, .74, dBand);
    vec2 dh = heard(clamp(.05 + .25 * abs(p.x), 0., 1.), clamp(abs(p.y) * 1.25, 0., 3.));
    outCol += hue(fract(.04 + .26 * dLine + p.y * .15)) * dLine * dripZone * (.22 + .38 * dh.y) * (.65 + dripExtra * .55);
  }

  ridgeOut = bandMask * edgeMask;
  return outCol * ao * edgeMask;
}

uniform sampler2D surfTex, melted;
uniform vec4 forms;      // fromId, toId, morph, rest
uniform vec4 motion;     // flowT, wobble, jaw, eyeOpen
uniform vec4 state;      // blink, bandFreq, pull, burst
uniform vec4 cam;        // offX, offY, zoom, dripExtra
uniform vec4 plunge;     // active(0..1), eyeSide(-1/+1), oldForm, newForm
uniform vec2 aspectFit, eyeCenter;
uniform float isTwins;
uniform float ripple;

// The outline of the face goes on outward for ever, each one larger: the whole room is its echo.
// Every ring is the baked face again, read nearer to its middle, so this costs seven reads.
vec3 echoes(vec2 p, vec2 minDim, float mask) {
  vec3 sum = vec3(0.);
  vec2 middle = vec2(0., .04);
  for (int i = 0; i < 7; i++) {
    float turnBy = floor(ripple), at = float(i) + fract(ripple);
    float k = exp2(.1 + at * .44);
    float id = float(i) - turnBy;
    vec2 q = middle + (p - middle) * turn(.035 * at * sin(travel * .11 + at * .5)) / k;
    q.x += .012 * at * sin(q.y * 7. + travel * .6 + at);
    vec2 there = ((q * cam.z + cam.xy) / aspectFit * minDim / size + 1.) * .5;
    float h = texture(surfTex, there).r;
    float line = smoothstep(.004, .03, h) * (1. - smoothstep(.05, .2, h));
    float loud = heard(fract(id * .23 + .08), .04 * at).x;
    float here = smoothstep(0., .9, at) * (1. - smoothstep(5., 6.9, at));
    sum += hue(fract(id * .19 + .1)) * line * here * (.1 + .5 * loud) * mix(1., .62, at / 7.);
  }
  return sum * (1. - mask);
}

void main() {
  vec2 minDimVec = vec2(min(size.x, size.y));
  vec2 screenP = ((uv * 2. - 1.) * size / minDimVec) * aspectFit;
  vec2 p = (screenP - cam.xy) / cam.z;

  float flowT = motion.x;
  float restVal = forms.w;
  float blink = state.x;
  float pull = state.z;
  float burst = state.w;

  vec3 dripTrail = texture(melted, uv).rgb;
  vec3 dripGlow = dripTrail * .42 + texture(melted, clamp(uv + vec2(0., .006), 0., 1.)).rgb * .14;

  vec4 s = texture(surfTex, uv);
  float h = s.r, ao = s.g, eyeMask = s.b;
  float mask = smoothstep(.018, .085, h);
  vec3 col = vec3(0.);

  if (h > .016 || eyeMask > .02) {
    // 3D normal from just 2 neighboring texel fetches — ultra crisp & nearly free at 1080p!
    vec2 tx = 1. / vec2(textureSize(surfTex, 0));
    float hx = texture(surfTex, clamp(uv + vec2(tx.x * 1.4, 0.), 0., 1.)).r;
    float hy = texture(surfTex, clamp(uv + vec2(0., tx.y * 1.4), 0., 1.)).r;
    float normScale = 38. * cam.z;
    vec3 n = normalize(vec3((h - hx) * normScale, (h - hy) * normScale, 1.));
    vec3 view = normalize(vec3(-p * .28, 1.));

    // Two slowly moving lights: warm key + cool rim carving wet relief from pure black.
    float kAng = travel * .21 + sin(travel * .083) * .5;
    vec3 keyDir = normalize(vec3(.82 * sin(kAng), -.28 + .48 * cos(kAng * .7), .60));
    vec3 rimDir = normalize(vec3(-.85 * cos(travel * .15), .60 * sin(travel * .11 + 1.4), .22));

    float diffKey = max(0., dot(n, keyDir));
    float diffRim = max(0., dot(n, rimDir));
    float fresnel = pow(1. - max(0., dot(n, view)), 3.4);
    vec3 halfK = normalize(keyDir + view);
    vec3 halfR = normalize(rimDir + view);
    float specKey = pow(max(0., dot(n, halfK)), 44.) * .68 + pow(max(0., dot(n, halfK)), 12.) * .14;
    float specRim = pow(max(0., dot(n, halfR)), 24.) * .32;

    float ridgeMask = 0.;
    vec3 bands = evalBands(p, s, eyeCenter, flowT, state.y, pull, burst, blink, restVal, cam.w, isTwins, ridgeMask);

    vec3 keyCol = mix(hue(.16 + .08 * sin(travel * .17)), vec3(1.), .18);
    vec3 rimCol = hue(.78 + .1 * cos(travel * .13));
    vec3 bodyShade = (keyCol * diffKey * .055 + rimCol * (diffRim * .04 + fresnel * .12)) * mask * ao;
    vec3 litBands = bands * (.34 + .82 * diffKey + .28 * diffRim);
    vec3 wet = keyCol * specKey * (.22 + 1.05 * ridgeMask + .85 * eyeMask) * ao
             + rimCol * specRim * (.18 + .65 * fresnel) * ao;

    // Small sharp cornea glint (delicate so the spiral iris stays crisp and hypnotic!).
    if (eyeMask > .05) {
      float eyeSide = p.x < 0. ? -1. : 1.;
      vec2 gPos = (p - vec2(eyeSide * eyeCenter.x, eyeCenter.y)) / (isTwins > .5 ? .105 : .118) - vec2(.30 * sin(kAng), .32);
      wet += mix(keyCol, vec3(1.), .55) * exp(-dot(gPos, gPos) * 72.) * eyeMask * (1. - blink * .92) * 1.15;
    }
    col = (bodyShade + litBands + wet) * (1. - restVal * .32);
  }

  // Swirling dark vortex tunnel filaments during the drop plunge.
  if (plunge.x > .002) {
    float tP = plunge.x;
    vec2 eyeC = vec2(plunge.y * .24, .115);
    float ang = atan(p.y - eyeC.y, p.x - eyeC.x);
    float rad = max(length(p - eyeC), .02);
    float tunnel = sin(log(rad) * 11. - tP * 11. + sin(ang * 5.) * .55) * .5 + .5;
    float tunnelRing = smoothstep(.62, .95, tunnel) * smoothstep(.08, .32, tP) * fall(.98, .58, tP);
    col += hue(fract(ang / TAU + .3 + tP * .4)) * tunnelRing * .38 * smoothstep(.08, .32, rad);
    col *= .42 + .58 * fall(1.45, .35, rad);
  }

  col += echoes(p, minDimVec, max(mask, eyeMask)) * (1. - rest) * (1. - .6 * plunge.x * fall(1., .6, plunge.x));

  // Composite melted feedback drips underneath and lingering below the chin.
  col += dripGlow * mix(.48, .16, mask * .82);

  // Outer darkness vignette + clean black crush so >= 55% stays pure black.
  col *= .3 + .7 * fall(2.2, .7, length(screenP * vec2(.82, .92)));
  col = max(vec3(0.), col - .005);
  color = vec4(col, 1.);
}
