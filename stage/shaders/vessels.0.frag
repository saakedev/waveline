#version 300 es
precision highp float;
in vec2 uv; out vec4 color;

//: common

//: walk

uniform vec3 camPos, camTarget, keyDir, rimDir;
uniform float camFov, beatV, beatA, beatWave, flutter, tear, valveOpen, blackout, heartScale;
uniform highp int mode;
uniform vec4 miniPos[12];
uniform vec4 miniInfo[12];

float smin(float a, float b, float k) {
  float h = max(k - abs(a - b), 0.0) / k;
  return min(a, b) - h * h * k * 0.25;
}
float ellip(vec3 p, vec3 r) {
  float k0 = length(p / r);
  return k0 * (k0 - 1.0) / max(length(p / (r * r)), 1e-4);
}
float cap(vec3 p, vec3 a, vec3 b, float ra, float rb) {
  vec3 pa = p - a, ba = b - a;
  float h = clamp(dot(pa, ba) / dot(ba, ba), 0.0, 1.0);
  return length(pa - ba * h) - mix(ra, rb, h);
}
float stump(vec3 p, vec3 a, vec3 b, float rO, float rI) {
  vec3 ba = b - a;
  float l = length(ba);
  float h = dot(p - a, ba) / (l * l);
  float rad = length((p - a) - ba * clamp(h, 0.0, 1.0));
  float jag = 0.035 * sin(p.x * 34.0 + p.z * 29.0) * smoothstep(0.65, 1.0, h);
  float solid = max(rad - rO, (abs(h - 0.5) - 0.5 - jag) * l);
  return max(solid, -max(-(rad - rI), -(h - 0.12) * l));
}

// Something small, pale & fragile curled tightly inside — ONE cohesive hunched body
float curledThing(vec3 p) {
  p -= vec3(0.01, -0.10, -0.02);
  p.xz = turn(0.45 + sin(time * 0.45) * 0.08) * p.xz;
  p.xy = turn(0.18) * p.xy;
  p /= 1.0 + 0.04 * sin(time * 1.4) + 0.045 * beatV;
  // Curved thick spine + hunched shoulders + neck smoothly connected into bowed head
  float torso = cap(p, vec3(-0.08, -0.12, -0.04), vec3(-0.04, 0.05, -0.02), 0.082, 0.072);
  float neck = cap(p, vec3(-0.04, 0.05, -0.02), vec3(0.04, 0.14, 0.04), 0.056, 0.048);
  float head = ellip(p - vec3(0.07, 0.16, 0.07), vec3(0.082, 0.094, 0.086));
  // Folded knees tucked tightly into belly & thin arms clasping shins
  float thigh = cap(p, vec3(-0.04, -0.12, 0.00), vec3(0.09, -0.05, 0.09), 0.048, 0.038);
  float shin = cap(p, vec3(0.09, -0.05, 0.09), vec3(0.01, -0.18, 0.03), 0.036, 0.022);
  float arm = cap(p, vec3(0.00, 0.06, 0.02), vec3(0.09, -0.01, 0.09), 0.028, 0.020);
  float body = smin(smin(torso, neck, 0.055), head, 0.052);
  body = smin(body, smin(thigh, shin, 0.034), 0.040);
  return smin(body, arm, 0.030);
}

// Three broad organic draped wet meat valve curtains slamming open & shut
float valvesSDF(vec3 p, float openAmt) {
  float d = 99.0;
  float sweep = mix(0.11, 0.27, openAmt);
  float dropY = mix(0.24, 0.14, openAmt);
  for (int i = ZERO; i < 3; i++) {
    float a = float(i) * 2.094395 + 0.52;
    vec2 dir = vec2(cos(a), sin(a));
    vec2 side = vec2(-dir.y, dir.x);
    vec3 lp = p - vec3(dir.x * sweep, dropY, -0.04 + dir.y * sweep);
    float across = dot(lp.xz, side);
    float rad = dot(lp.xz, dir) - (0.04 * sin(across * 16.0 + float(i)) + (0.35 - lp.y) * 0.18 * (1.0 - openAmt));
    vec3 q = vec3(across, lp.y + across * across * 0.9, rad);
    float cusp = ellip(q, vec3(0.22, 0.19, 0.034));
    d = smin(d, cusp, 0.045);
  }
  return d;
}

float smax(float a, float b, float k) { return -smin(-a, -b, k); }

vec2 hitInfo; // x = mat, y = extra (fatWeight or cluster band)

