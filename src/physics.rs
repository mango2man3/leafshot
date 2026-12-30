mod animal;
mod doll;
mod fx;
pub mod raft;
// Fixed-step rigid bodies. All distances are blocks and times are seconds.
use crate::{ai::Brain, cube, rig, track, vec3};
use glam::{Mat4, Quat, Vec3};
use rapier3d::prelude::*;
use serde_json::Value;
const HZ: u64 = 120;
fn num(v: &Value, d: f32) -> f32 {
    v.as_f64().map(|x| x as f32).unwrap_or(d)
}
fn xyz(v: &Value) -> Vec3 {
    if v.is_array() {
        vec3(v)
    } else {
        Vec3::ZERO
    }
}
fn rv(v: Vec3) -> Vector<f32> {
    vector![v.x, v.y, v.z]
}
fn iso(m: Mat4) -> Isometry<f32> {
    let (_, q, p) = m.to_scale_rotation_translation();
    Isometry::from_parts(
        rv(p).into(),
        rapier3d::na::UnitQuaternion::new_normalize(rapier3d::na::Quaternion::new(
            q.w, q.x, q.y, q.z,
        )),
    )
}
fn transform(p: Vec3, r: Vec3) -> Mat4 {
    let a = r * std::f32::consts::PI / 180.;
    Mat4::from_rotation_translation(Quat::from_euler(glam::EulerRot::YXZ, a.y, a.x, a.z), p)
}
fn group(g: &Value, t: f32) -> Mat4 {
    transform(track(&g["position"], t), track(&g["rotation"], t))
}
fn actor(a: &Value, t: f32) -> Mat4 {
    transform(track(&a["position"], t), track(&a["rotation"], t))
}
fn hand(pose: Option<[Mat4; 6]>, e: &Value, actors: &[Value], t: f32) -> Isometry<f32> {
    let a = &actors[e["actor"].as_u64().unwrap_or(0) as usize];
    let offset = if e["offset"].is_array() {
        vec3(&e["offset"])
    } else {
        Vec3::new(0., -13., 0.)
    };
    let joint = if a["rig"] == "quadruped" {
        pose.map(|p| p[2])
            .unwrap_or_else(|| crate::mob::pose(a, t)[2])
    } else {
        pose.unwrap_or_else(|| rig::pose(a, t))[if e["hand"] == "left" { 3 } else { 2 }]
    };
    iso(joint * Mat4::from_translation(offset))
}
struct Piece {
    fuse: Option<u64>,
    start: i32,
    body: Option<RigidBodyHandle>,
    held: Option<Value>,
    spec: Value,
    next: usize,
}
pub struct World {
    samples: Vec<Vec<(Vec3, Vec3)>>,
    dolls: Vec<doll::Doll>,
    animals: Vec<animal::Animal>,
    wet: Vec<doll::Wet>,
    fx: fx::Effects,
    pipeline: PhysicsPipeline,
    settings: IntegrationParameters,
    islands: IslandManager,
    broad: BroadPhaseMultiSap,
    narrow: NarrowPhase,
    bodies: RigidBodySet,
    colliders: ColliderSet,
    joints: ImpulseJointSet,
    multi: MultibodyJointSet,
    ccd: CCDSolver,
    gravity: Vector<f32>,
    pieces: Vec<Piece>,
    actors: Vec<(usize, RigidBodyHandle)>,
    groups: Vec<(usize, RigidBodyHandle)>,
    tick: u64,
}
impl World {
    fn attach(&mut self, h: RigidBodyHandle, size: Vec3, p: Vec3, spec: &Value) {
        assert!(size.is_finite() && size.min_element() > 0.);
        let d = size * 0.5;
        let c = ColliderBuilder::cuboid(d.x, d.y, d.z)
            .translation(rv(p))
            .density(num(&spec["density"], 1.))
            .friction(num(&spec["friction"], 0.65))
            .restitution(num(&spec["bounce"], 0.12).clamp(0., 1.))
            .build();
        self.colliders.insert_with_parent(c, h, &mut self.bodies);
    }
    pub fn new(
        scene: &Value,
        out: &mut Vec<f32>,
        actors: &[Value],
        groups: &[Value],
        slots: usize,
    ) -> Option<Self> {
        let config = &scene["physics"];
        if config["blocks"].is_null()
            && scene["particles"].is_null()
            && !actors
                .iter()
                .any(|a| a["dust"] == true || a["ragdoll"].is_object())
        {
            return None;
        }
        let defs = config["blocks"]
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        let mut w = Self {
            samples: vec![],
            dolls: vec![],
            animals: vec![],
            wet: doll::water(scene),
            fx: fx::Effects::new(scene, out, slots, actors.len()),
            pipeline: PhysicsPipeline::new(),
            settings: IntegrationParameters {
                dt: 1. / HZ as f32,
                max_ccd_substeps: 4,
                ..Default::default()
            },
            islands: IslandManager::new(),
            broad: BroadPhaseMultiSap::new(),
            narrow: NarrowPhase::new(),
            bodies: RigidBodySet::new(),
            colliders: ColliderSet::new(),
            joints: ImpulseJointSet::new(),
            multi: MultibodyJointSet::new(),
            ccd: CCDSolver::new(),
            gravity: vector![0., num(&config["gravity"], -9.81), 0.],
            pieces: vec![],
            actors: vec![],
            groups: vec![],
            tick: 0,
        };
        for (i, g) in groups.iter().enumerate() {
            if g["solid"] == false {
                continue;
            }
            let h = w
                .bodies
                .insert(RigidBodyBuilder::kinematic_position_based().position(iso(group(g, 0.))));
            for b in g["boxes"].as_array().unwrap() {
                let size = vec3(&b[1])
                    * if b[3].is_array() {
                        vec3(&b[3])
                    } else {
                        Vec3::ONE
                    };
                w.attach(h, size, vec3(&b[0]) + size * 0.5, g)
            }
            w.groups.push((i, h))
        }
        for (i, a) in actors.iter().enumerate() {
            if a["ragdoll"].is_object() {
                if a["rig"] == "quadruped" {
                    w.animal(i, a);
                } else {
                    w.doll(i, a);
                }
                continue;
            }
            if a["solid"] == false {
                continue;
            }
            let h = w
                .bodies
                .insert(RigidBodyBuilder::kinematic_position_based().position(iso(actor(a, 0.))));
            let size = if a["hitbox"].is_array() {
                vec3(&a["hitbox"])
            } else if a["rig"] == "quadruped" {
                Vec3::new(0.75, 1.45, 1.2)
            } else {
                Vec3::new(0.55, 2., 0.45)
            } * num(&a["scale"], 1.);
            w.attach(h, size, Vec3::Y * size.y * 0.5, a);
            w.actors.push((i, h))
        }
        for spec in defs {
            let tile = spec["tile"].as_u64().unwrap() as usize;
            assert!(tile < slots);
            let size = if spec["size"].is_array() {
                vec3(&spec["size"])
            } else {
                Vec3::ONE
            };
            let start = (out.len() / 15) as i32;
            cube(out, -size * 0.5, size, tile, 0);
            let mut spec = spec.clone();
            spec["events"]
                .as_array_mut()
                .expect("physics events")
                .sort_by(|a, b| {
                    a["at"]
                        .as_f64()
                        .unwrap()
                        .total_cmp(&b["at"].as_f64().unwrap())
                });
            w.pieces.push(Piece {
                fuse: None,
                start,
                spec,
                body: None,
                held: None,
                next: 0,
            })
        }
        w.events(actors);
        w.fx.update(0., actors);
        w.detonate(actors);
        Some(w)
    }
    fn events(&mut self, actors: &[Value]) {
        let now = self.tick as f64 / HZ as f64;
        for i in 0..self.pieces.len() {
            loop {
                let piece = &self.pieces[i];
                let Some(event) = piece.spec["events"].get(piece.next) else {
                    break;
                };
                if event["at"].as_f64().expect("event time") > now {
                    break;
                }
                let e = event.clone();
                let spec = piece.spec.clone();
                let current = piece.body;
                self.pieces[i].next += 1;
                let action = e["action"].as_str().unwrap();
                if action == "place" {
                    assert!(current.is_none(), "remove before replacing block {i}");
                    let m = transform(vec3(&e["position"]), xyz(&e["rotation"]));
                    let h = self
                        .bodies
                        .insert(RigidBodyBuilder::fixed().position(iso(m)).ccd_enabled(true));
                    let size = if spec["size"].is_array() {
                        vec3(&spec["size"])
                    } else {
                        Vec3::ONE
                    };
                    self.attach(h, size, Vec3::ZERO, &spec);
                    self.pieces[i].body = Some(h);
                    if e["dynamic"] != true {
                        continue;
                    }
                }
                if action == "ignite" {
                    if current.is_some() {
                        let end =
                            self.tick + (num(&e["fuse"], 2.).max(0.) * HZ as f32).round() as u64;
                        self.pieces[i].fuse =
                            Some(self.pieces[i].fuse.unwrap_or(u64::MAX).min(end));
                    }
                    continue;
                }
                if current.is_none() && spec["tnt"] == true {
                    continue;
                }
                let h = self.pieces[i].body.expect("place block before use");
                self.pieces[i].held = None;
                match action {
                    "remove" | "break" => {
                        self.pieces[i].fuse = None;
                        if action == "break" {
                            self.fx.burst(
                                Vec3::from_slice(self.bodies[h].translation().as_slice()),
                                "chip",
                                28,
                                Some(spec["tile"].as_u64().unwrap() as usize),
                            )
                        }
                        self.bodies.remove(
                            h,
                            &mut self.islands,
                            &mut self.colliders,
                            &mut self.joints,
                            &mut self.multi,
                            true,
                        );
                        self.pieces[i].body = None
                    }
                    "anchor" => {
                        self.bodies[h].set_body_type(RigidBodyType::Fixed, true);
                    }
                    "hold" => {
                        let p = hand(self.grip_pose(&e), &e, actors, now as f32);
                        self.bodies[h].set_body_type(RigidBodyType::KinematicPositionBased, true);
                        self.bodies[h].set_position(p, true);
                        self.pieces[i].held = Some(e)
                    }
                    "place" | "release" | "throw" => {
                        let b = &mut self.bodies[h];
                        b.set_body_type(RigidBodyType::Dynamic, true);
                        b.set_linvel(rv(xyz(&e["velocity"])), true);
                        b.set_angvel(rv(xyz(&e["spin"])), true);
                    }
                    "impulse" => self.bodies[h].apply_impulse(rv(vec3(&e["impulse"])), true),
                    _ => panic!("unknown physics action {action}"),
                }
            }
        }
    }
    pub fn advance(
        &mut self,
        brain: &mut Brain,
        actors: &[Value],
        groups: &[Value],
        frame: usize,
        fps: u64,
    ) {
        self.samples.clear();
        self.sample_water(actors);
        while self.tick < frame as u64 * HZ / fps {
            self.tick += 1;
            let t = self.tick as f32 / HZ as f32;
            let a = brain.frame(actors, self.tick as usize, HZ);
            self.fx.update(t, a);
            for &(i, h) in &self.groups {
                self.bodies[h].set_next_kinematic_position(iso(group(&groups[i], t)))
            }
            for &(i, h) in &self.actors {
                let off = self.offset(i);
                self.bodies[h]
                    .set_next_kinematic_position(iso(Mat4::from_translation(off) * actor(&a[i], t)))
            }
            for p in &self.pieces {
                if let Some(e) = &p.held {
                    let mut grip = hand(self.grip_pose(e), e, a, t);
                    grip.translation.vector +=
                        rv(self.offset(e["actor"].as_u64().unwrap_or(0) as usize));
                    self.bodies[p.body.unwrap()].set_next_kinematic_position(grip)
                }
            }
            for piece in &self.pieces {
                if let Some(h) = piece.body {
                    let block = &mut self.bodies[h];
                    if block.is_dynamic()
                        && piece.spec["water"] != false
                        && (piece.spec["water"] == true
                            || self.wet.iter().any(|pool| pool.waves.enabled()))
                    {
                        let size = if piece.spec["size"].is_array() {
                            vec3(&piece.spec["size"])
                        } else {
                            Vec3::ONE
                        };
                        doll::water_forces(
                            block,
                            size * 0.5,
                            &self.wet,
                            self.gravity.y,
                            &piece.spec,
                            t,
                            piece.spec["water"] != true,
                        );
                    }
                    crate::physics_logic::tick(
                        &piece.spec,
                        &mut self.bodies[h],
                        self.tick,
                        self.settings.dt,
                    )
                }
            }
            self.step_dolls(a, t);
            self.pipeline.step(
                &self.gravity,
                &self.settings,
                &mut self.islands,
                &mut self.broad,
                &mut self.narrow,
                &mut self.bodies,
                &mut self.colliders,
                &mut self.joints,
                &mut self.multi,
                &mut self.ccd,
                None,
                &(),
                &(),
            );
            self.sample_water(a);
            self.events(a);
            self.detonate(a);
        }
    }
    pub fn image_pose(&self, i: usize) -> Option<Mat4> {
        let h = self.pieces[i].body?;
        Some(Mat4::from_cols_slice(
            self.bodies[h].position().to_homogeneous().as_slice(),
        ))
    }
    pub fn block_index(&self, start: i32) -> usize {
        self.pieces.iter().position(|p| p.start == start).unwrap()
    }
    pub fn spec_at(&self, start: i32) -> &Value {
        &self.pieces.iter().find(|p| p.start == start).unwrap().spec
    }
    pub fn draw(&self, mut emit: impl FnMut(i32, Mat4)) {
        for p in &self.pieces {
            if let Some(h) = p.body {
                let m = self.bodies[h].position().to_homogeneous();
                emit(p.start, Mat4::from_cols_slice(m.as_slice()))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn lifecycle() {
        let scene = json!({"physics":{"blocks":[{"tile":0,"events":[{"at":0.25,"action":"place","position":[0,2,0]},{"at":0.5,"action":"release"},{"at":0.8,"action":"anchor"},{"at":1.2,"action":"remove"},{"at":1.5,"action":"place","position":[0,4,0]}]}]}});
        let mut w = World::new(&scene, &mut vec![], &[], &[], 1).unwrap();
        let mut brain = Brain::new(&scene, &[]);
        let mut sample = |f| {
            w.advance(&mut brain, &[], &[], f, 120);
            let mut y = None;
            w.draw(|_, m| y = Some(m.w_axis.y));
            y
        };
        assert_eq!(sample(29), None);
        assert_eq!(sample(30), Some(2.));
        assert_eq!(sample(60), Some(2.));
        let frozen = sample(96).unwrap();
        assert!(frozen < 1.7);
        assert_eq!(sample(140), Some(frozen));
        assert_eq!(sample(144), None);
        assert_eq!(sample(180), Some(4.));
    }
    #[test]
    fn throw_hits_stack_at_both_rates() {
        let s: Value = serde_json::from_str(include_str!("../physics.json")).unwrap();
        let a = s["actors"].as_array().unwrap();
        let g = s["groups"].as_array().unwrap();
        let run = |fps: u64| {
            let mut b = Brain::new(&s, a);
            let mut w = World::new(&s, &mut vec![], a, g, 5).unwrap();
            for frame in 0..=4 * fps {
                w.advance(&mut b, a, g, frame as usize, fps)
            }
            let mut poses = vec![];
            w.draw(|_, m| poses.push(m));
            poses
        };
        let p = run(30);
        assert_eq!(p, run(60));
        assert_eq!(p.len(), 17);
        assert!(p[0].w_axis.x > 0.);
        assert!(p[1..].iter().any(|m| (m.w_axis.x - 1.4).abs() > 0.6));
        assert!(p.iter().all(|m| m.w_axis.y > 0.2));
    }
}

#[cfg(test)]
mod crest_tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn surge_lifts_and_pushes_free_blocks() {
        let run = |fps: usize, enabled: bool| {
            let scene = json!({"groups":[],"actors":[],"physics":{"gravity":0,"blocks":[{"tile":0,"water":enabled,"events":[{"at":0,"action":"place","dynamic":true,"position":[1,1.7,2]}]}]},"liquids":[{"origin":[0,0,0],"size":[10,6,4],"fill":[[[0,0,0],[10,1,4]]],"waves":[{"at":0.5,"speed":2,"height":2,"width":4}]}]});
            let mut world = World::new(&scene, &mut vec![], &[], &[], 1).unwrap();
            let mut brain = Brain::new(&scene, &[]);
            for frame in 0..=fps * 2 {
                world.advance(&mut brain, &[], &[], frame, fps as u64);
                if frame == fps {
                    assert_eq!(
                        world.bodies[world.pieces[0].body.unwrap()].translation().x,
                        1.
                    );
                }
            }
            *world.bodies[world.pieces[0].body.unwrap()].translation()
        };
        let p = run(30, true);
        assert!(p.x > 1.1 && p.y > 1.8);
        assert_eq!(p, run(60, true));
        assert_eq!(run(30, false), vector![1., 1.7, 2.]);
    }
}
