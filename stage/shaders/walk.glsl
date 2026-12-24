// Walking through empty space is most of the work in a solid scene, and neighbours walk the same way. So one ray for every
// 8 by 8 pixels goes ahead (scout is 1), as wide as all of them together, and the pixels start where it stopped.
uniform sampler2D seen; uniform float scout;
vec2 pixel() { return gl_FragCoord.xy * (scout > .5 ? 8. : 1.); }
vec4 ahead() { return scout == 0. ? texelFetch(seen, ivec2(gl_FragCoord.xy) / 8, 0) : vec4(0.); }
// How wide that ray grows with every step away, when one pixel is this far from the next. 0 for the pixels themselves.
float beam(float apart) { return scout > .5 ? apart * 7.6 : 0.; }
