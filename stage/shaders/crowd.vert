#version 300 es
precision highp float;
layout(location = 0) in vec3 place; layout(location = 1) in vec3 faces; layout(location = 2) in vec4 more;

//: common

const float ROW = 0.66, APART = .6, ROUND = 24., CAST = 8., NEAR = .05, FAR = 40., PI = 3.14159;
uniform vec3 eye, ahead_, right, up;
uniform float zoom, bent, look, follow, arms, still, step_, leap;
// Which one of the cast this is, whose body they have, and the cells they are drawn in: so many rows and columns each
// way from the one the lens is in, without the rows and columns in the middle that a finer size has already.
uniform float which, body; uniform vec4 ring;
// Where every bone turns, for both bodies one after the other.
uniform vec3 joint[38];
// Where it is in the room and which way it faces, and where on the egg of their head it lies (far off if nowhere).
// Whose it is, how loud their note is, which part (0 cloth, 1 skin, 2 hair), and how the beat is where they stand.
// How much of it is a hand, how far they have come round to you, how much of it is an arm, and how high on them
// it is.
out vec3 at, facing_, peer; out vec4 own, its;

mat3 about_x(float a) { float c = cos(a), s = sin(a); return mat3(1., 0., 0., 0., c, s, 0., -s, c); }
mat3 about_y(float a) { float c = cos(a), s = sin(a); return mat3(c, 0., -s, 0., 1., 0., s, 0., c); }
mat3 about_z(float a) { float c = cos(a), s = sin(a); return mat3(c, s, 0., -s, c, 0., 0., 0., 1.); }

// The bones, in the order models/people.py gives them, and the bone each hangs on.
const int HIPS = 0, BELLY = 1, CHEST = 2, NECK = 3, HEAD = 4, COLLAR = 5, ARM = 6, FORE = 7, HAND = 8, THIGH = 13, SHIN = 14, FOOT = 15, BONES = 19;
const int ON[19] = int[19](-1, 0, 1, 2, 3, 2, 5, 6, 7, 2, 9, 10, 11, 0, 13, 14, 0, 16, 17);
// A head is an egg: where its middle lies from the place the head nods about, and how wide, high and deep it is.
// models/people.py has the same numbers.
const vec3 YOLK = vec3(0., .03, .018), EGG = vec3(.079, .123, .106);

// How one of them holds themselves right now. Knees bent, leaning forward, hips out to one side, the back wound
// round, the head down, shoulders up; how far the whole of them is turned and how far the head is ahead of that; how
// much their hands meet over their heads and how far their arms are thrown up; and for each arm how far up it is,
// how bent, and how it waves.
float knees, lean, sway, wind, nod, tilt, shrug, round_, ahead, meet, thrown;
vec2 lift, crook, wave_, shake;

// How far a bone is turned against the one it hangs on.
mat3 pose(int bone) {
  // The right side is the left one in a mirror.
  float side = 1.; int b = bone;
  if (bone >= 9 && bone <= 12) { side = -1.; b = bone - 4; }
  if (bone >= 16) { side = -1.; b = bone - 3; }
  float high = side > 0. ? lift.x : lift.y, bend = side > 0. ? crook.x : crook.y, wag = side > 0. ? wave_.x : wave_.y;
  if (b == HIPS) return about_y(round_) * about_z(sway * .09) * about_x(lean * .45);
  if (b == BELLY) return about_y(wind * .12 + ahead * .12) * about_z(-sway * .07) * about_x(lean * .5);
  if (b == CHEST) return about_y(wind * .18 + ahead * .18) * about_z(-sway * .06) * about_x(-lean * .25);
  if (b == NECK) return about_y(ahead * .3 - wind * .12) * about_x(nod * .4);
  if (b == HEAD) return about_y(ahead * .4 - wind * .14) * about_x(nod * .6) * about_z(tilt);
  if (b == COLLAR) return about_z(side * (shrug * .20 + high * .42));
  // An arm hangs down or goes up beside the head. It hangs a little off the body, and a bent forearm turns out to
  // the hip, not in to the middle: there it went under a loose shirt and came out below it. On its way up an arm
  // goes through the front, to the stage, not out to the side into whoever stands there. An arm that is up leans out a
  // little; thrown up, it is as straight up as it goes.
  if (b == ARM) return about_y(-side * (high * .35 + sin(PI * high) * 1.1)) * about_x(-bend * .25 * (1. - high)) * about_z(side * (mix(-.5, 1.72, high) + wag * .22 * high + meet * .34 + thrown * .3 * high));
  if (b == FORE) return about_x(-bend * mix(1.5, .55, high)) * about_z(side * (wag * .35 * high + bend * .2 * (1. - high) + meet * .6));
  if (b == HAND) return about_x(-.2 * high) * about_z(side * wag * .3 + (side > 0. ? shake.x : shake.y) * .45);
  if (b == THIGH) return about_x(-knees) * about_z(side * (.03 - sway * .05));
  if (b == SHIN) return about_x(knees * 2.);
  if (b == FOOT) return about_x(-knees);
  return mat3(1.);
}

