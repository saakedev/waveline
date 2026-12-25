//! The last pass over every picture. It follows the finished picture the way WCAG 2.3.1 counts flashes and stops a
//! stretch of it from brightening again once it has done so three times in little more than a second. Movement passes
//! untouched. It works on what is about to be shown, so it does not matter which scene, skin or change made the flash.
//! This lowers the risk of a seizure. It does not remove it.

use crate::gl::{desktop, smooth, Gl, Program, Texture};
use glow::HasContext;

/// The picture is watched as a grid; stretches are a third of it wide and high, and overlap.
const CELLS: (i32, i32) = (112, 63);
const VIEWS: i32 = 9;

struct Set {
    fbo: glow::Framebuffer,
    textures: Vec<Texture>,
    size: (i32, i32),
}

impl Set {
    fn new(gl: &Gl, size: (i32, i32), count: u32) -> Self {
        unsafe {
            let fbo = gl.create_framebuffer().expect("a framebuffer");
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(fbo));
            let textures = (0..count)
                .map(|i| {
                    let texture = gl.create_texture().expect("a texture");
                    gl.active_texture(glow::TEXTURE0);
                    gl.bind_texture(glow::TEXTURE_2D, Some(texture));
                    // The OpenGL of a Mac is older than this way of asking, and the older way gives the same picture.
                    if desktop(gl) {
                        let nothing = glow::PixelUnpackData::Slice(None);
                        gl.tex_image_2d(glow::TEXTURE_2D, 0, glow::RGBA16F as i32, size.0, size.1, 0, glow::RGBA, glow::HALF_FLOAT, nothing);
                    } else {
                        gl.tex_storage_2d(glow::TEXTURE_2D, 1, glow::RGBA16F, size.0, size.1);
                    }
                    smooth(gl, glow::LINEAR);
                    gl.framebuffer_texture_2d(glow::FRAMEBUFFER, glow::COLOR_ATTACHMENT0 + i, glow::TEXTURE_2D, Some(texture), 0);
                    texture
                })
                .collect();
            gl.draw_buffers(&(0..count).map(|i| glow::COLOR_ATTACHMENT0 + i).collect::<Vec<_>>());
            Self { fbo, textures, size }
        }
    }
}

pub struct Limit {
    gl: Gl,
    cells: [Set; 2],
    views: [Set; 2],
    follow: Program,
    count: Program,
    finish: Program,
    empty: glow::VertexArray,
    turn: usize,
    first: bool,
    last: f64,
}

impl Limit {
    pub fn new(gl: &Gl) -> Self {
        let vert = Some(shader!("limit.vert"));
        Self {
            gl: gl.clone(),
            cells: [Set::new(gl, CELLS, 3), Set::new(gl, CELLS, 3)],
            views: [Set::new(gl, (VIEWS, VIEWS), 2), Set::new(gl, (VIEWS, VIEWS), 2)],
            follow: Program::new(gl, vert, shader!("limit.cells.frag")),
            count: Program::new(gl, vert, shader!("limit.view.frag")),
            finish: Program::new(gl, vert, shader!("limit.show.frag")),
            empty: unsafe { gl.create_vertex_array().expect("a vertex array") },
            turn: 0,
            first: true,
            last: 0.0,
        }
    }

    fn run(&self, program: &Program, to: Option<&Set>, inputs: &[(&str, Texture)], dt: f64) {
        program.select();
        unsafe {
            if let Some(to) = to {
                self.gl.bind_framebuffer(glow::FRAMEBUFFER, Some(to.fbo));
                self.gl.viewport(0, 0, to.size.0, to.size.1);
            }
            for (unit, (name, texture)) in inputs.iter().enumerate() {
                program.texture(name, Some(*texture), unit as u32);
            }
            program.f("dt", dt).f("first", f64::from(u8::from(self.first)));
            self.gl.bind_vertex_array(Some(self.empty));
            self.gl.draw_arrays(glow::TRIANGLES, 0, 3);
        }
    }

    /// Shows the picture. `screen` points drawing at where it is shown; `now` is in milliseconds.
    pub fn show(&mut self, picture: Texture, now: f64, screen: impl FnOnce()) {
        let dt = if self.first { 0.0 } else { ((now - self.last).max(0.0) / 1000.0).min(2.0) };
        self.last = now;
        let (was, next) = (&self.cells[self.turn], &self.cells[1 - self.turn]);
        let (was_view, next_view) = (&self.views[self.turn], &self.views[1 - self.turn]);
        unsafe { self.gl.disable(glow::BLEND) }
        let [bright, red, marks] = was.textures[..] else { return };
        let [brights, reds] = was_view.textures[..] else { return };
        self.run(
            &self.follow,
            Some(next),
            &[("picture", picture), ("bright", bright), ("red", red), ("marks", marks), ("brights", brights), ("reds", reds)],
            dt,
        );
        self.run(&self.count, Some(next_view), &[("marks", next.textures[2]), ("brights", brights), ("reds", reds)], dt);
        screen();
        // The last pass does not ask whether it is the first picture.
        self.run(&self.finish, None, &[("picture", picture), ("bright", next.textures[0]), ("red", next.textures[1])], dt);
        self.turn = 1 - self.turn;
        self.first = false;
    }

    pub fn forget(&mut self) {
        self.first = true;
    }
}

impl Drop for Limit {
    fn drop(&mut self) {
        unsafe {
            for set in self.cells.iter().chain(&self.views) {
                self.gl.delete_framebuffer(set.fbo);
                for texture in &set.textures {
                    self.gl.delete_texture(*texture);
                }
            }
            self.gl.delete_vertex_array(self.empty);
        }
    }
}
