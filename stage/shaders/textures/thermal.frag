//: screen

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
}
