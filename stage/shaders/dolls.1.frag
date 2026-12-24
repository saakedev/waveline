#version 300 es
precision highp float;

//: common

uniform vec3 lampDir;
in vec3 vNormal;
in vec3 vViewPos;
in float vBand;
in float vEdge;
in float vAlpha;
in float vSeed;
in float vBlur;
out vec4 color;

void main() {
  if (vAlpha < 0.01) discard;
  vec3 n = normalize(vNormal);
  vec3 v = normalize(-vViewPos);
  // Flip normal for inside of spinning curved shard (matte darker bisque interior!)
  float outer = step(0., dot(n, v));
  if (outer < 0.5) n = -n;

  float ndl = max(0., dot(n, lampDir));
  vec3 h = normalize(lampDir + v);
  float ndh = max(0., dot(n, h));
  vec3 ivory = mix(vec3(0.98, 0.93, 0.88), hue(0.12), 0.14);
  vec3 bandCol = hue(vBand);

  // Outer side is glossy glazed china; inner side is matte raw pale bisque (NO purple silhouettes!)
  float spec = outer > 0.5 ? pow(ndh, 130.) * 2.6 : pow(ndh, 20.) * 0.16;
  float fres = pow(1. - max(0., dot(n, v)), 3.2);
  vec3 col = outer > 0.5
    ? ivory * (0.06 + ndl * 0.58) + vec3(1., 0.97, 0.93) * spec + ivory * fres * 0.24
    : mix(vec3(0.14, 0.12, 0.105), ivory * 0.34, 0.55) * (0.28 + ndl * 0.72) + ivory * fres * 0.20;

  // Faint crazed crack line running across the shard surface
  float fineCrack = smoothstep(0.05, 0.0, abs(sin(vEdge * 11. + vSeed * 19.)));
  col += bandCol * fineCrack * 0.24 * outer;

  // Crisp luminous glazed broken porcelain rim (readable white china thickness edge!)
  float rimGlow = smoothstep(0.84, 0.985, vEdge);
  col += mix(ivory, bandCol, 0.22) * rimGlow * (0.64 + bass * 0.22);

  // Crisp edge normally, soft defocus blur only when shard whips right past the lens!
  float feather = smoothstep(1.0, mix(0.96, 0.28, vBlur), vEdge);
  color = vec4(col * vAlpha * feather, vAlpha * feather);
}