// Where a bone has carried everything that hangs on it: turned, then shifted.
void carried(int bone, int first, out mat3 turned, out vec3 shifted) {
  int chain[8]; int links = 0;
  for (int i = bone; i >= 0 && links < 8; i = ON[i]) chain[links++] = i;
  turned = mat3(1.); shifted = vec3(0.);
  for (int k = links - 1; k >= 0; k--) {
    mat3 own_ = pose(chain[k]); vec3 hinge = joint[first + chain[k]];
    shifted += turned * (hinge - own_ * hinge);
    turned = turned * own_;
  }
}

// How much of a corner hangs on a bone, when it hangs on the two bones a and b. An arm's bone counts on both sides:
// the right one comes four after the left.
float held_by(int bone, int a, int b, float share) {
  int twin = bone >= COLLAR && bone <= HAND ? bone + 4 : bone;
  return (a == bone || a == twin ? share : 0.) + (b == bone || b == twin ? 1. - share : 0.);
}

void main() {
  gl_Position = vec4(2., 2., 2., 1.);
  // The floor is a shallow bowl: a piece of a very wide roll that lies along the room.
  float R = 1. / bent, wedge = APART * bent;
  // Along a row every eighth is the same one of the cast; where that begins and how the eight are mixed changes from
  // row to row. So the copies of one of them only go to the cells that one stands in.
  float per = floor((ring.y * 2. + 1.) / CAST) + 1., copy = float(gl_InstanceID);
  float row = floor(eye.z / ROW + .5) + floor(copy / per) - ring.x, odd = .5 * mod(row, 2.);
  float here = floor(atan(eye.x, R - eye.y) / wedge + .5 - odd), from_ = here - ring.y;
  float mixed = 1. + 2. * floor(hash(vec2(mod(row, 389.), 3.3)) * 4.), start = floor(hash(vec2(mod(row, 389.), 8.1)) * CAST);
  float col = from_ + mod((which - start) * mixed - from_, CAST) + mod(copy, per) * CAST, mid_ = (col + odd) * wedge;
  vec2 cell = vec2(col - here, row - floor(eye.z / ROW + .5));
  if (cell.x > ring.y || (abs(cell.x) <= ring.w && abs(cell.y) <= ring.z)) return;
  float who = mod(col, ROUND), id = hash(vec2(who + 3.1, mod(row, 389.) + 7.7));
  // Their own piece of floor, as stiff as they are, however the floor lies.
  vec2 across = vec2(cos(mid_), sin(mid_)), upward = vec2(-across.y, across.x), base = vec2(R * across.y, R - R * across.x);
  vec3 middle = vec3(base + upward, row * ROW) - eye;
  float away = dot(middle, ahead_), wide_ = size.x / min(size.x, size.y), high_ = size.y / min(size.x, size.y);
  // Nobody behind the lens, beside the picture or too far to be seen is worked out.
  if (away < -1.3 || length(middle) > 22.5 || abs(dot(middle, right)) * zoom > (away + 1.6) * wide_ + 1.6 || abs(dot(middle, up)) * zoom > (away + 1.6) * high_ + 1.6) return;

  float band = abs(mod(who + 6., 12.) - 6.) / 6.6 + .04 * id, dist = abs(row * ROW - eye.z);
  // Nobody stands in line with anybody.
  vec2 jitter = vec2(id - .5, fract(id * 17.) - .5) * vec2(.3, .34);
  vec3 you = vec3(dot(eye.xy - base, across), dot(eye.xy - base, upward), eye.z - row * ROW);
  // Nobody stands right at the lens: they make way, as a crowd does for somebody who walks through it. Everybody
  // moves out a little for it, those close by the most, so that they are no thicker round you than anywhere else.
  float close = length(you.xz - jitter), room_ = sqrt(close * close + 1.3);
  jitter += (jitter - you.xz) / max(close, 1e-3) * (room_ - close);
  close = room_;
  float to_you = atan(you.x - jitter.x, you.z - jitter.y);
  // Some are tall and some are not.
  float tall = .98 + .14 * fract(id * 5.) - .05 * body;

  // Everything they do is something the song does, and it runs through the room from the front to the back a few
  // hundredths of a second a row, like a wave. Everybody dances their own way: how much in the knees, how much in
  // the hips.
  float late = dist * .012, keen = .7 + .6 * fract(id * 23.7), hips = .3 + .7 * fract(id * 51.3), held = still;
  // The drum: the whole room dips and comes up. The snare: hands meet over their heads. Their own pitch: arms.
  float thump = heard(.07, late).y, clap = smoothstep(.2, .6, heard(.6, late).y) * (1. - held);
  float tune = heard(band, late + .04).y, deep = bass, quick = clamp(hits.z * 1.5 + treble, 0., 1.);
  float loud = tune * (1. - held * .7);
  // Two beats to go there and back, and everybody starts on their own quarter of it.
  float swing = step_ * PI + floor(fract(id * 9.1) * 4.) * PI * .5;
  // Nobody turns round. Only when somebody is feeling spooky a few of them do, the head first, slowly.
  // And whoever has turned turns back as you come close: nobody looks at you from right before the lens.
  float few = step(fract(id * 57.3), .06) * smoothstep(2.2, 3.6, close);
  float mine = few * smoothstep(0., 1., look);
  round_ = to_you * few * smoothstep(0., 1., follow);
  ahead = clamp(to_you * mine - round_, -1.45, 1.45);
  // Bass is in the knees and the hips. As the song winds up they get low and tight, each as low as they like, and
  // hardly move.
  float low = held * (.26 + .3 * fract(id * 13.7));
  knees = (.06 + .22 * deep + .40 * thump * keen) * (1. - held * .6) + low;
  lean = (.06 * deep + .10 * thump) * (1. - held) + low * .5;
  sway = sin(swing) * hips * (.25 + .9 * deep) * (1. - held * .85);
  wind = sin(swing * .5 + id * 6.) * (.3 + .5 * hips) * (.3 + .7 * deep) * (1. - held * .85);
  nod = .16 * thump + .14 * quick * (1. - held) - .04 + low * .6;
  tilt = sin(swing * .5 + id * 3.) * .06 * (1. - held);
  shrug = (.6 * thump + .4 * tune) * (1. - held);
  // A drop: everybody is in the air at once, with both arms thrown up.
  float air = sin(PI * clamp(1. - leap, 0., 1.)) * step(.02, leap);
  thrown = clamp(arms - 1., 0., .3) / .3;
  vec2 one = vec2(fract(id * 7.3), fract(id * 7.3 + .37)) * .9;
  lift = max(max(smoothstep(one, one + .25, vec2(arms + tune * .9)) * (1. - held), vec2(clap)), vec2(thrown));
  // When it is quiet they stand and breathe, and some hold a light up.
  float quiet = smoothstep(.35, .8, rest) * (1. - held);
  if (fract(id * 91.) > .72) lift.x = max(lift.x, quiet);
  meet = clap * (1. - thrown);
  // An arm that is down pumps with the beat; one that is up waves, and what is high and quick in the song is in
  // their hands.
  crook = (.25 + vec2(fract(id * 29.), fract(id * 37.)) * .5) * (.4 + .9 * thump) * (1. - held) + .12 + held * .5;
  wave_ = sin(swing + vec2(0., 1.3) + id * 5.) * (1. - held) * (1. - clap);
  shake = sin(step_ * PI * 4. + vec2(0., 2.) + id * 9.) * quick * (1. - held);
  float jump = (.17 * thump * keen + .03 * tune) * (1. - held) + .5 * air + .012 * sin(time * 1.3 + id * 40.) * quiet;
  // Whoever has turned round stands still and looks at you, up or down to where you are, while the rest dances on.
  float on_ = 1. - mine, down = atan(1.62 * tall - you.y, max(.3, close));
  knees = mix(knees, .03, mine); lean *= on_; sway *= on_; wind *= on_; tilt *= on_; shrug *= on_;
  nod = mix(nod, clamp(down, -.7, .9) * .85, mine);
  lift *= on_; meet *= on_; crook = mix(crook, vec2(.1), mine); wave_ *= on_; shake *= on_; jump *= on_;

  // Every corner hangs on two bones. It is not moved by each and then put halfway, which would squeeze every joint
  // that bends far: it is turned by a turn halfway between theirs, about the joint the two bones meet in.
  int first = int(body) * BONES, one_ = int(more.x + .5), other = int(more.y + .5);
  mat3 turned, turned_; vec3 shifted, shifted_;
  carried(one_, first, turned, shifted);
  carried(other, first, turned_, shifted_);
  float share = more.z / 255.;
  mat3 both = turned * share + turned_ * (1. - share);
  vec3 bx = normalize(both[0]), by = normalize(both[1] - bx * dot(bx, both[1]));
  both = mat3(bx, by, cross(bx, by));
  vec3 hinge = joint[first + max(one_, other)];
  vec3 p = mix(turned_ * hinge + shifted_, turned * hinge + shifted, share) + both * (place - hinge);
  // That is right close to the joint. Far from it, it would swing flesh out that only lies near a bone, so there the
  // plain way is kept.
  p = mix(mix(turned_ * place + shifted_, turned * place + shifted, share), p, smoothstep(.17, .07, length(place - hinge)));
  vec3 n = both * faces;
  // Bent knees bring the whole of them down, and hips that go out to one side take them along.
  p.y -= .78 * (1. - cos(knees));
  p += about_y(round_) * vec3(sway * .035, 0., 0.);
  // Some are broad and some are slight.
  float broad = .93 + .17 * fract(id * 31.);
  vec3 q = p * vec3(broad, tall, broad) + vec3(jitter.x, jump, jitter.y);
  n = normalize(n / vec3(broad, tall, broad));
  at = vec3(base + across * q.x + upward * q.y, row * ROW + q.z);
  facing_ = vec3(across * n.x + upward * n.y, n.z);
  // Where on the egg of their head it lies, for the two points of light that somebody who has turned round looks
  // out of. Only skin of the head that lies on the egg is anywhere on it.
  float part = floor(more.w / 16.);
  vec3 d = (place - joint[first + HEAD] - YOLK) / EGG;
  peer = part == 1. && held_by(HEAD, one_, other, share) > .5 && length(d) > .93 ? normalize(d) : vec3(9.);
  own = vec4(id, loud, part, thump);
  its = vec4(held_by(HAND, one_, other, share), mine, held_by(ARM, one_, other, share) + held_by(FORE, one_, other, share), p.y * tall);
  vec3 from = at - eye; float depth = dot(from, ahead_);
  gl_Position = vec4(vec2(dot(from, right), dot(from, up)) * zoom * min(size.x, size.y) / size, (depth * (FAR + NEAR) - 2. * FAR * NEAR) / (FAR - NEAR), depth);
}
