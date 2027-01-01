//! Small helpers around OpenGL. Everything made here cleans up after itself.

use glow::HasContext;
use std::cell::{Cell, OnceCell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

pub type Gl = Rc<glow::Context>;
pub type Texture = glow::Texture;

/// How every shader begins, and how it begins where OpenGL is the kind for desktops.
const BEGINS: [&str; 2] = ["#version 300 es\n", "#version 410 core\n"];

/// Whether this is OpenGL the way desktops have it. Everything here is written for the kind phones and browsers have,
/// which Windows gets too. A Mac only has the other one.
pub fn desktop(gl: &Gl) -> bool {
    !gl.version().is_embedded
}

/// What has to be said once before anything is drawn.
pub(crate) fn settle(gl: &Gl) {
    // A desktop only lets a shader choose how large its dots are when it is asked to.
    if desktop(gl) {
        unsafe { gl.enable(glow::PROGRAM_POINT_SIZE) }
    }
}

/// The parts that shaders share, put in where a shader names them. A desktop reads the same lines, once the first one
/// names its own language.
fn whole(source: &str, desktop: bool) -> String {
    let mut text = source.to_string();
    for (name, part) in [
        ("//: screen", shader!("screen.glsl")),
        ("//: common", shader!("common.glsl")),
        ("//: walk", shader!("walk.glsl")),
        ("//: planet", shader!("planet.glsl")),
    ] {
        text = text.replace(name, part);
    }
    if desktop {
        text = text.replacen(BEGINS[0], BEGINS[1], 1);
    }
    text
}

pub const WHOLE: &str = shader!("whole.vert");

thread_local! {
    /// Shaders the graphics driver was given and nobody has asked about yet.
    static BEGUN: RefCell<Vec<glow::Program>> = const { RefCell::new(vec![]) };
}

thread_local! {
    /// What is on the graphics card right now.
    static HELD: Cell<Held> = const { Cell::new(Held { shaders: 0, pictures: 0, bytes: 0 }) };
}

/// What Waveline keeps on the graphics card: shaders, pictures to draw into or read from, and the bytes they take.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Held {
    pub shaders: i64,
    pub pictures: i64,
    pub bytes: i64,
}

pub fn held() -> Held {
    HELD.get()
}

fn keep(shaders: i64, pictures: i64, bytes: i64) {
    let now = HELD.get();
    HELD.set(Held { shaders: now.shaders + shaders, pictures: now.pictures + pictures, bytes: now.bytes + bytes });
}

/// All shaders begun since the last time this was called.
pub(crate) fn begun() -> Vec<glow::Program> {
    BEGUN.take()
}

/// Whether the driver is done with a shader. Where it cannot say, the answer is yes, and the first use waits for it.
/// A shader that is gone is done as well: nobody waits for what will never come.
pub(crate) fn done(gl: &Gl, program: glow::Program) -> bool {
    let says = ["GL_KHR_parallel_shader_compile", "KHR_parallel_shader_compile"].iter().any(|name| gl.supported_extensions().contains(*name));
    !says || unsafe { !gl.is_program(program) || gl.get_program_completion_status(program) }
}

/// A shader. The driver works on it from the moment it is made, and only the first use waits until that is done.
pub struct Program {
    gl: Gl,
    id: glow::Program,
    parts: [glow::Shader; 2],
    names: OnceCell<HashMap<String, (glow::UniformLocation, u32)>>,
}

impl Program {
    /// Without a vertex shader it covers the whole picture and gets `in vec2 uv`.
    pub fn new(gl: &Gl, vert: Option<&str>, frag: &str) -> Self {
        // SAFETY: plain OpenGL calls on a context that is current; nothing made here outlives it.
        unsafe {
            let id = gl.create_program().expect("a program");
            let desktop = desktop(gl);
            let parts = [(glow::VERTEX_SHADER, vert.unwrap_or(WHOLE)), (glow::FRAGMENT_SHADER, frag)].map(|(kind, source)| {
                let shader = gl.create_shader(kind).expect("a shader");
                gl.shader_source(shader, &whole(source, desktop));
                gl.compile_shader(shader);
                gl.attach_shader(id, shader);
                shader
            });
            gl.link_program(id);
            BEGUN.with_borrow_mut(|begun| begun.push(id));
            keep(1, 0, 0);
            Self { gl: gl.clone(), id, parts, names: OnceCell::new() }
        }
    }

