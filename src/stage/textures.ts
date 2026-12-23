// What the finished picture is printed on: a full-screen pass over any scene. An entry without a shader leaves it alone.
import { SCREEN } from './glsl';
import { MORE } from './textures2';

export interface Texture { id: string; name: string; frag: string }

// 1. Film — 16mm projection: gate weave, warm red-orange halation, clumpy living grain only in light, rare dust & scratches.
const FILM = `${SCREEN}
void main() {
  float f = mod(floor(time * 24.), 97.);
  // Gentle mechanical gate weave (stronger vertically like a 16mm claw).
  vec2 weave = vec2(
    sin(time * 1.73) * .8 + sin(time * 4.1) * .35 + (hash1(f * 1.13) - .5) * .9,
    sin(time * 2.31) * 1.2 + sin(time * 5.3) * .55 + (hash1(f * 2.71 + 9.) - .5) * 1.4
  ) * unit / size;
  vec2 p = uv + weave;

  // Rounded 16mm projector gate corners stay true black.
  vec2 gc = abs(uv - .5) * 2.;
  vec2 gr = max(gc - vec2(.945, .925), 0.);
  float gate = 1. - smoothstep(.032, .052, length(gr));
  if (gate <= 0.) { color = vec4(0., 0., 0., 1.); return; }

  vec3 base = samp(p);
  // Subtle emulsion softness from 4 close taps.
  vec2 s1 = vec2(1.45 * unit) / size;
  vec3 soft = base * .46 + (samp(p + vec2(s1.x, 0.)) + samp(p - vec2(s1.x, 0.)) + samp(p + vec2(0., s1.y)) + samp(p - vec2(0., s1.y))) * .135;

  // Dual-ring halation: warm crimson-amber scatter off the film base behind bright emulsion.
  vec3 hInner = vec3(0.), hOuter = vec3(0.);
  float rIn = 8.5 * unit;
  float rOut = 27. * unit;
  for (int i = 0; i < 8; i++) {
    float a = float(i) * .785398 + .39;
    vec2 d = vec2(cos(a), sin(a)) / size;
    vec3 c1 = samp(p + d * rIn);
    float l1 = max(0., luma(c1) - .20);
    hInner += c1 * l1;
    vec2 d2 = vec2(cos(a + .39), sin(a + .39)) / size;
    vec3 c2 = samp(p + d2 * rOut);
    float l2 = max(0., luma(c2) - .30);
    hOuter += c2 * l2;
  }
  vec3 hal = hInner * .12 * vec3(1.45, .42, .10) + hOuter * .095 * vec3(1.55, .26, .06);
  hal += mix(hInner, hOuter, .5) * .03;

  vec3 col = soft + hal;

  // Print film tone curve: rich warm midtones, subtle cool toe, creamy shoulder.
  float lum0 = luma(base);
  float lum = luma(col);
  float litMask = smoothstep(.01, .14, lum);
  col = mix(col, col * vec3(1.03, .97, .91) + col * col * vec3(.08, .02, -.05), litMask * .62);
  col = col / (1. + col * .16) * 1.15;

  // Slow projector lamp breath (well under 1 Hz).
  col *= 1. + .018 * sin(time * 2.9) + .012 * sin(time * 1.37);

  // Clumpy 16mm silver-halide grain at 24 fps, strictly where there is light.
  vec2 gp = uv * size / (1.75 * unit);
  vec2 gOff = vec2(hash1(f * 3.17), hash1(f * 7.91)) * 47.;
  float gFine = noise(gp + gOff) - .5;
  float gCoarse = noise(gp * .48 - gOff * .6) - .5;
  vec3 grain = vec3(
    gFine * .7 + gCoarse * .55,
    (noise(gp * 1.06 + gOff + 11.) - .5) * .62 + gCoarse * .42,
    (noise(gp * .94 + gOff - 17.) - .5) * .78 + gCoarse * .58
  );
  float grainEnv = smoothstep(.025, .18, lum) * (1.2 - .68 * clamp(lum, 0., 1.));
  col += grain * .22 * grainEnv;

  // Rare vertical emulsion scratch & floating gate dust — only visible against light/halation.
  vec2 vpx = uv * size / unit;
  float scrSlot = mod(floor(time * .35), 41.);
  float scrX = hash1(scrSlot * 13.7 + 4.) * (size.x / unit);
  float scrOn = step(.62, hash1(scrSlot * 3.3));
  float scrW = abs(vpx.x - (scrX + sin(vpx.y * .018 + time) * 2.2));
  float scrMask = scrOn * sstep(1.15, .18, scrW) * smoothstep(.22, .72, noise(vec2(vpx.y * .042, mod(time, 50.) * 2.2)));
  col = mix(col, col * .35 + vec3(.22, .18, .13) * litMask, scrMask * litMask * .82);

  for (int i = 0; i < 2; i++) {
    float ds = f * 3.1 + float(i) * 19.7;
    if (hash1(ds + 1.3) > .90) {
      vec2 dc = vec2(hash1(ds * 2.1), hash1(ds * 5.7)) * size / unit;
      vec2 dv = vpx - dc;
      float r = 2.0 + hash1(ds * 9.2) * 4.2;
      float hair = sstep(r, r * .25, length(dv * vec2(1., .42 + hash1(ds * 4.4))));
      col *= 1. - hair * .78 * smoothstep(.02, .18, lum0 + luma(hal) * 1.5);
    }
  }

  col *= gate * smoothstep(.003, .016, max(lum, max(col.r, max(col.g, col.b))));
  color = vec4(max(col, 0.), 1.);
}`;

