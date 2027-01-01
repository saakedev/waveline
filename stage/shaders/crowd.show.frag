#version 300 es
precision highp float;
in vec2 uv; out vec4 color;

//: common

uniform sampler2D people; uniform vec3 eye, ahead_, right, up; uniform float zoom, pit;
// The lamps: where they hang and which way they point, and for each its colour, how bright it is, how much wider it
// gets with every step, and how far it is to where it points.
uniform vec3 lampAt[7], lampTo[7]; uniform vec4 lamp[7];

void main() {
  // The people as they were drawn, and how far away each dot of them is. Nothing is 0 away.
  vec4 seen = texelFetch(people, ivec2(gl_FragCoord.xy), 0);
  vec2 sp = (uv * 2. - 1.) * size / min(size.x, size.y);
  vec3 rd = normalize(right * sp.x + up * sp.y + ahead_ * zoom), ro = eye, col = seen.rgb;
  bool hit = seen.a > 0.; float t = seen.a;
  // The piece of floor they have left free. It is only there where a lamp falls on it.
  float ground = pit > .01 && rd.y < -.02 ? -ro.y / rd.y : 1e3;
  bool floor_ = ground < 7. && (!hit || ground < t);
  vec3 on = ro + rd * ground;
  if (floor_) { hit = true; t = ground; }
  for (int i = ZERO; i < 7; i++) {
    if (lamp[i].y < .004) continue;
    vec3 w = ro - lampAt[i], D = lampTo[i], tint = hue(lamp[i].x);
    if (floor_) {
      vec3 q = on - lampAt[i]; float a = dot(q, D), off = length(q - D * a) / (.06 + a * lamp[i].z);
      float worn = .7 + .3 * noise(on.xz * vec2(9., 2.3)) * noise(on.xz * 31.);
      col += tint * smoothstep(1.1, .5, off) * worn * lamp[i].y * .20 * pit * smoothstep(5.5, 2.5, length(on.xz - ro.xz));
    }
    // The glass of the lamp, as far as nobody stands in front of it.
    float far = length(w), glass = length(w + rd * dot(-w, rd));
    if (dot(-w, rd) > 0. && (!hit || far < t)) col += (tint + .25) * lamp[i].y * (1.6 * exp(-glass * glass * 190.) + .10 * exp(-glass * 5.)) * (.35 + .65 * max(0., -dot(rd, D)));
    float b = dot(rd, D), e = dot(rd, w), g = dot(D, w), den = max(1e-3, 1. - b * b);
    float tr = (b * g - e) / den, along = (g - b * e) / den;
    if (tr < 0. || along < 0.) continue;
    float width = .07 + along * lamp[i].z, off_ = length(w + rd * tr - D * along) / width;
    if (off_ > 2.) continue;
    float smoke = .5 + .9 * smoothstep(.02, .25, den) * noise(vec2(along * .9 - travel * .6, off_ * 1.7 + float(i) * 9.)) * (.4 + 1.1 * noise(vec2(along * 1.7 - travel + off_ * 1.3, off_ * 2.6 - float(i) * 5.)));
    float body = smoothstep(1., .55, off_) * .55 + .45 * exp(-off_ * off_ * 5.);
    // It stops at whoever stands in it, and where it has arrived there is little left of it.
    float solid_ = (hit ? smoothstep(-.6, .6, t - tr) : 1.) * smoothstep(lamp[i].w + 1.5, lamp[i].w - 1.5, along);
    // A wide one is as much light as a narrow one, spread out.
    float thin = .045 / (.02 + lamp[i].z);
    col += tint * body * smoke * solid_ * lamp[i].y * thin * .5 / sqrt(den + .02) / (1. + along * .10) * exp(-tr * .03) * smoothstep(.8, 5., tr);
  }
  color = vec4(max(col, 0.), 1.);
}
