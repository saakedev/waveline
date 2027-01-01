#version 300 es
precision highp float;
in vec2 uv; out vec4 color;

//: common

uniform sampler2D people; uniform vec3 eye, ahead_, right, up; uniform float zoom, waits; uniform vec2 pit;
// The lamps: where they hang, which way they point and what light they give. And how much wider each gets with every
// step, and how far it is to where it points.
uniform vec3 lampAt[8], lampTo[8], tint[8]; uniform vec2 lamp[8];

void main() {
  // The people as they were drawn, and how far away each dot of them is. Nothing is 0 away.
  vec4 seen = texelFetch(people, ivec2(gl_FragCoord.xy), 0);
  // The picture is bent: see the end of crowd.vert.
  vec2 sp = (uv * 2. - 1.) * size / min(size.x, size.y) / zoom; float bent = dot(sp, sp) * .25;
  vec3 rd = (right * sp.x + up * sp.y + ahead_ * (1. - bent)) / (1. + bent), ro = eye, col = seen.rgb;
  bool hit = seen.a > 0.; float t = seen.a;
  // The piece of floor they have left free. It is only there where a lamp falls on it.
  float ground = pit.x > .01 && rd.y < -.02 ? -ro.y / rd.y : 1e3;
  bool floor_ = ground < 7. && (!hit || ground < t);
  vec3 on = ro + rd * ground;
  // Boards, scuffed by everybody who danced on them.
  float scuffed = 0.;
  if (floor_) {
    hit = true; t = ground;
    scuffed = (.45 + .9 * noise(on.xz * 2.1) * noise(on.xz * vec2(23., 5.)) + .35 * noise(on.xz * 47.)) * (.35 + .65 * smoothstep(.0, .05, abs(fract(on.x * 3.3) - .5)));
  }
  for (int i = ZERO; i < 8; i++) {
    float bright = max(tint[i].x, max(tint[i].y, tint[i].z));
    if (bright < .004) continue;
    vec3 w = ro - lampAt[i], D = lampTo[i];
    // Smoke that is hardly lit is a deeper colour, not a muddy one.
    vec3 thick = mix(tint[i], tint[i] * tint[i] / bright, .75);
    if (floor_) {
      vec3 q = on - lampAt[i]; float a = dot(q, D), off = length(q - D * a) / (.06 + a * lamp[i].x);
      col += thick * (exp(-off * off * 2.6) * smoothstep(1.5, .9, off) + .03) * scuffed * .25 * pit.x;
    }
    // The glass of the lamp, as far as nobody stands in front of it.
    float c = dot(w, rd), long_ = dot(w, w), glass = long_ - c * c;
    if (c < 0. && glass < 1. && (!hit || long_ < t * t)) col += (tint[i] + .25 * bright) * (1.6 * exp(-glass * 190.) + .10 * (exp(-sqrt(max(glass, 0.)) * 5.) - .0067)) * (.35 + .65 * max(0., -dot(rd, D)));
    // Where the way this dot looks comes nearest to the middle of the beam, as wide as the beam is there. That is not
    // where the two lines are closest: a beam that comes at you would have a hole beside its lamp.
    float a = dot(w, D), b = dot(rd, D), den = 1. - b * b, turns = a - b * c;
    float tr = turns > 1e-4 ? (b * long_ - a * c) / turns : b > 0. ? 40. : 0.;
    float far_ = clamp(tr, .3, hit ? max(t, .3) : 40.), along = a + b * far_;
    if (along < 0.) continue;
    float width = .07 + along * lamp[i].x; vec3 near_ = w + rd * far_ - D * along; float off_ = dot(near_, near_);
    if (off_ > 2.6 * width * width || along > lamp[i].y + 1.5) continue;
    off_ = sqrt(off_) / width;
    float smoke = .5 + .9 * smoothstep(.02, .25, den) * noise(vec2(along * .9 - travel * .6, off_ * 1.7 + float(i) * 9.)) * (.4 + 1.1 * noise(vec2(along * 1.7 - travel + off_ * 1.3, off_ * 2.6 - float(i) * 5.)));
    // Looked into, it has no edge.
    float body = mix(exp(-off_ * off_ * 4.), smoothstep(1., .55, off_) * .55 + .45 * exp(-off_ * off_ * 5.), smoothstep(.15, .6, den));
    // It stops at whoever stands in it, and where it has arrived there is little left of it.
    float solid_ = (hit ? smoothstep(-.8, .8, t - tr) : 1.) * smoothstep(lamp[i].y + 1.5, lamp[i].y - 1.5, along);
    // A wide one is as much light as a narrow one, spread out.
    float thin = .045 / (.02 + lamp[i].x);
    col += thick * body * smoke * solid_ * thin * .6 * (1. - .45 * smoothstep(0., .5, pit.x) + .35 * waits) / sqrt(den + .02) / (1. + along * .10) * exp(-far_ * .03) * smoothstep(.3, 4., far_);
  }
  color = vec4(max(col, 0.), 1.);
}