// 2. Tube — real curved CRT: strong barrel glass, rounded bezel, slot shadow mask, brightness-modulated scanlines, phosphor glow.
const TUBE = `${SCREEN}
void main() {
  // Spherical barrel distortion.
  vec2 c = uv * 2. - 1.;
  float r2 = dot(c, c);
  vec2 k = c * (1. + .115 * r2 + .045 * r2 * r2);
  vec2 p = k * .5 + .5;

  // Curved dark glass bezel edge.
  vec2 be = abs(k);
  float corner = length(max(be - vec2(.86, .84), 0.));
  float bezel = 1. - smoothstep(.115, .14, corner);
  if (bezel <= 0. || p.x < 0. || p.x > 1. || p.y < 0. || p.y > 1.) {
    color = vec4(0., 0., 0., 1.); return;
  }

  // Edge convergence misregistration (red right, blue left toward outer glass).
  vec2 conv = (k * vec2(1., .4)) * .0042 * r2;
  vec3 raw;
  raw.r = samp(p + conv).r;
  raw.g = samp(p).g;
  raw.b = samp(p - conv).b;

  // Wide phosphor bloom & horizontal electron-beam spread.
  vec3 bloom = vec3(0.);
  vec2 px = unit / size;
  for (int i = -2; i <= 2; i++) {
    float fi = float(i);
    if (i != 0) {
      float w = i == -1 || i == 1 ? .25 : .13;
      bloom += samp(p + vec2(fi * 4.2, 0.) * px) * w;
      bloom += samp(p + vec2(fi * 2.2, fi * 2.2) * px) * (w * .5);
    }
  }
  vec3 src = raw * .86 + bloom * .38;
  float lum = luma(src);
  float localLum = max(lum, luma(bloom) * .9);

  // Scanlines whose width follows beam brightness: tight glowing slits in dark, swollen touching bands in highlights.
  vec2 vpx = p * size / unit;
  float linePitch = 4.2;
  float ly = fract(vpx.y / linePitch) - .5;
  float beamWidth = mix(.15, .52, pow(clamp(lum * 1.18, 0., 1.), .7));
  float scan = exp(-pow(abs(ly) / beamWidth, 2.35));
  scan = mix(scan, 1., smoothstep(.62, 1.0, lum) * .58);

  // Fine RGB aperture grille / slot mask (tighter pitch avoids vertical moire against Planet grains).
  float triad = 2.6;
  float colId = floor(vpx.x / triad);
  float mx = fract(vpx.x / triad);
  float my = fract((vpx.y + mod(colId, 2.) * triad * .8) / (triad * 1.6));
  float rSub = sstep(.38, .14, abs(mx - .18));
  float gSub = sstep(.38, .14, abs(mx - .50));
  float bSub = sstep(.38, .14, abs(mx - .82));
  float slotBridge = smoothstep(.04, .18, my) * sstep(.96, .82, my);
  vec3 mask = mix(vec3(.38), vec3(rSub, gSub, bSub) * 1.32 * (.72 + .28 * slotBridge), mix(.68, .32, smoothstep(.45, .95, lum)));

  vec3 col = src * scan * mask * 1.56;
  col += bloom * .26 * smoothstep(.05, .45, luma(bloom));

  // Curved glass internal reflection & faint upper-left room glint strictly over illuminated glass.
  float reflArc = exp(-sq(length(k - vec2(-.38, .48)) - .62) * 26.) * smoothstep(-.2, .9, -k.x + k.y * .6);
  float glassRim = pow(smoothstep(.42, 1., length(k)), 2.8) * .28;
  float glassLit = smoothstep(.02, .30, localLum);
  col += vec3(.58, .72, .88) * (reflArc * .13 + glassRim * .20) * glassLit;

  float edgeVig = 1. - .26 * r2 * r2;
  col *= bezel * edgeVig * smoothstep(.004, .018, localLum);
  color = vec4(clamp(col, 0., 1.), 1.);
}`;

