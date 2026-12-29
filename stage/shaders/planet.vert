#version 300 es
precision highp float;
precision highp sampler2D;

//: common
//: planet

uniform sampler2D rung; uniform vec4 waves[8]; uniform vec2 force[8]; uniform float grains, rough, owed;
out vec3 tone; out float soft;
void main() {
  float i = float(gl_VertexID);
  float v = (i + .5) / grains;
  float lat = 1. - 2. * v;
  float around = i * 2.399963;
  float belt = sqrt(max(0., 1. - lat * lat));
  vec3 n = vec3(cos(around) * belt, lat, sin(around) * belt);
  vec4 chance = dice(gl_VertexID, 1u);
  float seed = chance.x, other = chance.y;

  // Land and sea, which turn with it: without them nobody could tell that it turns.
  vec3 q = n * 1.9 + 4.;
  float land = noise(q.xy + q.z * 1.7) * .6 + noise(q.yz * 2.1 - q.x * 1.3 + 9.) * .4;
  land = smoothstep(.42, .60, land);

  // The ground: every wave that is on its way, by how far it is from where it was struck.
  float ground = 0., steep = 0.;
  for (int w = int(ZERO); w < 8; w++) {
    float ago = waves[w].w;
    if (ago > 3.2) continue;
    float far = acos(clamp(dot(n, waves[w].xyz), -1., 1.)) / 3.14159;
    vec2 at = vec2((far * 127. + .5) / 128., (ago / 3.2 * 159. + .5) / 160.);
    vec4 here = texture(rung, at);
    float up = mix(here.x, here.y, force[w].y) * force[w].x;
    ground += up * mix(.19, .24, force[w].y);
    steep += abs(up) * mix(1.5, .8, force[w].y);
  }
  // Every circle of latitude is still a pitch: where one sounds, the ground stands up, and gravity keeps it round.
  float turn_ = abs(mod(around + time * .2, 6.28318) - 3.14159) / 3.14159;
  vec2 h = heard(1. - v, turn_ * .22);
  float wave = sin(around * 3. + time * 1.3) * sin(lat * 9. - time * .8);
  float stood = h.y * h.y / (h.y + .22) * .66 * (.8 + .2 * wave);
  stood = .22 * (1. - exp(-stood / .22));
  // Noise roughens the ground, notes leave it smooth.
  float bumps = (other - .5) * rough * (.02 + .05 * h.y);
  float r = SIZE * (GROUND + h.x * h.x * .035 + stood + ground + bumps + land * .022);
  // Some of the ground is loose and hangs over it as haze.
  float loose = step(.93, seed);
  r += loose * (.02 + .10 * other * other * (.5 + treble));
  // Bass holds the dust down. Without it some of that drifts off, and falls when it comes back.
  r += loose * owed * (.05 + .26 * other * other);
  vec3 p = n * r;
  // Flat at the poles, wide in the middle, and as large as before.
  p.y *= 1. - FLAT;
  p.xz *= 1. + FLAT * .5;
  p = mat3(stand[0], stand[1], stand[2]) * p;

  float near;
  vec4 at = seen(p, near);
  float focus = abs(p.z + hangs.z - hangs.w - .40);
  float grain = 1.2 * max(unit, .6) * near * 1.75;
  soft = focus * 4.5 * unit * (1. + loose * 2.);
  dot_(at, grain, soft);

  vec3 face = normalize(p), eye = normalize(vec3(0., 0., 2.1) - hangs.xyz - p);
  float toward = dot(face, eye);
  // It is a body: what is on its far side stays there. Only the rim lets some light through.
  float solid = smoothstep(-.22, .12, toward);
  float rim = pow(1. - clamp(toward, 0., 1.), 3.);
  float day = smoothstep(-.40, .75, dot(face, SUN));
  float lit = .05 + h.x * h.x * .30 + h.y * h.y * 5.5 + min(steep, 1.4) * .75;
  lit *= mix(.55, 1.5, land);
  lit *= mix(.13, 1.4, day) * (1. + rim * 1.6);
  lit += rim * day * .10 + rest * .04;
  lit = mix(lit, .10 + .12 * level, loose);
  lit *= mix(.05, 1., solid);
  float area = grain / (grain + soft);
  // The crest of a wave is a little nearer to white.
  vec3 light_ = mix(hue(1. - v), vec3(dot(hue(1. - v), vec3(.45))) + .3, clamp(steep * .35, 0., .5));
  tone = light_ * lit * area * area * 2.6 * (.45 + 1.1 * other * other) * .7;
}
