//: screen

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
}