// 3. Tape — worn VHS: delayed smeared chroma, wandering tracking band, hit-driven line jitter, oxide dropouts.
const TAPE = `${SCREEN}
vec3 toYIQ(vec3 c) {
  return vec3(
    dot(c, vec3(.299, .587, .114)),
    dot(c, vec3(.596, -.274, -.322)),
    dot(c, vec3(.211, -.523, .312))
  );
}
vec3 fromYIQ(vec3 y) {
  return vec3(
    y.x + .956 * y.y + .621 * y.z,
    y.x - .272 * y.y - .647 * y.z,
    y.x - 1.106 * y.y + 1.703 * y.z
  );
}
void main() {
  vec2 vpx = uv * size / unit;
  float lineY = floor(vpx.y / 2.4);
  float pxX = unit / size.x;
  float f24 = mod(floor(time * 24.), 67.);
  float f18 = mod(floor(time * 18.), 53.);

  // Wandering tracking band + head-switch distortion at very bottom.
  float bandY = fract(time * .068 + sin(time * .17) * .11);
  float bd = abs(uv.y - bandY);
  bd = min(bd, 1. - bd);
  float track = sstep(.085, .012, bd);
  float headSwitch = sstep(.038, 0., uv.y);

  // Horizontal line jitter: gentle tape flutter + sharp horizontal tear on hits.
  float jitterAmp = (hits.x * 14. + kick * 10. + hits.y * 4.) * smoothstep(.22, .95, noise(vec2(lineY * .12, f24 * .7)));
  float flutter = (noise(vec2(lineY * .16, mod(time, 40.) * 9.)) - .5) * 2.4;
  float trackTear = track * (sin(vpx.y * .16 + time * 9.) * 6. + (hash1(lineY + f24 * 1.7) - .5) * 18.);
  float headTear = headSwitch * (1. - uv.y / .038) * (12. + sin(time * 6.) * 6.) * (hash1(lineY * 1.3 + f24 * .9) - .35);
  float shiftX = (flutter + jitterAmp * (hash1(lineY + f24 * 2.3) - .5) + trackTear + headTear) * pxX;

  vec2 p = vec2(uv.x + shiftX, uv.y);
  vec3 c0 = samp(p);
  vec3 yiq0 = toYIQ(c0);

  // Luma edge sharpening (classic VCR edge enhancer).
  float yL = toYIQ(samp(p - vec2(2.4 * pxX, 0.))).x;
  float yR = toYIQ(samp(p + vec2(2.4 * pxX, 0.))).x;
  float ySharp = max(0., yiq0.x * 1.24 - (yL + yR) * .12);

  // Delayed & smeared chroma (color-under trails rightward ~10-22 virtual px).
  vec2 iq = vec2(0.);
  float wSum = 0.;
  for (int i = 0; i < 6; i++) {
    float fi = float(i);
    float dx = (-3. - fi * 4.2 - track * 5.) * pxX;
    float w = exp(-fi * .28);
    vec3 sy = toYIQ(samp(p + vec2(dx, 0.)));
    iq += sy.yz * w;
    wSum += w;
  }
  iq /= wSum;
  // Chroma phase wobble inside tracking band.
  float phase = track * .9 * sin(time * 3.1 + uv.y * 28.);
  iq = turn(phase) * iq;
  iq *= mix(1.25, .42, track * .75);
  // Subtle rainbow artifact strictly on crisp high-contrast edges (never in smooth bloom!).
  float edge = smoothstep(.05, .28, abs(yL - yR));
  iq += vec2(sin(vpx.x * .65 + vpx.y * .15), cos(vpx.x * .65 - vpx.y * .15)) * edge * .10;

  vec3 col = max(vec3(0.), fromYIQ(vec3(ySharp, iq)));

  // Soft analog horizontal scanline shading.
  float sl = .9 + .1 * cos(vpx.y * 2.65);
  col *= sl;

  // Fine horizontal tape grain & tracking snow strictly where real signal exists (keeps faint bloom clean).
  float sig = smoothstep(.055, .24, max(ySharp, max(c0.r, max(c0.g, c0.b))));
  float tNoise = hash(vec2(mod(floor(vpx.x * .35), 251.), mod(lineY + f24 * 3.7, 197.))) - .5;
  col += vec3(tNoise * .085) * sig;
  float trackSnow = track * step(.74, hash(vec2(mod(floor(vpx.x / 5.5), 211.), mod(lineY + f24 * 5.3, 173.)))) * sig;
  col = mix(col, vec3(.88, .90, .94) * (.55 + .45 * hash1(lineY)), trackSnow * .88);

  // Brief horizontal oxide dropouts over lit regions.
  float dy = mod(floor(vpx.y / 2.0), 307.);
  float dHit = step(.985, hash1(dy * 1.7 + f18 * 3.1));
  float dStart = hash1(dy * 3.7 + f18 * 1.9) * size.x / unit;
  float dLen = 18. + hash1(dy * 5.1 + f18) * 52.;
  float dMask = dHit * step(dStart, vpx.x) * step(vpx.x, dStart + dLen);
  col = mix(col, vec3(.92, .92, .95) * (.7 + .3 * hash1(mod(floor(vpx.x * .2), 97.) + f18)), dMask * sig * .85);

  // Subtle faded VHS lift only in strong picture regions; true black & deep fade stay pure black.
  col = col * (1. - .07 * sig) + vec3(.01, .009, .015) * sig;
  col *= smoothstep(.008, .032, max(ySharp, luma(col)));
  color = vec4(clamp(col, 0., 1.), 1.);
}`;

// 4. Wall — concert LED video wall: round SMD lamps with dark gaps, per-lamp variance, tiled cabinet panels.
const WALL = `${SCREEN}
void main() {
  vec2 vpx = uv * size / unit;
  float pitch = 9.6;
  float panelCount = 10.;

  vec2 cell = floor(vpx / pitch);
  vec2 panel = floor(cell / panelCount);
  vec2 inPanel = mod(cell, panelCount);
  vec2 f = fract(vpx / pitch) - .5;

  // Panel-to-panel calibration differences: visible warm/cool tint, brightness & dark cabinet seam.
  float pHash = hash(panel + 13.1);
  vec3 pGain = mix(vec3(.88, .92, 1.04), vec3(1.08, .98, .90), pHash) * (.84 + .28 * hash(panel + 3.7));
  float seamX = step(.01, inPanel.x) + step(inPanel.x, panelCount - 1.01) - 1.;
  float seamY = step(.01, inPanel.y) + step(inPanel.y, panelCount - 1.01) - 1.;
  float isSeam = 1. - seamX * seamY;
  float panelSeam = 1. - .18 * isSeam;

  // Sample strictly from the lamp center so every lamp shows one solid colour.
  vec2 cellUv = (cell + .5) * pitch * unit / size;
  vec3 lamp = samp(cellUv);
  float lum = luma(lamp);

  // Per-lamp variation + occasional slightly tired diode.
  float lHash = hash(cell + 41.7);
  float tired = mix(1., .52, step(.99, lHash));
  vec3 lampCol = lamp * pGain * tired * (.90 + .19 * hash(cell + 7.3));
  lampCol *= mix(vec3(1.), vec3(1.05, .96, .98), hash(cell + 91.2));

  // Round LED dome with dark matte shroud gap.
  float r = length(f) * 2.;
  float radius = mix(.60, .77, smoothstep(.05, .85, lum)) * panelSeam;
  float aa = .085;
  float dotShape = sstep(radius + aa, radius - aa, r);

  // Domed optical lens core + faint internal 3-diode SMD structure.
  float rn = min(r / max(radius, .01), 1.);
  float dome = sqrt(max(0., 1. - rn * rn));
  vec3 core = lampCol * (1.35 + 1.05 * dome * dome);
  float subR = sstep(.42, .05, length(f - vec2(-.14, .08)));
  float subG = sstep(.42, .05, length(f - vec2(.14, .08)));
  float subB = sstep(.42, .05, length(f - vec2(0., -.13)));
  vec3 smd = mix(vec3(1.), vec3(subR, subG, subB) * 1.38 + .35, smoothstep(.08, .72, lum) * .30);
  vec3 col = core * smd * dotShape;

  // Faint bezel lip reflection around each lit lamp.
  float bezelRing = exp(-sq(r - (radius + .13)) * 42.) * smoothstep(.04, .55, lum);
  col += lampCol * bezelRing * .26;

  // Subtle spill from bright neighboring lamps onto the matte shroud between them.
  vec3 nb = (samp(cellUv + vec2(pitch * unit / size.x, 0.)) + samp(cellUv - vec2(pitch * unit / size.x, 0.)) +
             samp(cellUv + vec2(0., pitch * unit / size.y)) + samp(cellUv - vec2(0., pitch * unit / size.y))) * .25;
  col += nb * (1. - dotShape) * smoothstep(.08, .75, luma(nb)) * .16;

  // Subtle dark hairline recess right between cabinet panels.
  vec2 pf = fract(vpx / (pitch * panelCount));
  float cabinetGap = smoothstep(.0, .014, pf.x) * smoothstep(.0, .014, 1. - pf.x) *
                     smoothstep(.0, .014, pf.y) * smoothstep(.0, .014, 1. - pf.y);
  col *= .42 + .58 * cabinetGap;

  // True black stays strictly black.
  col *= smoothstep(.003, .015, max(lum, luma(nb)));
  color = vec4(clamp(col, 0., 1.), 1.);
}`;