    /// Where the numbers go that the shader wants to know.
    ///
    /// # Panics
    /// When the graphics driver refuses the shader: that is a mistake in Waveline and there is nothing to draw without it.
    fn names(&self) -> &HashMap<String, (glow::UniformLocation, u32)> {
        self.names.get_or_init(|| unsafe {
            let (gl, id) = (&self.gl, self.id);
            if !gl.get_program_link_status(id) {
                let said: String = self.parts.iter().map(|part| gl.get_shader_info_log(*part)).collect();
                panic!("shader: {said}{}", gl.get_program_info_log(id));
            }
            for part in self.parts {
                gl.detach_shader(id, part);
                gl.delete_shader(part);
            }
            (0..gl.get_active_uniforms(id))
                .filter_map(|i| gl.get_active_uniform(id, i))
                .filter_map(|one| Some((one.name.trim_end_matches("[0]").to_string(), (gl.get_uniform_location(id, &one.name)?, one.utype))))
                .collect()
        })
    }

    pub fn select(&self) {
        unsafe { self.gl.use_program(Some(self.id)) }
    }

    // A name the compiler dropped is ignored, so a scene can say everything it knows.
    /// One number, whether the shader counts with it or measures.
    pub fn f(&self, name: &str, value: f64) -> &Self {
        match self.names().get(name) {
            Some((at, glow::INT)) => unsafe { self.gl.uniform_1_i32(Some(at), value as i32) },
            Some((at, _)) => unsafe { self.gl.uniform_1_f32(Some(at), value as f32) },
            None => {}
        }
        self
    }
    pub fn v2(&self, name: &str, [x, y]: [f64; 2]) -> &Self {
        if let Some((at, _)) = self.names().get(name) {
            unsafe { self.gl.uniform_2_f32(Some(at), x as f32, y as f32) }
        }
        self
    }
    pub fn v3(&self, name: &str, [x, y, z]: [f64; 3]) -> &Self {
        if let Some((at, _)) = self.names().get(name) {
            unsafe { self.gl.uniform_3_f32(Some(at), x as f32, y as f32, z as f32) }
        }
        self
    }
    pub fn v4(&self, name: &str, [x, y, z, w]: [f64; 4]) -> &Self {
        if let Some((at, _)) = self.names().get(name) {
            unsafe { self.gl.uniform_4_f32(Some(at), x as f32, y as f32, z as f32, w as f32) }
        }
        self
    }
    /// Lists of numbers, places, or whatever else a shader wants several of.
    pub fn list1(&self, name: &str, values: &[f64]) -> &Self {
        if let Some((at, _)) = self.names().get(name) {
            let flat: Vec<f32> = values.iter().map(|value| *value as f32).collect();
            unsafe { self.gl.uniform_1_f32_slice(Some(at), &flat) }
        }
        self
    }
    pub fn list2(&self, name: &str, values: &[[f64; 2]]) -> &Self {
        if let Some((at, _)) = self.names().get(name) {
            unsafe { self.gl.uniform_2_f32_slice(Some(at), &flat(values)) }
        }
        self
    }
    pub fn list3(&self, name: &str, values: &[[f64; 3]]) -> &Self {
        if let Some((at, _)) = self.names().get(name) {
            unsafe { self.gl.uniform_3_f32_slice(Some(at), &flat(values)) }
        }
        self
    }
    pub fn list4(&self, name: &str, values: &[[f64; 4]]) -> &Self {
        if let Some((at, _)) = self.names().get(name) {
            unsafe { self.gl.uniform_4_f32_slice(Some(at), &flat(values)) }
        }
        self
    }
    pub fn texture(&self, name: &str, texture: Option<Texture>, unit: u32) -> &Self {
        if let Some((at, _)) = self.names().get(name) {
            unsafe {
                self.gl.active_texture(glow::TEXTURE0 + unit);
                self.gl.bind_texture(glow::TEXTURE_2D, texture);
                self.gl.uniform_1_i32(Some(at), unit as i32);
            }
        }
        self
    }
}

impl Drop for Program {
    fn drop(&mut self) {
        unsafe {
            if self.names.get().is_none() {
                self.parts.iter().for_each(|part| self.gl.delete_shader(*part));
            }
            self.gl.delete_program(self.id);
        }
        keep(-1, 0, 0);
    }
}

fn flat<const N: usize>(values: &[[f64; N]]) -> Vec<f32> {
    values.iter().flatten().map(|value| *value as f32).collect()
}

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    /// What a screen can show.
    Plain,
    /// Holds more than white, and less than nothing.
    Hdr,
}

