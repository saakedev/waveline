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

uniform sampler2D prev, surfTex;
uniform vec4 forms;      // fromId, toId, morph, rest
uniform vec4 motion;     // flowT, wobble, jaw, eyeOpen
uniform vec4 state;      // blink, bandFreq, pull, burst
uniform vec4 cam;        // offX, offY, zoom, dripExtra
uniform vec2 aspectFit, eyeCenter;
uniform float dtStep, isTwins;

void main() {
  vec2 minDimVec = vec2(min(size.x, size.y));
  vec2 p = (((uv * 2. - 1.) * size / minDimVec) * aspectFit - cam.xy) / cam.z;
  float flowT = motion.x, pull = state.z, burst = state.w;

  vec2 curl = vec2(
    fbm2(p * 2.4 + vec2(0., flowT * .28)) - .5,
    fbm2(p * 2.4 + vec2(5.2, -flowT * .24)) - .5
  );
  vec2 vel = vec2(curl.x * .14, -.24 - .26 * fall(.2, -.6, p.y) + curl.y * .08);
  vel.y -= .28 * fall(-.1, -.65, p.y) * fall(.58, .05, abs(p.x));

  if (pull > .02) {
    vec2 toL = vec2(-eyeCenter.x, eyeCenter.y) - p;
    vec2 toR = vec2(eyeCenter.x, eyeCenter.y) - p;
    vec2 nearest = dot(toL, toL) < dot(toR, toR) ? toL : toR;
    vec2 dir = normalize(nearest + 1e-4);
    vel = mix(vel, dir * .46 + vec2(-dir.y, dir.x) * .20, pull * .82);
  }
  if (burst > .02) vel += normalize(p + vec2(0., .01)) * burst * 1.1;

  float stepK = clamp(dtStep, 0., .05) * (.55 + .45 * (1. - forms.w));
  vec2 uvVel = (vel * stepK * cam.z / aspectFit) * (minDimVec / size) * .5;
  vec2 sUV = clamp(uv - uvVel, vec2(.001), vec2(.999));

  vec2 px = 1. / vec2(textureSize(prev, 0));
  vec3 old = texture(prev, sUV).rgb * .56
           + texture(prev, clamp(sUV + vec2(0., -px.y * 1.6), 0., 1.)).rgb * .24
           + texture(prev, clamp(sUV + vec2(curl.x * px.x * 1.6, px.y * .9), 0., 1.)).rgb * .20;

  // Drips linger cleanly under the chin so "the drips stay" after a drop, while background decays fast to pure black!
  float dripHold = fall(-.18, -.70, p.y) * fall(.58, .08, abs(p.x)) * (.045 + cam.w * .055);
  float decay = mix(.87, .945, dripHold) * mix(1., .90, forms.w);
  old = max(vec3(0.), old * pow(max(decay, .5), max(dtStep * 60., .001)) - .005);

  vec4 s = texture(surfTex, uv);
  float rMask = 0.;
  vec3 fresh = evalBands(p, s, eyeCenter, flowT, state.y, pull, burst, state.x, forms.w, cam.w, isTwins, rMask);

  vec3 res = max(old, fresh * .68 + old * .22);
  float lum = max(res.r, max(res.g, res.b));
  if (lum > 1.35) res *= 1.35 / lum;
  color = vec4(res, 1.);
}
