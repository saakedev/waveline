#version 300 es
precision highp float;
in vec2 uv; out vec4 color;

//: common
//: walk

uniform vec4 drops[6];
// How far the largest drop bulges with two, three, four and five corners, and how still all of it is.
uniform vec4 shapes; uniform float calms;
uniform float flow, recoil;
uniform sampler2D portrait;
uniform float haunt;
const float PI = 3.14159265;

// A soft union keeps a neck between two drops until the surface breaks.
mat2 lies;
float liquid(vec3 p) {
  vec3 from = p - drops[0].xyz; float far = length(from);
  // The shapes a drop swings in, written without any angles: they go round the line of sight, so all of them show.
  vec2 e = lies * from.xy / max(far, .02), s = e * e;
  float bulge = shapes.x * (1. - 2.4 * from.y * from.y / max(far * far, 4e-4)) + shapes.y * e.x * (s.x - 3. * s.y)
    + shapes.z * (s.x * s.x - 6. * s.x * s.y + s.y * s.y) + shapes.w * e.x * (s.x * s.x - 10. * s.x * s.y + 5. * s.y * s.y);
  float d = far - drops[0].w * (1. + bulge * smoothstep(.1, .5, far));
  for (int i = 1; i < 6; i++) {
    float b = length(p - drops[i].xyz) - drops[i].w;
    float k = .29 - .18 * recoil;
    float h = max(0., k - abs(b - d)) / k;
    d = min(b, d) - .25 * k * h * h;
  }
  float ripple = sin(p.x * 5.4 + flow) * sin(p.z * 6. - flow) * cos(p.y * 4.6 + 2.1 * flow);
  return d + ripple * (.024 + .026 * bass) * (1. - .92 * calms);
}

void main() {
  float scale = min(size.x, size.y);
  lies = turn(flow * .23);
  vec2 screen = (2. * pixel() - size) / scale;
  vec3 eye = vec3(0., 0., 3.95);
  vec3 ray = normalize(vec3(screen, -2.55));
  float t = max(1.3, ahead().x), radius = beam(1. / scale);
  bool hit = false;
  for (int i = ZERO; i < 62; i++) {
    float d = liquid(eye + ray * t);
    if (d < .0015 + t * radius) {
      hit = true;
      break;
    }
    t += d * .66;
    if (t > 6.) break;
  }
  if (scout > .5) { color = vec4(max(1.3, t * .97 - .025)); return; }
  if (!hit) { color = vec4(0., 0., 0., 1.); return; }

  vec3 p = eye + ray * t, n = vec3(0.);
  for (int i = ZERO; i < 4; i++) {
    vec3 axis = corner(i);
    n += axis * liquid(p + axis * .004);
  }
  n = normalize(n + 1e-6);
  vec3 r = reflect(ray, n);
  float rim = pow(1. - clamp(dot(-ray, n), 0., 1.), 2.4);
  // Long strips of reflected light bend over the moving surface. The
  // stereo signal creases the reflection, without deforming the silhouette.
  float x = clamp(.5 + .37 * p.x, 0., 1.);
  float music = .5 * (shape(x, 0) + shape(x, 1));
  float band = clamp(.50 + .45 * r.y + .095 * sin(4. * r.x + 1.4 * p.y + flow) + .02 * music, .0, 1.);
  float played = heard(band, .3 * abs(p.x)).y;
  float arc = 4.6 * band + .32 * r.z + .45 * sin(p.y * 3. - flow) + .5 * flow;
  float shine = .5 + .5 * cos(2. * PI * arc);
  float ribbon = pow(shine, 10.) * (.13 + .52 * played);
  // The lamp is one long bent strip of soft light, brightest along its middle, and there is a small one below it. Lying on
  // the glass they show how it bends.
  const vec3 LAMP = vec3(-.512, .741, .434), WIDE = vec3(.647, 0., .763), HIGH = vec3(.565, .671, -.479);
  float faces = dot(r, LAMP);
  vec2 pane = vec2(dot(r, WIDE), dot(r, HIGH)) / max(faces, .15);
  float bow = pane.x + .16 - .62 * pane.y * pane.y - .10 * pane.y + .035 * sin(flow * .8 + pane.y * 4.);
  float long_ = length(vec2(bow / max(.05, .15 + .07 * pane.y), pane.y / .66)), small = length((pane - vec2(.30, -.52)) / vec2(.10, .075));
  float key = (1. - smoothstep(.35, 1.10, long_)) + .45 * (1. - smoothstep(.25, 1.1, small));
  key *= smoothstep(.12, .34, faces);
  float strip = exp(-abs(r.x + .33 * r.z - .15 * sin(flow)) * 22.) * smoothstep(-.5, .5, r.y);
  float depth = clamp(liquid(p + n * .22) / .24, .08, 1.);
  vec3 tint = hue(.12 + .78 * band);
  vec3 col = tint * (.016 + .13 * shine + .35 * rim + ribbon);
  col += hue(.95 - .84 * band) * (.10 + .50 * rim) * smoothstep(.15, .9, -r.y);
  col += mix(tint, vec3(1., .97, .89), .74) * (key * .94 + strip * .66 + .10 * pow(shine, 46.));
  if (haunt > .01) {
    vec2 lens = (p.xy - drops[0].xy) / drops[0].w;
    // Out of focus the glass throws it about, and there is only colour that moves. It comes together with the tension.
    float loose = 1. - smoothstep(.1, .9, haunt);
    vec2 thrown = n.xy * .42 + .13 * sin(lens.yx * vec2(7., 9.) + vec2(flow * 2.3, -flow * 1.9));
    vec2 here = .5 + (.49 * lens + .11 * n.xy - .04 * r.xy + thrown * loose) * scale / size;
    float inside = 1. - smoothstep(.68, 1.05, length(lens));
    vec3 face = texture(portrait, clamp(here, .0, 1.)).rgb;
    float seen_ = haunt * mix(.45, 1., 1. - loose);
    col = col * (1. - seen_ * (.35 + .48 * inside)) + face * inside * .85 * seen_;
  }
  color = vec4(col * depth * (.88 + .12 * level), 1.);
}