// 5. Print — four-colour halftone on black: rosette angles (15°, 75°, 0°, 45°), misregistration, crisp ink dots.
const PRINT = `${SCREEN}
float plate(vec2 vpx, float angle, float pitch, vec2 misreg, int ch) {
  mat2 rot = turn(angle);
  mat2 irot = turn(-angle);
  vec2 gp = rot * (vpx + misreg) / pitch;
  vec2 cell = floor(gp);
  vec2 f = fract(gp) - .5;
  vec2 sampleUv = (irot * (cell + .5) * pitch - misreg) * unit / size;
  vec3 c = samp(sampleUv);
  float val = ch == 0 ? c.r : (ch == 1 ? c.g : (ch == 2 ? c.b : max(0., luma(c) - .40) * 1.65));
  float inkNoise = (noise(vpx * .52 + float(ch) * 13.) - .5) * .045;
  float rad = sqrt(clamp(val, 0., 1.)) * .60;
  float aa = .07;
  float d = length(f) + inkNoise * smoothstep(.05, .3, val);
  return sstep(rad + aa, rad - aa, d) * step(.022, val);
}
void main() {
  vec2 vpx = uv * size / unit;
  float pitch = 8.8;

  // Classic screenprint rosette angles: 15°, 75°, 0°, 45° with visible plate misregistration.
  float dR = plate(vpx, .2618, pitch, vec2(1.9, -.85), 0);
  float dG = plate(vpx, 1.3090, pitch, vec2(-.45, .62), 1);
  float dB = plate(vpx, 0.0, pitch, vec2(-1.75, 1.35), 2);
  float dK = plate(vpx, .7854, pitch * .92, vec2(.7, 1.15), 3);

  vec3 col = vec3(dR * 1.16, dG * 1.12, dB * 1.18);
  col += vec3(.95, .93, .89) * dK * .64;

  // Paper tooth visible only inside printed ink dots.
  float tooth = .86 + .25 * noise(vpx * .82);
  float hasInk = smoothstep(.01, .15, max(dR, max(dG, max(dB, dK))));
  col *= mix(1., tooth, hasInk);

  color = vec4(clamp(col, 0., 1.), 1.);
}`;

// 6. Etch — copperplate/silver engraving: sweeping contour lines following shape gradients, thickening with light, silver on black.
const ETCH = `${SCREEN}
void main() {
  vec2 px = unit / size;
  vec2 vpx = uv * size / unit;

  vec3 tintSrc = samp(uv);
  float c0 = luma(tintSrc);
  float g1 = 3.8, g2 = 9.0;
  float rL = luma(samp(uv - vec2(g1, 0.) * px));
  float rR = luma(samp(uv + vec2(g1, 0.) * px));
  float rD = luma(samp(uv - vec2(0., g1) * px));
  float rU = luma(samp(uv + vec2(0., g1) * px));

  float wL = luma(samp(uv - vec2(g2, 0.) * px));
  float wR = luma(samp(uv + vec2(g2, 0.) * px));
  float wD = luma(samp(uv - vec2(0., g2) * px));
  float wU = luma(samp(uv + vec2(0., g2) * px));

  float dL = luma(samp(uv + vec2(g1, g1) * px * .85));
  float dR = luma(samp(uv + vec2(-g1, g1) * px * .85));
  float dB = luma(samp(uv + vec2(g1, -g1) * px * .85));
  float dC = luma(samp(uv + vec2(-g1, -g1) * px * .85));

  float avg = (c0 * 2. + rL + rR + rD + rU + (wL + wR + wD + wU) * .9 + (dL + dR + dB + dC) * .65) / 12.2;

  vec2 grad = vec2((rR - rL) + (wR - wL) * 1.5, (rU - rD) + (wU - wD) * 1.5);
  float gMag = length(grad);
  float ang = (gMag > 1e-4 ? atan(grad.y, grad.x) : 0.) + 1.570796;
  float w0 = .5 + .5 * cos(2. * ang);
  float w1 = .5 + .5 * cos(2. * (ang - 1.0472));
  float w2 = .5 + .5 * cos(2. * (ang - 2.0944));
  float wSum = w0 + w1 + w2 + 1e-4;
  w0 /= wSum; w1 /= wSum; w2 /= wSum;

  float wob = (noise(vpx * .042) - .5) * .85;
  float sp = 5.0;
  float h0 = abs(fract((vpx.y + wob) / sp) - .5) * 2.;
  float h1 = abs(fract(((turn(1.0472) * vpx).y + wob) / sp) - .5) * 2.;
  float h2 = abs(fract(((turn(2.0944) * vpx).y + wob) / sp) - .5) * 2.;
  float dirWave = h0 * w0 + h1 * w1 + h2 * w2;

  // Sweeping topographic contour engraving lines directly hug shape gradients.
  float contourPhase = abs(fract(avg * 11.5 + wob * .07) - .5) * 2.;
  float contourMix = smoothstep(.012, .11, gMag);
  float lineDist = mix(dirWave, mix(dirWave, contourPhase, .68), contourMix);

  // Brightness thickens the cut silver line.
  float ton = clamp(mix(avg, c0, .38) * 1.48, 0., 1.);
  float width = mix(.09, .78, pow(ton, .74));
  float aa = .095;
  float primary = sstep(width + aa, width - aa, lineDist) * smoothstep(.018, .055, ton);

  // Cross-hatch burin cuts emerge in bright highlights.
  float crossWave = abs(fract(((turn(.7854) * vpx).y - wob * .6) / 4.8) - .5) * 2.;
  float crossWidth = smoothstep(.28, .92, ton) * .58;
  float crossLine = sstep(crossWidth + .1, crossWidth - .1, crossWave) * smoothstep(.28, .44, ton);

  float ridge = smoothstep(.04, .34, gMag) * .32;
  float silver = clamp(primary * 1.08 + crossLine * .64 + ridge * primary, 0., 1.28);

  vec3 silverCol = vec3(.88, .91, .97);
  vec3 origHue = tintSrc / max(c0, .06);
  vec3 ink = mix(silverCol, clamp(origHue, .2, 1.35) * silverCol, .14);
  vec3 col = ink * silver * (.32 + 1.08 * ton);

  col *= smoothstep(.012, .05, max(c0, avg));
  color = vec4(clamp(col, 0., 1.), 1.);
}`;

