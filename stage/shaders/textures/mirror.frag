//: screen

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
}
