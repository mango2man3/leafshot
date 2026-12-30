// Interactive blocks share the AI clock and the world's texture atlas.
use crate::{cube, vec3};
use glam::{Mat4, Vec2, Vec3};
use serde_json::Value;
use std::f32::consts::FRAC_PI_2;
fn n(v: &Value, d: f32) -> f32 {
    v.as_f64().map(|x| x as f32).unwrap_or(d)
}
fn tr(x: f32, y: f32, z: f32) -> Mat4 {
    Mat4::from_translation(Vec3::new(x, y, z))
}
pub struct Block {
    spec: Value,
    base: Mat4,
    width: f32,
    amount: f32,
    until: f32,
    signal: bool,
    start: i32,
    count: i32,
}
impl Block {
    fn kind(&self) -> &str {
        self.spec["kind"].as_str().unwrap()
    }
    fn pivot(&self) -> Mat4 {
        let a = self.amount;
        let f = crate::block_logic::ease(self.spec["easing"].as_str().unwrap_or("smoothstep"), a);
        let sign = if self.spec["reverse"] == true {
            -1.
        } else {
            1.
        };
        match self.kind() {
            "door" | "gate" => {
                tr(-self.width / 2., 0., 0.) * Mat4::from_rotation_y(-sign * f * FRAC_PI_2)
            }
            "piston" => tr(0., f, 0.),
            "bell" => tr(0., 1.2, 0.) * Mat4::from_rotation_z(sign * f * 0.48),
            "twist_box" => tr(0., 0.5 + f * 0.52, 0.) * Mat4::from_rotation_y(sign * f * FRAC_PI_2),
            "chest" => tr(0., 0.64, -0.45) * Mat4::from_rotation_x(-f * 1.42),
            "trapdoor" => tr(0., 0., -0.5) * Mat4::from_rotation_x(-f * FRAC_PI_2),
            "plate" => tr(0., -0.07 * f, 0.),
            "button" => tr(0., 0., -0.07 * f),
            "lever" => tr(0., 0.12, 0.) * Mat4::from_rotation_x((f - 0.5) * 1.55),
            _ => panic!("unknown block kind"),
        }
    }
    fn mesh(&mut self, out: &mut Vec<f32>, slots: usize) {
        let tile = self.spec["tile"].as_u64().unwrap_or(0) as usize;
        let accent = self.spec["accent"].as_u64().unwrap_or(tile as u64) as usize;
        assert!(tile < slots && accent < slots);
        self.start = (out.len() / 15) as i32;
        let mut add = |p: [f32; 3], s: [f32; 3], tex, id| cube(out, p.into(), s.into(), tex, id);
        let w = self.width;
        match self.kind() {
            "door" => {
                let h = n(&self.spec["height"], 2.);
                add([0., 0., -0.07], [w, h, 0.14], tile, 1);
                for z in [-0.1, 0.07] {
                    for y in [0.08, h * 0.46, h - 0.18] {
                        add([0., y, z], [w, 0.1, 0.03], accent, 1)
                    }
                    for x in [0.04, w - 0.14] {
                        add([x, 0., z], [0.1, h, 0.03], accent, 1)
                    }
                }
                add([w - 0.29, h * 0.44, -0.18], [0.12, 0.17, 0.36], accent, 1);
            }
            "gate" => {
                for x in [-w / 2. - 0.14, w / 2.] {
                    add([x, 0., -0.1], [0.14, 1.2, 0.2], accent, 0)
                }
                for y in [0.28, 0.85] {
                    add([0., y, -0.06], [w, 0.16, 0.12], tile, 1)
                }
                for x in [0.08, w - 0.18] {
                    add([x, 0.2, -0.08], [0.1, 0.9, 0.16], tile, 1)
                }
            }
            "trapdoor" => {
                add([-w / 2., 0., 0.], [w, 0.12, 1.], tile, 1);
                for x in [-w / 2. + 0.04, w / 2. - 0.14] {
                    add([x, 0.12, 0.], [0.1, 0.03, 1.], accent, 1)
                }
            }
            "piston" => {
                add([-0.5, 0., -0.5], [1., 0.79, 1.], tile, 0);
                add([-0.5, 0.8, -0.5], [1., 0.2, 1.], accent, 1);
                add([-0.12, -0.21, -0.12], [0.24, 1.01, 0.24], accent, 1);
            }
            "bell" => {
                for x in [-0.64, 0.51] {
                    add([x, 0., -0.1], [0.13, 1.22, 0.2], tile, 0);
                }
                add([-0.66, 1.22, -0.13], [1.32, 0.14, 0.26], tile, 0);
                add([-0.07, -0.22, -0.07], [0.14, 0.24, 0.14], accent, 1);
                add([-0.24, -0.62, -0.24], [0.48, 0.4, 0.48], accent, 1);
                add([-0.33, -0.75, -0.33], [0.66, 0.13, 0.66], accent, 1);
                add([-0.08, -0.86, -0.08], [0.16, 0.11, 0.16], tile, 1);
            }
            "twist_box" => {
                add([-0.5, 0., -0.5], [1., 0.5, 1.], tile, 0);
                add([-0.31, 0.5, -0.31], [0.62, 0.42, 0.62], accent, 0);
                add([-0.5, 0., -0.5], [1., 0.5, 1.], tile, 1);
                add([-0.5, 0.06, 0.501], [1., 0.09, 0.02], accent, 1);
            }
            "chest" => {
                add([-0.5, 0., -0.45], [1., 0.12, 0.9], tile, 0);
                for x in [-0.5, 0.4] {
                    add([x, 0.12, -0.45], [0.1, 0.52, 0.9], tile, 0)
                }
                for z in [-0.45, 0.35] {
                    add([-0.4, 0.12, z], [0.8, 0.52, 0.1], tile, 0)
                }
                add([-0.5, 0., 0.], [1., 0.21, 0.9], tile, 1);
                add([-0.09, -0.1, 0.9], [0.18, 0.25, 0.06], accent, 1);
            }
            "plate" => add([-w / 2., 0., -w / 2.], [w, 0.09, w], tile, 1),
            "button" => add([-0.16, 0., 0.], [0.32, 0.2, 0.12], tile, 1),
            "lever" => {
                add([-0.23, 0., -0.2], [0.46, 0.13, 0.4], tile, 0);
                add([-0.05, 0., -0.05], [0.1, 0.48, 0.1], accent, 1)
            }
            k => panic!("unknown block {k}"),
        }
        self.count = (out.len() / 15) as i32 - self.start;
    }
}
pub struct Blocks(Vec<Block>);
impl Blocks {
    pub fn new(scene: &Value) -> Self {
        Self(
            scene["blocks"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|b| {
                    let base = Mat4::from_translation(vec3(&b["position"]))
                        * Mat4::from_rotation_y(n(&b["yaw"], 0.).to_radians());
                    let width = n(&b["width"], 1.);
                    assert!(width >= 0.35 && width <= 64.);
                    let on = b["open"] == true;
                    Block {
                        spec: b.clone(),
                        base,
                        width,
                        amount: if on { 1. } else { 0. },
                        until: -1.,
                        signal: on,
                        start: 0,
                        count: 0,
                    }
                })
                .collect(),
        )
    }
    pub fn mesh(&mut self, out: &mut Vec<f32>, slots: usize) {
        for b in &mut self.0 {
            b.mesh(out, slots)
        }
    }
    pub fn draw(&self, mut emit: impl FnMut(i32, i32, Mat4, Mat4)) {
        for b in &self.0 {
            emit(b.start, b.count, b.base, b.base * b.pivot())
        }
    }
    pub fn tick(&mut self, t: f32, dt: f32, positions: &[Vec2], obstacles: &mut Vec<(Vec2, f32)>) {
        let mut signals = Vec::new();
        for b in &mut self.0 {
            let spec = &b.spec;
            let p = b.base.transform_point3(Vec3::ZERO);
            let center = Vec2::new(p.x, p.z);
            let mut on = spec["open"] == true;
            for key in spec["events"].as_array().into_iter().flatten() {
                if t >= n(&key[0], 0.) {
                    on = key[1].as_bool().expect("event state")
                }
            }
            let range = n(
                &spec["range"],
                if b.kind() == "plate" {
                    b.width / 2.
                } else {
                    0.
                },
            );
            if range > 0.
                && positions.iter().enumerate().any(|(i, pos)| {
                    if spec["actor"].as_u64().is_some_and(|a| a as usize != i) {
                        return false;
                    }
                    let d = *pos - center;
                    if b.kind() == "plate" {
                        let local = b.base.inverse().transform_vector3(Vec3::new(d.x, 0., d.y));
                        local.x.abs().max(local.z.abs()) <= range
                    } else {
                        d.length() <= range
                    }
                })
            {
                b.until = t + n(&spec["hold"], 0.35)
            }
            if let Some(link) = spec["source"].as_u64() {
                on |= *signals
                    .get(link as usize)
                    .expect("source must precede driven block")
            }
            if let Some(name) = spec["controller"].as_str() {
                on |= crate::block_logic::active(name, t, center, positions, spec)
            }
            b.signal = on || t <= b.until;
            signals.push(b.signal);
            let rate = dt
                / n(
                    &spec["duration"],
                    if matches!(b.kind(), "plate" | "button") {
                        0.1
                    } else {
                        0.45
                    },
                )
                .max(dt);
            let rate = if spec["easing"] == "instant" {
                1.
            } else {
                rate
            };
            b.amount = (b.amount + if b.signal { rate } else { -rate }).clamp(0., 1.);
            if matches!(b.kind(), "door" | "gate") && spec["solid"] != false {
                let panel = b.base * b.pivot();
                let count = (b.width / 0.12).ceil() as usize;
                for i in 0..=count {
                    let q = panel.transform_point3(Vec3::X * (b.width * i as f32 / count as f32));
                    obstacles.push((Vec2::new(q.x, q.z), 0.09))
                }
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn hinges_and_triggers() {
        let mut b = Blocks::new(
            &json!({"blocks":[{"kind":"plate","position":[0,0,0],"hold":0.2},{"kind":"door","position":[0,0,1],"source":0,"width":2,"duration":0.5}]}),
        );
        let mut hits = vec![];
        for i in 0..40 {
            hits.clear();
            b.tick(i as f32 / 60., 1. / 60., &[Vec2::ZERO], &mut hits)
        }
        assert_eq!(b.0[1].amount, 1.);
        assert!(hits[0].0.abs_diff_eq(Vec2::new(-1., 1.), 1e-5));
        assert!(hits.last().unwrap().0.abs_diff_eq(Vec2::new(-1., 3.), 1e-5));
        for i in 40..100 {
            hits.clear();
            b.tick(i as f32 / 60., 1. / 60., &[], &mut hits)
        }
        assert_eq!(b.0[1].amount, 0.);
        assert!(hits.last().unwrap().0.abs_diff_eq(Vec2::new(1., 1.), 1e-5))
    }
    #[test]
    fn all_parts() {
        for kind in [
            "piston",
            "bell",
            "twist_box",
            "chest",
            "door",
            "gate",
            "trapdoor",
            "button",
            "lever",
            "plate",
        ] {
            let mut b = Blocks::new(
                &json!({"blocks":[{"kind":kind,"position":[0,0,0],"controller":"pulse"}]}),
            );
            let mut v = vec![];
            b.mesh(&mut v, 1);
            assert!(!v.is_empty());
            let start = b.0[0].pivot();
            b.tick(0., 1., &[], &mut vec![]);
            assert_ne!(start, b.0[0].pivot());
            b.tick(1.1, 1., &[], &mut vec![]);
            assert_eq!(start, b.0[0].pivot());
        }
    }
    #[test]
    fn mob_passes_then_door_closes() {
        let scene: Value = serde_json::from_str(include_str!("../doors.json")).unwrap();
        let actors = scene["actors"].as_array().unwrap();
        let mut brain = crate::ai::Brain::new(&scene, actors);
        brain.frame(actors, 72, 30);
        assert_eq!(brain.blocks.0[1].amount, 1.);
        brain.frame(actors, 180, 30);
        assert!(crate::track(&brain.actors()[0]["position"], 6.).z > 1.9);
        assert_eq!(brain.blocks.0[1].amount, 0.);
    }
}
