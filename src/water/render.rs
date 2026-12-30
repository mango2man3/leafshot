use super::*;
use glow::*;
pub struct Painter {
    program: NativeProgram,
    vao: NativeVertexArray,
    buffer: NativeBuffer,
    vertices: Vec<Vertex>,
    background: NativeTexture,
    resolution: (i32, i32),
}
impl Painter {
    pub unsafe fn new(g: &Context) -> Self {
        let program = g.create_program().unwrap();
        for (kind, src) in [
            (VERTEX_SHADER, include_str!("../shaders/water.vert")),
            (FRAGMENT_SHADER, include_str!("../shaders/water.frag")),
        ] {
            let sh = g.create_shader(kind).unwrap();
            g.shader_source(sh, src);
            g.compile_shader(sh);
            assert!(
                g.get_shader_compile_status(sh),
                "{}",
                g.get_shader_info_log(sh)
            );
            g.attach_shader(program, sh);
            g.delete_shader(sh);
        }
        g.link_program(program);
        assert!(
            g.get_program_link_status(program),
            "{}",
            g.get_program_info_log(program)
        );
        let vao = g.create_vertex_array().unwrap();
        let buffer = g.create_buffer().unwrap();
        g.bind_vertex_array(Some(vao));
        g.bind_buffer(ARRAY_BUFFER, Some(buffer));
        for j in 0..2 {
            g.enable_vertex_attrib_array(j);
            g.vertex_attrib_pointer_f32(j, 3, FLOAT, false, 24, 12 * j as i32);
        }
        Self {
            program,
            vao,
            buffer,
            vertices: vec![],
            background: g.create_texture().unwrap(),
            resolution: (0, 0),
        }
    }
    pub unsafe fn draw(&mut self, g: &Context, water: &Water, scene: &Value, t: f32) {
        self.vertices.clear();
        let mut style = 0;
        let smooth = match &water.engine {
            Engine::VoxelTA(f) => {
                style = if f.glass { 2 } else { 1 };
                let alpha = (t * 60. - water.tick as f32).clamp(0., 1.);
                f.mesh(&mut self.vertices, alpha);
                false
            }
            Engine::Vox(f) => {
                f.mesh(&mut self.vertices);
                false
            }
            Engine::Smooth(f) => {
                f.mesh(&mut self.vertices);
                true
            }
        };
        water.waves.deform(&mut self.vertices, t);
        water.waves.flood_mesh(&mut self.vertices, t);
        if self.vertices.is_empty() {
            return;
        }
        g.use_program(Some(self.program));
        g.bind_vertex_array(Some(self.vao));
        g.bind_buffer(ARRAY_BUFFER, Some(self.buffer));
        let bytes =
            std::slice::from_raw_parts(self.vertices.as_ptr().cast(), self.vertices.len() * 24);
        g.buffer_data_u8_slice(ARRAY_BUFFER, bytes, STREAM_DRAW);
        let loc = |name| g.get_uniform_location(self.program, name);
        let eye = track(&scene["camera"], t);
        let m = Mat4::perspective_rh_gl(
            crate::lens::fov(scene, t),
            val(&scene["width"], 1.) / val(&scene["height"], 1.),
            0.05,
            500.,
        ) * crate::lens::view(scene, t);
        g.uniform_matrix_4_f32_slice(loc("vp").as_ref(), false, &m.to_cols_array());
        for (name, c) in [
            ("eye", eye),
            ("tint", water.color),
            ("sky", vec3(&scene["sky"])),
        ] {
            g.uniform_3_f32(loc(name).as_ref(), c.x, c.y, c.z);
        }
        g.uniform_1_f32(loc("alpha").as_ref(), water.alpha);
        g.uniform_1_f32(loc("day").as_ref(), crate::lighting::daylight(scene, t));
        g.uniform_1_i32(loc("smoothSurface").as_ref(), smooth as i32);
        g.uniform_1_i32(loc("cubeStyle").as_ref(), style);
        g.uniform_1_i32(loc("background").as_ref(), 1);
        g.uniform_1_f32(loc("clockTime").as_ref(), t);
        if style == 2 {
            let w = scene["width"].as_i64().unwrap() as i32;
            let h = scene["height"].as_i64().unwrap() as i32;
            g.active_texture(TEXTURE1);
            g.bind_texture(TEXTURE_2D, Some(self.background));
            if self.resolution != (w, h) {
                g.tex_image_2d(
                    TEXTURE_2D,
                    0,
                    RGBA8 as i32,
                    w,
                    h,
                    0,
                    RGBA,
                    UNSIGNED_BYTE,
                    None,
                );
                g.tex_parameter_i32(TEXTURE_2D, TEXTURE_MIN_FILTER, LINEAR as i32);
                g.tex_parameter_i32(TEXTURE_2D, TEXTURE_MAG_FILTER, LINEAR as i32);
                self.resolution = (w, h);
            }
            g.copy_tex_sub_image_2d(TEXTURE_2D, 0, 0, 0, 0, 0, w, h);
            g.active_texture(TEXTURE0);
        }
        // Only shade the nearest water interface, including for transparent water.
        let n = self.vertices.len() as i32;
        g.color_mask(false, false, false, false);
        g.draw_arrays(TRIANGLES, 0, n);
        g.color_mask(true, true, true, true);
        g.depth_func(EQUAL);
        g.depth_mask(false);
        g.enable(BLEND);
        g.blend_func(SRC_ALPHA, ONE_MINUS_SRC_ALPHA);
        g.draw_arrays(TRIANGLES, 0, n);
        g.disable(BLEND);
        g.depth_mask(true);
        g.depth_func(LESS);
    }
}