// 7. Glyph — invented alphabet signs of growing density (no fonts, pure SDF geometry).
const GLYPH = `${SCREEN}
float seg(vec2 p, vec2 a, vec2 b) {
  vec2 pa = p - a, ba = b - a;
  float h = clamp(dot(pa, ba) / max(dot(ba, ba), 1e-5), 0., 1.);
  return length(pa - ba * h);
}
float ring(vec2 p, float r) { return abs(length(p) - r); }
float rune(vec2 p, int lvl, float var) {
  if (var > .5 && lvl < 9) p.x = -p.x;
  float d = 10.;
  if (lvl <= 0) return 10.;
  if (lvl == 1) {
    d = length(p) - .055;
  } else if (lvl == 2) {
    d = min(seg(p, vec2(0., -.24), vec2(0., .16)), length(p - vec2(0., .30)) - .045);
  } else if (lvl == 3) {
    d = min(seg(p, vec2(-.23, -.17), vec2(.0, .25)), seg(p, vec2(.0, .25), vec2(.23, -.17)));
    if (var > .35) d = min(d, length(p - vec2(0., -.24)) - .038);
  } else if (lvl == 4) {
    d = min(seg(p, vec2(-.23, -.29), vec2(.23, .29)), seg(p, vec2(-.22, .05), vec2(.20, .05)));
    d = min(d, length(p - vec2(-.19, .26)) - .042);
  } else if (lvl == 5) {
    d = min(seg(p, vec2(-.19, -.32), vec2(-.19, .30)), seg(p, vec2(-.19, .30), vec2(.21, .12)));
    d = min(d, seg(p, vec2(-.26, -.06), vec2(.22, -.06)));
    d = min(d, length(p - vec2(.19, -.26)) - .045);
  } else if (lvl == 6) {
    vec2 ap = abs(p);
    d = abs(ap.x * 1.15 + ap.y - .34);
    d = min(d, seg(p, vec2(0., -.35), vec2(0., .35)));
    d = min(d, length(p) - .06);
  } else if (lvl == 7) {
    d = min(ring(p, .26), seg(p, vec2(-.31, 0.), vec2(.31, 0.)));
    d = min(d, seg(p, vec2(0., -.36), vec2(0., .36)));
    d = min(d, length(p - vec2(.22, .26)) - .04);
  } else if (lvl == 8) {
    vec2 ap = abs(p);
    d = min(ring(p, .29), abs(ap.x + ap.y - .35));
    d = min(d, min(seg(p, vec2(-.33, -.12), vec2(.33, -.12)), seg(p, vec2(-.33, .12), vec2(.33, .12))));
    d = min(d, seg(p, vec2(0., -.38), vec2(0., .38)));
  } else {
    vec2 ap = abs(p);
    float box = max(ap.x - .31, ap.y - .35);
    d = min(abs(box), ring(p, .16) - .03);
    d = min(d, seg(p, vec2(-.30, -.32), vec2(.30, .32)));
    d = min(d, seg(p, vec2(-.30, .32), vec2(.30, -.32)));
    d = min(d, length(p) - .09);
  }
  return d;
}
void main() {
  vec2 vpx = uv * size / unit;
  vec2 cellSize = vec2(12.2, 14.2);
  vec2 cell = floor(vpx / cellSize);
  vec2 f = fract(vpx / cellSize) - .5;
  vec2 lp = f * vec2(1., 1.16);

  vec2 cellUv = (cell + .5) * cellSize * unit / size;
  vec3 c = samp(cellUv);
  float lum = luma(c);

  if (lum < .016) { color = vec4(0., 0., 0., 1.); return; }

  int lvl = int(clamp(floor(pow(lum, .68) * 10.), 0., 9.));
  float h = hash(cell + 17.3);
  float drift = h > .86 ? mod(floor(time * .45 + h * 11.), 29.) : 0.;
  float var = hash(cell + vec2(drift * 3.1, 7.9));
  if (h > .82) lp = vec2(lp.y, -lp.x) * (lvl == 9 ? 1. : .92);

  float d = rune(lp, lvl, var);
  float thick = mix(.074, .110, smoothstep(.18, .88, lum));
  float stroke = sstep(thick + .038, thick - .015, d);
  float glow = exp(-max(0., d) * 8.5) * .36;

  vec3 col = c * (stroke * 2.15 + glow);
  col += mix(c, vec3(1.), .28) * stroke * smoothstep(.45, .95, lum) * .48;
  color = vec4(clamp(col, 0., 1.), 1.);
}`;

