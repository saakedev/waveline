#version 300 es
precision highp float;

//: common

in vec2 qUv;
in float alpha;
in float band;
in float blurAmt;
out vec4 color;

void main() {
  float r = length(qUv);
  if (r > 1.0) discard;
  float sharp = exp(-r * r * 12.0);
  float bokeh = smoothstep(1.0, 0.62, r) * (0.35 + 0.65 * smoothstep(0.32, 0.82, r)) * 0.65;
  float mask = mix(sharp, bokeh, smoothstep(0.30, 0.88, blurAmt));
  vec3 c = mix(hue(band), vec3(1.0), (1.0 - blurAmt) * 0.45);
  color = vec4(c * mask * alpha * 1.15, 1.0);
}
