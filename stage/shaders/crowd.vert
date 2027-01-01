#version 300 es
precision highp float;
layout(location = 0) in vec3 place; layout(location = 1) in vec3 faces; layout(location = 2) in vec4 more;

//: common

// Which column and which row this one stands in.
layout(location = 3) in vec2 cell;

const float ROW = 0.66, APART = .6, ROUND = 24., NEAR = .30, FAR = 40., PI = 3.14159;
// How soon they come down. A little softer than on Earth, or nobody would see it.
const float FALLS = 6.6;
uniform vec3 eye, ahead_, right, up;
uniform float zoom, arms, still, step_, beatAge, roll, sure, tender, waits, stars;
// How far the floor is bent under the lens, now and every twentieth of a second before; how much smaller the ring is
// for being squeezed. crowd/ring.rs has the same numbers.
uniform float bends[12], small;
// Seconds since the floor threw them, and how hard. And who looks: their column, their row, how far they came round.
uniform vec2 flung; uniform vec3 looker;
// Whose body they have: the first or the second.
uniform float body;
// Where every bone turns, for both bodies one after the other.
uniform vec3 joint[38];
// Where it is in the room and which way it faces, and where on the egg of their head it lies (far off if nowhere).
// Whose it is, how loud their note is, which part (0 cloth, 1 skin, 2 hair), and how the beat is where they stand.
// How much they hold a light up, how far they have come round to you, how much of it is an arm, and how high on them it is.
out vec3 at, facing_, peer, palm; out vec4 own, its;
// Where it was on them before they moved, and how far down an arm: 0 at the shoulder, 1 at the elbow, 2 at the wrist.
out vec4 worn;
// Where it is on the floor if that were flat, which way is across there, and who they are for their neighbours.
out vec3 floor_; flat out vec2 across_, cell_;
// What the places where the lamps fall throw on to everybody: on what they wear, and on their edges.
out vec3 thrown_, edged;
uniform vec3 lampAt[8], lampTo[8], tint[8]; uniform vec2 lamp[8];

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

