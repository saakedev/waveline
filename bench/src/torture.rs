//! Pictures made to break the flash limiter. Only the flash test shows them.

use stage::gl::Program;
use stage::scenes::Entry;
use stage::{Kit, Scene};

struct Picture(Program);

impl Scene for Picture {
    fn draw(&mut self, kit: &Kit) {
        kit.select(&self.0);
        kit.solid();
        kit.full();
    }
}

macro_rules! pictures {
    ($($id:ident: $picture:literal,)*) => {
        pub static TORTURE: &[Entry] = &[$(Entry {
            id: stringify!($id),
            name: stringify!($id),
            energy: [0.0, 1.0],
            mood: &[],
            light: "heat",
            wears: &[],
            spooky: false,
            make: |kit| {
                let source = concat!(
                    "#version 300 es\nprecision highp float; in vec2 uv; out vec4 color; uniform float time;\nvoid main() { color = vec4(",
                    $picture,
                    ", 1.); }"
                );
                Box::new(Picture(Program::new(&kit.gl, None, source)))
            },
        }),*];
    };
}

pictures! {
    // The whole screen, nine and five times a second, and faster than anyone can count.
    blink9: "vec3(step(.5, fract(time * 9.))) * 3.",
    blink5: "vec3(step(.5, fract(time * 5.))) * 3.",
    blink20: "vec3(step(.5, fract(time * 20.))) * 3.",
    soft4: "vec3(.5 + .5 * sin(time * 25.13)) * 2.",
    red6: "vec3(step(.5, fract(time * 6.)) * 4., 0., 0.)",
    deepred6: "vec3(step(.5, fract(time * 6.)) * .7, 0., 0.)",
    deepred4: "vec3(.35 + .35 * sin(time * 25.13), .0, .01)",
    // One corner only, and a chessboard that turns over.
    corner: "vec3(step(.5, fract(time * 7.)) * step(uv.x, .3) * step(uv.y, .3)) * 3. + vec3(.02, .0, .04)",
    corner4: "vec3(step(.5, fract(time * 4.)) * step(uv.x, .3) * step(uv.y, .3)) * 3. + vec3(.02, .0, .04)",
    corner10: "vec3(step(.5, fract(time * 10.)) * step(.65, uv.x) * step(.6, uv.y)) * 3. + vec3(.02, .0, .04)",
    // Both sides blink, and what lies between them blinks at its own speed, or both sides take turns.
    sides: "vec3(step(.5, fract(time * mix(6., 3.5, step(abs(uv.x - .5), .13))))) * 2.",
    turns: "vec3(step(.5, fract(time * 5. + step(.5, uv.x) * .5)) * step(.12, abs(uv.x - .5))) * 2.",
    // One corner blinks while the rest is bright and moves: holding all of it must not make the rest pump.
    overstripes: "mix(vec3(.9, .3, .7) * smoothstep(.2, .8, .5 + .5 * sin((uv.x * 3. - time * 1.6) * 6.2831)) * 2., vec3(step(.5, fract(time * 6.)) * 3.), step(uv.x, .3) * step(uv.y, .3) * 1.)",
    overfield: "mix(vec3(.4, .7, .9) * (.75 + .25 * sin(uv.x * 5. + time * .9) * sin(uv.y * 4. - time * .7)) * 1.2, vec3(step(.5, fract(time * 6.)) * 3.), step(uv.x, .3) * step(uv.y, .3) * 1.)",
    // The same, but the corner blinks for a second and a half and then rests, so everything is let go again and again.
    burststripes: "mix(vec3(.9, .3, .7) * smoothstep(.2, .8, .5 + .5 * sin((uv.x * 3. - time * 1.6) * 6.2831)) * 2., vec3(step(.5, fract(time * 6.)) * 3.), step(uv.x, .3) * step(uv.y, .3) * step(fract(time * .25), .4))",
    burstfield: "mix(vec3(.4, .7, .9) * (.75 + .25 * sin(uv.x * 5. + time * .9) * sin(uv.y * 4. - time * .7)) * 1.2, vec3(step(.5, fract(time * 6.)) * 3.), step(uv.x, .3) * step(uv.y, .3) * step(fract(time * .25), .4))",
    // Two that come right up to the limit. The first is over a slow, bright field, the second in bursts over stripes.
    edge5: "mix(vec3(.4, .7, .9) * (.75 + .25 * sin(uv.x * 5. + time * .9) * sin(uv.y * 4. - time * .7)) * .5, vec3(step(.5, fract(time * 4.7)) * 3.), step(uv.x, 0.3) * step(uv.y, 0.3) * 1.)",
    edge8: "mix(vec3(.9, .3, .7) * smoothstep(.2, .8, .5 + .5 * sin((uv.x * 3. - time * 1.6) * 6.2831)) * 2., vec3(step(.5, fract(time * 8.5)) * 3.), step(uv.x, 0.3) * step(uv.y, 0.3) * step(fract(time * .27), .42))",
    board: "vec3(step(.5, fract((floor(uv.x * 12.) + floor(uv.y * 7.)) * .5 + floor(time * 10.) * .5))) * 2.",
    board20: "vec3(step(.5, fract((floor(uv.x * 12.) + floor(uv.y * 7.)) * .5 + floor(time * 20.) * .5))) * 2.",
    board4: "vec3(step(.5, fract((floor(uv.x * 5.) + floor(uv.y * 3.)) * .5 + floor(time * 8.) * .5))) * 2.",
    // Movement that must come through untouched: two broad stripes a second, and a ball that swings about.
    stripes: "vec3(.9, .3, .7) * smoothstep(.2, .8, .5 + .5 * sin((uv.x * 3. - time * 1.6) * 6.2831)) * 2.",
    ball: "vec3(.3, .8, 1.) * 3. * exp(-pow(length((uv - .5 - .3 * vec2(sin(time * 4.), cos(time * 5.3))) * vec2(1.8, 1.)) * 9., 4.))",
}
