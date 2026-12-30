use crate::{
    effects::{sample, Effects},
    physics::World,
    rig, track, vec3,
};
use glam::{EulerRot, Mat4, Quat, Vec3};
use glow::*;
use image::{AnimationDecoder, ImageFormat};
use serde_json::Value;
use std::{collections::HashMap, fs::File, io::BufReader, path::Path};
fn num(v: &Value, d: f32) -> f32 {
    if v.is_null() {
        d
    } else {
        v.as_f64().unwrap() as f32
    }
}
fn prop(v: &Value, t: f32, d: f32) -> f32 {
    if v.is_null() {
        d
    } else {
        sample(v, t)
    }
}
fn rot(v: Vec3) -> Mat4 {
    Mat4::from_euler(
        EulerRot::YXZ,
        v.y.to_radians(),
        v.x.to_radians(),
        v.z.to_radians(),
    )
}
struct Clip {
    frames: Vec<(f32, NativeTexture)>,
    aspect: f32,
}
fn index(ends: &[(f32, NativeTexture)], t: f32, repeat: bool) -> usize {
    let dur = ends.last().unwrap().0;
    let time = if repeat { t.rem_euclid(dur) } else { t };
    ends.partition_point(|f| f.0 <= time).min(ends.len() - 1)
}
fn decode(path: &Path) -> image::ImageResult<image::Frames<'static>> {
    let f = BufReader::new(File::open(path)?);
    match image::ImageReader::open(path)?
        .with_guessed_format()?
        .format()
    {
        Some(ImageFormat::Gif) => return Ok(image::codecs::gif::GifDecoder::new(f)?.into_frames()),
        Some(ImageFormat::Png) => {
            let d = image::codecs::png::PngDecoder::new(f)?;
            if d.is_apng()? {
                return Ok(d.apng()?.into_frames());
            }
        }
        _ => {}
    }
    let rgba = image::ImageReader::open(path)?
        .with_guessed_format()?
        .decode()?
        .into_rgba8();
    Ok(image::Frames::new(Box::new(std::iter::once(Ok(
        image::Frame::new(rgba),
    )))))
}
impl Clip {
    unsafe fn load(g: &Context, path: &Path) -> Self {
        let mut frames = vec![];
        let mut time = 0.;
        let mut aspect = 1.;
        for frame in decode(path).expect("image decode") {
            let f = frame.unwrap();
            let (n, d) = f.delay().numer_denom_ms();
            time += (n as f32 / d as f32 * 0.001).max(0.01);
            let img = f.buffer();
            let (w, h) = img.dimensions();
            aspect = w as f32 / h as f32;
            let tex = g.create_texture().unwrap();
            g.bind_texture(TEXTURE_2D, Some(tex));
            g.tex_image_2d(
                TEXTURE_2D,
                0,
                RGBA8 as i32,
                w as i32,
                h as i32,
                0,
                RGBA,
                UNSIGNED_BYTE,
                Some(img.as_raw()),
            );
            for param in [TEXTURE_MAG_FILTER, TEXTURE_MIN_FILTER] {
                g.tex_parameter_i32(TEXTURE_2D, param, LINEAR as i32);
            }
            for param in [TEXTURE_WRAP_S, TEXTURE_WRAP_T] {
                g.tex_parameter_i32(TEXTURE_2D, param, CLAMP_TO_EDGE as i32);
            }
            frames.push((time, tex));
        }
        assert!(!frames.is_empty());
        Self { frames, aspect }
    }
}
fn chase(p: Vec3, target: Vec3, distance: f32) -> Vec3 {
    p + (target - p).clamp_length_max(distance.max(0.))
}
pub struct Images {
    p: NativeProgram,
    clips: HashMap<String, Clip>,
    follow: Vec<Option<(Vec3, f32)>>,
}
impl Images {
    pub unsafe fn new(g: &Context, scene: &Value, path: &str, fx: &Effects) -> Option<Self> {
        let list = scene["images"].as_array()?;
        let root = Path::new(path)
            .canonicalize()
            .unwrap()
            .parent()
            .unwrap()
            .to_owned();
        let mut clips = HashMap::new();
        for s in list {
            let name = s["file"].as_str().expect("image file");
            let path = root.join(name).canonicalize().unwrap();
            assert!(path.starts_with(&root), "use scene-local images");
            clips
                .entry(name.to_owned())
                .or_insert_with(|| Clip::load(g, &path));
        }
        let p = g.create_program().unwrap();
        for (kind, src) in [
            (VERTEX_SHADER, include_str!("shaders/image.vert").to_owned()),
            (
                FRAGMENT_SHADER,
                format!("{}\n{}", fx.source, include_str!("shaders/image.frag")),
            ),
        ] {
            let sh = g.create_shader(kind).unwrap();
            g.shader_source(sh, &format!("#version 330 core\n{src}"));
            g.compile_shader(sh);
            assert!(
                g.get_shader_compile_status(sh),
                "{}",
                g.get_shader_info_log(sh)
            );
            g.attach_shader(p, sh);
            g.delete_shader(sh);
        }
        g.link_program(p);
        assert!(
            g.get_program_link_status(p),
            "{}",
            g.get_program_info_log(p)
        );
        Some(Self {
            p,
            clips,
            follow: vec![None; list.len()],
        })
    }
    pub unsafe fn draw(
        &mut self,
        g: &Context,
        old: NativeProgram,
        s: &Value,
        actors: &[Value],
        world: Option<&World>,
        fx: &Effects,
        t: f32,
    ) {
        let view = Mat4::look_at_rh(track(&s["camera"], t), track(&s["target"], t), Vec3::Y);
        let projection = Mat4::perspective_rh_gl(
            0.85,
            num(&s["width"], 1.) / num(&s["height"], 1.),
            0.05,
            500.,
        );
        let mut draws = vec![];
        for (i, obj) in s["images"].as_array().unwrap().iter().enumerate() {
            let at = num(&obj["appear"], 0.);
            if t < at || t >= num(&obj["hide"], f32::INFINITY) {
                continue;
            }
            let clip = &self.clips[obj["file"].as_str().unwrap()];
            let frame = index(
                &clip.frames,
                (t - at) * num(&obj["speed"], 1.),
                obj["loop"] != false,
            );
            let mut pos = track(&obj["position"], t);
            let mut orient = Quat::IDENTITY;
            let offset = if obj["offset"].is_array() {
                vec3(&obj["offset"])
            } else {
                Vec3::ZERO
            };
            if let Some(j) = obj["physics_block"].as_u64() {
                let Some(m) = world.and_then(|w| w.image_pose(j as usize)) else {
                    continue;
                };
                pos += m.transform_point3(offset);
                orient = m.to_scale_rotation_translation().1;
            } else if let Some(j) = obj["actor"].as_u64() {
                let a = &actors[j as usize];
                if t < num(&a["appear"], 0.) || t > num(&a["hide"], f32::INFINITY) {
                    continue;
                }
                let limb = obj["joint"].as_str().unwrap_or("head");
                let joint = if a["rig"] == "quadruped" {
                    crate::mob::pose(a, t)[(0..10)
                        .find(|k| crate::vanish::joint(a, *k) == limb)
                        .unwrap()]
                } else {
                    rig::pose(a, t)[rig::PARTS.iter().position(|x| *x == limb).unwrap()]
                };
                orient = joint.to_scale_rotation_translation().1;
                pos += joint.transform_point3(offset);
            } else if let Some(j) = obj["group"].as_u64() {
                let a = &s["groups"][j as usize];
                let m = rot(track(&a["rotation"], t));
                pos += track(&a["position"], t) + m.transform_vector3(offset);
                orient = m.to_scale_rotation_translation().1;
            } else if let Some(j) = obj["chase"].as_u64() {
                let target = track(&actors[j as usize]["position"], t) + offset;
                let (prev, last) = self.follow[i].unwrap_or((track(&obj["position"], at), at));
                pos = chase(prev, target, num(&obj["chase_speed"], 4.) * (t - last));
                self.follow[i] = Some((pos, t));
            }
            if obj["billboard"] != false {
                orient = view.inverse().to_scale_rotation_translation().1;
            }
            let width = prop(&obj["width"], t, 1.);
            let model = Mat4::from_rotation_translation(orient, pos)
                * rot(track(&obj["rotation"], t))
                * Mat4::from_scale(Vec3::new(width, width / clip.aspect, 1.));
            draws.push((
                view.transform_point3(pos).z,
                model,
                clip.frames[frame].1,
                obj,
            ));
        }
        draws.sort_by(|a, b| a.0.total_cmp(&b.0));
        g.use_program(Some(self.p));
        g.enable(BLEND);
        g.blend_func(SRC_ALPHA, ONE_MINUS_SRC_ALPHA);
        g.depth_mask(false);
        let u = |name| g.get_uniform_location(self.p, name);
        g.uniform_matrix_4_f32_slice(
            u("vp").as_ref(),
            false,
            &(projection * view).to_cols_array(),
        );
        for (_, model, tex, obj) in draws {
            g.bind_texture(TEXTURE_2D, Some(tex));
            g.uniform_matrix_4_f32_slice(u("card").as_ref(), false, &model.to_cols_array());
            g.uniform_1_f32(
                u("alpha").as_ref(),
                prop(&obj["opacity"], t, 1.).clamp(0., 1.),
            );
            if !fx.bind(g, self.p, obj, t) {
                g.uniform_1_i32(u("effectID").as_ref(), 0);
            }
            g.draw_arrays(TRIANGLE_STRIP, 0, 4);
        }
        g.depth_mask(true);
        g.disable(BLEND);
        g.use_program(Some(old));
    }
}
#[test]
fn pursuit() {
    assert_eq!(chase(Vec3::ZERO, Vec3::X, 2.), Vec3::X);
    assert_eq!(chase(Vec3::ZERO, Vec3::X, 0.4), Vec3::X * 0.4);
}
