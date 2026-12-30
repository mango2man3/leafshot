use crate::{rig, track, vec3};
use glam::{EulerRot, Mat4, Quat, Vec3, Vec4};
use glow::HasContext;
use serde_json::Value;
use std::path::Path;
mod blockbench;
mod formats;

pub struct Atlas {
    pub first: usize,
    pub tiles: Vec<Vec<u8>>,
}
impl Atlas {
    fn add(&mut self, img: image::DynamicImage) -> usize {
        let id = self.first + self.tiles.len();
        assert!(id < 64, "model textures exceed atlas capacity");
        self.tiles.push(
            img.resize_exact(256, 256, image::imageops::FilterType::Nearest)
                .into_rgba8()
                .into_raw(),
        );
        id
    }
    fn white(&mut self) -> usize {
        if self.tiles.is_empty() {
            assert!(self.first < 64);
            self.tiles.push(vec![255; 256 * 256 * 4]);
        }
        self.first
    }
}
#[derive(Clone, Default)]
struct Node {
    parent: Option<usize>,
    name: String,
    pos: Vec3,
    rot: Quat,
    scale: Vec3,
    pivot: Vec3,
}
impl Node {
    fn new() -> Self {
        Self {
            scale: Vec3::ONE,
            ..Default::default()
        }
    }
    fn matrix(&self) -> Mat4 {
        Mat4::from_scale_rotation_translation(self.scale, self.rot, self.pos + self.pivot)
            * Mat4::from_translation(-self.pivot)
    }
}
fn rotation(v: Vec3) -> Quat {
    let d = v * std::f32::consts::PI / 180.;
    Quat::from_euler(EulerRot::ZYX, d.z, d.y, d.x)
}
struct Channel {
    node: usize,
    kind: char,
    keys: Vec<(f32, Vec4)>,
    step: bool,
}
impl Channel {
    fn apply(&self, n: &mut Node, t: f32) {
        let i = self.keys.partition_point(|k| k.0 <= t);
        let (a, x) = self.keys[i.saturating_sub(1)];
        let (b, y) = self.keys[i.min(self.keys.len() - 1)];
        let f = if self.step || a == b {
            0.
        } else {
            (t - a) / (b - a)
        };
        let v = x.lerp(y, f).truncate();
        match self.kind {
            't' => n.pos = v,
            's' => n.scale = v,
            'e' => n.rot *= rotation(v),
            'r' => {
                n.rot = Quat::from_array(x.to_array())
                    .normalize()
                    .slerp(Quat::from_array(y.to_array()).normalize(), f)
            }
            _ => unreachable!(),
        }
    }
}
struct Point {
    p: Vec3,
    joints: [usize; 4],
    weights: [f32; 4],
}
#[derive(Default)]
pub struct Model {
    nodes: Vec<Node>,
    channels: Vec<Channel>,
    duration: f32,
    bind: Vec<(usize, Mat4)>,
    points: Vec<Point>,
    start: usize,
}
impl Model {
    fn emit(
        &mut self,
        out: &mut Vec<f32>,
        p: Vec3,
        node: usize,
        tile: usize,
        uv: [f32; 2],
        color: [f32; 4],
    ) {
        self.points.push(Point {
            p,
            joints: [node; 4],
            weights: [1., 0., 0., 0.],
        });
        let [u, v] = uv.map(|x| f32::from_bits((x * 4096.).round() as i32 as u32));
        out.extend([
            p.x,
            -p.y,
            p.z,
            (tile % 8 * 256) as f32,
            (tile / 8 * 256) as f32,
            256.,
            256.,
            u,
            v,
            0.,
            color[0],
            color[1],
            color[2],
            color[3],
            0.,
        ]);
    }
    fn bake(&self, s: &Value, time: f32, out: &mut [f32]) {
        let mut nodes = self.nodes.clone();
        let mut t =
            (time - num(&s["appear"], 0.)).max(0.) * num(&s["speed"], 1.) + num(&s["offset"], 0.);
        if self.duration > 0. && s["loop"] != false {
            t = t.rem_euclid(self.duration);
        }
        for ch in &self.channels {
            ch.apply(&mut nodes[ch.node], t)
        }
        for n in &mut nodes {
            if let Some(k) = s["bones"].get(&n.name) {
                n.rot *= rotation(track(k, time));
            }
        }
        let mut world = Vec::with_capacity(nodes.len() + self.bind.len());
        for n in &nodes {
            let mut m = n.matrix();
            let mut parent = n.parent;
            let mut depth = 0;
            while let Some(j) = parent {
                depth += 1;
                assert!(depth <= nodes.len(), "cyclic node tree");
                m = nodes[j].matrix() * m;
                parent = nodes[j].parent;
            }
            world.push(m);
        }
        for &(j, inv) in &self.bind {
            world.push(world[j] * inv);
        }
        for (v, pt) in out.chunks_exact_mut(15).zip(&self.points) {
            let mut p = Vec3::ZERO;
            for (&j, &w) in pt.joints.iter().zip(&pt.weights) {
                if w != 0. {
                    p += world[j].transform_point3(pt.p) * w;
                }
            }
            v[..3].copy_from_slice(&[p.x, -p.y, p.z]);
        }
        // Flat lighting from the deformed face normal, preserving the RGB tint.
        for tri in out.chunks_exact_mut(45) {
            let p = |i: usize| Vec3::new(tri[i], -tri[i + 1], tri[i + 2]);
            let n = (p(15) - p(0)).cross(p(30) - p(0)).normalize_or_zero();
            let shade = 0.78 + 0.22 * n.dot(Vec3::new(-0.48, 0.8, 0.36)).max(0.);
            for v in tri.chunks_exact_mut(15) {
                v[9] = f32::from_bits((shade * 1000.) as u32);
            }
        }
    }
    pub unsafe fn update(&self, gl: &glow::Context, s: &Value, t: f32, out: &mut [f32]) {
        if self.channels.is_empty() && s["bones"].is_null() {
            return;
        }
        let data = &mut out[self.start..self.start + self.points.len() * 15];
        self.bake(s, t, data);
        gl.buffer_sub_data_u8_slice(
            glow::ARRAY_BUFFER,
            (self.start * 4) as i32,
            std::slice::from_raw_parts(data.as_ptr().cast(), data.len() * 4),
        );
    }
    pub fn draw(&self, s: &Value, t: f32, actors: &[Value], mut emit: impl FnMut(i32, i32, Mat4)) {
        if t < num(&s["appear"], 0.) || t > num(&s["hide"], f32::INFINITY) {
            return;
        }
        let parent = if let Some(i) = s["actor"].as_u64() {
            let a = &actors[i as usize];
            if t < num(&a["appear"], 0.) || t > num(&a["hide"], f32::INFINITY) {
                return;
            }
            if let Some(hand) = s["hand"].as_str() {
                assert!(a["rig"] != "quadruped");
                rig::pose(a, t)[if hand == "left" { 3 } else { 2 }]
                    * Mat4::from_translation(Vec3::NEG_Y * 8.)
                    * Mat4::from_scale(Vec3::splat(16.))
            } else {
                Mat4::from_rotation_translation(
                    rotation(track(&a["rotation"], t)),
                    track(&a["position"], t),
                )
            }
        } else {
            Mat4::IDENTITY
        };
        let scale = if s["scale"].is_array() {
            track(&s["scale"], t)
        } else {
            Vec3::splat(num(&s["scale"], 1.))
        };
        emit(
            (self.start / 15) as i32,
            self.points.len() as i32,
            parent
                * Mat4::from_scale_rotation_translation(
                    scale,
                    rotation(track(&s["rotation"], t)),
                    track(&s["position"], t),
                ),
        );
    }
}
fn num(v: &Value, d: f32) -> f32 {
    v.as_f64().map(|x| x as f32).unwrap_or(d)
}
pub fn load(s: &Value, dir: &Path, a: &mut Atlas, out: &mut Vec<f32>) -> Model {
    let path = dir.join(s["file"].as_str().expect("model file"));
    let mut m = Model {
        start: out.len(),
        ..Default::default()
    };
    a.white();
    let tex = s["texture"]
        .as_str()
        .map(|p| a.add(image::open(dir.join(p)).expect("model texture")));
    match path
        .extension()
        .unwrap()
        .to_str()
        .unwrap()
        .to_ascii_lowercase()
        .as_str()
    {
        "gltf" | "glb" => m.gltf(&path, s, a, out, tex),
        "obj" => m.obj(&path, a, out, tex),
        "bbmodel" => m.bb(&path, s, a, out, tex),
        _ => panic!("use glb, gltf, bbmodel or obj"),
    };
    assert!(!m.points.is_empty(), "empty model {}", path.display());
    m.bake(s, 0., &mut out[m.start..]);
    m
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn fixture(file: &str) -> (Model, Vec<f32>, Atlas) {
        let mut atlas = Atlas {
            first: 2,
            tiles: vec![],
        };
        let mut out = vec![];
        let model = load(
            &json!({"file":file}),
            Path::new(env!("CARGO_MANIFEST_DIR")),
            &mut atlas,
            &mut out,
        );
        assert_eq!(out.len() % 45, 0);
        (model, out, atlas)
    }
    #[test]
    fn skin_and_clip_loop() {
        let (m, mut data, _) = fixture("pilot.glb");
        assert_eq!(m.bind.len(), 4);
        let original = data.clone();
        m.bake(&Value::Null, 1., &mut data);
        assert_ne!(original, data);
        m.bake(&Value::Null, 3., &mut data);
        assert_eq!(original, data);
    }
    #[test]
    fn blockbench_group_and_palette() {
        let (m, mut data, atlas) = fixture("probe.bbmodel");
        assert_eq!(atlas.tiles.len(), 2);
        assert_eq!(data[3], 768.);
        let p = data[..3].to_vec();
        m.bake(&Value::Null, 0.5, &mut data);
        assert_ne!(p, data[..3]);
    }
    #[test]
    fn obj_material_and_placement() {
        let (m, data, _) = fixture("gem.obj");
        assert_eq!(data.len(), 12 * 45);
        assert_eq!(data[10], 0.23);
        let mut calls = 0;
        for t in [0., 1., 2.] {
            m.draw(
                &json!({"appear":0.5,"hide":1.5,"position":[[0,1,0,0],[2,3,0,0]]}),
                t,
                &[],
                |_, count, transform| {
                    assert_eq!(count, 36);
                    assert_eq!(transform.transform_point3(Vec3::ZERO), Vec3::X * 2.);
                    calls += 1;
                },
            );
        }
        assert_eq!(calls, 1);
    }
}