float odd_(float row) { return .5 * mod(row, 2.); }
// How far the floor is bent there. What happens to it under the lens runs along the room.
float bent_at(float z) {
  float ago = min(abs(z - eye.z) * .020 / .05, 10.99); int i = int(ago);
  return mix(bends[i], bends[i + 1], ago - float(i));
}
void main() {
  float col = cell.x, row = cell.y, odd = odd_(row), bent = bent_at(row * ROW);
  // The floor is a piece of a roll that lies along the room, and sometimes all of it.
  float R = small / bent, mid_ = (col + odd) * APART * bent;
  float who = mod(col, ROUND), id = hash(vec2(who + 3.1, mod(row, 389.) + 7.7));
  // Their own piece of floor, as stiff as they are, however the floor lies.
  vec2 across = vec2(cos(mid_), sin(mid_)), upward = vec2(-across.y, across.x), base = vec2(R * across.y, R - R * across.x);

  float band = abs(mod(who + 6., 12.) - 6.) / 6.6 + .04 * id, dist = abs(row * ROW - eye.z);
  // Nobody stands in line with anybody.
  vec2 jitter = vec2(id - .5, fract(id * 17.) - .5) * vec2(.3, .34);
  vec3 you = vec3(dot(eye.xy - base, across), dot(eye.xy - base, upward), eye.z - row * ROW);
  float it = step(abs(col - looker.x), .5) * step(abs(row - looker.y), .5) * looker.z;
  // Everybody stands where they stand, and only we move. Whoever is right in the way of the lens does not step aside,
  // which looked like sliding: they duck, and come up again behind it.
  float close = length(you.xz - jitter), ducks = smoothstep(1.25, .45, close) * smoothstep(3.2, 2.2, you.y);
  // Put the angular seam behind the camera. A viewer moving past a
  // dancer no longer makes the head spin around at the -PI / PI cut.
  float to_you = PI + atan(jitter.x - you.x, jitter.y - you.z);
  // Some are tall and some are not.
  float tall = .98 + .14 * fract(id * 5.) - .05 * body;

  // Everything they do is something the song does, and it runs through the room from the front to the back a few
  // hundredths of a second a row, like a wave. Everybody dances their own way: how much in the knees, how much in
  // the hips.
  float late = dist * .012, keen = .7 + .6 * fract(id * 23.7), hips = .3 + .7 * fract(id * 51.3), held = still;
  // The drum: the whole room dips and comes up. The snare: hands meet over their heads. Their own pitch: arms.
  float thump = heard(.07, late).y, clap = smoothstep(.2, .6, heard(.6, late).y) * (1. - held * step(.35, fract(id * 67.)));
  float tune = heard(band, late + .04).y, deep = bass, quick = clamp(hits.z * 1.5 + treble, 0., 1.);
  // The front rows spring first. Give a hit time to reach the back of
  // the room so the dancers do not move as a single rigid mesh.
  float age = beatAge - max(0., 17. - dist) * .009;
  float pulse = smoothstep(-.04, .04, age) * exp(-max(age, 0.) * 7.) * (1. - rest);
  thump = max(thump, pulse * (.36 + .56 * deep));
  // Nobody who dances waits for the drum: they are at their lowest on the beat, because they know when it comes. This
  // only leads while the beat is sure. What is really struck still counts for more.
  float down_ = .5 + .5 * cos((step_ + .03 - late * 2.) * 2. * PI);
  thump = max(thump, down_ * down_ * down_ * (.20 + .45 * deep) * sure * (1. - rest) * (1. - held));
  float loud = tune * (1. - held * .7);
  // Two beats to go there and back, and everybody starts on their own quarter of it.
  float swing = step_ * PI + floor(fract(id * 9.1) * 4.) * PI * .5;
  // One in ten only knows one dance, and it is the robot: from beat to beat they stand, and then all of them clicks over.
  // Another few bang their heads.
  float kind_ = fract(id * 83.7), robot = step(kind_, .10), bang = step(.10, kind_) * step(kind_, .24);
  if (robot > .5) swing = (floor(step_) + smoothstep(0., .22, fract(step_))) * PI + floor(fract(id * 9.1) * 2.) * PI;
  // One of them may look over their shoulder at you: half of it is the body, and the rest the head. They dance on.
  if (fract(id * 47.) < .5) to_you -= 2. * PI;
  round_ = to_you * it * .54;
  ahead = clamp(to_you * it - round_, -1.45, 1.45);
  // Bass is in the knees and the hips. As the song winds up they get low and tight, each as low as they like, and
  // hardly move.
  float low = held * (1.02 + .34 * fract(id * 13.7));
  knees = (.06 + .22 * deep + .40 * thump * keen) * (1. - held * .6) + low;
  lean = (.06 * deep + .10 * thump) * (1. - held) + low * .50;
  sway = sin(swing) * hips * (.25 + .9 * deep) * (1. - held * .85);
  wind = sin(swing * .5 + id * 6.) * (.3 + .5 * hips) * (.3 + .7 * deep) * (1. - held * .85);
  nod = .16 * thump + .14 * quick * (1. - held) - .04 + low * .22;
  tilt = sin(swing * .5 + id * 3.) * .06 * (1. - held);
  shrug = (.6 * thump + .4 * tune) * (1. - held);
  // A drop throws them off the floor, those round you first. How fast somebody leaves it is all there is to know: how
  // high they get and how long they are gone follows from it. It is away from you or to the side, never into the lens.
  float high_ = fract(id * 73.1), fast = flung.y * (1.0 + 3.1 * high_ * high_ * high_) * smoothstep(.8, 2.4, close) * (1. - it);
  float since = flung.x - close * .020 - .05 * fract(id * 19.), gone_ = 2. * fast / FALLS;
  float flies = clamp(since / max(gone_, 1e-3), 0., 1.), landed = max(0., since - gone_);
  float air = 4. * flies * (1. - flies) * fast * fast / (2. * FALLS), midair = sin(PI * flies) * smoothstep(1., 2.6, fast);
  // Whoever is up there long enough goes over, forwards, backwards or like a wheel, and is back on their feet for the
  // landing.
  float over_ = step(2.7, fast) * (1. + step(4.1, fast)) * (fract(id * 63.) < .6 ? 1. : -1.) * flies * 2. * PI;
  float gives = exp(-landed * 5.) * step(gone_, since) * clamp(fast / 4., 0., 1.);
  vec2 way_ = vec2(cos(id * 40.), abs(sin(id * 40.)));
  // They come down where they stood.
  jitter += way_ * fast * .3 * flies * (1. - flies);
  thrown = clamp(arms - 1., 0., .3) / .3;
  vec2 one = vec2(fract(id * 7.3), fract(id * 7.3 + .37)) * .9;
  lift = max(max(smoothstep(one, one + .25, vec2(arms + tune * .9)) * (1. - held), vec2(clap)), thrown * vec2(1., fract(id * 57.) < .35 ? .25 : 1.));
  // The longer they wait the more of them reach up to the light, one after the other, and look at it.
  float reach = .12 + .8 * fract(id * 77.3), reaches = held * smoothstep(reach, reach + .14, waits * 1.1);
  lift = max(lift, reaches * vec2(.80 + .2 * fract(id * 31.), step(.6, fract(id * 15.)) * .9));
  nod -= held * waits * (.25 + .5 * fract(id * 21.)); lean *= 1. - .35 * reaches;
  // When it is quiet they stand and breathe. In a tender song they all sway together, slowly, and some hold a light up.
  float quiet = max(smoothstep(.35, .8, rest), tender), holds = smoothstep(0., .04, stars * 1.04 - fract(id * 91.));
  lift.x = max(lift.x, holds * (.86 + .1 * fract(id * 33.))); lift.y *= 1. - .8 * tender;
  // Down there they rock from side to side, all of them, and the longer it takes the less they can keep still.
  sway += held * (sin(step_ * PI + id) * (.5 + .9 * waits) + waits * .35 * sin(time * 31. + id * 80.));
  knees += held * waits * (.05 * sin(time * 27. + id * 50.) - .10 * down_);
  float together = sin(step_ * PI * .5 + id * .9 + row * .05) * tender;
  sway = mix(sway, together * 2.1, tender); tilt += together * .13; wind *= 1. - .7 * tender;
  meet = clap * (1. - thrown);
  // An arm that is down pumps with the beat; one that is up waves, and what is high and quick in the song is in
  // their hands.
  crook = (.25 + vec2(fract(id * 29.), fract(id * 37.)) * .5) * (.4 + .9 * thump) * (1. - held) + .12 + held * .5;
  wave_ = sin(swing + vec2(0., 1.3) + id * 5.) * (1. - held) * (1. - clap);
  if (robot > .5) {
    lift = mix(vec2(.42) + .34 * sin(swing * .5 + vec2(0., PI)), lift, max(thrown, held)); crook = vec2(1.25); wave_ = vec2(0.);
    wind = sin(swing) * .7 * (1. - held);
  }
  wave_.x = mix(wave_.x, together * .8, holds); crook.x = mix(crook.x, .25, holds);
  nod += bang * (.62 * thump - .1) * (1. - held); lean += bang * .32 * thump * (1. - held);
  shake = sin(step_ * PI * 4. + vec2(0., 2.) + id * 9.) * quick * (1. - held);
  // Some pogo, others lean far enough to have to catch themselves.
  float hops = smoothstep(.34, .72, hips);
  float pop = 4. * clamp(age * 3.4, 0., 1.) * (1. - clamp(age * 3.4, 0., 1.));
  float party = (.24 + .42 * roll) * (1. - held) * (1. - rest);
  sway += sin(swing + 1.2) * party * (1. - hops) * 2.3;
  tilt += sin(swing + .7) * (.10 + .13 * thump) * (1. - hops) * (1. - held);
  lift = clamp(lift + vec2(pulse, pop) * party * keen, 0., 1.);
  float jump = (.17 * thump * keen + .03 * tune) * (1. - held) + .012 * sin(time * 1.3 + id * 40.) * quiet * (1. - held);
  jump += hops * pop * party * (.35 + deep * .50) * (1. - robot);
  // In the air knees come up and arms go round looking for something to hold. On the floor the knees take it.
  jump = mix(jump, 0., step(1e-3, flies) * step(flies, .999)) + air;
  knees += .85 * midair + .75 * gives; lean += .35 * gives;
  // Whoever ducks goes down on their knees, with the head in and the arms down, and their feet stay on the floor.
  knees = mix(knees, max(knees, 1.45), ducks); lean += .25 * ducks; nod += .35 * ducks; jump *= 1. - ducks;
  lift = mix(lift, .55 + .45 * sin(flung.x * 11. + vec2(0., 2.2) + id * 30.), midair * .85);
  lift *= 1. - .9 * ducks;
  // Whoever looks at you looks up or down to where you are.
  nod = mix(nod, clamp(atan(1.62 * tall - you.y, max(.3, close)), -.7, .9) * .85, it);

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
  // Their feet stay where they are.
  p += about_y(round_) * vec3(sway * .035 * clamp(p.y, 0., 1.), 0., 0.);
  // Some are broad and some are slight.
  float broad = .93 + .17 * fract(id * 31.);
  vec3 q = p * vec3(broad, tall, broad);
  n = normalize(n / vec3(broad, tall, broad));
  if (over_ != 0.) {
    // About the hips, where somebody's weight is.
    vec3 weight = vec3(0., .95 * tall, 0.); float facing_way = fract(id * 7.7) * 1.6;
    mat3 tumbles = about_y(facing_way) * about_x(over_) * about_y(-facing_way);
    q = tumbles * (q - weight) + weight; n = tumbles * n;
  }
  q += vec3(jitter.x, jump, jitter.y);
  at = vec3(base + across * q.x + upward * q.y, row * ROW + q.z);
  facing_ = vec3(across * n.x + upward * n.y, n.z);
  // Where on the egg of their head it lies, for the two points of light that somebody who has turned round looks
  // out of. Only skin of the head that lies on the egg is anywhere on it.
  float part = floor(more.w / 16.);
  vec3 d = (place - joint[first + HEAD] - YOLK) / EGG;
  peer = part == 1. && held_by(HEAD, one_, other, share) > .5 && length(d) > .93 ? normalize(d) : vec3(9.);
  // And where in their hand, for the light that some of them hold.
  palm = holds > .01 && held_by(HAND, one_, other, share) > .3 && place.x > 0. ? place - joint[first + HAND] : vec3(9.);
  // What is skin and what is cloth is decided dot by dot, or a sleeve would end in teeth. Here only: how far down an
  // arm it is, and far off for the head and the neck, which are bare.
  float limb = held_by(ARM, one_, other, share) + held_by(FORE, one_, other, share);
  float bare = held_by(HEAD, one_, other, share) + held_by(NECK, one_, other, share), down_arm = -1.;
  if (limb + held_by(HAND, one_, other, share) > .5) {
    vec3 left = vec3(abs(place.x), place.yz), a = joint[first + ARM], b = joint[first + FORE], c = joint[first + HAND];
    float upper = dot(left - a, b - a) / dot(b - a, b - a), lower = dot(left - b, c - b) / dot(c - b, c - b);
    down_arm = upper < 1. ? upper : 1. + max(lower, 0.);
  } else if (bare > .6) down_arm = 9.;
  worn = vec4(place, down_arm);
  own = vec4(id, loud, part, thump);
  floor_ = vec3((col + odd) * APART + q.x, q.y, row * ROW + q.z); across_ = across; cell_ = cell;
  its = vec4(holds, it, limb, (p.y + .78 * (1. - cos(knees))) * tall);
  // Where a lamp falls everybody throws some of it on, and whoever stands close by gets a little of its colour. And the
  // lamp itself is seen from everywhere: that is the line round everybody who stands against it. Both change so little
  // from one dot to the next that it is enough to know them at the corners.
  thrown_ = edged = vec3(0.); float soft_ = max(still, tender) * (1. - roll);
  vec3 sees = normalize(eye - at);
  for (int i = ZERO; i < 8; i++) {
    float bright = max(tint[i].x, max(tint[i].y, tint[i].z));
    if (bright < .004) continue;
    vec3 patch_ = lampAt[i] + lampTo[i] * (lamp[i].y - .3) - at; float far = dot(patch_, patch_);
    // The one lamp that is left where it is soft reaches further, or there is nobody to see.
    float gives_ = (.09 + .10 * roll + .09 * soft_) / (1. + far * .12 + far * far * mix(mix(.05, .012, soft_), .014, roll)) * 6.;
    vec3 tone = mix(tint[i], vec3(bright), .10);
    thrown_ += tone * gives_ * (.55 + .45 * dot(facing_, patch_) / sqrt(far + .01)) * .5;
    edged += tone * (gives_ * 1.3 + .36 * max(0., .2 - dot(normalize(lampAt[i] - at), sees)));
  }
  // A flat picture this wide pulls everybody at its edges long. This one is bent, so that a head stays round wherever
  // it is: what is at an angle lies twice the tangent of half of it from the middle. crowd.show.frag turns it back.
  vec3 from = at - eye; float deep_ = (length(from) + dot(from, ahead_)) * .5;
  gl_Position = vec4(vec2(dot(from, right), dot(from, up)) * zoom * min(size.x, size.y) / size, (deep_ * (FAR + NEAR) - 2. * FAR * NEAR) / (FAR - NEAR), deep_);
}
