#version 300 es
precision highp float;
in vec2 uv; out vec4 color;

//: common

// lam says how much each copy is turned and shrunk; into is where this moment of the fall starts.
uniform vec2 lam, into; uniform float part, wind, fold, rich;
// What it looked like before the drop, and how far the hole has eaten into it and the new pattern has grown inside.
uniform vec2 wasLam, wasInto; uniform float wasPart, wasFold, hole, born;
vec2 mul(vec2 a, vec2 b) { return vec2(a.x * b.x - a.y * b.y, a.x * b.y + a.y * b.x); }
void main() {
  vec2 p = (gl_FragCoord.xy * 2. - size) / min(size.x, size.y);
  vec3 sum = vec3(0.);
  vec2 lam_ = lam, into_ = into;
  float part_ = part, fold_ = fold;
  if (born < 3.) {
    // It is not a round hole but a tear: cracks run ahead of it, wander, and the pieces between them give way later.
    float len = length(p), px = 2. / min(size.x, size.y);
    vec2 dir = p / max(len, 1e-4), roam = p * 2.6 + wasInto * 3.;
    roam += (vec2(noise(roam * 1.7), noise(roam * 1.7 + 31.)) - .5) * .9;
    float crack = 1. - abs(2. * noise(dir * 2.1 + roam * .22 + wasLam * 9.) - 1.), chip = noise(roam) + .5 * noise(roam * 2.7) + .25 * noise(roam * 6.1);
    float pitch = clamp(noise(roam * .55 + 7.) * 1.5 - .25, 0., 1.);
    vec2 torn = heard(pitch, .02);
    float reach = pow(crack, 5.) * .95 + (chip - .85) * .5 + .12 * torn.y;
    float lip = len - reach * min(1., hole * 1.6) - hole * 1.25 + .1;
    float seed = born - len + (noise(roam * 1.3 + 50.) - .5) * .7 * min(1., born * 2.) + (crack - .5) * .3 * min(1., born * 2.);
    // As far as it really is, so the edge is one thin burning line wherever it runs.
    float edge_ = lip / max(fwidth(lip) / px, .35), rim_ = seed / max(fwidth(seed) / px, .35);
    float alive = smoothstep(0., .12, hole) * smoothstep(3., 2., hole);
    sum += (mix(hue(pitch), vec3(1.), .25) * (.004 / (abs(edge_) + .004)) * smoothstep(.12, .0, abs(edge_)) * smoothstep(.45, .1, abs(lip)) * (.5 + torn.y * 2.4)
      + hue(pitch) * .1 * exp(-max(0., edge_) * 24.) * step(0., edge_) * smoothstep(.45, .1, abs(lip)) * (.4 + torn.x)) * alive * smoothstep(.05, .2, len);
    sum += hue(1. - pitch) * (.0018 / (abs(rim_) + .0018)) * smoothstep(.09, 0., abs(rim_)) * smoothstep(.4, .1, abs(seed)) * smoothstep(.02, .12, len) * (.25 + torn.x) * smoothstep(0., .3, born) * smoothstep(2.4, 1., born);
    if (lip > 0.) {
      // Outside it the old pattern still stands, stretched towards the edge it is about to go over.
      p *= 1. - .55 * exp(-lip * 4.5) * smoothstep(0., .3, hole);
      lam_ = wasLam; into_ = wasInto; part_ = wasPart; fold_ = wasFold;
    } else if (seed < 0.) { color = vec4(sum, 1.); return; }
    else p *= 1. + .5 * exp(-seed * 5.);
  }
  vec2 w = mul(p, into_), dw = into_, half_ = lam_ * .5;
  float dark = 1.;
  vec2 z = half_;
  int n = 0;
  float out_ = 0.;
  for (; n < 52; n++) {
    dw = mul(lam_ + 2. * w, dw);
    w = mul(lam_, w) + mul(w, w);
    if (n < 25) continue;
    z = half_ + w;
    float r = length(z), slope = max(length(dw), 1e-9);
    // How far out this copy is: the centre is now, the edge is up to two seconds ago.
    float level_ = float(51 - n) + part_;
    float age = level_ * .075;
    float a = atan(z.y, z.x) / 6.2831853;
    float band = abs(fract(a * fold_ + .25 + wind) * 2. - 1.);
    band = clamp(band * .94 + .03, 0., 1.);
    // Rounded between one pitch and the next, so the petals bend instead of breaking.
    float key = band * 63.;
    vec2 h = heard((floor(key) + smoothstep(0., 1., fract(key))) / 63., age);
    // The newest and the oldest copies come and go softly.
    float seen = smoothstep(0., 3., float(52 - n) - 1. + part_) * smoothstep(float(27), float(21), level_);
    float ring = .3 + .34 * h.y + .1 * h.x;
    float d = (r - ring) / slope;
    // Copies smaller than a few dots pile up, so each gives less and the pile keeps its colour.
    float small = smoothstep(.004, .09, r / slope);
    float line = .0016 / (abs(d) + .0016);
    float halo = .02 / (abs(d) + .02);
    vec3 tone = hue(band) * mix(vec3(1.), hue(band), .45);
    sum += tone * dark * seen * mix(.22, 1., small) * (line * line * (.1 + h.y * h.y * 3.4 + h.x * .25) + halo * halo * h.y * h.y * .3);
    // Inside each ring hangs a sheet of dark glass, with the colour gathered along its rim.
    float inside = smoothstep(0., -.004, d);
    float rim = exp(-max(0., -d) / (.012 + .05 * h.x));
    sum += tone * dark * seen * inside * rim * (.012 + h.x * h.x * .32);
    // After a drop the hollows are not empty: the same edge hangs in there again and again, each time an earlier sound.
    if (rich > .01 && inside > 0. && r > .02) {
      float deep = log(ring / r) * 3.4 + .25 * sin(a * 6.2831853 * fold_ + wind * 9.);
      float nth = floor(deep + .5), off = abs(deep - nth) * r / 3.4 / slope;
      vec2 then = heard((floor(key) + smoothstep(0., 1., fract(key))) / 63., age + nth * .11);
      float veil = .0014 / (off + .0014);
      sum += hue(fract(band * .7 + nth * .17)) * dark * seen * rich * small * inside * step(.5, nth) * exp(-nth * .16)
        * (veil * veil * (.45 + then.x * 1.6 + then.y * then.y * 3.) + (.02 / (off + .02)) * .14 * (.35 + then.x));
    }
    dark *= 1. - inside * .55 * seen;
    if (r > 6.) { out_ = 1.; break; }
  }
  if (out_ > 0.) {
    // Between the copies the pattern is a surface, lit from one side like beaten metal.
    float r = length(z);
    float smooth_ = float(n) - log2(log(r) / log(6.));
    // Around some points the pattern hardly changes at all; dividing by that would burn a white hole.
    vec2 slope = mul(z, vec2(dw.x, -dw.y) / max(max(abs(dw.x), abs(dw.y)), 1e-30));
    slope /= max(length(slope), 1e-6);
    vec2 from = vec2(cos(time * .23), sin(time * .23));
    float facing = dot(slope, from) * .5 + .5;
    float level_ = float(51) - smooth_ + part_;
    float band = .5 + .5 * sin(level_ * .42 + chapter * 1.3 + centre * 2.);
    vec2 h = heard(band, clamp(level_ * .075, 0., 3.5));
    float edge = r * log(r) / max(length(dw), 1e-9);
    // Loud songs would fill it with light, and a sheet of light on every passing copy is a flash. So only its ridges
    // shine, close to the lace, and the open water between stays black.
    float relief = pow(facing, 9.) * .8 + pow(facing, 40.) * 2.6;
    sum += hue(band) * dark * relief * (.008 + h.x * h.x * .06 + h.y * h.y * .5) * smoothstep(0., .02, edge) * exp(-edge * 5.);
  }
  color = vec4(sum * (1. - rest * .35), 1.);
}
