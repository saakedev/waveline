#version 300 es
precision highp float;

//: common

uniform float aspect, fov;
uniform float camRoll;
uniform vec2 camOff;
uniform vec3 lampDir;
uniform vec4 sPos[28];   // xyz pos, w scale
uniform vec4 sRot[28];   // xyz euler, w band
uniform vec4 sMeta[28];  // x alpha/vis, y seed, z thickness, w curve

out vec3 vNormal;
out vec3 vViewPos;
out float vBand;
out float vEdge;
out float vAlpha;
out float vSeed;
out float vBlur;

mat3 rotMat(vec3 r) {
  float cy = cos(r.x), sy = sin(r.x);
  float cp = cos(r.y), sp = sin(r.y);
  float cr = cos(r.z), sr = sin(r.z);
  return mat3(cr, sr, 0., -sr, cr, 0., 0., 0., 1.)
       * mat3(1., 0., 0., 0., cp, -sp, 0., sp, cp)
       * mat3(cy, 0., -sy, 0., 1., 0., sy, 0., cy);
}

void main() {
  int id = gl_InstanceID;
  vec4 sp = sPos[id];
  vec4 sr = sRot[id];
  vec4 sm = sMeta[id];

  int seg = 8;
  int qid = gl_VertexID / 6;
  int corner = gl_VertexID % 6;
  int qx = qid % seg;
  int qy = qid / seg;
  vec2 off = vec2(
    (corner == 1 || corner == 2 || corner == 4) ? 1. : 0.,
    (corner == 2 || corner == 4 || corner == 5) ? 1. : 0.
  );
  vec2 uv = (vec2(float(qx), float(qy)) + off) / float(seg);
  vec2 p2 = uv * 2. - 1.;

  // Sharp angular broken porcelain plate silhouette (straight fractured planes, NOT bat wings!)
  float ang = atan(p2.y, p2.x);
  float sectors = 4. + floor(sm.y * 3.);
  float aStep = 6.283185 / sectors;
  float aSnap = mod(ang + sm.y * 6.28, aStep) - aStep * 0.5;
  float poly = 0.78 / max(0.45, cos(aSnap * 0.92));
  float asp = 0.72 + 0.52 * fract(sm.y * 7.3);
  p2 = vec2(p2.x * asp, p2.y / asp) * poly;

  // Curved spherical cap matching a broken doll skull shell
  float r2 = dot(p2, p2);
  vec3 local = vec3(p2.x, p2.y, -r2 * sm.w) * sp.w;
  vec3 localN = normalize(vec3(p2.x * 2. * sm.w, p2.y * 2. * sm.w, 1.));

  mat3 m = rotMat(sr.xyz);
  vec3 world = sp.xyz + m * local;
  vec3 rel = world - vec3(0., 0., 3.15);
  float zDist = max(0.08, -rel.z);

  vec2 scr = rel.xy * (fov / zDist);
  scr.x /= aspect;
  scr += camOff;
  float cc = cos(camRoll), cs = sin(camRoll);
  scr = mat2(cc, -cs, cs, cc) * scr;

  gl_Position = vec4(scr, 0., 1.);
  vNormal = normalize(m * localN);
  vViewPos = rel;
  vBand = sr.w;
  vEdge = clamp(length(uv * 2. - 1.), 0., 1.);
  vAlpha = sm.x * smoothstep(0.09, 0.34, zDist);
  vSeed = sm.y;
  vBlur = clamp((1.15 - zDist) * 1.1, 0., 1.);
}
