//: screen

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
}