/// A picture to draw into.
pub struct Target {
    gl: Gl,
    pub fbo: glow::Framebuffer,
    pub texture: Texture,
    pub width: i32,
    pub height: i32,
    /// How far away everything in it is, if it keeps that.
    far: Option<glow::Renderbuffer>,
    bytes: i64,
}

impl Target {
    pub fn new(gl: &Gl, width: f64, height: f64, kind: Kind) -> Self {
        Self::make(gl, width, height, kind, false)
    }

    /// One that also knows how far away everything in it is, so that what is near can hide what is behind it.
    pub fn deep(gl: &Gl, width: f64, height: f64) -> Self {
        Self::make(gl, width, height, Kind::Hdr, true)
    }

    fn make(gl: &Gl, width: f64, height: f64, kind: Kind, deep: bool) -> Self {
        let (width, height) = (width.round().max(1.0) as i32, height.round().max(1.0) as i32);
        unsafe {
            let texture = gl.create_texture().expect("a texture");
            gl.bind_texture(glow::TEXTURE_2D, Some(texture));
            let (inside, of) = if kind == Kind::Hdr { (glow::RGBA16F, glow::HALF_FLOAT) } else { (glow::RGBA8, glow::UNSIGNED_BYTE) };
            gl.tex_image_2d(glow::TEXTURE_2D, 0, inside as i32, width, height, 0, glow::RGBA, of, glow::PixelUnpackData::Slice(None));
            smooth(gl, glow::LINEAR);
            let fbo = gl.create_framebuffer().expect("a framebuffer");
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(fbo));
            gl.framebuffer_texture_2d(glow::FRAMEBUFFER, glow::COLOR_ATTACHMENT0, glow::TEXTURE_2D, Some(texture), 0);
            let far = deep.then(|| {
                let far = gl.create_renderbuffer().expect("a renderbuffer");
                gl.bind_renderbuffer(glow::RENDERBUFFER, Some(far));
                gl.renderbuffer_storage(glow::RENDERBUFFER, glow::DEPTH_COMPONENT24, width, height);
                gl.framebuffer_renderbuffer(glow::FRAMEBUFFER, glow::DEPTH_ATTACHMENT, glow::RENDERBUFFER, Some(far));
                far
            });
            gl.viewport(0, 0, width, height);
            gl.clear_color(0.0, 0.0, 0.0, 0.0);
            gl.clear(glow::COLOR_BUFFER_BIT);
            let bytes = i64::from(width) * i64::from(height) * (if kind == Kind::Hdr { 8 } else { 4 } + if deep { 4 } else { 0 });
            keep(0, 1, bytes);
            Self { gl: gl.clone(), fbo, texture, width, height, far, bytes }
        }
    }

    pub fn bind(&self) {
        unsafe {
            self.gl.bind_framebuffer(glow::FRAMEBUFFER, Some(self.fbo));
            self.gl.viewport(0, 0, self.width, self.height);
        }
    }

    pub fn size(&self) -> [f64; 2] {
        [f64::from(self.width), f64::from(self.height)]
    }

    /// One dot of it, in its own measure.
    pub fn texel(&self) -> [f64; 2] {
        [1.0 / f64::from(self.width), 1.0 / f64::from(self.height)]
    }

    pub fn copy_to(&self, other: &Target) {
        unsafe {
            self.gl.bind_framebuffer(glow::READ_FRAMEBUFFER, Some(self.fbo));
            self.gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, Some(other.fbo));
            self.gl.blit_framebuffer(0, 0, self.width, self.height, 0, 0, other.width, other.height, glow::COLOR_BUFFER_BIT, glow::NEAREST);
        }
    }
}

impl Drop for Target {
    fn drop(&mut self) {
        unsafe {
            self.gl.delete_framebuffer(self.fbo);
            self.gl.delete_texture(self.texture);
            if let Some(far) = self.far {
                self.gl.delete_renderbuffer(far);
            }
        }
        keep(0, -1, -self.bytes);
    }
}

/// Two that take turns, for anything that grows out of its last picture: read from one, draw into the other, swap.
pub struct Pair {
    both: [Target; 2],
    turn: usize,
}

impl Pair {
    pub fn new(gl: &Gl, width: f64, height: f64, kind: Kind) -> Self {
        Self { both: [Target::new(gl, width, height, kind), Target::new(gl, width, height, kind)], turn: 0 }
    }
    pub fn read(&self) -> &Target {
        &self.both[self.turn]
    }
    pub fn write(&self) -> &Target {
        &self.both[1 - self.turn]
    }
    pub fn swap(&mut self) {
        self.turn = 1 - self.turn;
    }
}

