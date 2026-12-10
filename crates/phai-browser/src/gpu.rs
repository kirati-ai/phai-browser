//! The window shown by the graphics card, as Chrome's compositor shows it: Servo draws the page
//! into a texture (OffscreenRenderingContext), which is copied to its place in the window's own
//! back buffer (WindowRenderingContext); the window's frame that phai-app drew (tabs, address
//! bar, menus, the find bar; see-through where the page is) lies over it as a second texture; one
//! present. Nothing is read back to the processor, and a frame of the page alone (scrolling) does
//! not draw the rest of the window again: only the two textures are laid down again.

use std::rc::Rc;

use dpi::PhysicalSize;
use gleam::gl::{self, Gl};
use servo::{OffscreenRenderingContext, RenderingContext, WindowRenderingContext};

/// The frame's texture laid over the page: a triangle that covers the window, its texture's
/// pixels as phai-app keeps them (0xAARRGGBB, so B G R A in memory), premultiplied.
const VERTEX: &str = "#version 300 es
out vec2 uv;
void main() {
    vec2 p = vec2(float((gl_VertexID << 1) & 2), float(gl_VertexID & 2));
    uv = vec2(p.x, 1.0 - p.y);
    gl_Position = vec4(p * 2.0 - 1.0, 0.0, 1.0);
}";

/// The window's canvas keeps no alpha outside what was cleared (Windows' GDI never needed it):
/// outside the page's place every pixel is opaque; inside it, what is drawn over the page (a menu,
/// the find bar) has its own alpha over the see-through.
const FRAGMENT: &str = "#version 300 es
precision mediump float;
in vec2 uv;
uniform sampler2D frame;
uniform vec4 hole;
out vec4 color;
void main() {
    vec4 c = texture(frame, uv).bgra;
    vec2 p = gl_FragCoord.xy;
    bool inside = p.x >= hole.x && p.y >= hole.y && p.x < hole.z && p.y < hole.w;
    color = inside ? c : vec4(c.rgb, 1.0);
}";

pub struct Gpu {
    pub window: Rc<WindowRenderingContext>,
    /// What the web views draw into (as big as the page's place).
    pub offscreen: Rc<OffscreenRenderingContext>,
    gl: Rc<dyn Gl>,
    program: gl::GLuint,
    texture: gl::GLuint,
    vao: gl::GLuint,
    /// The window's size in pixels, and the frame texture's.
    size: (u32, u32),
    texture_size: (u32, u32),
    /// Where the page is in the window (device pixels, from the top left).
    pub page_at: (i32, i32),
    /// A picture of the next frame shown, to be saved here (a test: PHAI_SHOT).
    pub shot: std::cell::RefCell<Option<std::path::PathBuf>>,
}

impl Gpu {
    /// The graphics card's drawing on window `hwnd` (`width` x `height` pixels), the page drawn
    /// `page` big.
    pub fn new(hwnd: isize, width: u32, height: u32, page: (u32, u32)) -> Result<Gpu, String> {
        use raw_window_handle::{DisplayHandle, RawDisplayHandle, RawWindowHandle, Win32WindowHandle, WindowHandle, WindowsDisplayHandle};
        let raw = Win32WindowHandle::new(std::num::NonZeroIsize::new(hwnd).ok_or("no window")?);
        // SAFETY: the window lives as long as the program (phai-app's run), longer than Servo
        let window_handle = unsafe { WindowHandle::borrow_raw(RawWindowHandle::Win32(raw)) };
        let display_handle = unsafe { DisplayHandle::borrow_raw(RawDisplayHandle::Windows(WindowsDisplayHandle::new())) };
        let window = Rc::new(WindowRenderingContext::new(display_handle, window_handle, PhysicalSize::new(width.max(1), height.max(1))).map_err(|e| format!("the graphics card: {e:?}"))?);
        window.make_current().map_err(|e| format!("the graphics card: {e:?}"))?;
        let offscreen = Rc::new(window.offscreen_context(PhysicalSize::new(page.0.max(1), page.1.max(1))));
        let gl = window.gleam_gl_api();
        let shader = |kind, src: &str| -> Result<gl::GLuint, String> {
            let s = gl.create_shader(kind);
            gl.shader_source(s, &[src.as_bytes()]);
            gl.compile_shader(s);
            let mut ok = [0];
            // SAFETY: one value asked, room for one
            unsafe { gl.get_shader_iv(s, gl::COMPILE_STATUS, &mut ok) };
            if ok[0] == 0 {
                return Err(format!("a shader: {}", gl.get_shader_info_log(s)));
            }
            Ok(s)
        };
        let (vs, fs) = (shader(gl::VERTEX_SHADER, VERTEX)?, shader(gl::FRAGMENT_SHADER, FRAGMENT)?);
        let program = gl.create_program();
        gl.attach_shader(program, vs);
        gl.attach_shader(program, fs);
        gl.link_program(program);
        let mut ok = [0];
        // SAFETY: one value asked, room for one
        unsafe { gl.get_program_iv(program, gl::LINK_STATUS, &mut ok) };
        if ok[0] == 0 {
            return Err(format!("the shaders: {}", gl.get_program_info_log(program)));
        }
        let texture = gl.gen_textures(1)[0];
        gl.bind_texture(gl::TEXTURE_2D, texture);
        for (k, v) in [(gl::TEXTURE_MIN_FILTER, gl::NEAREST), (gl::TEXTURE_MAG_FILTER, gl::NEAREST), (gl::TEXTURE_WRAP_S, gl::CLAMP_TO_EDGE), (gl::TEXTURE_WRAP_T, gl::CLAMP_TO_EDGE)] {
            gl.tex_parameter_i(gl::TEXTURE_2D, k, v as gl::GLint);
        }
        gl.bind_texture(gl::TEXTURE_2D, 0);
        let vao = gl.gen_vertex_arrays(1)[0];
        Ok(Gpu { window, offscreen, gl, program, texture, vao, size: (width.max(1), height.max(1)), texture_size: (0, 0), page_at: (0, 0), shot: Default::default() })
    }

