//! Seven physical boxes. Mesh matrices use unit cubes rooted at joints.
use super::*;
use std::array::from_fn;
const NAMES: [&str; 7] = [
    "torso",
    "neck",
    "head",
    "front_right",
    "front_left",
    "back_right",
    "back_left",
];
const PARENT: [usize; 7] = [0, 0, 1, 0, 0, 0, 0];
type Pose = [Mat4; 10];
fn center(i: usize) -> Vec3 {
    Vec3::Y * if i < 3 { 0.5 } else { -0.5 }
}
fn box_frame(pose: &Pose, i: usize) -> Mat4 {
    pose[i] * Mat4::from_translation(center(i))
}
fn dimensions(pose: &Pose) -> [Vec3; 7] {
    from_fn(|i| pose[i].to_scale_rotation_translation().0 * 0.5)
}
pub(super) struct Animal {
    pub index: usize,
    pub handles: [RigidBodyHandle; 7],
    pub half: [Vec3; 7],
    mask: [bool; 7],
    start: f32,
    end: f32,
    active: bool,
    template: Pose,
    recovery: Option<Pose>,
    links: Vec<ImpulseJointHandle>,
    cow: bool,
}
impl World {
    pub(super) fn animal(&mut self, index: usize, a: &Value) {
        let spec = &a["ragdoll"];
        let start = num(&spec["at"], 0.).max(num(&a["appear"], 0.));
        let end = num(&spec["recover_at"], f32::INFINITY);
        assert!(end > start);
        let template = crate::mob::pose(a, 0.);
        let half = dimensions(&template);
        let mask = from_fn(|i| {
            spec["parts"]
                .as_array()
                .is_none_or(|names| names.iter().any(|n| n == NAMES[i]))
        });
        assert!(mask.iter().any(|x| *x), "unknown quadruped ragdoll parts");
        let handles = from_fn(|i| {
            let h = self.bodies.insert(
                RigidBodyBuilder::kinematic_position_based()
                    .position(iso(box_frame(&template, i)))
                    .ccd_enabled(true)
                    .angular_damping(1.6)
                    .linear_damping(0.1),
            );
            self.attach(h, half[i] * 1.94, Vec3::ZERO, a);
            h
        });
        let mut animal = Animal {
            index,
            handles,
            half,
            mask,
            start,
            end,
            template,
            active: false,
            recovery: None,
            links: vec![],
            cow: a["cow"] == true,
        };
        animal.update(
            &mut self.bodies,
            &mut self.colliders,
            &mut self.joints,
            a,
            0.,
            &self.wet,
            self.gravity.y,
        );
        self.animals.push(animal);
    }
}
impl Animal {
    pub fn pose(&self, bodies: &RigidBodySet) -> Pose {
        let mut pose = self.template;
        for (i, &handle) in self.handles.iter().enumerate() {
            let world =
                Mat4::from_cols_slice(bodies[handle].position().to_homogeneous().as_slice());
            pose[i] =
                world * Mat4::from_scale(self.half[i] * 2.) * Mat4::from_translation(-center(i));
        }
        // Jaw and ears follow the head. A non-cow tail follows the torso.
        for i in 7..10 {
            let parent = if i == 7 && !self.cow { 0 } else { 2 };
            pose[i] = pose[parent] * self.template[parent].inverse() * self.template[i];
        }
        pose
    }
    pub fn render(&self, bodies: &RigidBodySet, a: &mut Value) {
        if !self.active && self.recovery.is_none() {
            return;
        }
        let pose = self.pose(bodies);
        let feet = pose[0].w_axis.truncate() - Vec3::Y * self.half[3].y * 2.;
        a["position"] = serde_json::json!([[0, feet.x, feet.y, feet.z]]);
        a["_physical_pose"] = serde_json::json!(pose.map(|m| m.to_cols_array()));
    }
    fn connect(&mut self, joints: &mut ImpulseJointSet) {
        for child in 1..7 {
            let parent = PARENT[child];
            let pivot = self.template[child].w_axis.truncate();
            let local =
                |i| iso(box_frame(&self.template, i)).inverse_transform_point(&rv(pivot).into());
            let limits = match child {
                1 => [1.15, 1., 1.],
                2 => [1.2, 1.5, 1.],
                _ => [1.75, 0.65, 0.9],
            };
            let mut joint = SphericalJointBuilder::new()
                .contacts_enabled(false)
                .local_anchor1(local(parent))
                .local_anchor2(local(child));
            for (axis, limit) in [JointAxis::AngX, JointAxis::AngY, JointAxis::AngZ]
                .into_iter()
                .zip(limits)
            {
                joint = joint.limits(axis, [-limit, limit]);
            }
            self.links
                .push(joints.insert(self.handles[parent], self.handles[child], joint, true));
        }
    }
    pub fn update(
        &mut self,
        bodies: &mut RigidBodySet,
        colliders: &mut ColliderSet,
        joints: &mut ImpulseJointSet,
        a: &Value,
        time: f32,
        wet: &[doll::Wet],
        gravity: f32,
    ) {
        let spec = &a["ragdoll"];
        let live = time >= self.start && time < self.end;
        let release = live && !self.active;
        if !live && self.active {
            self.recovery = Some(self.pose(bodies));
            for link in self.links.drain(..) {
                joints.remove(link, true);
            }
        }
        self.active = live;
        let mut target = crate::mob::pose(a, time);
        if let Some(old) = self.recovery {
            let blend = ((time - self.end) / num(&spec["blend"], 0.65).max(0.001)).clamp(0., 1.);
            if blend >= 1. {
                self.recovery = None;
            } else {
                let weight = blend * blend * (3. - 2. * blend);
                let goal = target;
                for i in 0..10 {
                    let (old_size, old_rot, old_pos) = old[i].to_scale_rotation_translation();
                    let (size, rot, pos) = goal[i].to_scale_rotation_translation();
                    let parent = if i < 7 {
                        PARENT[i]
                    } else if i == 7 && !self.cow {
                        0
                    } else {
                        2
                    };
                    let pivot = if i == 0 {
                        old_pos.lerp(pos, weight)
                    } else {
                        let offset = goal[parent].inverse().transform_point3(pos);
                        target[parent].transform_point3(offset)
                    };
                    target[i] = Mat4::from_scale_rotation_translation(
                        old_size.lerp(size, weight),
                        old_rot.slerp(rot, weight),
                        pivot,
                    );
                }
            }
        }
        if !live || release {
            self.template = target;
            let sizes = dimensions(&target);
            for i in 0..7 {
                if !sizes[i].abs_diff_eq(self.half[i], 0.00001) {
                    self.half[i] = sizes[i];
                    let extent = sizes[i] * 0.97;
                    let collider = bodies[self.handles[i]].colliders()[0];
                    colliders[collider]
                        .set_shape(SharedShape::cuboid(extent.x, extent.y, extent.z));
                }
            }
        }
        if release {
            self.connect(joints);
        }
        for i in 0..7 {
            let body = &mut bodies[self.handles[i]];
            body.set_enabled(
                time >= num(&a["appear"], 0.) && time <= num(&a["hide"], f32::INFINITY),
            );
            if !live || !self.mask[i] {
                body.set_body_type(RigidBodyType::KinematicPositionBased, true);
                body.set_next_kinematic_position(iso(box_frame(&target, i)));
                continue;
            }
            if release {
                let velocity = *body.linvel() + rv(xyz(&spec["velocity"]));
                let spin = *body.angvel() + rv(xyz(&spec["spin"]));
                body.set_body_type(RigidBodyType::Dynamic, true);
                body.set_linvel(velocity, true);
                body.set_angvel(spin, true);
            }
            doll::water_forces(body, self.half[i], wet, gravity, spec, time, false);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn simulate(actor: Value, fps: usize, frames: usize) -> (Pose, usize) {
        let scene = json!({"groups":[],"actors":[actor],"liquids":[{"fill":[[[-10,-10,-10],[20,20,20]]],"current":[1,0,0]}]});
        let actors = scene["actors"].as_array().unwrap();
        let mut world = World::new(&scene, &mut vec![], actors, &[], 1).unwrap();
        let mut brain = Brain::new(&scene, actors);
        for frame in 0..=frames {
            world.advance(&mut brain, actors, &[], frame, fps as u64);
        }
        let mut drawn = actors.clone();
        world.render_poses(&mut drawn);
        let pose = crate::mob::pose(&drawn[0], frames as f32 / fps as f32);
        assert!(pose.iter().all(|m| m.is_finite()));
        (pose, world.obstacles(frames as f32 / fps as f32).len())
    }
    #[test]
    fn current_lift_sink_and_displacement() {
        let mut actor =
            json!({"rig":"quadruped","cow":true,"ragdoll":{"buoyancy":1.8,"displace":true}});
        let (floating, count) = simulate(actor.clone(), 30, 15);
        assert_eq!(count, 7);
        assert!(floating[0].w_axis.y > 0.8 && floating[0].w_axis.x > 0.1);
        actor["ragdoll"] = json!({"buoyancy":0.3});
        let (sinking, count) = simulate(actor, 30, 15);
        assert_eq!(count, 0);
        assert!(sinking[0].w_axis.y < 0.4);
    }
    #[test]
    fn long_neck_and_frame_rate() {
        let actor = json!({"rig":"quadruped","scale":0.72,"dimensions":{"neck":[[0,5,6,5],[0.25,5,40,5]]},"ragdoll":{"at":0.3,"spin":[0,0,2]}});
        let (pose, _) = simulate(actor.clone(), 30, 30);
        assert_eq!(pose, simulate(actor, 60, 60).0);
        assert!((pose[1].y_axis.length() - 1.8).abs() < 0.001);
        assert!(
            pose[1]
                .transform_point3(Vec3::Y * 0.97)
                .distance(pose[2].w_axis.truncate())
                < 0.04
        );
    }
    #[test]
    fn leg_release_and_recovery() {
        let actor = json!({"rig":"quadruped","ragdoll":{"parts":["front_left"],"spin":[4,0,0],"recover_at":0.5,"blend":0.3}});
        let rest = crate::mob::pose(&actor, 0.);
        let (during, _) = simulate(actor.clone(), 30, 8);
        assert!(rest[0].abs_diff_eq(during[0], 0.001));
        assert!(!rest[4].abs_diff_eq(during[4], 0.01));
        assert_eq!(simulate(actor, 30, 30).0, rest);
    }
}