/// A table of numbers a shader can look things up in: four to a place.
pub struct Table {
    gl: Gl,
    pub texture: Texture,
    width: i32,
    height: i32,
}

impl Table {
    pub fn new(gl: &Gl, width: i32, height: i32) -> Self {
        Self::make(gl, width, height, glow::RGBA32F, glow::NEAREST)
    }

    /// One that says what is between two places as well. It is less exact, because that is all every card can do.
    pub fn smooth(gl: &Gl, width: i32, height: i32) -> Self {
        Self::make(gl, width, height, glow::RGBA16F, glow::LINEAR)
    }

    fn make(gl: &Gl, width: i32, height: i32, inside: u32, between: u32) -> Self {
        let nothing = vec![0.0; (width * height * 4) as usize];
        unsafe {
            let texture = gl.create_texture().expect("a texture");
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, Some(texture));
            let from = glow::PixelUnpackData::Slice(Some(floats(&nothing)));
            gl.tex_image_2d(glow::TEXTURE_2D, 0, inside as i32, width, height, 0, glow::RGBA, glow::FLOAT, from);
            smooth(gl, between);
            keep(0, 1, i64::from(width) * i64::from(height) * 16);
            Self { gl: gl.clone(), texture, width, height }
        }
    }

    pub fn fill(&self, values: &[f32]) {
        unsafe {
            self.gl.active_texture(glow::TEXTURE0);
            self.gl.bind_texture(glow::TEXTURE_2D, Some(self.texture));
            let from = glow::PixelUnpackData::Slice(Some(floats(values)));
            self.gl.tex_sub_image_2d(glow::TEXTURE_2D, 0, 0, 0, self.width, self.height, glow::RGBA, glow::FLOAT, from);
        }
    }
}

impl Drop for Table {
    fn drop(&mut self) {
        unsafe { self.gl.delete_texture(self.texture) }
        keep(0, -1, -i64::from(self.width) * i64::from(self.height) * 16);
    }
}

/// Triangles that are worked out once and stay on the graphics card.
pub struct Mesh {
    gl: Gl,
    place: glow::VertexArray,
    buffers: Vec<glow::Buffer>,
    /// Where the copies stand, and at which number the shader finds it.
    stands: Option<(u32, glow::Buffer)>,
    count: i32,
    bytes: i64,
}

impl Mesh {
    /// `parts` are the inputs of the vertex shader in order: how many numbers each corner has, and all of them.
    pub fn new(gl: &Gl, parts: &[(i32, &[f32])], corners: &[u32]) -> Self {
        unsafe {
            let place = gl.create_vertex_array().expect("a vertex array");
            gl.bind_vertex_array(Some(place));
            let mut buffers = vec![];
            for (i, (each, values)) in parts.iter().enumerate() {
                let buffer = gl.create_buffer().expect("a buffer");
                gl.bind_buffer(glow::ARRAY_BUFFER, Some(buffer));
                gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, floats(values), glow::STATIC_DRAW);
                gl.enable_vertex_attrib_array(i as u32);
                gl.vertex_attrib_pointer_f32(i as u32, *each, glow::FLOAT, false, 0, 0);
                buffers.push(buffer);
            }
            let order = gl.create_buffer().expect("a buffer");
            gl.bind_buffer(glow::ELEMENT_ARRAY_BUFFER, Some(order));
            let bytes: Vec<u8> = corners.iter().flat_map(|corner| corner.to_ne_bytes()).collect();
            gl.buffer_data_u8_slice(glow::ELEMENT_ARRAY_BUFFER, &bytes, glow::STATIC_DRAW);
            buffers.push(order);
            gl.bind_vertex_array(None);
            let bytes = (parts.iter().map(|(_, values)| values.len()).sum::<usize>() + corners.len()) as i64 * 4;
            keep(0, 0, bytes);
            Self { gl: gl.clone(), place, buffers, stands: None, count: corners.len() as i32, bytes }
        }
    }

    /// A sheet of so many squares, whose corners know their place from their number alone.
    pub fn sheet(gl: &Gl, wide: u32, high: u32) -> Self {
        let mut corners = vec![];
        for y in 0..high {
            for x in 0..wide {
                let (a, c) = (y * (wide + 1) + x, (y + 1) * (wide + 1) + x);
                corners.extend([a, a + 1, c, a + 1, c + 1, c]);
            }
        }
        Self::new(gl, &[], &corners)
    }

    pub fn draw(&self, copies: i32) {
        self.some(0, self.count, copies);
    }

    /// Copies of a stretch of it: so many corners of its triangles, from the one with this number on.
    pub fn some(&self, first: i32, count: i32, copies: i32) {
        unsafe {
            self.gl.bind_vertex_array(Some(self.place));
            self.gl.draw_elements_instanced(glow::TRIANGLES, count, glow::UNSIGNED_INT, first * 4, copies);
            self.gl.bind_vertex_array(None);
        }
    }

    /// Says where every copy stands: two numbers each, that the shader finds at this number of its own.
    pub fn stand(&mut self, at: u32, places: &[f32]) {
        unsafe {
            self.gl.bind_vertex_array(Some(self.place));
            if self.stands.is_none() {
                let buffer = self.gl.create_buffer().expect("a buffer");
                self.buffers.push(buffer);
                self.gl.enable_vertex_attrib_array(at);
                self.gl.vertex_attrib_divisor(at, 1);
                self.stands = Some((at, buffer));
            }
            let buffer = self.stands.map(|(_, buffer)| buffer);
            self.gl.bind_buffer(glow::ARRAY_BUFFER, buffer);
            self.gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, floats(places), glow::STREAM_DRAW);
            self.gl.bind_vertex_array(None);
        }
    }

    /// As `some`, for the copies that stand in so many of those places, from the one with this number on.
    pub fn there(&self, first: i32, count: i32, from: usize, copies: usize) {
        let Some((at, buffer)) = self.stands else { return };
        unsafe {
            self.gl.bind_vertex_array(Some(self.place));
            self.gl.bind_buffer(glow::ARRAY_BUFFER, Some(buffer));
            self.gl.vertex_attrib_pointer_f32(at, 2, glow::FLOAT, false, 0, from as i32 * 8);
            self.gl.draw_elements_instanced(glow::TRIANGLES, count, glow::UNSIGNED_INT, first * 4, copies as i32);
            self.gl.bind_vertex_array(None);
        }
    }
}

