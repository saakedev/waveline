// Seventy thousand grains hold the shape of a sphere. Each circle of latitude is a pitch, so the sound
// pushes the surface out in rings, and a beat sends a shell of dust off into the dark.
import type { Kit, Scene } from '../engine';
import { COMMON } from '../glsl';

const GRAINS = 70000;

const VERT = `#version 300 es
precision highp float;
${COMMON}
out vec3 tone; out float soft;
void main() {
  float i = float(gl_VertexID);
  float v = (i + .5) / ${GRAINS}.;
  float lat = 1. - 2. * v;
  float around = i * 2.399963;
  float belt = sqrt(max(0., 1. - lat * lat));
  vec3 n = vec3(cos(around) * belt, lat, sin(around) * belt);
  float seed = hash1(i), other = hash1(i + 77.);
  float band = v;
  // Ripples travel around each ring from where it is struck.
  float turn_ = abs(mod(around + time * .2, 6.28318) - 3.14159) / 3.14159;
  vec2 h = heard(1. - band, turn_ * .22);
  float wave = sin(around * 3. + time * 1.3) * sin(lat * 9. - time * .8);
  // A drum pushes the low half out all at once; everything above rings on its own.
  float low = smoothstep(.5, .95, v);
  float r = .54 + h.x * h.x * .08 + h.y * .4 * (.75 + .25 * wave) + low * (kick * .15 + bass * .06);
  // One grain in seven is loose and drifts; beats blow it outward.
  float loose = step(.86, seed);
  float life = fract(other + time * .05 * (.4 + other));
  r += loose * (life * life * 1.3 + kick * .06 * other);
  // A bright sound throws sparks off the crown, and they fly for as long as it is remembered.
  float flight = other * .5;
  float thrown = heard(1. - band, flight).y * smoothstep(.55, .1, v) * step(.6, seed);
  r += thrown * thrown * flight * 1.7;
  vec3 p = n * r;
  p.xz = turn(time * .11 + loose * life * .6) * p.xz;
  p.xy = turn(.42) * p.xy;
  p.yz = turn(.3 + .1 * sin(time * .13)) * p.yz;
  float near = 1. / (2.1 - p.z);
  vec2 at = p.xy * near * 2.05;
  at.x *= size.y / size.x;
  if (size.x < size.y) at *= size.x / size.y * 1.25;
  at.y += .07 + rest * .22;
  at.x += rest * .12;
  gl_Position = vec4(at, 0., 1.);
  float focus = abs(p.z - .42);
  float grain = 1.35 * max(unit, .6);
  soft = focus * 5.5 * unit * (1. + loose);
  gl_PointSize = grain * 2. + soft * 2.;
  // The far side is dim, and the rim catches light.
  vec3 face = normalize(p);
  float rim = pow(1. - abs(face.z), 2.);
  float facing = .1 + .9 * smoothstep(-.6, .8, p.z);
  float lit = .04 + h.x * h.x * .34 + h.y * h.y * 8. + low * kick * .2 + thrown * thrown * (1. - other) * 2.;
  lit += rest * .06;
  lit = mix(lit * (.5 + rim * 1.3) * facing, .22 * (1. - life) * (.3 + level + kick), loose);
  float area = grain / (grain + soft);
  tone = hue(1. - band) * lit * area * area * 2.6 * (.35 + 1.3 * other * other);
}`;
const FRAG = `#version 300 es
precision highp float;
in vec3 tone; in float soft; out vec4 color;
void main() {
  float d = length(gl_PointCoord - .5) * 2.;
  // Sharp grains are points; blurred ones are flat discs, like lights through a lens.
  float shape = mix(exp(-d * d * 3.), smoothstep(1., .82, d) * .75, clamp(soft / 6., 0., 1.));
  color = vec4(tone * shape, 1.);
}`;

export default function create({ gl, make, add }: Kit): Scene {
  const grains = make(VERT, FRAG);
  const empty = gl.createVertexArray();
  return {
    draw() {
      grains.use();
      add();
      gl.bindVertexArray(empty);
      gl.drawArrays(gl.POINTS, 0, GRAINS);
    },
    dispose() { grains.dispose(); gl.deleteVertexArray(empty); },
  };
}
