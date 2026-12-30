// Orthographic directional shadow map. Unit 0 is the atlas, 1 is water refraction.
use glam::{Mat4, Vec3};
use glow::*;
use serde_json::Value;
pub struct Sun {
    texture: NativeTexture,
    fbo: NativeFramebuffer,
    res: i32,
    span: f32,
    bounds: Vec<f32>,
    overlap: f32,
    power: f32,
    bias: f32,
}
impl Sun {
    pub unsafe fn new(g: &Context, c: &Value) -> Option<Self> {
        if c != true && !c.is_object() {
            return None;
        }
        let res = c["resolution"].as_i64().unwrap_or(1536).clamp(128, 4096) as i32;
        let span = c["span"].as_f64().unwrap_or(24.).clamp(1., 500.) as f32;
        let bounds = if c["mode"] == "bevy" {
            let count = c["cascades"].as_u64().unwrap_or(3) as usize;
            crate::cascade::splits(
                count,
                c["first"].as_f64().unwrap_or(6.) as f32,
                c["distance"].as_f64().unwrap_or(54.) as f32,
            )
        } else {
            vec![]
        };
        let texture = g.create_texture().unwrap();
        g.active_texture(TEXTURE2);
        g.bind_texture(TEXTURE_2D_ARRAY, Some(texture));
        g.tex_image_3d(
            TEXTURE_2D_ARRAY,
            0,
            DEPTH_COMPONENT24 as i32,
            res,
            res,
            bounds.len().max(1) as i32,
            0,
            DEPTH_COMPONENT,
            UNSIGNED_INT,
            None,
        );
        for p in [TEXTURE_MIN_FILTER, TEXTURE_MAG_FILTER] {
            g.tex_parameter_i32(TEXTURE_2D_ARRAY, p, NEAREST as i32);
        }
        for p in [TEXTURE_WRAP_S, TEXTURE_WRAP_T] {
            g.tex_parameter_i32(TEXTURE_2D_ARRAY, p, CLAMP_TO_EDGE as i32);
        }
        let fbo = g.create_framebuffer().unwrap();
        g.bind_framebuffer(FRAMEBUFFER, Some(fbo));
        g.framebuffer_texture_layer(FRAMEBUFFER, DEPTH_ATTACHMENT, Some(texture), 0, 0);
        g.draw_buffer(NONE);
        g.read_buffer(NONE);
        assert_eq!(
            g.check_framebuffer_status(FRAMEBUFFER),
            FRAMEBUFFER_COMPLETE
        );
        g.bind_framebuffer(FRAMEBUFFER, None);
        g.bind_texture(TEXTURE_2D_ARRAY, None);
        g.active_texture(TEXTURE0);
        Some(Self {
            texture,
            fbo,
            res,
            span,
            bounds,
            overlap: c["overlap"].as_f64().unwrap_or(0.15).clamp(0.01, 0.5) as f32,
            power: c["strength"].as_f64().unwrap_or(0.46).clamp(0., 1.) as f32,
            bias: c["bias"].as_f64().unwrap_or(1.).max(0.) as f32,
        })
    }
    pub fn layers(&self) -> i32 {
        self.bounds.len().max(1) as i32
    }
    pub unsafe fn setup(
        &self,
        g: &Context,
        p: NativeProgram,
        s: &Value,
        t: f32,
        pass: i32,
        w: i32,
        h: i32,
    ) {
        let cast = pass < 0;
        let c = &s["shadows"];
        let get = |key: &str, default: Vec3| {
            if c[key][0].is_array() {
                crate::track(&c[key], t)
            } else if c[key].is_array() {
                crate::vec3(&c[key])
            } else {
                default
            }
        };
        let dir = get("sun_direction", Vec3::new(-0.8, 1., 0.45)).normalize();
        assert!(dir.is_finite(), "sun_direction must be nonzero");
        let up = if dir.y.abs() > 0.99 { Vec3::Z } else { Vec3::Y };
        let center = get("center", crate::track(&s["target"], t));
        let r = self.span * 0.5;
        let view = Mat4::look_at_rh(dir * self.span * 2., Vec3::ZERO, up);
        let mut shift = view.transform_vector3(center);
        let texel = self.span / self.res as f32;
        shift.x = (shift.x / texel).round() * texel;
        shift.y = (shift.y / texel).round() * texel;
        let vp = Mat4::orthographic_rh_gl(-r, r, -r, r, 0., self.span * 4.)
            * Mat4::from_translation(-shift)
            * view;
        let u = |key: &str| g.get_uniform_location(p, key);
        let mut cast_vp = vp;
        if !self.bounds.is_empty() {
            let camera = crate::lens::view(s, t);
            let light = Mat4::look_at_rh(Vec3::ZERO, -dir, up);
            let mut near = 0.05;
            for (i, &far) in self.bounds.iter().enumerate() {
                let fitted = crate::cascade::fit(
                    camera,
                    light,
                    w as f32 / h as f32,
                    near,
                    far,
                    self.res,
                    crate::lens::fov(s, t),
                );
                if pass == -(i as i32) - 1 {
                    cast_vp = fitted;
                }
                g.uniform_matrix_4_f32_slice(
                    u(&format!("layerVP[{i}]")).as_ref(),
                    false,
                    &fitted.to_cols_array(),
                );
                near = far * (1. - self.overlap);
            }
            g.uniform_1_f32_slice(u("splits[0]").as_ref(), &self.bounds);
            g.uniform_1_f32(u("overlap").as_ref(), self.overlap);
        }
        g.uniform_1_i32(u("cascadeCount").as_ref(), self.bounds.len() as i32);
        g.uniform_matrix_4_f32_slice(u("sunVP").as_ref(), false, &cast_vp.to_cols_array());
        g.uniform_1_i32(u("sunPass").as_ref(), if cast { 1 } else { 2 });
        g.uniform_3_f32(u("toSun").as_ref(), dir.x, dir.y, dir.z);
        g.uniform_2_f32(u("shadowParams").as_ref(), self.power, self.bias);
        g.bind_framebuffer(FRAMEBUFFER, cast.then_some(self.fbo));
        g.active_texture(TEXTURE2);
        g.bind_texture(TEXTURE_2D_ARRAY, (!cast).then_some(self.texture));
        g.active_texture(TEXTURE0);
        if cast {
            g.framebuffer_texture_layer(
                FRAMEBUFFER,
                DEPTH_ATTACHMENT,
                Some(self.texture),
                0,
                -pass - 1,
            );
            g.viewport(0, 0, self.res, self.res)
        } else {
            g.viewport(0, 0, w, h)
        }
    }
}