impl Drop for Mesh {
    fn drop(&mut self) {
        unsafe {
            self.gl.delete_vertex_array(self.place);
            for buffer in &self.buffers {
                self.gl.delete_buffer(*buffer);
            }
        }
        keep(0, 0, -self.bytes);
    }
}

/// How the texture that is bound now is looked at between its dots and past its edges.
pub fn smooth(gl: &Gl, filter: u32) {
    for (name, value) in [
        (glow::TEXTURE_MIN_FILTER, filter),
        (glow::TEXTURE_MAG_FILTER, filter),
        (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE),
        (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE),
    ] {
        unsafe { gl.tex_parameter_i32(glow::TEXTURE_2D, name, value as i32) }
    }
}

pub fn floats(values: &[f32]) -> &[u8] {
    // SAFETY: any four bytes of an f32 are four bytes, and they live as long as the slice.
    unsafe { std::slice::from_raw_parts(values.as_ptr().cast(), std::mem::size_of_val(values)) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    /// Every shader there is, as the program carries it.
    fn shaders(folder: &Path, found: &mut Vec<(String, String)>) {
        for entry in std::fs::read_dir(folder).expect("the shaders") {
            let path = entry.expect("a shader").path();
            if path.is_dir() {
                shaders(&path, found);
            } else if path.extension().is_some_and(|kind| kind == "vert" || kind == "frag") {
                found.push((path.display().to_string(), std::fs::read_to_string(&path).expect("its text")));
            }
        }
    }

    #[test]
    fn every_shader_names_its_language_first_and_once() {
        let mut found = vec![];
        shaders(Path::new(concat!(env!("OUT_DIR"), "/shaders")), &mut found);
        assert!(found.len() > 80, "only {} shaders", found.len());
        for (name, text) in found {
            for (desktop, begins) in [(false, BEGINS[0]), (true, BEGINS[1])] {
                let text = whole(&text, desktop);
                assert!(text.starts_with(begins), "{name} begins with {:?}", text.lines().next());
                assert_eq!(text.matches("#version").count(), 1, "{name} names a language more than once");
            }
        }
    }

    #[test]
    fn a_desktop_reads_the_same_shader() {
        let text = shader!("planet.vert");
        let (usual, desktop) = (whole(text, false), whole(text, true));
        assert_eq!(usual.strip_prefix(BEGINS[0]), desktop.strip_prefix(BEGINS[1]));
        assert!(usual.len() > text.len(), "the shared part is put in");
    }
}
