use crate::{mob, models::Model, rig, track, vanish};
use fontdue::{
    layout::{CoordinateSystem, Layout, TextStyle},
    Font,
};
use glam::{Mat4, Vec3};
use glow::*;
use serde_json::Value;
use std::{collections::HashMap, path::Path};

fn num(x: &Value, d: f32) -> f32 {
    x.as_f64().map_or(d, |v| v as f32)
}
fn selected(text: &Value, t: f32) -> Option<&str> {
    if let Some(s) = text.as_str() {
        return Some(s);
    }
    text.as_array()?
        .iter()
        .rev()
        .find(|k| num(&k[0], 0.) <= t)?[1]
        .as_str()
}
fn mask(font: &Font, text: &str, bubble: bool) -> (usize, usize, Vec<u8>) {
    let mut l = Layout::new(CoordinateSystem::PositiveYDown);
    l.append(&[font], &TextStyle::new(text, 48., 0));
    let glyphs = l.glyphs();
    let left = glyphs.iter().map(|g| g.x as i32).min().unwrap_or(0);
    let top = glyphs.iter().map(|g| g.y as i32).min().unwrap_or(0);
    let w = glyphs
        .iter()
        .map(|g| (g.x as i32 - left) as usize + g.width)
        .max()
        .unwrap_or(0)
        + 40;
    let h = glyphs
        .iter()
        .map(|g| (g.y as i32 - top) as usize + g.height)
        .max()
        .unwrap_or(0)
        + 26
        + if bubble { 16 } else { 0 };
    assert!(w <= 8192 && h <= 4096, "tag too large");
    let mut data = vec![0u8; w * h];
    for g in glyphs {
        let (_, pixels) = font.rasterize_config(g.key);
        for (i, c) in pixels.iter().enumerate() {
            let j = (13 + (g.y as i32 - top) as usize + i / g.width) * w
                + 20
                + (g.x as i32 - left) as usize
                + i % g.width;
            data[j] = data[j].max(*c);
        }
    }
    (w, h, data)
}
struct Label {
    spec: Value,
    images: HashMap<String, (NativeTexture, f32, f32)>,
}
pub struct Tags {
    program: NativeProgram,
    labels: Vec<Label>,
}
impl Tags {
    pub unsafe fn new(gl: &Context, scene: &Value, dir: &Path) -> Option<Self> {
        let list = scene["tags"].as_array()?;
        let p = gl.create_program().unwrap();
        for (kind, src) in [
            (VERTEX_SHADER, include_str!("shaders/tag.vert")),
            (FRAGMENT_SHADER, include_str!("shaders/tag.frag")),
        ] {
            let shader = gl.create_shader(kind).unwrap();
            gl.shader_source(shader, src);
            gl.compile_shader(shader);
            assert!(
                gl.get_shader_compile_status(shader),
                "{}",
                gl.get_shader_info_log(shader)
            );
            gl.attach_shader(p, shader);
            gl.delete_shader(shader);
        }
        gl.link_program(p);
        assert!(
            gl.get_program_link_status(p),
            "{}",
            gl.get_program_info_log(p)
        );
        let mut fonts = HashMap::new();
        let mut labels = vec![];
        gl.pixel_store_i32(UNPACK_ALIGNMENT, 1);
        for s in list {
            let file = s["font"].as_str().unwrap_or("");
            let font = fonts.entry(file).or_insert_with(|| {
                let bytes = if file.is_empty() {
                    include_bytes!("../fonts/DejaVuSans-Bold.ttf").to_vec()
                } else {
                    std::fs::read(dir.join(file)).expect("tag font")
                };
                Font::from_bytes(bytes, Default::default()).expect("tag font")
            });
            let mut images = HashMap::new();
            for text in s["text"].as_str().into_iter().chain(
                s["text"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|k| k[1].as_str()),
            ) {
                if text.is_empty() || images.contains_key(text) {
                    continue;
                }
                let (w, h, data) = mask(font, text, s["bubble"] == true);
                let tex = gl.create_texture().unwrap();
                gl.bind_texture(TEXTURE_2D, Some(tex));
                gl.tex_image_2d(
                    TEXTURE_2D,
                    0,
                    R8 as i32,
                    w as i32,
                    h as i32,
                    0,
                    RED,
                    UNSIGNED_BYTE,
                    Some(&data),
                );
                for param in [TEXTURE_MIN_FILTER, TEXTURE_MAG_FILTER] {
                    gl.tex_parameter_i32(TEXTURE_2D, param, LINEAR as i32)
                }
                images.insert(text.to_owned(), (tex, w as f32 / 48., h as f32 / 48.));
            }
            labels.push(Label {
                spec: s.clone(),
                images,
            });
        }
        gl.pixel_store_i32(UNPACK_ALIGNMENT, 4);
        Some(Self { program: p, labels })
    }
    pub unsafe fn draw(
        &self,
        g: &Context,
        old: NativeProgram,
        scene: &Value,
        actors: &[Value],
        models: &[Model],
        vertices: &[f32],
        t: f32,
    ) {
        let view = Mat4::look_at_rh(
            track(&scene["camera"], t),
            track(&scene["target"], t),
            Vec3::Y,
        );
        let projection = Mat4::perspective_rh_gl(
            0.85,
            num(&scene["width"], 1.) / num(&scene["height"], 1.),
            0.05,
            500.,
        );
        let u = |name| g.get_uniform_location(self.program, name);
        g.use_program(Some(self.program));
        g.uniform_matrix_4_f32_slice(u("projection").as_ref(), false, &projection.to_cols_array());
        g.enable(BLEND);
        g.blend_func(SRC_ALPHA, ONE_MINUS_SRC_ALPHA);
        g.depth_mask(false);
        let mut draws = vec![];
        for l in &self.labels {
            let s = &l.spec;
            if t < num(&s["appear"], 0.) || t > num(&s["hide"], f32::INFINITY) {
                continue;
            }
            let Some(img) = selected(&s["text"], t).and_then(|k| l.images.get(k)) else {
                continue;
            };
            let mut pos = track(&s["position"], t);
            let mut alpha = num(&s["opacity"], 1.);
            if let Some(i) = s["actor"].as_u64() {
                let a = &actors[i as usize];
                if t < num(&a["appear"], 0.) || t > num(&a["hide"], f32::INFINITY) {
                    continue;
                }
                alpha *= vanish::visibility(a, t);
                pos += if a["rig"] == "quadruped" {
                    mob::pose(a, t)[2].transform_point3(Vec3::Y * 1.2)
                } else {
                    rig::pose(a, t)[1].transform_point3(Vec3::Y * 8.5)
                };
            } else if let Some(i) = s["model"].as_u64() {
                let i = i as usize;
                let spec = &scene["models"][i];
                let mut point = None;
                models[i].draw(spec, t, actors, |start, count, m| {
                    let mut p = m.transform_point3(Vec3::ZERO);
                    p.y = vertices[start as usize * 15..(start + count) as usize * 15]
                        .chunks_exact(15)
                        .map(|v| m.transform_point3(Vec3::new(v[0], -v[1], v[2])).y)
                        .fold(f32::NEG_INFINITY, f32::max);
                    point = Some(p);
                });
                let Some(anchor) = point else { continue };
                pos += anchor;
                alpha *= vanish::visibility(spec, t);
            }
            pos.y += num(&s["height"], 0.15) + num(&s["bob"], 0.) * (t * 4.).sin();
            let v = view.transform_point3(pos);
            if v.z < -0.05 && alpha > 0. {
                draws.push((v, s, img, alpha));
            }
        }
        draws.sort_by(|a, b| a.0.z.total_cmp(&b.0.z));
        for (v, s, &(tex, w, h), alpha) in draws {
            if s["through_walls"] == true {
                g.disable(DEPTH_TEST)
            } else {
                g.enable(DEPTH_TEST)
            }
            g.bind_texture(TEXTURE_2D, Some(tex));
            let size = num(&s["size"], 0.22);
            g.uniform_3_f32(u("anchor").as_ref(), v.x, v.y, v.z);
            g.uniform_2_f32(u("extent").as_ref(), w * size, h * size);
            let bubble = s["bubble"] == true;
            let light = [1.; 4];
            let dark = [0.03, 0.04, 0.10, 0.88];
            for (key, name, default) in [
                ("color", "ink", if bubble { dark } else { light }),
                ("background", "paper", if bubble { light } else { dark }),
            ] {
                let rgba: [f32; 4] = std::array::from_fn(|i| num(&s[key][i], default[i]));
                g.uniform_4_f32_slice(u(name).as_ref(), &rgba);
            }
            g.uniform_1_f32(u("opacity").as_ref(), alpha);
            g.uniform_1_f32(
                u("phase").as_ref(),
                if s["rainbow"] == true { t * 0.5 } else { -1. },
            );
            g.uniform_1_i32(u("bubble").as_ref(), bubble as i32);
            g.draw_arrays(TRIANGLE_STRIP, 0, 4);
        }
        g.enable(DEPTH_TEST);
        g.depth_mask(true);
        g.disable(BLEND);
        g.use_program(Some(old));
    }
}
#[test]
fn timed_text() {
    let keys = serde_json::json!([[1, "hello"], [2, "world"], [3, null]]);
    assert_eq!(selected(&keys, 0.), None);
    assert_eq!(selected(&keys, 2.), Some("world"));
    assert_eq!(selected(&keys, 3.), None);
}
