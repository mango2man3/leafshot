// Rust adaptation of the water portions of VoxelTA v444's liquidsim.js,
// liquid.js and liquid gun, from the supplied VoxelTA-v444.html.
// Preserve Float32Array storage with double precision intermediates.
use super::*;
use glam::DVec3;
const DT: f64 = 1.0 / 60.0;
const TABLE: usize = 8192;
const MAX_NB: usize = 48;
const CAP: usize = 3200;
struct Drop {
    p: Vec3,
    prev: Vec3,
    v: Vec3,
    shade: f32,
    born: u64,
}
struct Source {
    position: Value,
    direction: Value,
    start: f64,
    end: f64,
    rate: f64,
    speed: f64,
    spread: f64,
    credit: f64,
}
fn sample(a: &Value, t: f32) -> Vec3 {
    if a[0].is_array() {
        track(a, t)
    } else {
        vec3(a)
    }
}
impl Source {
    fn new(v: &Value) -> Self {
        let (rate, speed, spread) = match v["preset"].as_str().unwrap_or("flow") {
            "flow" => (130., 5.5, 0.035),
            "spray" => (300., 9.5, 0.19),
            "jet" => (70., 21., 0.008),
            _ => panic!("expected flow, spray, or jet"),
        };
        let rate = v["rate"].as_f64().unwrap_or(rate);
        assert!((0.0..=10000.).contains(&rate));
        Self {
            position: v["position"].clone(),
            direction: v["direction"].clone(),
            start: v["at"].as_f64().unwrap_or(0.),
            end: v["until"].as_f64().unwrap_or(f64::INFINITY),
            rate,
            speed: v["speed"].as_f64().unwrap_or(speed),
            spread: v["spread"].as_f64().unwrap_or(spread),
            credit: 0.,
        }
    }
}
fn hash(c: IVec3) -> usize {
    ((c.x.wrapping_mul(73856093) ^ c.y.wrapping_mul(19349663) ^ c.z.wrapping_mul(83492791))
        as usize)
        & (TABLE - 1)
}
struct Seed(u32);
impl Seed {
    fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_mul(1664525).wrapping_add(1013904223);
        self.0 as f64 / 4294967296.
    }
}
pub(super) struct Fluid {
    domain: Bounds,
    vs: f64,
    drops: Vec<Drop>,
    sources: Vec<Source>,
    rng: Seed,
    serial: u64,
    buckets: Vec<Vec<usize>>,
    pairs: Vec<(usize, usize, f32)>,
    rho: Vec<[f32; 2]>,
    pub(super) glass: bool,
}
impl Fluid {
    pub(super) fn new(domain: Bounds, fill: &[Bounds], walls: &[Bounds], s: &Value) -> Self {
        let vs = s["cell"].as_f64().unwrap_or(0.2);
        assert!(vs > 0. && vs.is_finite());
        let grid = Grid::new(
            ((domain.hi - domain.lo) / vs as f32 + 1e-5)
                .floor()
                .as_ivec3(),
        );
        let mut sim = Self {
            domain,
            vs,
            drops: vec![],
            sources: s["emitters"]
                .as_array()
                .into_iter()
                .flatten()
                .map(Source::new)
                .collect(),
            rng: Seed(s["seed"].as_u64().unwrap_or(444) as u32),
            serial: 0,
            buckets: vec![vec![]; TABLE],
            pairs: vec![],
            rho: vec![],
            glass: s["glass"] == true,
        };
        let v = if s["velocity"].is_array() {
            vec3(&s["velocity"])
        } else {
            Vec3::ZERO
        };
        if !fill.is_empty() {
            for c in grid.coords() {
                let p = domain.lo + (c.as_vec3() + 0.5) * vs as f32;
                if fill.iter().any(|b| b.contains(p)) && !walls.iter().any(|b| b.contains(p)) {
                    assert!(
                        sim.drops.len() < CAP,
                        "VoxelTA fill exceeds 3200 cubes; reduce fill or increase cell"
                    );
                    sim.add(p, v)
                }
            }
        }
        sim
    }
    fn add(&mut self, p: Vec3, v: Vec3) {
        if self.drops.len() == CAP {
            let oldest = self
                .drops
                .iter()
                .enumerate()
                .min_by_key(|(_, d)| d.born)
                .unwrap()
                .0;
            self.drops.swap_remove(oldest);
        }
        self.serial += 1;
        self.drops.push(Drop {
            p,
            prev: p,
            v,
            born: self.serial,
            shade: (0.88 + self.rng.next() * 0.2) as f32,
        });
    }
    fn emit(&mut self, t: f64) {
        for i in 0..self.sources.len() {
            let s = &mut self.sources[i];
            if t < s.start || t >= s.end {
                continue;
            }
            s.credit += s.rate * DT;
            let count = (s.credit + 1e-10).floor() as usize;
            s.credit -= count as f64;
            let o = sample(&s.position, t as f32).as_dvec3();
            let d = sample(&s.direction, t as f32).as_dvec3().normalize();
            assert!(d.is_finite(), "emitter direction must be nonzero");
            let u = d
                .cross(if d.y.abs() > 0.9 { DVec3::X } else { DVec3::Y })
                .normalize();
            let v = u.cross(d);
            let (speed, spread) = (s.speed, s.spread);
            for _ in 0..count {
                let a = self.rng.next() * std::f64::consts::TAU;
                let r = self.rng.next().sqrt() * spread;
                let velocity =
                    (d + (u * a.cos() + v * a.sin()) * r) * (speed * (0.9 + self.rng.next() * 0.2));
                let p = (o + d * (self.rng.next() * 0.1)).as_vec3();
                if self.domain.contains(p) {
                    self.add(p, velocity.as_vec3());
                }
            }
        }
    }
    fn neighbors(&mut self) {
        let h = self.vs * 1.8;
        let cell = |p: Vec3| (p.as_dvec3() * (1. / h)).floor().as_ivec3();
        self.pairs.clear();
        for b in &mut self.buckets {
            b.clear()
        }
        for (i, d) in self.drops.iter().enumerate() {
            self.buckets[hash(cell(d.p))].push(i);
        }
        for (i, d) in self.drops.iter().enumerate() {
            let c = cell(d.p);
            let mut seen = [0usize; 27];
            let mut n = 0;
            let start = self.pairs.len();
            'search: for y in -1..=1 {
                for z in -1..=1 {
                    for x in -1..=1 {
                        let key = hash(c + IVec3::new(x, y, z));
                        if seen[..n].contains(&key) {
                            continue;
                        }
                        seen[n] = key;
                        n += 1;
                        for &j in &self.buckets[key] {
                            if j <= i {
                                continue;
                            }
                            let dist2 = self.drops[j].p.as_dvec3().distance_squared(d.p.as_dvec3());
                            if dist2 < h * h {
                                self.pairs.push((i, j, (dist2.sqrt() / h) as f32));
                                if self.pairs.len() - start == MAX_NB {
                                    break 'search;
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    pub(super) fn step(&mut self, walls: &[Bounds], tick: u64) {
        self.emit((tick - 1) as f64 * DT);
        if self.drops.is_empty() {
            return;
        }
        let h = self.vs * 1.8;
        for d in &mut self.drops {
            d.v.y = (d.v.y as f64 - 14. * DT) as f32;
        }
        self.neighbors();
        let p = &mut self.drops;
        for &(i, j, q) in &self.pairs {
            let q = q as f64;
            let r = q * h;
            if r < 1e-6 {
                continue;
            }
            let dir = (p[j].p.as_dvec3() - p[i].p.as_dvec3()) / r;
            let u = (p[i].v.as_dvec3() - p[j].v.as_dvec3()).dot(dir);
            if u <= 0. {
                continue;
            }
            let impulse = dir * (0.5 * u.min(DT * (1. - q) * (0.05 * u + 0.02 * u * u) * 60.));
            p[i].v = (p[i].v.as_dvec3() - impulse).as_vec3();
            p[j].v = (p[j].v.as_dvec3() + impulse).as_vec3();
        }
        for d in p.iter_mut() {
            d.prev = d.p;
            d.p =
                (d.p.as_dvec3() + (d.v.as_dvec3() * DT).clamp_length_max(self.vs * 0.85)).as_vec3();
        }
        self.rho.resize(p.len(), [0.; 2]);
        self.rho.fill([0.; 2]);
        for (i, j, q) in &mut self.pairs {
            let ratio = p[*i].p.as_dvec3().distance(p[*j].p.as_dvec3()) / h;
            *q = ratio as f32;
            if ratio >= 1. {
                continue;
            }
            let a = 1. - ratio;
            for k in [*i, *j] {
                let rho = &mut self.rho[k];
                rho[0] = (rho[0] as f64 + a * a) as f32;
                rho[1] = (rho[1] as f64 + a * a * a) as f32;
            }
        }
        for &(i, j, q) in &self.pairs {
            let q = q as f64;
            if q >= 1. {
                continue;
            }
            let a = 1. - q;
            let pressure = |k: usize| 38. * (self.rho[k][0] as f64 - 3.2);
            let near = |k: usize| 90. * self.rho[k][1] as f64;
            let shift = DT
                * DT
                * ((pressure(i) + pressure(j)) * 0.5 * a + (near(i) + near(j)) * 0.5 * a * a)
                * 0.5;
            let dir = if q * h < 1e-6 {
                DVec3::new(self.rng.next() - 0.5, 1., self.rng.next() - 0.5) * 0.001
            } else {
                (p[j].p.as_dvec3() - p[i].p.as_dvec3()) / (q * h)
            };
            let dp = dir * shift.min(h * 0.25);
            p[j].p = (p[j].p.as_dvec3() + dp).as_vec3();
            p[i].p = (p[i].p.as_dvec3() - dp).as_vec3();
        }
        // Sample translated Leafshot obstacles on the game's voxel lattice.
        let vs = self.vs;
        let origin = self.domain.lo.as_dvec3();
        let solid = |c: IVec3| {
            let center = (origin + (c.as_dvec3() + 0.5) * vs).as_vec3();
            !self.domain.contains(center) || walls.iter().any(|b| b.contains(center))
        };
        for d in p {
            let old = d.prev.as_dvec3();
            let mut x = old + (d.p.as_dvec3() - old).clamp_length_max(vs * 0.9);
            let cell = |a: DVec3| ((a - origin) * (1. / vs)).floor().as_ivec3();
            let mut pos = old;
            let mut floor = false;
            let mut side = false;
            for axis in 0..3 {
                if x[axis] == old[axis] {
                    continue;
                }
                let sign = (x[axis] - old[axis]).signum();
                pos[axis] = x[axis] + sign * vs * 0.36;
                let c = cell(pos);
                if solid(c) {
                    x[axis] = origin[axis]
                        + (c[axis] as f64 + if sign > 0. { 0. } else { 1. }) * vs
                        - sign * (vs * 0.36 + 1e-4);
                    if axis == 1 {
                        floor = x[axis] <= old[axis]
                    } else {
                        side = true
                    }
                }
                pos[axis] = x[axis];
            }
            if floor {
                for k in [0, 2] {
                    x[k] = old[k] + (x[k] - old[k]) * 0.76;
                }
            } else if side {
                x.y = old.y + (x.y - old.y) * (1. - 0.24 * 0.6);
            }
            if solid(cell(x)) {
                if !solid(cell(old)) {
                    x = old
                } else {
                    x.y = origin.y + (cell(x).y as f64 + 1.36) * vs;
                }
            }
            d.p = x
                .clamp(origin + 1e-5, self.domain.hi.as_dvec3() - 1e-5)
                .as_vec3();
            let mut vel = (d.p.as_dvec3() - old) * 60.;
            let speed2 = vel.length_squared();
            if speed2 < 0.36 {
                vel *= 0.8 + speed2 * 0.5;
            }
            d.v = vel.as_vec3();
        }
    }
    pub(super) fn mesh(&self, out: &mut Vec<Vertex>, alpha: f32) {
        let r = self.vs as f32 * 0.5;
        out.reserve(self.drops.len() * 36);
        for d in &self.drops {
            let center = d.prev.lerp(d.p, alpha);
            for (axis, u, v) in [
                (Vec3::X, Vec3::Y, Vec3::Z),
                (Vec3::Y, Vec3::Z, Vec3::X),
                (Vec3::Z, Vec3::X, Vec3::Y),
            ] {
                for n in [axis, -axis] {
                    for b in [-u - v, u - v, u + v, -u - v, u + v, -u + v] {
                        out.push(vertex(center + (n + b) * r, n * d.shade));
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    // Water-only snapshots captured from the supplied v444 LiquidSim at
    // ticks 1, 12, 30 and 60 with the same floor, wall and eight initial drops.
    #[test]
    fn v444_reference() {
        let samples: Vec<Vec<[f32; 3]>> =
            serde_json::from_str(include_str!("voxelta-reference.json")).unwrap();
        let domain = Bounds::new(Vec3::ZERO, Vec3::splat(4.));
        let walls = [Bounds::new(Vec3::X * 2., Vec3::new(0.2, 1.2, 4.))];
        let mut f = Fluid::new(domain, &[], &walls, &Value::Null);
        for i in 0..8 {
            f.add(
                DVec3::new(
                    1.45 + 0.16 * (i % 2) as f64,
                    0.87 + 0.16 * ((i >> 1) % 2) as f64,
                    0.53 + 0.16 * (i >> 2) as f64,
                )
                .as_vec3(),
                Vec3::new(2.8, -0.2, 0.1),
            );
        }
        let mut max_err = 0f32;
        for tick in 1..=60 {
            f.step(&walls, tick);
            if let Some(idx) = [1, 12, 30, 60].iter().position(|&k| k == tick) {
                for (d, expected) in f.drops.iter().zip(&samples[idx]) {
                    max_err = max_err.max(d.p.distance(Vec3::from_array(*expected)));
                }
            }
        }
        eprintln!("maximum v444 position error: {max_err}");
        assert!(max_err < 0.0001);
    }
    #[test]
    fn presets() {
        for (name, count) in [("flow", 130), ("spray", 300), ("jet", 70)] {
            let domain = Bounds::new(Vec3::ZERO, Vec3::splat(5.));
            let s = json!({"emitters":[{"preset":name,"position":[1,2,1],"direction":[1,0,0],"until":1}]});
            let mut f = Fluid::new(domain, &[], &[], &s);
            for tick in 0..120 {
                f.emit(tick as f64 * DT);
            }
            assert_eq!(f.drops.len(), count);
            assert!(f.drops.iter().all(|d| d.v.x > 0.));
        }
    }
}