// 8. Glass — architectural reeded/fluted glass: vertical flutes bending & repeating what's behind, bright caustic edges.
const GLASS = `${SCREEN}
void main() {
  vec2 vpx = uv * size / unit;
  float pxX = unit / size.x;
  float pxY = unit / size.y;
  float fluteW = 26.;

  float id = floor(vpx.x / fluteW);
  float fx = fract(vpx.x / fluteW) - .5;
  float nx = fx * 2.;

  // Tiny cast-glass vertical surface waviness unique to each reed.
  float wobble = (noise(vec2(id * 3.7, vpx.y * .018)) - .5) * .12;
  float bend = nx * (.70 + .30 * nx * nx) + wobble;

  // Cylindrical lens refraction: pulls adjacent content inward and repeats strips across flute curves.
  float shiftX = -bend * fluteW * .86 * pxX;
  float shiftY = (noise(vec2(id * 11.3, vpx.y * .012)) - .5) * 4. * pxY;
  vec2 rp = vec2(uv.x + shiftX, uv.y + shiftY);

  // Subtle chromatic edge dispersion through thick glass flutes.
  float disp = nx * abs(nx) * 2.8 * pxX;
  vec3 c;
  c.r = samp(rp + vec2(disp, 0.)).r;
  c.g = samp(rp).g;
  c.b = samp(rp - vec2(disp, 0.)).b;

  // Slight internal glass softness vertically.
  vec3 vSoft = (samp(rp + vec2(0., 3.2 * pxY)) + samp(rp - vec2(0., 3.2 * pxY))) * .5;
  c = mix(c, vSoft, .24);

  // Broad sample behind this flute powers bright vertical caustic edges (unlit flutes stay pure black).
  vec3 behind = (samp(uv) + samp(vec2(uv.x + 9. * pxX, uv.y)) + samp(vec2(uv.x - 9. * pxX, uv.y))) / 3.;
  float bLum = max(luma(c), luma(behind));

  // Specular ridge & valley groove highlights between vertical flutes.
  float edgeGroove = pow(abs(nx), 6.5);
  float specularLeft = exp(-sq((nx + .76) * 6.5));
  float specularRight = exp(-sq((nx - .82) * 8.5)) * .62;
  float valleyDark = 1. - smoothstep(.86, 1., abs(nx)) * .54;

  vec3 glassTint = vec3(.93, .98, 1.0);
  vec3 col = c * glassTint * valleyDark;
  float edgeLight = specularLeft * .62 + specularRight * .50 + edgeGroove * .30;
  col += mix(behind, glassTint * bLum, .50) * edgeLight * smoothstep(.015, .18, bLum);

  col *= smoothstep(.003, .016, bLum);
  color = vec4(clamp(col, 0., 1.), 1.);
}`;

// 9. Mirror — optical kaleidoscope: 6 or 8 segments changing smoothly with chapter, invisible seams.
const MIRROR = `${SCREEN}
vec3 kaleido(vec2 d, float seg, float twist) {
  float r = length(d);
  float a = (r > 1e-5 ? atan(d.y, d.x) : 0.) + twist;
  float sector = 6.2831853 / seg;
  a = mod(a, sector * 2.);
  if (a > sector) a = sector * 2. - a;
  vec2 p = vec2(cos(a), sin(a)) * (r * .92);
  vec2 aspect = vec2(size.y / size.x, 1.);
  vec2 uvOut = vec2(.5) + p * aspect;
  uvOut = abs(mod(uvOut + 1., 2.) - 1.);
  return samp(uvOut);
}
void main() {
  float ch = floor(chapter);
  float cf = smoothstep(.18, .82, fract(chapter));
  float segA = mod(ch, 2.) < .5 ? 6. : 8.;
  float segB = mod(ch + 1., 2.) < .5 ? 6. : 8.;

  vec2 cenA = vec2(sin(ch * 2.399) * .055, cos(ch * 1.713) * .04);
  vec2 cenB = vec2(sin((ch + 1.) * 2.399) * .055, cos((ch + 1.) * 1.713) * .04);
  vec2 cen = mix(cenA, cenB, cf);

  vec2 d = (uv - (.5 + cen)) * vec2(size.x / size.y, 1.);
  float twist = travel * .045 + sin(time * .11) * .08;

  vec3 mA = kaleido(d, segA, twist);
  vec3 mB = cf > .001 ? kaleido(d, segB, twist + .19) : mA;
  vec3 col = mix(mA, mB, cf);

  // Faint second-surface glass mirror reflection ghost for real optical mirror depth.
  vec2 d2 = d * .985 + vec2(.006, -.004);
  vec3 ghost = kaleido(d2, segA, twist + .008);
  col = col * vec3(.96, .985, 1.0) + ghost * .08;

  // Soften the optical vertex pole and gently tame overlapped lobe brightness.
  float pole = smoothstep(0., .045, length(d));
  col *= (.82 + .18 * pole) * .76;
  color = vec4(clamp(col, 0., 1.), 1.);
}`;

// 10. Prism — real 7-band radial spectral dispersion growing boldly with distance from centre and hits.
const PRISM = `${SCREEN}
vec3 spectrum(float t) {
  // Narrower spectral bands give vivid continuous rainbow separation through flint glass.
  vec3 c;
  c.r = smoothstep(.52, .88, t) + sstep(.20, .0, t) * .45;
  c.g = smoothstep(.18, .48, t) * sstep(.80, .52, t) * 1.25;
  c.b = sstep(.50, .14, t);
  return c;
}
void main() {
  vec2 d = uv - .5;
  vec2 da = d * vec2(size.x / size.y, 1.);
  float r = length(da);

  // Dispersion fans out radially with distance from center, flaring vividly on hits.
  float punch = 1. + hits.x * 1.55 + kick * 1.35 + hits.y * .75 + drop * .75;
  float spread = (.042 + .058 * pow(r, 1.15)) * pow(r, 1.05) * punch;
  float bend = 1. + r * r * (.06 + kick * .045);

  vec3 acc = vec3(0.);
  vec3 wSum = vec3(0.);
  for (int i = 0; i < 7; i++) {
    float t = float(i) / 6.;
    float off = (t - .5) * 2. * spread;
    vec2 sp = .5 + d * (bend + off);
    vec3 sw = spectrum(t);
    acc += samp(sp) * sw;
    wSum += sw;
  }
  vec3 col = acc / max(wSum, vec3(1e-4));

  // Crisp subtle anchor sample near dead center keeps the subject readable.
  float sharpMix = sstep(.24, .02, r) * .45;
  col = mix(col, samp(uv), sharpMix);

  // Slight luminous prismatic boost on outer refracted rays.
  col *= 1. + smoothstep(.12, .58, r) * (.22 + .12 * kick);

  color = vec4(clamp(col, 0., 1.), 1.);
}`;

