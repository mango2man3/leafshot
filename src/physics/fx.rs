use super::*;
struct Particle {
    p: Vec3,
    v: Vec3,
    life: f32,
    total: f32,
    size: f32,
    color: Vec3,
    gravity: f32,
    spin: f32,
    mesh: i32,
    grow: bool,
}
#[derive(Default)]
struct Push {
    offset: Vec3,
    v: Vec3,
    last: Option<Vec3>,
    stride: f32,
}
pub(super) struct Effects {
    particles: Vec<Particle>,
    push: Vec<Push>,
    seed: u32,
    base: i32,
    slots: usize,
    events: Vec<Value>,
    next: usize,
}
impl Effects {
    pub(super) fn new(scene: &Value, out: &mut Vec<f32>, slots: usize, count: usize) -> Self {
        let base = (out.len() / 15) as i32;
        for i in 0..=slots {
            cube(out, Vec3::splat(-0.5), Vec3::ONE, i.saturating_sub(1), 0);
            if i == 0 {
                for v in out[base as usize * 15..].chunks_mut(15) {
                    v[3] = -2.;
                }
            }
        }
        let mut events = scene["particles"].as_array().cloned().unwrap_or_default();
        events.sort_by(|a, b| num(&a["at"], 0.).total_cmp(&num(&b["at"], 0.)));
        Self {
            particles: vec![],
            push: (0..count).map(|_| Push::default()).collect(),
            seed: 144,
            base,
            slots,
            events,
            next: 0,
        }
    }
    fn random(&mut self) -> f32 {
        self.seed = self.seed.wrapping_mul(1664525).wrapping_add(1013904223);
        (self.seed >> 8) as f32 / 16777216.
    }
    pub(super) fn burst(&mut self, p: Vec3, kind: &str, count: usize, tile: Option<usize>) {
        let index = tile.map_or(0, |t| t + 1);
        assert!(index <= self.slots, "unknown particle material");
        for _ in 0..count.min(3000 - self.particles.len()) {
            let a = self.random() * 6.283185;
            let r = self.random();
            let y = self.random();
            let f = self.random();
            let dir = Vec3::new(a.cos() * r, y, a.sin() * r);
            let (v, life, size, color, gravity, grow) = match kind {
                "smoke" => (
                    dir * 2.2 + Vec3::Y * 0.6,
                    0.8 + f,
                    0.45 + r * 0.6,
                    Vec3::splat(0.28 + 0.55 * f),
                    0.5,
                    true,
                ),
                "fuse" => (
                    dir * 0.45 + Vec3::Y,
                    0.5 + f * 0.45,
                    0.08 + r * 0.08,
                    Vec3::splat(0.26 + r * 0.3),
                    0.2,
                    true,
                ),
                "dust" => (
                    dir * 0.7,
                    0.32 + f * 0.27,
                    0.07 + r * 0.09,
                    Vec3::new(0.89, 0.73, 0.49),
                    -0.8,
                    true,
                ),
                "fire" => (
                    dir * 4.,
                    0.22 + f * 0.3,
                    0.24 + r * 0.55,
                    Vec3::new(1.45, 0.22 + f * 0.85, 0.03),
                    1.8,
                    false,
                ),
                "spark" => (
                    dir * 8.,
                    0.3 + f * 0.65,
                    0.04 + r * 0.11,
                    Vec3::new(1.6, 1.05, 0.36),
                    -10.,
                    false,
                ),
                "hit" => (
                    dir * 3.,
                    0.3 + f * 0.2,
                    0.08 + r * 0.15,
                    Vec3::new(1.3, 0.16, 0.04),
                    -5.,
                    false,
                ),
                "crumb" => (
                    dir * 2.2,
                    0.35 + f * 0.28,
                    0.028 + r * 0.04,
                    Vec3::ONE,
                    -8.,
                    false,
                ),
                "chip" => (
                    dir * 4.,
                    0.45 + f * 0.5,
                    0.09 + r * 0.12,
                    Vec3::ONE,
                    -9.,
                    false,
                ),
                _ => panic!("unknown particle kind {kind}"),
            };
            let spin = self.random() * 10. - 5.;
            self.particles.push(Particle {
                p,
                v,
                life,
                total: life,
                size,
                color,
                gravity,
                spin,
                mesh: self.base + 36 * index as i32,
                grow,
            });
        }
    }
    pub(super) fn update(&mut self, t: f32, actors: &[Value]) {
        let dt = 1. / HZ as f32;
        self.particles.retain_mut(|p| {
            p.life -= dt;
            p.v.y += p.gravity * dt;
            p.p += p.v * dt;
            p.life > 0.
        });
        while self.next < self.events.len() && num(&self.events[self.next]["at"], 0.) <= t {
            let e = self.events[self.next].clone();
            self.next += 1;
            let p = if let Some(j) = e["actor"].as_u64() {
                track(&actors[j as usize]["position"], t)
                    + self.push[j as usize].offset
                    + xyz(&e["offset"])
            } else {
                vec3(&e["position"])
            };
            self.burst(
                p,
                e["kind"].as_str().unwrap_or("chip"),
                e["count"].as_u64().unwrap_or(16) as usize,
                e["tile"].as_u64().map(|v| v as usize),
            )
        }
        for (i, a) in actors.iter().enumerate() {
            let push = &mut self.push[i];
            push.offset += push.v * dt;
            push.v.x *= 0.978;
            push.v.z *= 0.978;
            push.v.y -= 15. * dt;
            if push.offset.y <= 0. {
                push.offset.y = 0.;
                push.v.y = 0.
            }
            if a["dust"] == true {
                let feet = track(&a["position"], t) + push.offset;
                if let Some(last) = push.last {
                    push.stride += feet.distance(last)
                }
                push.last = Some(feet);
                if push.stride > 0.32 && push.offset.y < 0.1 {
                    push.stride = 0.;
                    self.burst(feet, "dust", 4, None)
                }
            }
        }
    }
}
impl World {
    pub fn offset(&self, i: usize) -> Vec3 {
        self.fx.push[i].offset
    }
    pub fn flash(&self, start: i32) -> f32 {
        if let Some(end) = self
            .pieces
            .iter()
            .find(|p| p.start == start)
            .and_then(|p| p.fuse)
        {
            let left = end.saturating_sub(self.tick);
            if left % 48 < 17 {
                return 0.78;
            }
        }
        0.
    }
    pub fn particles(&self, eye: Vec3, mut draw: impl FnMut(i32, Mat4, [f32; 4])) {
        let mut order: Vec<_> = self.fx.particles.iter().collect();
        order.sort_by(|a, b| {
            b.p.distance_squared(eye)
                .total_cmp(&a.p.distance_squared(eye))
        });
        for p in order {
            let f = p.life / p.total;
            let s = p.size * if p.grow { 1.45 - f } else { f.sqrt() };
            let angle = (p.total - p.life) * p.spin;
            let m = Mat4::from_scale_rotation_translation(
                Vec3::splat(s),
                Quat::from_rotation_y(angle) * Quat::from_rotation_z(angle * 0.66),
                p.p,
            );
            draw(
                p.mesh,
                m,
                p.color
                    .extend((f * 2.).min(if p.grow { 0.66 } else { 1. }))
                    .to_array(),
            )
        }
    }
    pub(super) fn detonate(&mut self, a: &[Value]) {
        let now = self.tick;
        let t = now as f32 / HZ as f32;
        for i in 0..self.pieces.len() {
            let piece = &self.pieces[i];
            let Some(h) = piece.body else { continue };
            let Some(end) = piece.fuse else { continue };
            let p = Vec3::from_slice(self.bodies[h].translation().as_slice());
            if now < end {
                if now % 10 == 0 {
                    self.fx.burst(p + Vec3::Y * 0.52, "fuse", 1, None)
                }
                continue;
            }
            let radius = num(&piece.spec["range"], 4.).max(0.1);
            let power = num(&piece.spec["power"], 10.);
            self.fx.burst(p, "smoke", 34, None);
            self.fx.burst(p, "fire", 48, None);
            self.fx.burst(p, "spark", 76, None);
            self.fx.burst(
                p,
                "chip",
                22,
                piece.spec["tile"].as_u64().map(|v| v as usize),
            );
            self.bodies.remove(
                h,
                &mut self.islands,
                &mut self.colliders,
                &mut self.joints,
                &mut self.multi,
                true,
            );
            self.pieces[i].body = None;
            self.pieces[i].fuse = None;
            self.pieces[i].held = None;
            for piece in &mut self.pieces {
                let Some(other) = piece.body else { continue };
                let b = &mut self.bodies[other];
                let d = Vec3::from_slice(b.translation().as_slice()) - p;
                let strength = 1. - d.length() / radius;
                if strength <= 0. {
                    continue;
                }
                if piece.spec["tnt"] == true {
                    let delay = (num(&piece.spec["chain_delay"], 0.55) * HZ as f32)
                        .round()
                        .max(1.) as u64;
                    piece.fuse = Some(piece.fuse.unwrap_or(u64::MAX).min(now + delay));
                    continue;
                }
                if piece.spec["immune"] == true || piece.held.is_some() {
                    continue;
                }
                b.set_body_type(RigidBodyType::Dynamic, true);
                let kick = (d.normalize_or_zero() + Vec3::Y * 0.8) * strength * power;
                b.set_linvel(*b.linvel() + rv(kick), true);
                b.set_angvel(rv(Vec3::new(kick.z, 2., -kick.x)), true);
                self.fx.burst(
                    p + d,
                    "chip",
                    5,
                    piece.spec["tile"].as_u64().map(|v| v as usize),
                )
            }
            for (j, actor) in a.iter().enumerate() {
                if let Some(handles) = self
                    .dolls
                    .iter()
                    .find(|d| d.index == j)
                    .map(|d| d.h.as_slice())
                    .or_else(|| {
                        self.animals
                            .iter()
                            .find(|d| d.index == j)
                            .map(|d| d.handles.as_slice())
                    })
                {
                    for &h in handles {
                        let b = &mut self.bodies[h];
                        if !b.is_dynamic() {
                            continue;
                        }
                        let d = Vec3::from_slice(b.translation().as_slice()) - p;
                        let dv = (1. - d.length() / radius).max(0.)
                            * power
                            * num(&actor["knockback"], 1.);
                        b.set_linvel(
                            *b.linvel() + rv((d.normalize_or_zero() + Vec3::Y * 0.8) * dv),
                            true,
                        );
                    }
                    continue;
                }
                let point = track(&actor["position"], t) + self.offset(j) + Vec3::Y * 0.7;
                let d = point - p;
                let impulse = (1. - d.length() / radius) * num(&actor["knockback"], 1.) * power;
                if impulse > 0. {
                    self.fx.push[j].v +=
                        ((d * Vec3::new(1., 0., 1.)).normalize_or_zero() + Vec3::Y * 0.9) * impulse;
                    self.fx.burst(point, "hit", 12, None)
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn run(fps: u64) -> (Vec3, Vec<Mat4>) {
        let scene: Value = serde_json::from_str(include_str!("../../blast.json")).unwrap();
        let a = scene["actors"].as_array().unwrap();
        let g = scene["groups"].as_array().unwrap();
        let mut b = Brain::new(&scene, a);
        let mut w = World::new(&scene, &mut vec![], a, g, 11).unwrap();
        for f in 0..=8 * fps {
            w.advance(&mut b, a, g, f as usize, fps);
            if f == fps {
                assert!(w.pieces[0].fuse.is_some());
                assert!(w.pieces[1].fuse.is_none());
                assert!(w.pieces.last().unwrap().body.is_none())
            }
            if f == 3 * fps {
                assert!(w.pieces[0].body.is_none());
                assert!(w.pieces[1].fuse.is_some());
                assert!(w.pieces[2].fuse.is_none());
                assert!(w.fx.particles.len() > 100)
            }
            if f == 4 * fps {
                assert!(w.pieces[1].body.is_none());
                assert!(w.pieces[2].fuse.is_some())
            }
            if f == 5 * fps {
                assert!(w.pieces[2].body.is_none());
                assert!(w.offset(0).y > 0.1)
            }
        }
        assert!(w.fx.particles.is_empty());
        assert_eq!(w.offset(0).y, 0.);
        assert!(w.offset(0).x > 1.);
        let mut m = vec![];
        w.draw(|_, p| m.push(p));
        (w.offset(0), m)
    }
    #[test]
    fn chain_and_landing() {
        assert_eq!(run(30), run(60))
    }
}