    /// The window's new size in pixels.
    pub fn resize_window(&mut self, width: u32, height: u32) {
        let size = (width.max(1), height.max(1));
        if size != self.size {
            self.size = size;
            self.window.resize(PhysicalSize::new(size.0, size.1));
        }
    }

    /// The window's frame (phai-app's, premultiplied 0xAARRGGBB) put in its texture.
    pub fn upload(&mut self, frame: &[u32], w: usize, h: usize) {
        let _ = self.window.make_current();
        let gl = &self.gl;
        // SAFETY: u32s seen as their bytes, as many as there are
        let bytes = unsafe { std::slice::from_raw_parts(frame.as_ptr() as *const u8, frame.len() * 4) };
        gl.bind_texture(gl::TEXTURE_2D, self.texture);
        gl.pixel_store_i(gl::UNPACK_ALIGNMENT, 4);
        if self.texture_size != (w as u32, h as u32) {
            gl.tex_image_2d(gl::TEXTURE_2D, 0, gl::RGBA8 as gl::GLint, w as i32, h as i32, 0, gl::RGBA, gl::UNSIGNED_BYTE, Some(bytes));
            self.texture_size = (w as u32, h as u32);
        } else {
            gl.tex_sub_image_2d(gl::TEXTURE_2D, 0, 0, 0, w as i32, h as i32, gl::RGBA, gl::UNSIGNED_BYTE, bytes);
        }
        gl.bind_texture(gl::TEXTURE_2D, 0);
    }

    /// The window shown: the page (`paint` draws it into its texture first, when there is a new
    /// one), the frame over it, one present.
    /// Gives how long the page's drawing took, and the rest (laying down, presenting).
    pub fn show(&self, paint: impl FnOnce()) -> (std::time::Duration, std::time::Duration) {
        let _ = self.window.make_current();
        let t0 = std::time::Instant::now();
        paint();
        let t1 = std::time::Instant::now();
        self.window.prepare_for_rendering();
        let gl = &self.gl;
        let (w, h) = (self.size.0 as i32, self.size.1 as i32);
        gl.viewport(0, 0, w, h);
        gl.disable(gl::SCISSOR_TEST);
        gl.disable(gl::DEPTH_TEST);
        gl.clear_color(1.0, 1.0, 1.0, 1.0);
        gl.clear(gl::COLOR_BUFFER_BIT);
        // the page to its place (GL counts rows from the bottom)
        let size = self.offscreen.size();
        let (pw, ph) = (size.width as i32, size.height as i32);
        if std::env::var_os("PHAI_GL").is_some() {
            eprintln!("phai-browser: window {w} x {h}, page {pw} x {ph} at {:?}, frame {:?}", self.page_at, self.texture_size);
        }
        if let Some(copy) = self.offscreen.render_to_parent_callback() {
            let rect = euclid::Rect::new(euclid::Point2D::new(self.page_at.0, h - self.page_at.1 - ph), euclid::Size2D::new(pw, ph));
            copy(&self.window.glow_gl_api(), rect);
        }
        // the frame over it
        if self.texture_size != (0, 0) {
            self.window.prepare_for_rendering();
            gl.viewport(0, 0, w, h);
            gl.enable(gl::BLEND);
            gl.blend_func(gl::ONE, gl::ONE_MINUS_SRC_ALPHA);
            gl.use_program(self.program);
            gl.active_texture(gl::TEXTURE0);
            gl.bind_texture(gl::TEXTURE_2D, self.texture);
            gl.uniform_1i(gl.get_uniform_location(self.program, "frame"), 0);
            // the page's place, in GL's rows (from the bottom)
            let (x0, y0) = (self.page_at.0 as f32, (h - self.page_at.1 - ph) as f32);
            gl.uniform_4f(gl.get_uniform_location(self.program, "hole"), x0, y0, x0 + pw as f32, y0 + ph as f32);
            gl.bind_vertex_array(self.vao);
            gl.draw_arrays(gl::TRIANGLES, 0, 3);
            gl.bind_vertex_array(0);
            gl.bind_texture(gl::TEXTURE_2D, 0);
            gl.use_program(0);
            gl.disable(gl::BLEND);
        }
        if let Some(path) = self.shot.borrow_mut().take() {
            let rect = euclid::Box2D::from_size(euclid::Size2D::new(w, h));
            if let Some(img) = self.window.read_to_image(rect) {
                let _ = phai_ui::drawn::save_rgba_png(img.width(), img.height(), img.as_raw(), &path);
            }
        }
        self.window.present();
        (t1 - t0, t1.elapsed())
    }
}