float map(vec3 pIn) {
  if (mode == 1) {
    float sq = 1.0 - beatV * 0.10 - flutter * 0.016 * sin(pIn.z * 16.0 + time * 34.0);
    vec3 q = pIn; q.xy *= 1.0 / sq; q.xy = turn(pIn.z * 0.14 + beatV * 0.08) * q.xy;
    float wall = -ellip(q - vec3(0.0, 0.08, 0.25), vec3(1.56, 1.26, 2.48));
    wall += sin(q.x * 5.8 + q.z * 2.4) * sin(q.y * 5.2 - q.z * 2.2) * 0.12 + sin(q.x * 13.0 - q.y * 9.0) * 0.05;
    float crag = sin(q.x * 20.0 + q.z * 15.0) * sin(q.y * 17.0) * 0.04;
    wall = smin(wall, min(min(
      ellip(q - vec3(-0.84, -0.68, 0.32), vec3(0.32, 0.44, 0.36)) + crag,
      ellip(q - vec3(0.88, -0.64, 0.24), vec3(0.34, 0.40, 0.36)) - crag),
      ellip(q - vec3(-0.10, -0.86, -0.18), vec3(0.40, 0.36, 0.38)) + crag), 0.24);
    float d = wall * sq; hitInfo = vec2(3.0, 0.0);
    float vd = valvesSDF((pIn - vec3(0.0, 0.20, -0.58)) * 0.46, valveOpen) / 0.46;
    if (vd < d) { d = vd; hitInfo = vec2(4.0, 0.0); }
    float cd = curledThing((pIn - vec3(0.0, -0.14, -1.16)) * 0.56) / 0.56;
    if (cd < d) { d = cd; hitInfo = vec2(5.0, 0.0); }
    return d;
  }

  if (mode == 2) {
    float best = 99.0; float bestBand = 0.0;
    for (int i = ZERO; i < 12; i++) {
      vec4 mp = miniPos[i]; vec3 off = pIn - mp.xyz;
      float br = length(off) - mp.w * 1.12;
      if (br > best + 0.05) continue;
      vec4 mi = miniInfo[i];
      off.xz = turn(mi.x + mi.y * 0.26) * off.xz * (1.0 - mi.y * 0.14);
      off.xy = turn(-0.32) * off.xy;
      vec3 lp = off / mp.w;
      float cone = mix(1.0, 0.44, smoothstep(0.18, -0.78, lp.y));
      float d = smin(
        ellip((lp - vec3(0.0, -0.10, 0.0)) / vec3(cone, 1.0, cone * 0.92), vec3(0.56, 0.70, 0.48)) * min(cone, 0.9),
        ellip(lp - vec3(0.0, 0.38, -0.02), vec3(0.48, 0.26, 0.30)), 0.16);
      d = smin(d, cap(lp, vec3(-0.02, 0.44, -0.02), vec3(0.08, 0.86, -0.08), 0.14, 0.11), 0.08) * mp.w;
      if (d < best) { best = d; bestBand = mi.z; }
    }
    hitInfo = vec2(0.0, bestBand);
    return best;
  }

  // Main colossal sculpted wet human heart (Chapters 0 & 3)
  float br = length(pIn - vec3(0.0, 0.06, -0.08)) - 1.42 * heartScale;
  if (br > 0.28) { hitInfo = vec2(0.0, 0.0); return br; }

  vec3 p = pIn / heartScale;
  float h = clamp((p.y + 0.78) / 1.32, 0.0, 1.0);
  float localSq = clamp(beatV * exp(-pow((h - beatWave * 0.85) * 1.4, 2.0) * 1.35 + 0.25), -0.25, 1.35);
  float vMask = smoothstep(0.84, 0.26, h);
  p.xz = turn(localSq * vMask * 0.36 * (1.0 - h)) * p.xz;
  p.xz *= 1.0 - localSq * vMask * 0.14 - beatA * smoothstep(0.45, 0.90, h) * 0.13
        + flutter * sin(p.y * 32.0 + time * 46.0) * 0.008;
  p.y *= 1.0 - localSq * vMask * 0.045;

  vec3 v = p; v.xy = turn(-0.30) * v.xy; v.yz = turn(0.14) * v.yz;
  // Single cohesive muscular ventricular mass tapering to ONE rounded blunt apex (no W-notch!)
  float taper = mix(1.0, 0.42, smoothstep(0.24, -0.78, v.y));
  float lv = ellip((v - vec3(0.04, -0.14, 0.0)) / vec3(taper * 1.02, 1.0, taper * 0.92), vec3(0.50, 0.70, 0.47)) * min(taper * 0.92, 0.94);
  float rv = ellip((v - vec3(-0.18, -0.02, 0.12)) / vec3(mix(1.0, 0.62, smoothstep(0.24, -0.52, v.y)), 1.0, 0.88), vec3(0.42, 0.50, 0.37)) * 0.86;
  float body = smin(lv, rv, 0.24);
  float atria = smin(
    ellip(p - vec3(-0.34, 0.30, -0.04), vec3(0.30, 0.28, 0.28)),
    ellip(p - vec3(0.28, 0.30, -0.12), vec3(0.29, 0.27, 0.27)), 0.20);
  float heart = smin(body, atria, 0.22);

  // Softly curved organic AV & interventricular sulcus grooves (no straight horizontal pinch!)
  float warp = sin(v.x * 7.5 + v.z * 5.8) * 0.075 + cos(v.z * 10.5 - v.y * 7.2) * 0.042;
  float avDist = abs(v.y - 0.26 + warp);
  heart += max(0.0, 0.036 - avDist) * smoothstep(0.84, 0.50, length(v.xz)) * 0.32;
  float sulcDist = abs((v.x - 0.01) + (v.y + 0.10) * 0.24 - sin(v.y * 6.0 + v.z * 3.0) * 0.048);
  heart += max(0.0, 0.052 - sulcDist) * smoothstep(0.08, 0.34, v.z) * smoothstep(0.42, -0.46, v.y) * 0.44;

  // Clumpy irregular epicardial fat pads clinging to grooves & base (NO straight belt!)
  float fatClump = sin(v.x * 13.0 + v.y * 10.0 + warp * 12.0) * cos(v.z * 12.0 - v.y * 9.0 + v.x * 7.0);
  float fatPatch = smoothstep(0.18, -0.01, sulcDist) * smoothstep(0.08, 0.32, v.z) * smoothstep(0.42, -0.48, v.y);
  float avPatch = smoothstep(0.15, -0.01, avDist) * smoothstep(-0.18, 0.24, v.z) * 0.85;
  float fatW = clamp(max(fatPatch, avPatch) * smoothstep(-0.15, 0.65, fatClump + 0.28), 0.0, 1.0);

  // 6 sculpted torn hollow great-vessel stumps (no atan() inside march loop!)
  float stumps = smin(
    cap(p, vec3(-0.02, 0.34, -0.02), vec3(0.08, 0.76, -0.02), 0.15, 0.135),
    stump(p, vec3(0.08, 0.74, -0.02), vec3(-0.24, 0.34, -0.32), 0.132, 0.075), 0.08);
  stumps = min(stumps, min(
    stump(p, vec3(0.04, 0.74, -0.04), vec3(0.06, 0.96, -0.05), 0.062, 0.036),
    stump(p, vec3(-0.10, 0.78, -0.10), vec3(-0.24, 0.95, -0.15), 0.056, 0.032)));
  stumps = smin(stumps, min(
    stump(p, vec3(-0.04, 0.34, 0.12), vec3(0.38, 0.56, 0.02), 0.105, 0.062),
    stump(p, vec3(-0.38, 0.36, -0.05), vec3(-0.46, 0.74, -0.04), 0.122, 0.076)), 0.06);
  stumps = min(stumps, stump(p, vec3(-0.36, -0.04, -0.18), vec3(-0.44, -0.28, -0.26), 0.108, 0.068));

  float d = smin(heart, stumps, 0.085);
  float mat = stumps < heart + 0.02 ? 2.0 : 0.0;
  d -= fatW * 0.018 * step(mat, 1.5);

  if (v.z > 0.16 && v.y < 0.32 && v.y > -0.66 && mat < 1.5) {
    float cx = (v.x - 0.02) + (v.y + 0.12) * 0.26 - sin(v.y * 12.0) * 0.028;
    float cor = length(vec2(cx, heart + 0.004)) - mix(0.020, 0.008, smoothstep(0.28, -0.62, v.y));
    if (cor < d + 0.03) { d = smin(d, cor, 0.016); if (cor < 0.008) mat = 6.0; }
  }

  if (tear > 0.01) {
    float jag = sin(p.y * 19.0 + p.x * 6.0) * 0.042 + sin(p.y * 46.0 + 1.3) * 0.020;
    float openW = (0.04 + 0.31 * tear) * smoothstep(0.49 * tear, 0.04, abs(p.y + 0.05));
    float slit = max(abs(p.x - 0.01 - p.y * 0.14 - jag) - openW,
                     max(abs(p.y + 0.05) - 0.45 * tear, -(p.z - 0.04)));
    // Keep thick curved wet posterior wall SOLID (cavity stops at z = -0.22!)
    float cavity = ellip(p - vec3(0.01, -0.05, 0.08), vec3(0.32 * tear + 0.06, 0.45, 0.29));
    float cutVol = smin(cavity, slit, 0.075);
    float carved = smax(d, -cutVol, 0.036);
    if (carved > d + 0.002) { d = carved; mat = 3.0; fatW = 0.0; }
    float vd = valvesSDF(p - vec3(0.0, -0.02, 0.10), valveOpen);
    if (vd < d) { d = vd; mat = 4.0; fatW = 0.0; }
    float cd = curledThing(p);
    if (cd < d) { d = cd; mat = 5.0; fatW = 0.0; }
  }
  hitInfo = vec2(mat, fatW);
  return d * heartScale;
}

