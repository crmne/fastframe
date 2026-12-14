//! Rounded corners for a transparent window: after everything else is
//! painted, a pass clears the pixels outside each corner's arc, so the
//! desktop shows there, as Breeze's frame and GTK's client-side decorations
//! leave it.

// egui clips only to rectangles, so the corners take raw OpenGL calls.
#![allow(unsafe_code)]

use std::sync::{Arc, Mutex, Weak};

use eframe::egui_glow;
use eframe::glow::{self, HasContext as _};

/// Clears the window's corners, `radius` points round, at the end of this
/// frame.
pub(crate) fn round(ctx: &egui::Context, radius: f32) {
    // While the window is minimized eframe runs `App::logic` with no pass,
    // and egui keeps what it paints for the next one: one mask per pass, or
    // the corners would be cleared again for each logic-only call.
    let pass = ctx.cumulative_pass_nr();
    let id = egui::Id::unique("fastframe-titlebar-corners-pass");
    let last = ctx.data_mut(|data| {
        let last = data.get_temp::<u64>(id);
        data.insert_temp(id, pass);
        last
    });
    if last == Some(pass) {
        return;
    }
    // The shadow's tiles follow the window's scale, not the app's zoom, so
    // the arcs do too.
    let radius = radius / ctx.zoom_factor();
    let callback = egui_glow::CallbackFn::new(move |info, painter| {
        let [width, height] = info.screen_size_px;
        let radius = radius * info.pixels_per_point;
        // SAFETY: egui calls this on its painting thread with its own GL
        // context current, and restores its state afterwards.
        unsafe { draw(painter.gl(), width as f32, height as f32, radius) };
    });
    let layer = egui::LayerId::new(
        egui::Order::Debug,
        egui::Id::unique("fastframe-titlebar-corners"),
    );
    ctx.layer_painter(layer).add(egui::PaintCallback {
        rect: ctx.content_rect(),
        callback: Arc::new(callback),
    });
}

/// The pass's GL objects, made on the first frame of each GL context.
struct Mask {
    program: glow::Program,
    buffer: glow::Buffer,
    vertex_array: Option<glow::VertexArray>,
    size: Option<glow::UniformLocation>,
    radius: Option<glow::UniformLocation>,
}

/// The GL context the mask was made for, and the mask, `None` when making
/// it failed: a new window brings a new context, and the old objects went
/// with the old one. A failure is not retried in the same context.
static MASK: Mutex<(Weak<glow::Context>, Option<Mask>)> = Mutex::new((Weak::new(), None));

const VERTEX: &str = "
#if NEW_SHADER_INTERFACE
in vec2 a_pos;
#else
attribute vec2 a_pos;
#endif
void main() { gl_Position = vec4(a_pos, 0.0, 1.0); }
";

// How much of each pixel lies outside the nearest corner's arc: 1 clears
// it, 0 keeps it, with a pixel of antialiasing on the arc.
const FRAGMENT: &str = "
#ifdef GL_ES
precision mediump float;
#endif
uniform vec2 u_size;
uniform float u_radius;
#if NEW_SHADER_INTERFACE
out vec4 f_color;
#define gl_FragColor f_color
#endif
void main() {
    vec2 p = gl_FragCoord.xy;
    vec2 centre = clamp(p, vec2(u_radius), u_size - vec2(u_radius));
    float outside = clamp(length(p - centre) - u_radius + 0.5, 0.0, 1.0);
    if (outside <= 0.0) discard;
    gl_FragColor = vec4(outside);
}
";

unsafe fn draw(gl: &Arc<glow::Context>, width: f32, height: f32, radius: f32) {
    let Ok(mut slot) = MASK.lock() else {
        return;
    };
    let (context, mask) = &mut *slot;
    if !context.ptr_eq(&Arc::downgrade(gl)) {
        *context = Arc::downgrade(gl);
        *mask = unsafe { Mask::new(gl) };
    }
    let Some(mask) = mask.as_ref() else {
        return;
    };
    unsafe {
        gl.use_program(Some(mask.program));
        gl.uniform_2_f32(mask.size.as_ref(), width, height);
        gl.uniform_1_f32(mask.radius.as_ref(), radius);
        gl.enable(glow::BLEND);
        // The pixel keeps (1 - outside) of itself, colour and alpha alike:
        // premultiplied, so the corners turn transparent.
        gl.blend_func_separate(
            glow::ZERO,
            glow::ONE_MINUS_SRC_ALPHA,
            glow::ZERO,
            glow::ONE_MINUS_SRC_ALPHA,
        );
        if let Some(vertex_array) = mask.vertex_array {
            gl.bind_vertex_array(Some(vertex_array));
        }
        gl.bind_buffer(glow::ARRAY_BUFFER, Some(mask.buffer));
        gl.enable_vertex_attrib_array(0);
        gl.vertex_attrib_pointer_f32(0, 2, glow::FLOAT, false, 0, 0);
        gl.draw_arrays(glow::TRIANGLES, 0, 3);
        gl.disable_vertex_attrib_array(0);
        if mask.vertex_array.is_some() {
            gl.bind_vertex_array(None);
        }
    }
}

impl Mask {
    unsafe fn new(gl: &Arc<glow::Context>) -> Option<Self> {
        let version = egui_glow::ShaderVersion::get(gl);
        let header = format!(
            "{}\n#define NEW_SHADER_INTERFACE {}\n",
            version.version_declaration(),
            i32::from(version.is_new_shader_interface())
        );
        unsafe {
            let program = gl.create_program().ok()?;
            let mut shaders = Vec::new();
            let mut compiled = true;
            for (kind, source) in [
                (glow::VERTEX_SHADER, VERTEX),
                (glow::FRAGMENT_SHADER, FRAGMENT),
            ] {
                let Ok(shader) = gl.create_shader(kind) else {
                    compiled = false;
                    break;
                };
                gl.shader_source(shader, &format!("{header}{source}"));
                gl.compile_shader(shader);
                gl.attach_shader(program, shader);
                shaders.push(shader);
                if !gl.get_shader_compile_status(shader) {
                    compiled = false;
                    break;
                }
            }
            if compiled {
                gl.bind_attrib_location(program, 0, "a_pos");
                gl.link_program(program);
            }
            for shader in shaders {
                gl.detach_shader(program, shader);
                gl.delete_shader(shader);
            }
            if !compiled || !gl.get_program_link_status(program) {
                gl.delete_program(program);
                return None;
            }
            // One triangle over the whole window.
            let corners: [f32; 6] = [-1.0, -1.0, 3.0, -1.0, -1.0, 3.0];
            let bytes: Vec<u8> = corners
                .iter()
                .flat_map(|value| value.to_ne_bytes())
                .collect();
            let Ok(buffer) = gl.create_buffer() else {
                gl.delete_program(program);
                return None;
            };
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(buffer));
            gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, &bytes, glow::STATIC_DRAW);
            gl.bind_buffer(glow::ARRAY_BUFFER, None);
            Some(Self {
                program,
                buffer,
                vertex_array: gl.create_vertex_array().ok(),
                size: gl.get_uniform_location(program, "u_size"),
                radius: gl.get_uniform_location(program, "u_radius"),
            })
        }
    }
}
