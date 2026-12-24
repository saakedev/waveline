#version 300 es
precision highp float;
in vec2 uv; out vec4 color; uniform sampler2D source; uniform vec2 texel;
void main() {
  vec3 sum = texture(source, uv).rgb * 4.;
  sum += texture(source, uv + texel).rgb + texture(source, uv - texel).rgb;
  sum += texture(source, uv + texel * vec2(1, -1)).rgb + texture(source, uv + texel * vec2(-1, 1)).rgb;
  // A dot a scene could not work out must not spread through the glow.
  color = vec4(sum.r + sum.g + sum.b >= 0. && sum.r + sum.g + sum.b < 1e6 ? min(sum / 8., vec3(24.)) : vec3(0.), 1.);
}
