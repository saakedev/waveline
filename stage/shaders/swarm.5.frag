#version 300 es
precision highp float;
in vec2 quadUV;
in vec3 tone;
in float blurAmt;
out vec4 color;
void main() {
  // Sharp bird streak tapers crisply head-to-tail; out-of-focus lens birds become soft discs.
  float across = abs(quadUV.x);
  float headTail = quadUV.y;
  float taper = mix(smoothstep(0., .14, headTail) * smoothstep(1., .12, headTail), 1., blurAmt * .65);
  float sharp = exp(-across * across * 3.8) * taper;
  vec2 disc = vec2(quadUV.x, (headTail - .5) * 2.);
  float bokeh = smoothstep(1., .68, length(disc)) * .72;
  float alpha = mix(sharp, bokeh, blurAmt * .82);
  if (alpha < .004) discard;
  color = vec4(tone * alpha, 1.);
}