float quickBump(vec3 p, float mat, float fatW) {
  // Organic mottled wet muscle bundles (no uniform corduroy stripes!)
  float n1 = noise(p.xy * 7.5 + p.z * 5.2);
  float n2 = noise(p.yz * 15.0 - p.x * 11.0 + n1 * 2.2);
  float bundle = sin((p.y * 18.0 + p.x * 9.0) + n1 * 6.4) * (0.45 + 0.55 * n2);
  float grain = (n2 - 0.5) * 1.15;
  float fatLob = abs(noise(p.xy * 18.0 + p.z * 14.0) - 0.5) * 2.1 + (n2 - 0.5) * 0.5;
  return mat > 4.5 ? grain * 0.16 : mat > 2.5 && mat < 3.5 ? bundle * 0.25 + grain * 0.85 : mix(bundle * 0.34 + grain * 0.52, fatLob * 0.72, fatW);
}

void main() {
  if (blackout > 0.99) { color = vec4(0.0, 0.0, 0.0, 99.0); return; }
  vec2 aspect = vec2(size.x / size.y, 1.0);
  vec2 sc = (pixel() / size * 2.0 - 1.0 - vec2(rest * 0.16, rest * 0.12)) * aspect * (size.x < size.y ? 1.12 : 1.0);
  vec3 fwd = normalize(camTarget - camPos);
  vec3 right = normalize(cross(fwd, abs(fwd.y) > 0.95 ? vec3(0.0, 0.0, 1.0) : vec3(0.0, 1.0, 0.0)));
  vec3 up = cross(right, fwd);
  vec3 rd = normalize(sc.x * right + sc.y * up + fwd * camFov);

  float t = max(0.05, ahead().x), wide = beam(2.3 / size.y / camFov); bool hit = false;
  float maxT = mode == 2 ? 9.4 : 6.4;
  for (int i = ZERO; i < 48 && t < maxT; i++) {
    float d = map(camPos + rd * t);
    if (d < max(0.0016 * t + 0.0005, wide * t)) {
      if (i == 0 && t > 0.05) { t = 0.05; continue; } // the ray ahead went too far
      hit = true; break;
    }
    t += (d - wide * t) * 0.86;
  }
  if (scout > .5) { color = vec4(t * .995, 0., 0., 1.); return; }
  if (!hit) { color = vec4(0.0, 0.0, 0.0, 99.0); return; }

  vec3 p = camPos + rd * t;
  vec2 hi = hitInfo;
  float e = 0.0024 * t + 0.0008;
  // Which way the surface faces, then how much room there is in front of it, close by and further out.
  vec3 n = vec3(0.0);
  float occ = 1.0, occW = 1.0;
  for (int i = ZERO; i < 6; i++) {
    float reach = i == 4 ? 0.14 : 0.30, d = map(i < 4 ? p + corner(i) * e : p + n * reach);
    if (i < 3) n += corner(i) * d;
    else if (i == 3) n = normalize(n + corner(i) * d);
    else if (i == 4) { occ = clamp(d / reach, 0.10, 1.0); occW = occ; if (mode == 2) break; }
    else occW = clamp(d / reach, 0.14, 1.0);
  }

  float fatW = (hi.x < 0.5 && mode != 2) ? smoothstep(0.24, 0.78, hi.y) : 0.0;
  float b0 = quickBump(p, hi.x, fatW);
  float bX = quickBump(p + right * 0.007, hi.x, fatW);
  float bY = quickBump(p + up * 0.007, hi.x, fatW);
  n = normalize(n - (right * (bX - b0) + up * (bY - b0)) * (hi.x > 4.5 ? 0.5 : 1.15));

  vec3 view = -rd;
  float ndv = max(0.0, dot(n, view));
  occ *= 0.40 + 0.60 * occW;

  vec3 oxblood = hue(0.01 + 0.030 * clamp(b0 * 0.5 + 0.5, 0.0, 1.0)) * vec3(1.0, 0.58, 0.38);
  vec3 fatCol = mix(hue(0.42), hue(0.52), 0.35) * vec3(0.92, 0.72, 0.44);
  vec3 valveCol = mix(hue(0.05), hue(0.42), 0.25) * 0.22;
  vec3 embryoCol = mix(hue(0.14), hue(0.44), 0.36) * 0.28;
  vec3 baseCol = mix(oxblood * 0.20, fatCol * 0.24, fatW);
  float rough = mix(48.0, 28.0, fatW), sssStr = mix(0.22, 0.30, fatW), specStr = mix(0.85, 0.90, fatW);

  if (hi.x > 1.5 && hi.x < 2.5) { baseCol = mix(hue(0.02), hue(0.92), 0.20) * 0.20; rough = 58.0; specStr = 0.95; }
  else if (hi.x > 2.5 && hi.x < 3.5) { baseCol = hue(0.01) * 0.095; rough = 46.0; sssStr = 0.24; specStr = 0.42; }
  else if (hi.x > 3.5 && hi.x < 4.5) { baseCol = valveCol; rough = 62.0; sssStr = 0.45; specStr = 0.72; }
  else if (hi.x > 4.5 && hi.x < 5.5) { baseCol = embryoCol; rough = 32.0; sssStr = 0.55; specStr = 0.48; }
  else if (hi.x > 5.5) { baseCol = mix(hue(0.90), hue(0.03), 0.55) * 0.22; rough = 78.0; specStr = 1.25; }

  float miniGlow = 0.0;
  if (mode == 2) {
    vec2 mh = heard(hi.y, 0.04);
    baseCol = mix(oxblood * 0.20, hue(hi.y) * 0.30, 0.38);
    miniGlow = mh.y * mh.y * 0.44;
  }

  // Stronger chiaroscuro: half the enormous heart drops deep into pitch black!
  float dKey = pow(max(0.0, dot(n, keyDir)), 1.35);
  vec3 hKey = normalize(keyDir + view);
  vec3 hRim = normalize(rimDir + view);
  float specKey = pow(max(0.0, dot(n, hKey)), rough);
  float specCoat = pow(max(0.0, dot(n, hKey)), 240.0) * 1.75;
  float fres = pow(1.0 - ndv, 5.2);
  float sss = pow(clamp(dot(view, -keyDir + n * 0.55), 0.0, 1.0), 3.0) * sssStr;

  vec3 sum = baseCol * (0.010 + dKey * 1.02) * occ;
  sum += hue(0.02) * sss * (0.35 + 0.65 * occW);
  sum += mix(hue(0.42), vec3(1.0), 0.56) * (specKey * 0.32 + specCoat) * specStr * occ;
  sum += mix(hue(0.86), vec3(0.88), 0.16) * (max(0.0, dot(n, rimDir)) * 0.08 + fres * 0.18 + pow(max(0.0, dot(n, hRim)), rough * 0.9) * (mode == 1 ? 0.14 : 0.28)) * occ;
  if (mode == 1) sum *= 0.72;

  if (hi.x < 0.5 || hi.x > 5.5) {
    float age = clamp((0.6 - p.y) * 0.65, 0.0, 2.0);
    vec2 vh = heard(hi.x > 5.5 ? 0.10 : clamp(abs(atan(p.x, p.z)) / 3.1416, 0.05, 0.95), age);
    float veinLine = smoothstep(0.07, 0.0, abs(noise(p.xy * 5.2 + p.z * 4.5) - 0.5));
    sum += mix(hue(0.88), hue(0.02), 0.52) * veinLine * (0.04 + vh.y * vh.y * 0.55) * (1.0 - fatW * 0.65) * occ;
  }

  if (tear > 0.05 || mode == 1) {
    vec3 coreAt = mode == 1 ? vec3(0.0, -0.08, -1.14) : vec3(0.02, -0.10, -0.08);
    float dCore = length(p - coreAt);
    float innerVis = mode == 1 ? 1.0 : tear * smoothstep(0.85, 0.18, dCore);
    if (hi.x > 4.5 && hi.x < 5.5) sum += embryoCol * (0.7 + fres * 1.6) * innerVis * 0.6;
    else sum += hue(0.04) * (0.26 / (0.34 + dCore * dCore * 3.0)) * innerVis * occ * 0.7;
  }
  sum += hue(hi.y) * miniGlow * (0.20 + 0.80 * fres);
  sum *= mode == 1 ? smoothstep(4.9, 1.3, t) : mode == 2 ? smoothstep(8.2, 2.5, t) : smoothstep(5.8, 1.9, t);
  color = vec4(max(sum * (1.0 - blackout) * 1.35, vec3(0.0)), t);
}
