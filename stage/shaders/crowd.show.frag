#version 300 es
precision highp float;
in vec2 uv; out vec4 color;

//: common

uniform float uncanny;
uniform sampler2D people; uniform vec3 eye, ahead_, right, up; uniform float zoom;
uniform vec3 from[7], toward[7]; uniform vec2 beamBand[7];

void main() {
  // The people as they were drawn, and how far away each dot of them is. Nothing is 0 away.
  vec4 seen = texelFetch(people, ivec2(gl_FragCoord.xy), 0);
  vec2 sp = (uv * 2. - 1.) * size / min(size.x, size.y);
  vec3 rd = normalize(right * sp.x + up * sp.y + ahead_ * zoom), ro = eye, col = seen.rgb;
  bool hit = seen.a > 0.; float t = seen.a;
  // Beams from the stage, thick with smoke, that stop at whoever stands in them.
  for (int i = ZERO; i < 7; i++) {
    vec3 w = ro - from[i], D = toward[i]; float b = dot(rd, D), e = dot(rd, w), g = dot(D, w), den = max(1e-3, 1. - b * b);
    float tr = (b * g - e) / den, along = (g - b * e) / den;
    if (tr < 0. || along < 0.) continue;
    float width = .05 + along * .035, off_ = length(w + rd * tr - D * along) / width;
    float smoke = .62 + .75 * smoothstep(.02, .25, den) * noise(vec2(along * .9 - travel * .6, off_ * 1.1 + float(i) * 9.)) * noise(vec2(along * 2.7 - travel, float(i) * 5.));
    float body = smoothstep(1., .55, off_) * .55 + .45 * exp(-off_ * off_ * 5.);
    float solid_ = hit ? smoothstep(-.6, .6, t - tr) : 1.;
    vec3 beam = mix(hue(beamBand[i].x), mix(vec3(.12, .11, .42), vec3(.82, .085, .22), .5 + .5 * sin(float(i) * 3. + travel * .3)), uncanny * .84);
    col += beam * body * smoke * solid_ * beamBand[i].y / sqrt(den + .02) / (1. + along * .10) * exp(-tr * .03) * smoothstep(1.5, 7., tr);
  }
  color = vec4(max(col, 0.), 1.);
}
