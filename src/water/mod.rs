mod particles;
mod surface;
pub(crate) mod waves;
use crate::{track, vec3};
use glam::{IVec3, Mat4, Vec3};
use serde_json::Value;
mod render;
mod voxel;
mod voxelta;
pub use render::Painter;

#[derive(Clone, Copy)]
struct Bounds {
    lo: Vec3,
    hi: Vec3,
}
impl Bounds {
    fn new(lo: Vec3, size: Vec3) -> Self {
        assert!(
            size.cmpgt(Vec3::ZERO).all(),
            "positive water box size required"
        );
        Self { lo, hi: lo + size }
    }
    fn contains(self, p: Vec3) -> bool {
        p.cmpge(self.lo).all() && p.cmplt(self.hi).all()
    }
}
fn val(v: &Value, d: f32) -> f32 {
    v.as_f64().map(|x| x as f32).unwrap_or(d)
}
fn solids(scene: &Value, t: f32) -> Vec<Bounds> {
    let mut boxes = vec![];
    for g in scene["groups"].as_array().unwrap() {
        if g["water_solid"] != true {
            continue;
        }
        assert!(
            g["rotation"]
                .as_array()
                .into_iter()
                .flatten()
                .all(|k| (1..4).all(|i| val(&k[i], 0.) == 0.)),
            "water obstacles must stay axis aligned"
        );
        let pos = track(&g["position"], t);
        for b in g["boxes"].as_array().unwrap() {
            let count = if b[3].is_array() {
                vec3(&b[3])
            } else {
                Vec3::ONE
            };
            boxes.push(Bounds::new(pos + vec3(&b[0]), count * vec3(&b[1])));
        }
    }
    boxes
}
struct Grid {
    dims: IVec3,
}
impl Grid {
    fn new(dims: IVec3) -> Self {
        assert!(dims.cmpgt(IVec3::ZERO).all() && dims.cmple(IVec3::splat(1024)).all());
        assert!(
            dims.x * dims.y * dims.z <= 4_000_000,
            "water grid too large"
        );
        Self { dims }
    }
    fn len(&self) -> usize {
        (self.dims.x * self.dims.y * self.dims.z) as usize
    }
    fn id(&self, c: IVec3) -> usize {
        ((c.z * self.dims.y + c.y) * self.dims.x + c.x) as usize
    }
    fn inside(&self, c: IVec3) -> bool {
        c.cmpge(IVec3::ZERO).all() && c.cmplt(self.dims).all()
    }
    fn coords(&self) -> impl Iterator<Item = IVec3> {
        let d = self.dims;
        (0..d.y).flat_map(move |y| {
            (0..d.z).flat_map(move |z| (0..d.x).map(move |x| IVec3::new(x, y, z)))
        })
    }
}
type Vertex = [f32; 6];
fn vertex(p: Vec3, n: Vec3) -> Vertex {
    [p.x, p.y, p.z, n.x, n.y, n.z]
}
enum Engine {
    Vox(voxel::Fluid),
    VoxelTA(voxelta::Fluid),
    Smooth(particles::Fluid),
}
pub struct Water {
    waves: waves::Waves,
    engine: Engine,
    tick: u64,
    hz: u64,
    color: Vec3,
    alpha: f32,
}
impl Water {
    pub fn load(scene: &Value) -> Vec<Self> {
        scene["liquids"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|s| {
                let domain = Bounds::new(vec3(&s["origin"]), vec3(&s["size"]));
                let fill: Vec<Bounds> = s["fill"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(|b| Bounds::new(vec3(&b[0]), vec3(&b[1])))
                    .collect();
                let walls = solids(scene, 0.);
                let (engine, hz) = match s["mode"].as_str().unwrap_or("voxel") {
                    "voxelta" => (
                        Engine::VoxelTA(voxelta::Fluid::new(domain, &fill, &walls, s)),
                        60,
                    ),
                    "voxel" => (
                        Engine::Vox(voxel::Fluid::new(domain, &fill, &walls, s)),
                        s["hz"].as_u64().unwrap_or(14),
                    ),
                    "realistic" => (
                        Engine::Smooth(particles::Fluid::new(domain, &fill, &walls, s)),
                        90,
                    ),
                    _ => panic!("unknown liquid mode"),
                };
                assert!((1..=240).contains(&hz));
                Self {
                    waves: waves::Waves::load(scene, s),
                    engine,
                    tick: 0,
                    hz,
                    color: if s["color"].is_array() {
                        vec3(&s["color"])
                    } else if s["mode"] == "voxelta" {
                        Vec3::new(61., 143., 230.) / 255.
                    } else {
                        Vec3::new(0.025, 0.47, 0.78)
                    },
                    alpha: val(
                        &s["opacity"],
                        if s["mode"] == "voxelta" { 1. } else { 0.86 },
                    )
                    .clamp(0., 1.),
                }
            })
            .collect()
    }
    pub fn advance(
        &mut self,
        scene: &Value,
        frame: usize,
        fps: u64,
        world: Option<&crate::physics::World>,
    ) {
        let target = frame as u64 * self.hz / fps;
        while self.tick < target {
            self.tick += 1;
            let t = self.tick as f32 / self.hz as f32;
            let mut walls = solids(scene, t);
            if let Some(w) = world {
                walls.extend(w.obstacles(t).iter().map(|&(lo, hi)| Bounds { lo, hi }));
            }
            match &mut self.engine {
                Engine::VoxelTA(f) => f.step(&walls, self.tick),
                Engine::Vox(f) => f.step(&walls, self.tick),
                Engine::Smooth(f) => f.step(&walls),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn frame_rate_independent_surfaces() {
        for mode in ["voxel", "realistic", "voxelta"] {
            let scene = serde_json::json!({"groups":[],"liquids":[{"mode":mode,"origin":[0,0,0],"size":[3,2,2],"fill":[[[0,0,0],[1,1.5,1]]]}]});
            let run = |fps: usize| {
                let mut w = Water::load(&scene).pop().unwrap();
                for frame in 0..=fps / 2 {
                    w.advance(&scene, frame, fps as u64, None);
                }
                let mut vertices = vec![];
                match w.engine {
                    Engine::VoxelTA(f) => f.mesh(&mut vertices, 1.),
                    Engine::Vox(f) => f.mesh(&mut vertices),
                    Engine::Smooth(f) => f.mesh(&mut vertices),
                }
                assert!(!vertices.is_empty());
                assert_eq!(vertices.len() % 3, 0);
                assert!(vertices.iter().flatten().all(|v| v.is_finite()));
                vertices
            };
            assert_eq!(run(24), run(60));
        }
    }
}