// 11. Thermal — heat camera using hue() by brightness, soft bolometer optics & living sensor noise.
const THERMAL = `${SCREEN}
void main() {
  vec2 px = unit / size;
  vec2 vpx = uv * size / unit;

  // Soft thermal lens blur (9-tap disc) + small sharp core so subject stays legible.
  vec3 c0 = samp(uv);
  vec3 sum = c0 * .22;
  float r1 = 4.2, r2 = 9.5;
  sum += (samp(uv + vec2(r1, 0.) * px) + samp(uv - vec2(r1, 0.) * px) + samp(uv + vec2(0., r1) * px) + samp(uv - vec2(0., r1) * px)) * .11;
  sum += (samp(uv + vec2(r2, r2) * px * .7) + samp(uv + vec2(-r2, r2) * px * .7) + samp(uv + vec2(r2, -r2) * px * .7) + samp(uv + vec2(-r2, -r2) * px * .7)) * .085;

  float rawLum = luma(sum);
  float detail = luma(c0);
  float heat = mix(rawLum, detail, .20);

  // Microbolometer noise & subtle horizontal readout streak (only where thermal energy exists).
  float f = mod(floor(time * 20.), 61.);
  float n1 = noise(vpx * .34 + vec2(f * 1.7, f * 3.3)) - .5;
  float n2 = hash(vec2(mod(floor(vpx.x * .52), 251.), mod(floor(vpx.y * .52) + f * 3.7, 197.))) - .5;
  float rowNoise = (hash1(mod(floor(vpx.y * .45) + f * 7.3, 193.)) - .5) * .042;
  float sig = smoothstep(.012, .10, heat);
  heat = clamp(heat + (n1 * .07 + n2 * .048 + rowNoise) * sig, 0., 1.);

  // Map brightness through the user's chosen hue() palette, incandescent white-hot at peak.
  float band = pow(smoothstep(.02, .86, heat), .78);
  vec3 therm = hue(band) * (.26 + 1.12 * band);
  therm = mix(therm, vec3(1., .98, .94), smoothstep(.76, 1., heat) * .68);

  // Subtle isothermal contour shimmer on mid-hot gradients.
  float iso = smoothstep(.86, .99, abs(sin(heat * 24.))) * .09 * sig;
  therm += hue(min(1., band + .15)) * iso;

  // Cold background (true black) stays strictly true black.
  therm *= smoothstep(.012, .06, rawLum + detail * .5);
  color = vec4(clamp(therm, 0., 1.), 1.);
}`;

// 12. Thread — unmistakable woven cloth: elongated interlocking warp & weft ribbons in 2/2 twill catching silk sheen.
const THREAD = `${SCREEN}
void main() {
  vec2 vpx = uv * size / unit;
  float pitch = 11.2;

  vec2 cell = floor(vpx / pitch);
  vec2 f = fract(vpx / pitch);

  // Subtle hand-loomed irregularity.
  float jitter = (hash(cell * .37) - .5) * .05;
  vec2 fc = clamp(f + jitter, 0., 1.);

  // 2/2 twill weave creates unmistakable diagonal cloth grain that catches light.
  float phase = mod(cell.x + cell.y, 4.);
  float isWarp = step(1.5, phase) * step(phase, 3.5);
  float across = isWarp > .5 ? fc.x - .5 : fc.y - .5;
  float along = isWarp > .5 ? fc.y - .5 : fc.x - .5;

  // Position within the 2-cell floating segment so threads visually span across two crossings.
  float segPos = isWarp > .5 ? mod(phase - 2., 2.) : phase;
  float span = (segPos + (along + .5)) * .5 - .5; // -0.5 .. 0.5 along the whole 2-cell float

  // Plump rounded yarn ribbon with dark crevices between adjacent threads.
  float width = .44;
  float threadBody = sstep(width + .045, width - .055, abs(across));
  float t = clamp(across / width, -1., 1.);
  float dome = sqrt(max(0., 1. - t * t));

  // Strong over/under dipping shadow at the ends of each 2-cell float!
  float arch = cos(span * 3.14159 * .98);
  float occlude = mix(.34, 1.18, max(0., arch));

  // Pronounced longitudinal spun-yarn striations & diagonal ply twist.
  float twist = sin((span * 4.5 + across * 2.1) * 16.);
  float fiber = .72 + .42 * noise(vec2(across * 26. + cell.x * 3.1, along * 3.8 + cell.y * 5.7))
              + .16 * twist;

  vec2 cu = (cell + .5) * pitch * unit / size;
  vec3 c = samp(cu);
  float lum = luma(c);

  // Subtle perpendicular crossing thread visible inside the dark gaps between top yarns.
  float gapMask = 1. - threadBody;
  float crossRib = sstep(.44, .12, abs(along));
  vec3 underCol = c * gapMask * crossRib * .26;

  // Anisotropic silk/lurex sheen: warp & weft catch distinct directional highlights.
  float sheenPos = isWarp > .5 ? span + .10 : span - .10;
  float sheen = exp(-sheenPos * sheenPos * 10.) * dome * dome * (.42 + .45 * smoothstep(.18, .85, lum));
  vec3 orientTint = isWarp > .5 ? vec3(1.04, .98, .94) : vec3(.93, .98, 1.06);

  vec3 col = c * orientTint * (threadBody * (.30 + 1.08 * dome) * occlude * fiber) + underCol;
  col += mix(c, vec3(1.), .48) * sheen * threadBody * smoothstep(.04, .35, lum);

  // Unlit black fabric stays strictly black.
  col *= smoothstep(.003, .016, lum);
  color = vec4(clamp(col, 0., 1.), 1.);
}`;

