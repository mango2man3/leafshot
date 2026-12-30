// Six box bodies. Rapier works in blocks about each box centre, while
// mesh matrices map skin pixels about the original rig pivots.
use super::*;
use std::array::from_fn;
type Pose = [Mat4; 6];
const CENTRE: [f32; 6] = [6., 4., -4., -4., -6., -6.];
fn centre(i: usize) -> Vec3 {
    Vec3::Y * CENTRE[i]
}
fn mat(b: &RigidBody) -> Mat4 {
    Mat4::from_cols_slice(b.position().to_homogeneous().as_slice())
}
fn anchor(i: usize, arm: f32) -> Vec3 {
    let x = 4. + arm / 2.;
    [
        Vec3::ZERO,
        Vec3::Y * 12.,
        Vec3::new(-x, 10., 0.),
        Vec3::new(x, 10., 0.),
        -Vec3::X * 2.,
        Vec3::X * 2.,
    ][i]
}
pub(super) struct Wet {
    lo: Vec3,
    hi: Vec3,
    current: Vec3,
    pub(super) waves: crate::water::waves::Waves,
}
pub(super) fn water(s: &Value) -> Vec<Wet> {
    let mut out = vec![];
    for l in s["liquids"].as_array().into_iter().flatten() {
        for f in l["fill"].as_array().into_iter().flatten() {
            let lo = vec3(&f[0]);
            out.push(Wet {
                lo,
                hi: lo + vec3(&f[1]),
                waves: crate::water::waves::Waves::load(s, l),
                current: xyz(&l["current"]),
            });
        }
    }
    out
}
pub(super) struct Doll {
    pub index: usize,
    pub h: [RigidBodyHandle; 6],
    scale: f32,
    arm: f32,
    half: [Vec3; 6],
    mask: [bool; 6],
    start: f32,
    end: f32,
    duration: f32,
    active: bool,
    recovery: Option<Pose>,
}
impl Doll {
    fn pose(&self, b: &RigidBodySet) -> Pose {
        from_fn(|i| {
            mat(&b[self.h[i]])
                * Mat4::from_scale(Vec3::splat(self.scale))
                * Mat4::from_translation(-centre(i))
        })
    }
    fn update(&mut self, b: &mut RigidBodySet, a: &Value, t: f32, wet: &[Wet], g: f32) {
        let spec = &a["ragdoll"];
        let mut target = rig::pose(a, t);
        let live = t >= self.start && t < self.end;
        let release = live && !self.active;
        if !live && self.active {
            self.recovery = Some(self.pose(b));
        }
        self.active = live;
        if let Some(old) = self.recovery {
            // Blend orientations and hips, then reconstruct pivots so joints stay closed.
            let u = ((t - self.end) / self.duration).clamp(0., 1.);
            let u = u * u * (3. - 2. * u);
            if u >= 1. {
                self.recovery = None;
            } else {
                for i in 0..6 {
                    let (_, q, p) = old[i].to_scale_rotation_translation();
                    let (_, r, x) = target[i].to_scale_rotation_translation();
                    let pivot = if i == 0 {
                        p.lerp(x, u)
                    } else {
                        target[0].transform_point3(anchor(i, self.arm))
                    };
                    target[i] = Mat4::from_scale_rotation_translation(
                        Vec3::splat(self.scale),
                        q.slerp(r, u),
                        pivot,
                    );
                }
            }
        }
        for i in 0..6 {
            let body = &mut b[self.h[i]];
            let visible = t >= num(&a["appear"], 0.) && t <= num(&a["hide"], f32::INFINITY);
            body.set_enabled(visible);
            if !live || !self.mask[i] {
                body.set_body_type(RigidBodyType::KinematicPositionBased, true);
                body.set_next_kinematic_position(
                    iso(target[i] * Mat4::from_translation(centre(i))),
                );
                continue;
            }
            if release {
                let v = *body.linvel();
                let w = *body.angvel();
                body.set_body_type(RigidBodyType::Dynamic, true);
                body.set_linvel(v + rv(xyz(&spec["velocity"])), true);
                body.set_angvel(w + rv(xyz(&spec["spin"])), true);
            }
            water_forces(body, self.half[i], wet, g, spec, t, false);
        }
    }
}
impl World {
    pub(super) fn doll(&mut self, index: usize, a: &Value) {
        assert!(a["rig"] != "quadruped", "ragdoll requires a player");
        let spec = &a["ragdoll"];
        let scale = num(&a["scale"], 1.) / 16.;
        let arm = if a["slim"] == true { 3. } else { 4. };
        let pose = rig::pose(a, 0.);
        let half = from_fn(|i| {
            let pixels = match i {
                0 => Vec3::new(4., 6., 2.),
                1 => Vec3::splat(4.),
                _ => Vec3::new(if i < 4 { arm / 2. } else { 2. }, 6., 2.),
            };
            pixels * scale
        });
        let h = from_fn(|i| {
            let h = self.bodies.insert(
                RigidBodyBuilder::kinematic_position_based()
                    .position(iso(pose[i] * Mat4::from_translation(centre(i))))
                    .ccd_enabled(true)
                    .angular_damping(1.6)
                    .linear_damping(0.1),
            );
            self.attach(h, half[i] * 1.94, Vec3::ZERO, a);
            h
        });
        let parts = spec["parts"].as_array();
        let mask = from_fn(|i| parts.is_none_or(|names| names.iter().any(|n| n == rig::PARTS[i])));
        assert!(mask.iter().any(|x| *x), "empty or unknown ragdoll parts");
        for i in 1..6 {
            let limits = match i {
                1 => [1.2, 1.45, 0.85],
                2 | 3 => [2.95, 1.65, 2.75],
                _ => [1.95, 0.8, 1.1],
            };
            let mut joint = SphericalJointBuilder::new()
                .contacts_enabled(false)
                .local_anchor1(rv((anchor(i, arm) - centre(0)) * scale).into())
                .local_anchor2(rv(-centre(i) * scale).into());
            for (axis, r) in [JointAxis::AngX, JointAxis::AngY, JointAxis::AngZ]
                .into_iter()
                .zip(limits)
            {
                joint = joint.limits(axis, [-r, r]);
            }
            self.joints.insert(h[0], h[i], joint, true);
        }
        let start = num(&spec["at"], 0.).max(num(&a["appear"], 0.));
        let end = num(&spec["recover_at"], f32::INFINITY);
        assert!(end > start);
        let mut d = Doll {
            index,
            h,
            scale,
            arm,
            half,
            mask,
            start,
            end,
            duration: num(&spec["blend"], 0.65).max(0.001),
            active: false,
            recovery: None,
        };
        if start == 0. {
            d.update(&mut self.bodies, a, 0., &[], self.gravity.y);
        }
        self.dolls.push(d);
    }
    pub fn render_poses(&self, a: &mut [Value]) {
        for d in &self.animals {
            d.render(&self.bodies, &mut a[d.index]);
        }
        for d in &self.dolls {
            let pose = d.pose(&self.bodies);
            let p = pose[0].transform_point3(-Vec3::Y * 12.);
            a[d.index]["position"] = serde_json::json!([[0, p.x, p.y, p.z]]);
            a[d.index]["_physical_pose"] = serde_json::json!(pose.map(|m| m.to_cols_array()));
        }
    }
    pub fn has_dolls(&self) -> bool {
        !self.dolls.is_empty() || !self.animals.is_empty()
    }
    pub(super) fn step_dolls(&mut self, a: &[Value], t: f32) {
        for d in &mut self.animals {
            d.update(
                &mut self.bodies,
                &mut self.colliders,
                &mut self.joints,
                &a[d.index],
                t,
                &self.wet,
                self.gravity.y,
            );
        }
        for d in &mut self.dolls {
            d.update(&mut self.bodies, &a[d.index], t, &self.wet, self.gravity.y);
        }
    }
}
impl World {
    pub(super) fn sample_water(&mut self, actors: &[Value]) {
        if self.wet.is_empty() || !self.has_dolls() {
            return;
        }
        let mut sample = vec![];
        for (index, handles, half) in self
            .dolls
            .iter()
            .map(|d| (d.index, d.h.as_slice(), d.half.as_slice()))
            .chain(
                self.animals
                    .iter()
                    .map(|d| (d.index, d.handles.as_slice(), d.half.as_slice())),
            )
        {
            if actors[index]["ragdoll"]["displace"] != true {
                continue;
            }
            for (i, h) in handles.iter().enumerate() {
                let b = &self.bodies[*h];
                if !b.is_enabled() {
                    continue;
                }
                let m = mat(b);
                let e = half[i];
                let extent = (m.x_axis.truncate().abs() * e.x
                    + m.y_axis.truncate().abs() * e.y
                    + m.z_axis.truncate().abs() * e.z)
                    * 0.76;
                let p = m.w_axis.truncate();
                sample.push((p - extent, p + extent));
            }
        }
        self.samples.push(sample);
    }
    pub fn obstacles(&self, t: f32) -> &[(Vec3, Vec3)] {
        let ago = self.tick.saturating_sub((t * HZ as f32).round() as u64);
        self.samples
            .iter()
            .rev()
            .nth(ago as usize)
            .map(Vec::as_slice)
            .unwrap_or_default()
    }
    pub(super) fn grip_pose(&self, e: &Value) -> Option<Pose> {
        self.dolls
            .iter()
            .find(|d| d.index == e["actor"].as_u64().unwrap_or(0) as usize)
            .map(|d| d.pose(&self.bodies))
            .or_else(|| {
                self.animals
                    .iter()
                    .find(|d| d.index == e["actor"].as_u64().unwrap_or(0) as usize)
                    .map(|d| {
                        let pose = d.pose(&self.bodies);
                        from_fn(|i| pose[i])
                    })
            })
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn run(scene: Value, fps: usize, frames: usize) -> Pose {
        let a = scene["actors"].as_array().unwrap();
        let g = scene["groups"].as_array().unwrap();
        let mut w = World::new(&scene, &mut vec![], a, g, 1).unwrap();
        let mut brain = Brain::new(&scene, a);
        for f in 0..=frames {
            w.advance(&mut brain, a, g, f, fps as u64)
        }
        let mut drawn = a.clone();
        w.render_poses(&mut drawn);
        let pose = rig::pose(&drawn[0], 0.);
        for i in 1..6 {
            assert!(pose[i].is_finite());
            assert!(
                pose[0]
                    .transform_point3(anchor(i, 4.))
                    .distance(pose[i].w_axis.truncate())
                    < 0.04
            );
        }
        pose
    }
    #[test]
    fn floor_and_clock() {
        let s = json!({"groups":[{"boxes":[[[-10,-1,-10],[20,1,20],0]]}],"actors":[{"position":[[0,0,2,0]],"ragdoll":{"at":0.1,"spin":[2,0,1]}}]});
        let p = run(s.clone(), 30, 60);
        assert_eq!(p, run(s, 60, 120));
        assert!(p[0].w_axis.y < 1.);
        for i in 0..6 {
            assert!(p[i].transform_point3(centre(i)).y > 0.05);
        }
    }
    #[test]
    fn partial_and_recovery() {
        let a = json!({"position":[[0,0,2,0]],"right_arm":[[0,0,0,-80]],"ragdoll":{"parts":["right_arm"],"recover_at":0.6,"blend":0.4}});
        let s = json!({"groups":[],"actors":[a]});
        let before = rig::pose(&a, 0.);
        let mid = run(s.clone(), 30, 12);
        assert!(mid[0].abs_diff_eq(before[0], 0.0001));
        assert!(!mid[2].abs_diff_eq(before[2], 0.01));
        let after = run(s, 30, 33);
        for i in 0..6 {
            assert!(after[i].abs_diff_eq(before[i], 0.0001));
        }
    }
    #[test]
    fn water_lift_and_flow() {
        let s = json!({"groups":[],"actors":[{"ragdoll":{"buoyancy":1.6}}],"liquids":[{"fill":[[[-4,-4,-4],[8,8,8]]],"current":[1,0,0]}]});
        let p = run(s, 30, 15);
        assert!(p[0].w_axis.y > 0.9 && p[0].w_axis.x > 0.1);
    }
    #[test]
    fn player_impact_transfers_motion() {
        let s = json!({"physics":{"gravity":0},"groups":[],"actors":[{"ragdoll":{}},{"position":[[0,0,0,-1.5]],"ragdoll":{"velocity":[0,0,4]}}]});
        assert!(run(s, 30, 18)[0].w_axis.z > 0.12);
    }

    #[test]
    fn blast_pushes_active_rig() {
        let s = json!({"physics":{"gravity":0,"blocks":[{"tile":0,"tnt":true,"events":[{"at":0,"action":"place","position":[-2,1,0]},{"at":0.1,"action":"ignite","fuse":0.05}]}]},"groups":[],"actors":[{"ragdoll":{}}]});
        assert!(run(s, 30, 15)[0].w_axis.x > 0.5);
    }
}

pub(super) fn water_forces(
    body: &mut RigidBody,
    half: Vec3,
    wet: &[Wet],
    g: f32,
    spec: &Value,
    time: f32,
    waves_only: bool,
) {
    let p = Vec3::from_slice(body.translation().as_slice());
    let m = mat(body);
    let h = half.dot(Vec3::new(m.x_axis.y, m.y_axis.y, m.z_axis.y).abs());
    let mut depth = 0.;
    let mut flow = Vec3::ZERO;
    for pool in wet {
        if waves_only && !pool.waves.enabled() {
            continue;
        }
        let outside = p.x < pool.lo.x || p.x > pool.hi.x || p.z < pool.lo.z || p.z > pool.hi.z;
        let floor = if outside {
            let Some(y) = pool.waves.land_floor(p) else {
                continue;
            };
            y
        } else {
            pool.lo.y
        };
        let crest = pool.waves.sample(p, time);
        if outside && crest.height <= 0.001 {
            continue;
        }
        let d = ((p.y + h).min(pool.hi.y + crest.height) - (p.y - h).max(floor)) / (2. * h);
        if d > depth {
            depth = d;
            flow = pool.current + crest.current;
        }
    }
    if depth > 0. {
        let dt = depth / HZ as f32;
        let drag = 1. - (-num(&spec["drag"], 3.5) * dt).exp();
        let mut v = *body.linvel() + (rv(flow) - body.linvel()) * drag;
        v.y -= g * num(&spec["buoyancy"], 1.28) * dt;
        body.set_linvel(v, true);
        body.set_angvel(*body.angvel() * (1. - drag), true);
    }
}

#[cfg(test)]
mod shore_physics {
    use super::*;
    use serde_json::json;

    #[test]
    fn dry_land_only_pushes_during_overflow_and_return() {
        let scene = json!({"groups":[{"wave_barrier":true,"boxes":[[[6,1,0],[1,3,2],0]]}],
            "liquids":[{"origin":[0,0,0],"size":[4,4,2],"fill":[[[0,0,0],[4,1,2]]],
            "waves":[{"at":0,"width":2,"height":1,"speed":1}],
            "flood_land":true,"land_y":1,"reflect_barriers":true}]});
        let pools = water(&scene);
        let velocity = |time| {
            let mut body = RigidBodyBuilder::dynamic()
                .translation(vector![5., 1.3, 1.])
                .build();
            water_forces(
                &mut body,
                Vec3::splat(0.25),
                &pools,
                -9.81,
                &Value::Null,
                time,
                false,
            );
            *body.linvel()
        };
        assert_eq!(velocity(2.), Vector::zeros());
        assert!(velocity(6.).x > 0. && velocity(6.).y > 0.);
        assert!(velocity(8.).x < 0.);
        assert_eq!(velocity(10.), Vector::zeros());
    }
}
