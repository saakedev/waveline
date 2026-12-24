#version 300 es
precision highp float; precision highp int;
const float UP = 1., DOWN = .5;
bool is(float way, float which) { return abs(way - which) < .1; }
vec3 linear(vec3 c) { return mix(c / 12.92, pow((c + .055) / 1.055, vec3(2.4)), step(.04045, c)); }
const vec2 STEP = vec2(75., 42.) / 8.;

in vec2 uv; out vec4 color; uniform sampler2D picture, bright, red;
void main() {
  color = vec4(texelFetch(picture, ivec2(gl_FragCoord.xy), 0).rgb, 1.);
  float gain = 0., mute = 0., all_ = 0., tight = 0.;
  for (int y = -2; y <= 2; y++) for (int x = -2; x <= 2; x++) {
    float part = float((3 - abs(x)) * (3 - abs(y)));
    vec2 cell = vec2(x, y) / vec2(112., 63.), at = uv + cell * 1.3;
    gain += texture(bright, at).w * part; mute += texture(red, at).w * part; all_ += part;
    tight += texture(bright, uv + cell * .5).w * part;
  }
  // A soft edge, but never one that lets more through than a sharp one would.
  gain = min(gain, tight) / all_; mute /= all_;
  if (gain < .999 || mute > .001) {
    vec3 c = linear(color.rgb);
    // What was burnt out to white would turn grey when it is darkened. It takes the colour of what is around it
    // instead, at the very same brightness.
    float held_ = 1. - gain, was = dot(c, vec3(.2126, .7152, .0722));
    if (held_ > .02) {
      vec3 around = vec3(0.);
      for (int i = 0; i < 12; i++) {
        float a = float(i) * 2.4, r = .5 + float(i) * .22;
        vec3 one = linear(textureLod(picture, uv + vec2(cos(a), sin(a)) * r / vec2(112., 63.), 0.).rgb);
        around += one * (.02 + max(one.r, max(one.g, one.b)) - min(one.r, min(one.g, one.b)));
      }
      float top = max(around.r, max(around.g, around.b));
      if (top > 1e-5 && was > 1e-5) {
        around = pow(around / top, vec3(1.3)) + .004;
        around *= was / dot(around, vec3(.2126, .7152, .0722));
        // Never purer red than the picture itself.
        float pure = around.r / (around.r + around.g + around.b), own = c.r / max(c.r + c.g + c.b, 1e-5);
        c = mix(c, around, min(1., held_ * 1.4) * (1. - smoothstep(.66, .74, pure) * step(own, .74)));
      }
    }
    c *= gain;
    // Red that is held leans the way it leaned already, to orange or to rose, until it is just short of pure, and stays
    // as bright as it was.
    float before = dot(c, vec3(.2126, .7152, .0722)), more = max(0., c.r / .75 - (c.r + c.g + c.b)) * mute;
    float orange = clamp(.42 + (c.g - c.b) / max(c.r * .16, 1e-5), .15, .85);
    c += more * vec3(0., orange, 1. - orange);
    c *= before / max(dot(c, vec3(.2126, .7152, .0722)), 1e-5);
    color.rgb = mix(12.92 * c, 1.055 * pow(max(c, 0.), vec3(1. / 2.4)) - .055, step(.0031308, c));
  }
}