// 13. Ghost — eerie X-ray double exposure: bright parts doubled, sunken & hollow; edges glow while middle goes dark.
const GHOST = `${SCREEN}
float ringEdge(vec2 p, vec2 px, out float avg, out vec3 tint) {
  vec3 c = samp(p);
  float l0 = luma(c);
  float r = 6.8;
  float rL = luma(samp(p - vec2(r, 0.) * px));
  float rR = luma(samp(p + vec2(r, 0.) * px));
  float rD = luma(samp(p - vec2(0., r) * px));
  float rU = luma(samp(p + vec2(0., r) * px));
  float d1 = luma(samp(p + vec2(r, r) * px * .8));
  float d2 = luma(samp(p + vec2(-r, r) * px * .8));
  float d3 = luma(samp(p + vec2(r, -r) * px * .8));
  float d4 = luma(samp(p + vec2(-r, -r) * px * .8));
  avg = (rL + rR + rD + rU + (d1 + d2 + d3 + d4) * .7) / 6.8;
  vec2 grad = vec2(rR - rL, rU - rD) + vec2(d1 - d2 + d3 - d4, d1 + d2 - d3 - d4) * .45;
  float edge = length(grad);
  // Hollow X-ray cavity: blazing outline, deeply sunken dark middle.
  float hollow = edge * 1.95 + max(0., avg - l0 * .85) * 1.35;
  float sink = smoothstep(.14, .65, l0 * avg * 1.8);
  tint = c;
  return max(0., hollow * (1. - sink * .68) + l0 * .10 * (1. - sink * .90));
}
void main() {
  vec2 px = unit / size;
  vec2 drift = vec2(sin(time * .41) * 12. + cos(time * .23) * 6., cos(time * .37) * 7. + sin(time * .29) * 3.5) * px;
  float scale = 1.038 + .020 * sin(time * .31) + kick * .022;

  float avg1, avg2;
  vec3 t1, t2;
  float g1 = ringEdge(uv, px, avg1, t1);
  vec2 p2 = .5 + (uv - .5) / scale + drift;
  float g2 = ringEdge(p2, px * 1.55, avg2, t2);

  vec3 xrayCol = vec3(.52, .84, 1.0);
  vec3 ghostCol = vec3(.78, .60, 1.0);
  vec3 c1 = mix(xrayCol, clamp(t1 * 1.4, 0., 1.), .32) * g1 * .72;
  vec3 c2 = mix(ghostCol, clamp(t2 * 1.2, 0., 1.), .25) * g2 * .48;

  vec3 col = c1 + c2;
  float solidCore = smoothstep(.28, .82, luma(t1) * smoothstep(.16, .58, avg1));
  col *= 1. - solidCore * .62;

  float lum = luma(col);
  float f16 = mod(floor(time * 16.), 59.);
  float grain = (hash(vec2(mod(floor(uv.x * size.x / (1.5 * unit)), 251.), mod(floor(uv.y * size.y / (1.5 * unit)) + f16 * 3.1, 197.))) - .5) * .07;
  col += xrayCol * grain * smoothstep(.02, .2, lum);

  col *= smoothstep(.004, .02, max(max(luma(t1), avg1), max(luma(t2), avg2)));
  color = vec4(clamp(col, 0., 1.), 1.);
}`;

// 14. Bitmap — big chunky pixels with crisp 8×8 Bayer ordered dithering in four tones of the light.
const BITMAP = `${SCREEN}
float bayer8(vec2 p) {
  ivec2 i = ivec2(mod(p, 8.));
  int x = i.x ^ i.y, y = i.y;
  int v = ((x & 1) << 5) | ((y & 1) << 4) | ((x & 2) << 2) | ((y & 2) << 1) | ((x & 4) >> 1) | ((y & 4) >> 2);
  return (float(v) + .5) / 64.;
}
void main() {
  vec2 vpx = uv * size / unit;
  float pxSize = 7.0;
  vec2 cell = floor(vpx / pxSize);
  vec2 cellUv = (cell + .5) * pxSize * unit / size;
  vec3 c = samp(cellUv);
  float lum = luma(c);

  // Strictly keep true black pixels at tone 0 (zero dither scatter on dead black).
  if (lum < .014) { color = vec4(0., 0., 0., 1.); return; }

  float thr = (bayer8(cell) - .5) * .32;
  float val = clamp(pow(lum, .72) + thr, 0., .999);
  int tone = int(floor(val * 4.));

  vec3 col = vec3(0.);
  if (tone == 1) col = hue(.16) * .38;
  else if (tone == 2) col = hue(.52) * .84;
  else if (tone >= 3) col = mix(hue(.90), vec3(1., .98, .94), .40);

  color = vec4(clamp(col, 0., 1.), 1.);
}`;

export const TEXTURES: Texture[] = [
  { id: 'clean', name: 'Clean', frag: '' },
  { id: 'film', name: 'Film', frag: FILM },
  { id: 'tube', name: 'Tube', frag: TUBE },
  { id: 'tape', name: 'Tape', frag: TAPE },
  { id: 'wall', name: 'Wall', frag: WALL },
  { id: 'print', name: 'Print', frag: PRINT },
  { id: 'etch', name: 'Etch', frag: ETCH },
  { id: 'glyph', name: 'Glyph', frag: GLYPH },
  { id: 'glass', name: 'Glass', frag: GLASS },
  { id: 'mirror', name: 'Mirror', frag: MIRROR },
  { id: 'prism', name: 'Prism', frag: PRISM },
  { id: 'thermal', name: 'Thermal', frag: THERMAL },
  { id: 'thread', name: 'Thread', frag: THREAD },
  { id: 'ghost', name: 'Ghost', frag: GHOST },
  { id: 'bitmap', name: 'Bitmap', frag: BITMAP },
  ...MORE,
];
