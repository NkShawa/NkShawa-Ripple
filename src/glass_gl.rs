//! Runs only in Slint's current GL context. No frame timer or framebuffer readback.
use super::App;
use glow::{self as gl, HasContext};
use slint::{ComponentHandle, GraphicsAPI, Image, RenderingState};

const VERT: &str = "#version 330 core
out vec2 uv;
void main(){
 vec2 v=vec2((gl_VertexID<<1)&2,gl_VertexID&2);
 uv=vec2(v.x,1.-v.y);
 gl_Position=vec4(v*2.-1.,0.,1.);
}";
struct Surface {
    g: gl::Context,
    program: gl::Program,
    vao: gl::VertexArray,
    textures: [gl::Texture; 2],
    // Two dedicated rim crop textures (0 = tabs bar, 1 = dock) so copy_tex_sub_image_2d
    // reuses GPU allocations instead of reallocating every frame.
    crops: [(Option<gl::Texture>, i32, i32); 2],
    last: Image,
    have_previous: bool,
    loc: [Option<gl::UniformLocation>; 22],
}
impl Surface {
    unsafe fn new(g: gl::Context) -> Result<Self, String> {
        let es = g.version().is_embedded;
        if (g.version().major, g.version().minor) < (3, if es { 0 } else { 3 }) {
            return Err("requires desktop GL 3.3 or GLES 3.0".into());
        }
        let program = g.create_program()?;
        for (kind, source) in [
            (gl::VERTEX_SHADER, VERT),
            (gl::FRAGMENT_SHADER, include_str!("glass.frag")),
        ] {
            let shader = match g.create_shader(kind) {
                Ok(s) => s,
                Err(e) => {
                    g.delete_program(program);
                    return Err(e);
                }
            };
            if es {
                g.shader_source(
                    shader,
                    &source.replace(
                        "#version 330 core",
                        "#version 300 es\nprecision highp float;",
                    ),
                );
            } else {
                g.shader_source(shader, source);
            }
            g.compile_shader(shader);
            if !g.get_shader_compile_status(shader) {
                let err = g.get_shader_info_log(shader);
                g.delete_shader(shader);
                g.delete_program(program);
                return Err(err);
            }
            g.attach_shader(program, shader);
            g.delete_shader(shader);
        }
        g.link_program(program);
        if !g.get_program_link_status(program) {
            let err = g.get_program_info_log(program);
            g.delete_program(program);
            return Err(err);
        }
        let loc = [
            "nowArt", "prevArt", "viewport", "dock", "nav", "radius", "phase", "power", "pulse",
            "home", "linkData", "dpi", "aurora", "touch", "lightMode", "mood", "keyTint",
            "fillTint", "finish", "rimStrength", "cropOrigin", "cropSize",
        ]
        .map(|n| g.get_uniform_location(program, n));
        let vao = g
            .create_vertex_array()
            .inspect_err(|_| g.delete_program(program))?;
        let t = g.create_texture().inspect_err(|_| {
            g.delete_vertex_array(vao);
            g.delete_program(program)
        })?;
        let u = g.create_texture().inspect_err(|_| {
            g.delete_texture(t);
            g.delete_vertex_array(vao);
            g.delete_program(program)
        })?;
        Ok(Self {
            g,
            program,
            vao,
            textures: [t, u],
            crops: [(None, 0, 0), (None, 0, 0)],
            last: Image::default(),
            have_previous: false,
            loc,
        })
    }
    unsafe fn destroy(self) {
        for (tex, _, _) in self.crops {
            if let Some(t) = tex {
                self.g.delete_texture(t);
            }
        }
        for t in self.textures {
            self.g.delete_texture(t)
        }
        self.g.delete_vertex_array(self.vao);
        self.g.delete_program(self.program);
    }
    // The two refracting edges share the same post-render GL state.
    // Capture FemtoVG's bindings once, even when both crops are visible.
    unsafe fn rim(&mut self, w: &App) {
        let a = w.get_lens_scene();
        let strength = w.get_rim_strength();
        let tabs = w.get_tabs_rim() && a.tabs > 48.;
        let dock = strength > 0. && a.r >= 12. && a.width >= 2. * a.r;
        if !tabs && !dock { return; }
        let scale = w.window().scale_factor();
        let g = &self.g;
        let active = g.get_parameter_i32(gl::ACTIVE_TEXTURE);
        let prog = g.get_parameter_program(gl::CURRENT_PROGRAM);
        let vao = g.get_parameter_vertex_array(gl::VERTEX_ARRAY_BINDING);
        let mut rect = [0; 4];
        g.get_parameter_i32_slice(gl::SCISSOR_BOX, &mut rect);
        let caps = [
            gl::BLEND,
            gl::DEPTH_TEST,
            gl::CULL_FACE,
            gl::STENCIL_TEST,
            gl::SCISSOR_TEST,
        ];
        let enabled = caps.map(|c| g.is_enabled(c));
        for (cap, was_enabled) in caps.into_iter().zip(enabled) {
            match (cap == gl::SCISSOR_TEST, was_enabled) {
                (true, false) => g.enable(cap),
                (false, true) => g.disable(cap),
                _ => (),
            }
        }
        g.active_texture(gl::TEXTURE0);
        let old = g.get_parameter_texture(gl::TEXTURE_BINDING_2D);
        let samp = g.get_parameter_sampler(gl::SAMPLER_BINDING);
        g.bind_sampler(0, None);
        g.use_program(Some(self.program));
        g.bind_vertex_array(Some(self.vao));
        g.uniform_1_i32(self.loc[0].as_ref(), 0);
        g.uniform_2_f32(self.loc[2].as_ref(), a.w, a.h);
        g.uniform_1_f32(self.loc[11].as_ref(), scale);
        g.uniform_1_i32(self.loc[14].as_ref(), w.get_light() as i32);
        for (slot, (visible, strength, left, top, span, tall, radius)) in [
            (tabs, 0.72, a.hx, a.tabs_y, a.tabs, a.tabs_height, a.tabs_height * 0.5),
            (dock, strength, a.x, a.y, a.width, a.height, a.r),
        ].into_iter().enumerate() {
            if !visible { continue; }
            let x = ((left - 14.) * scale).floor().max(0.) as i32;
            let y = ((a.h - top - tall - 14.) * scale).floor().max(0.) as i32;
            let width = (((left + span + 14.).min(a.w) * scale).ceil() as i32) - x;
            let height = (((a.h - top + 14.).min(a.h) * scale).ceil() as i32) - y;
            if width <= 0 || height <= 0 {
                continue;
            }
            let (crop_tex, cached_w, cached_h) = &mut self.crops[slot];
            if crop_tex.is_none() {
                *crop_tex = g.create_texture().ok();
                *cached_w = 0;
                *cached_h = 0;
            }
            let Some(tex) = *crop_tex else { continue };
            g.bind_texture(gl::TEXTURE_2D, Some(tex));
            if *cached_w != width || *cached_h != height {
                for k in [gl::TEXTURE_MIN_FILTER, gl::TEXTURE_MAG_FILTER] {
                    g.tex_parameter_i32(gl::TEXTURE_2D, k, gl::LINEAR as i32);
                }
                for k in [gl::TEXTURE_WRAP_S, gl::TEXTURE_WRAP_T] {
                    g.tex_parameter_i32(gl::TEXTURE_2D, k, gl::CLAMP_TO_EDGE as i32);
                }
                g.copy_tex_image_2d(gl::TEXTURE_2D, 0, gl::RGBA as _, x, y, width, height, 0);
                *cached_w = width;
                *cached_h = height;
            } else {
                g.copy_tex_sub_image_2d(gl::TEXTURE_2D, 0, 0, 0, x, y, width, height);
            }
            g.uniform_4_f32(self.loc[3].as_ref(), left, top, span, tall);
            g.uniform_2_f32(self.loc[5].as_ref(), radius, radius);
            g.uniform_1_f32(self.loc[19].as_ref(), strength);
            g.uniform_2_f32(self.loc[20].as_ref(), x as f32, y as f32);
            g.uniform_2_f32(self.loc[21].as_ref(), width as f32, height as f32);
            // The lens samples outside the capsule, but no pixels there can
            // survive its distance test. Keep the full crop, shade only its body.
            let left_px = (left * scale).floor() as i32;
            let bottom_px = ((a.h - top - tall) * scale).floor() as i32;
            let right_px = ((left + span) * scale).ceil() as i32;
            let top_px = ((a.h - top) * scale).ceil() as i32;
            g.scissor(left_px, bottom_px, (right_px-left_px).max(0), (top_px-bottom_px).max(0));
            g.draw_arrays(gl::TRIANGLES, 0, 3);
        }
        g.scissor(rect[0], rect[1], rect[2], rect[3]);
        g.bind_texture(gl::TEXTURE_2D, old);
        g.bind_sampler(0, samp);
        g.active_texture(active as u32);
        g.bind_vertex_array(vao);
        g.use_program(prog);
        for (cap, was_enabled) in caps.into_iter().zip(enabled) {
            match (cap == gl::SCISSOR_TEST, was_enabled) {
                (true, false) => g.disable(cap),
                (false, true) => g.enable(cap),
                _ => (),
            }
        }
    }
    unsafe fn draw(&mut self, w: &App) {
        let image = if w.get_design()==7 {w.get_aurora_art()}else{w.get_lens_art()};
        let update = if image != self.last {
            image.to_rgba8()
        } else {
            None
        };
        let g = &self.g;
        let prog = g.get_parameter_program(gl::CURRENT_PROGRAM);
        let vao = g.get_parameter_vertex_array(gl::VERTEX_ARRAY_BINDING);
        let active = g.get_parameter_i32(gl::ACTIVE_TEXTURE);
        let caps = [
            gl::BLEND,
            gl::DEPTH_TEST,
            gl::SCISSOR_TEST,
            gl::STENCIL_TEST,
            gl::CULL_FACE,
        ];
        let enabled = caps.map(|c| g.is_enabled(c));
        for c in caps {
            g.disable(c)
        }
        let saved = [0, 1].map(|i| {
            g.active_texture(gl::TEXTURE0 + i);
            let state = (
                g.get_parameter_texture(gl::TEXTURE_BINDING_2D),
                g.get_parameter_sampler(gl::SAMPLER_BINDING),
            );
            g.bind_sampler(i, None);
            state
        });
        g.active_texture(gl::TEXTURE0);
        if let Some(buf) = update {
            self.have_previous = self.last.size().width > 0;
            self.textures.swap(0, 1);
            g.bind_texture(gl::TEXTURE_2D, Some(self.textures[0]));
            for (k, v) in [
                (gl::TEXTURE_MIN_FILTER, gl::LINEAR_MIPMAP_LINEAR),
                (gl::TEXTURE_MAG_FILTER, gl::LINEAR),
                (gl::TEXTURE_WRAP_S, gl::CLAMP_TO_EDGE),
                (gl::TEXTURE_WRAP_T, gl::CLAMP_TO_EDGE),
            ] {
                g.tex_parameter_i32(gl::TEXTURE_2D, k, v as i32)
            }
            let row = g.get_parameter_i32(gl::UNPACK_ROW_LENGTH);
            let pbo = g.get_parameter_buffer(gl::PIXEL_UNPACK_BUFFER_BINDING);
            g.bind_buffer(gl::PIXEL_UNPACK_BUFFER, None);
            let skips = [gl::UNPACK_SKIP_ROWS, gl::UNPACK_SKIP_PIXELS].map(|k| {
                let value = g.get_parameter_i32(k);
                g.pixel_store_i32(k, 0);
                (k, value)
            });
            g.pixel_store_i32(gl::UNPACK_ROW_LENGTH, 0);
            g.tex_image_2d(
                gl::TEXTURE_2D,
                0,
                gl::RGBA8 as i32,
                buf.width() as i32,
                buf.height() as i32,
                0,
                gl::RGBA,
                gl::UNSIGNED_BYTE,
                gl::PixelUnpackData::Slice(Some(buf.as_bytes())),
            );
            // Rebuild the scale pyramid only on upload. Blur changes reuse the same texture.
            g.generate_mipmap(gl::TEXTURE_2D);
            g.pixel_store_i32(gl::UNPACK_ROW_LENGTH, row);
            for (k, value) in skips {
                g.pixel_store_i32(k, value);
            }
            g.bind_buffer(gl::PIXEL_UNPACK_BUFFER, pbo);
            self.last = image;
        } else {
            g.bind_texture(gl::TEXTURE_2D, Some(self.textures[0]));
        }
        g.active_texture(gl::TEXTURE1);
        g.bind_texture(
            gl::TEXTURE_2D,
            Some(self.textures[self.have_previous as usize]),
        );
        g.use_program(Some(self.program));
        g.bind_vertex_array(Some(self.vao));
        let a = w.get_lens_scene();
        let loc = &self.loc;
        g.uniform_1_i32(loc[0].as_ref(), 0);
        g.uniform_1_i32(loc[1].as_ref(), 1);
        g.uniform_2_f32(loc[2].as_ref(), a.w, a.h);
        g.uniform_4_f32(loc[3].as_ref(), a.x, a.y, a.width, a.height);
        g.uniform_4_f32(loc[4].as_ref(), a.left, a.top, a.span, a.tall);
        g.uniform_2_f32(loc[5].as_ref(), a.r, a.corner);
        g.uniform_1_f32(
            loc[6].as_ref(),
            if self.have_previous { a.phase } else { 1. },
        );
        g.uniform_1_f32(loc[7].as_ref(), a.power);
        g.uniform_1_f32(loc[8].as_ref(), a.pulse);
        g.uniform_4_f32(loc[9].as_ref(), a.hx, a.hy, a.hw, a.hh);
        g.uniform_4_f32(loc[10].as_ref(), a.seam, a.scroll, a.link, a.tabs);
        g.uniform_1_f32(loc[11].as_ref(), w.window().scale_factor());
        g.uniform_1_i32(loc[12].as_ref(),(w.get_design() == 7) as i32);
        let lod = if w.get_frost() { w.get_blur_amount().clamp(0,44) as f32 / 11. } else { 0. };
        g.uniform_2_f32(loc[18].as_ref(), lod, w.get_glass_alpha().clamp(0.15, 1.));
        g.uniform_3_f32(loc[13].as_ref(),a.pull,a.lift,a.queue);
        g.uniform_1_i32(loc[14].as_ref(), w.get_light() as i32);
        let t = w.get_progress() * std::f32::consts::TAU;
        let orb = if w.get_aurora() && a.hw > 0.0 { 1.0 } else { 0.0 };
        g.uniform_3_f32(loc[15].as_ref(), t, w.get_level().clamp(0.0, 1.0), orb);
        let kl = w.get_album_light();
        let fl = w.get_album_shadow();
        g.uniform_3_f32(
            loc[16].as_ref(),
            kl.red() as f32 / 255.0,
            kl.green() as f32 / 255.0,
            kl.blue() as f32 / 255.0,
        );
        g.uniform_3_f32(
            loc[17].as_ref(),
            fl.red() as f32 / 255.0,
            fl.green() as f32 / 255.0,
            fl.blue() as f32 / 255.0,
        );
        g.uniform_1_f32(loc[19].as_ref(), 0.);
        g.draw_arrays(gl::TRIANGLES, 0, 3);
        for (i, (tex, sampler)) in saved.into_iter().enumerate() {
            g.active_texture(gl::TEXTURE0 + i as u32);
            g.bind_texture(gl::TEXTURE_2D, tex);
            g.bind_sampler(i as u32, sampler);
        }
        g.active_texture(active as u32);
        g.bind_vertex_array(vao);
        g.use_program(prog);
        for (c, on) in caps.into_iter().zip(enabled) {
            if on {
                g.enable(c)
            }
        }
    }
}
pub fn hook(w: &App) -> impl FnMut(&RenderingState, &GraphicsAPI<'_>) {
    let weak = w.as_weak();
    let mut surface: Option<Surface> = None;
    move |stage, api| {
        let GraphicsAPI::NativeOpenGL { get_proc_address } = api else {
            return;
        };
        // SAFETY: Slint guarantees a current context for the duration of this callback.
        unsafe {
            match stage {
                RenderingState::RenderingSetup => {
                    if std::env::var_os("NS_DISABLE_LENS").is_some() {
                        return;
                    }
                    match Surface::new(gl::Context::from_loader_function_cstr(|n| {
                        get_proc_address(n)
                    })) {
                        Ok(s) => {
                            surface = Some(s);
                            if let Some(w) = weak.upgrade() {
                                w.set_lens_ready(true);
                            }
                        }
                        Err(e) => eprintln!("Glass fallback: {e}"),
                    }
                }
                RenderingState::BeforeRendering => {
                    if let (Some(s), Some(w)) = (surface.as_mut(), weak.upgrade()) {
                        if w.get_lens_active() {
                            s.draw(&w)
                        }
                    }
                }
                RenderingState::AfterRendering => {
                    if let (Some(s), Some(w)) = (surface.as_mut(), weak.upgrade()) {
                        if w.get_lens_active() {
                            s.rim(&w)
                        }
                    }
                }
                RenderingState::RenderingTeardown => {
                    if let Some(s) = surface.take() {
                        s.destroy()
                    }
                    if let Some(w) = weak.upgrade() {
                        w.set_lens_ready(false)
                    }
                }
                _ => {}
            }
        }
    }
}
