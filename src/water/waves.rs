//! Prescribed travelling crests shared by the surface mesh and Rapier.
use super::{val, vec3, Value, Vec3, Vertex};
#[derive(Clone)]
struct Crest {
    direction: Vec3,
    edge: f32,
    at: f32,
    until: f32,
    period: f32,
    height: f32,
    width: f32,
    speed: f32,
    push: f32,
}
#[derive(Clone, Default)]
pub(crate) struct Waves {
    shore: Shore,
    crests: Vec<Crest>,
    bottom: f32,
    depth: f32,
}
#[derive(Default)]
pub(crate) struct Sample {
    pub height: f32,
    pub current: Vec3,
    slope: Vec3,
}
impl Waves {
    pub fn enabled(&self) -> bool {
        !self.crests.is_empty()
    }
    pub fn load(scene: &Value, liquid: &Value) -> Self {
        let Some(events) = liquid.get("waves") else {
            return Self::default();
        };
        let origin = vec3(&liquid["origin"]);
        let size = vec3(&liquid["size"]);
        let mut bottom = f32::INFINITY;
        let mut top = f32::NEG_INFINITY;
        for region in liquid["fill"].as_array().into_iter().flatten() {
            let y = vec3(&region[0]).y;
            bottom = bottom.min(y);
            top = top.max(y + vec3(&region[1]).y);
        }
        let mut crests = vec![];
        for event in events.as_array().expect("waves must be an array") {
            assert!(top > bottom, "waves require filled water");
            let direction = if event["direction"].is_array() {
                (vec3(&event["direction"]) * Vec3::new(1., 0., 1.)).normalize()
            } else {
                Vec3::X
            };
            let edge = origin.dot(direction) + size.dot(direction.min(Vec3::ZERO));
            let at = val(&event["at"], 0.);
            let until = val(&event["until"], f32::INFINITY);
            let period = val(&event["period"], 0.);
            let speed = val(&event["speed"], 3.);
            let width = val(&event["width"], 3.);
            let height = val(&event["height"], 0.6);
            let push = val(&event["push"], speed * 0.8);
            assert!(
                direction.is_finite()
                    && at >= 0.
                    && until >= at
                    && speed > 0.
                    && width > 0.
                    && height >= 0.
                    && period >= 0.
                    && [speed, width, height, period, push]
                        .iter()
                        .all(|v| v.is_finite()),
                "invalid wave geometry or timing"
            );
            assert!(
                period == 0. || speed * period >= width,
                "wave period must allow one crest to pass"
            );
            crests.push(Crest {
                direction,
                edge,
                at,
                until,
                period,
                speed,
                width,
                height,
                push,
            });
        }
        Self {
            shore: Shore::new(scene, liquid),
            crests,
            bottom,
            depth: top - bottom,
        }
    }
    pub fn land_floor(&self, p: Vec3) -> Option<f32> {
        self.shore.floor(p)
    }
    pub fn sample(&self, point: Vec3, time: f32) -> Sample {
        let mut result = Sample::default();
        let shore = &self.shore;
        for wave in &self.crests {
            if time < wave.at {
                continue;
            }
            let direction = wave.direction;
            if shore.incident(point, direction) {
                wave.add(
                    &mut result,
                    point.dot(direction) - wave.edge,
                    direction,
                    time,
                    1.,
                );
            }
            if shore.reflection == 0. {
                continue;
            }
            // Trace the outgoing ray back to the illuminated face. A return
            // is valid only if neither leg is occluded by another barrier.
            for wall in &shore.barriers {
                for axis in [0, 2] {
                    if direction[axis].abs() < 1e-6 {
                        continue;
                    }
                    let face = if direction[axis] > 0. {
                        wall.lo[axis]
                    } else {
                        wall.hi[axis]
                    };
                    let distance = (face - point[axis]) / direction[axis];
                    if distance < 0. {
                        continue;
                    }
                    let mut reflected = direction;
                    reflected[axis] *= -1.;
                    let mut hit = point - reflected * distance;
                    hit[axis] = face;
                    if !wall.inside(hit)
                        || !shore.clear(point, -reflected, distance)
                        || !shore.incident(hit, direction)
                    {
                        continue;
                    }
                    wave.add(
                        &mut result,
                        hit.dot(direction) - wave.edge + distance,
                        reflected,
                        time,
                        shore.reflection,
                    );
                }
            }
        }
        result
    }
    pub(super) fn flood_mesh(&self, out: &mut Vec<Vertex>, time: f32) {
        let shore = &self.shore;
        let surface = self.bottom + self.depth;
        let x = Vec3::X * shore.step.x;
        let z = Vec3::Z * shore.step.z;
        for &(center, ground) in &shore.land {
            if !ground.is_finite() {
                continue;
            }
            let crest = self.sample(center, time);
            if crest.height <= 0.001 || surface + crest.height <= ground + 0.002 {
                continue;
            }
            let corner = center - shore.step * 0.5;
            let points = [corner, corner + z, corner + x + z, corner + x];
            let top = points.map(|p| {
                let wave = self.sample(p, time);
                let mut v = p;
                v.y = (surface + wave.height).max(ground);
                super::vertex(v, (Vec3::Y - wave.slope).normalize())
            });
            for i in [0, 1, 2, 0, 2, 3] {
                out.push(top[i]);
            }
            for i in 0..4 {
                let j = (i + 1) % 4;
                let normal = (points[j] - points[i]).cross(Vec3::Y);
                let neighbor = center + normal.normalize() * shore.step;
                if shore.pool.inside(neighbor) {
                    continue;
                }
                let floor = shore.floor(neighbor).unwrap_or(ground);
                if floor <= ground
                    && self.sample(neighbor, time).height > 0.001
                    && shore.floor(neighbor).is_some()
                {
                    continue;
                }
                let side = |k: usize, y: f32| {
                    super::vertex(Vec3::new(points[k].x, y, points[k].z), normal.normalize())
                };
                let a = side(i, top[i][1]);
                let b = side(j, top[j][1]);
                let c = side(i, ground);
                let d = side(j, ground);
                out.extend([a, c, d, a, d, b]);
            }
        }
    }
    pub(super) fn deform(&self, vertices: &mut [Vertex], time: f32) {
        if !self.enabled() {
            return;
        }
        for v in vertices {
            let p = Vec3::from_slice(v);
            let sample = self.sample(p, time);
            if sample.height == 0. {
                continue;
            }
            let fraction = ((p.y - self.bottom) / self.depth).clamp(0., 1.);
            v[1] += fraction * sample.height;
            // Inverse transpose of the vertical displacement, preserving AO magnitude.
            let mut n = Vec3::from_slice(&v[3..]);
            let length = n.length();
            if p.y >= self.bottom && p.y <= self.bottom + self.depth {
                n.y /= 1. + sample.height / self.depth;
            }
            n -= sample.slope * (fraction * n.y);
            v[3..].copy_from_slice(&(n.normalize_or_zero() * length).to_array());
        }
    }
}
impl Crest {
    fn add(&self, result: &mut Sample, distance: f32, direction: Vec3, time: f32, gain: f32) {
        let wave = self;
        let age = time - wave.at - distance.max(0.) / wave.speed;
        if age < 0. {
            return;
        }
        let launch = if wave.period > 0. {
            (age / wave.period).floor() * wave.period
        } else {
            0.
        };
        if wave.at + launch > wave.until {
            return;
        }
        let phase = (age - launch) * wave.speed / wave.width;
        if !(0.0..1.0).contains(&phase) {
            return;
        }
        let (sin, cos) = (phase * std::f32::consts::TAU).sin_cos();
        let weight = 0.5 * (1. - cos);
        let slope = std::f32::consts::PI * wave.height * sin / wave.width;
        result.height += gain * wave.height * weight;
        result.slope -= gain * direction * slope;
        result.current +=
            gain * (direction * (wave.push * weight) + Vec3::Y * (slope * wave.speed));
    }
}
#[derive(Clone, Copy, Default)]
struct Area {
    lo: Vec3,
    hi: Vec3,
}
impl Area {
    fn inside(self, p: Vec3) -> bool {
        p.x >= self.lo.x && p.x <= self.hi.x && p.z >= self.lo.z && p.z <= self.hi.z
    }
    // Horizontal ray/rectangle interval, in blocks along the ray.
    fn hit(self, p: Vec3, d: Vec3, limit: f32) -> bool {
        let mut near = 0.0001_f32;
        let mut far = limit - 0.0001;
        for axis in [0, 2] {
            if d[axis].abs() < 1e-6 {
                if p[axis] < self.lo[axis] || p[axis] > self.hi[axis] {
                    return false;
                }
            } else {
                let a = (self.lo[axis] - p[axis]) / d[axis];
                let b = (self.hi[axis] - p[axis]) / d[axis];
                near = near.max(a.min(b));
                far = far.min(a.max(b));
            }
        }
        near < far
    }
}
#[derive(Clone, Default)]
struct Shore {
    pool: Area,
    barriers: Vec<Area>,
    obstacles: usize,
    reflection: f32,
    reach: f32,
    land: Vec<(Vec3, f32)>,
    step: Vec3,
    nx: i32,
    nz: i32,
}
impl Shore {
    fn new(scene: &Value, liquid: &Value) -> Self {
        let flood = liquid["flood_land"] == true;
        let reflect = liquid["reflect_barriers"] == true;
        if !flood && !reflect {
            return Self::default();
        }
        let fill = liquid["fill"].as_array().expect("shore requires a fill");
        assert_eq!(fill.len(), 1, "shore requires one rectangular fill");
        let lo = vec3(&fill[0][0]);
        let hi = lo + vec3(&fill[0][1]);
        let pool = Area { lo, hi };
        let mut barriers = vec![];
        let mut ground = vec![];
        for group in scene["groups"].as_array().into_iter().flatten() {
            if group["position"]
                .as_array()
                .is_some_and(|keys| keys.len() > 1)
                || group["rotation"].as_array().is_some_and(|keys| {
                    keys.iter()
                        .any(|key| (1..4).any(|i| val(&key[i], 0.) != 0.))
                })
            {
                continue;
            }
            let offset = super::track(&group["position"], 0.);
            let wall = group["wave_barrier"] == true || group["water_solid"] == true;
            for b in group["boxes"].as_array().into_iter().flatten() {
                let min = vec3(&b[0]) + offset;
                let repeat = if b[3].is_array() {
                    vec3(&b[3])
                } else {
                    Vec3::ONE
                };
                let max = min + vec3(&b[1]) * repeat;
                let area = Area { lo: min, hi: max };
                if wall && max.y > hi.y && min.y <= val(&liquid["land_y"], hi.y) + 0.5 {
                    barriers.push(area);
                }
                if !wall && group["solid"] != false && min.y <= hi.y + 0.5 && max.y >= lo.y {
                    ground.push(area);
                }
            }
        }
        let reach = if flood {
            val(&liquid["flood_distance"], 6.)
        } else {
            0.
        };
        barriers.retain(|a| {
            a.lo.x <= hi.x + reach
                && a.hi.x >= lo.x - reach
                && a.lo.z <= hi.z + reach
                && a.hi.z >= lo.z - reach
        });
        let obstacles = barriers.len();
        if reflect && !flood {
            // If there is no spillway, the edge acts as a retaining wall.
            for axis in [0, 2] {
                for side in [-1., 1.] {
                    let mut a = pool;
                    if side < 0. {
                        a.hi[axis] = lo[axis];
                        a.lo[axis] -= 0.01;
                    } else {
                        a.lo[axis] = hi[axis];
                        a.hi[axis] += 0.01;
                    }
                    barriers.push(a);
                }
            }
        }
        let mut shore = Self {
            pool,
            barriers,
            obstacles,
            reflection: if reflect {
                val(&liquid["reflection"], 0.72).clamp(0., 1.)
            } else {
                0.
            },
            ..Self::default()
        };
        if !flood {
            return shore;
        }
        shore.reach = reach;
        assert!(shore.reach > 0. && shore.reach <= 64.);
        let cell = val(&liquid["flood_cell"], 0.2).clamp(0.1, 1.);
        shore.nx = ((hi.x - lo.x) / cell).ceil() as i32;
        shore.nz = ((hi.z - lo.z) / cell).ceil() as i32;
        shore.step = Vec3::new(
            (hi.x - lo.x) / shore.nx as f32,
            0.,
            (hi.z - lo.z) / shore.nz as f32,
        );
        let border_x = (shore.reach / shore.step.x).ceil() as i32;
        let border_z = (shore.reach / shore.step.z).ceil() as i32;
        let width = shore.nx + 2 * border_x;
        let length = shore.nz + 2 * border_z;
        assert!(
            width as i64 * length as i64 <= 300000,
            "flood grid too large"
        );
        for z in -border_z..shore.nz + border_z {
            for x in -border_x..shore.nx + border_x {
                let p = lo + shore.step * Vec3::new(x as f32 + 0.5, 0., z as f32 + 0.5);
                let ground_y = if pool.inside(p) || shore.barriers.iter().any(|b| b.inside(p)) {
                    f32::INFINITY
                } else if let Some(y) = liquid["land_y"].as_f64() {
                    y as f32
                } else {
                    ground
                        .iter()
                        .filter(|a| a.inside(p))
                        .map(|a| a.hi.y)
                        .fold(f32::NEG_INFINITY, f32::max)
                };
                shore.land.push((p, ground_y));
            }
        }
        shore.nx = width;
        shore.nz = length;
        shore
    }
    fn floor(&self, p: Vec3) -> Option<f32> {
        let first = self.land.first()?.0 - self.step * 0.5;
        let x = ((p.x - first.x) / self.step.x).floor() as i32;
        let z = ((p.z - first.z) / self.step.z).floor() as i32;
        if x < 0 || x >= self.nx || z < 0 || z >= self.nz {
            return None;
        }
        let y = self.land[(z * self.nx + x) as usize].1;
        y.is_finite().then_some(y)
    }
    fn clear(&self, p: Vec3, dir: Vec3, length: f32) -> bool {
        !self.barriers[..self.obstacles]
            .iter()
            .any(|a| a.hit(p, dir, length))
    }
    fn incident(&self, p: Vec3, dir: Vec3) -> bool {
        (self.reach == 0. || self.pool.inside(p) || self.pool.hit(p, -dir, f32::INFINITY))
            && self.clear(p, -dir, f32::INFINITY)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn train() -> Waves {
        Waves::load(
            &Value::Null,
            &json!({"origin":[0,0,0],"size":[8,5,4],"fill":[[[0,0,0],[8,1,4]]],"waves":[{"at":1,"direction":[-1,0,0],"height":2,"speed":2,"width":2,"period":2,"until":3}]}),
        )
    }
    #[test]
    fn delayed_travel_and_final_crest() {
        let w = train();
        let p = Vec3::new(4., 1., 2.);
        assert_eq!(w.sample(p, 2.9).height, 0.);
        for t in [3.5, 5.5] {
            let s = w.sample(p, t);
            assert_eq!(s.height, 2.);
            assert!(s.current.x < 0.);
        }
        assert_eq!(w.sample(p, 7.5).height, 0.);
    }
    #[test]
    fn fixed_bottom_and_moving_normal() {
        let mut v = [[4., 0., 2., 0., 1., 0.], [4., 1., 2., 0., 1., 0.]];
        train().deform(&mut v, 3.25);
        assert_eq!(v[0][1], 0.);
        assert!((v[1][1] - 2.).abs() < 0.001);
        assert!(v[1][3].abs() > 0.1);
    }
}

#[cfg(test)]
mod shore_tests {
    use super::*;
    use serde_json::json;
    fn setup(flood: bool, reflect: bool) -> Waves {
        let scene = json!({"groups":[{"boxes":[[[4,0,0],[5,1,3],0]]},{"wave_barrier":true,"boxes":[[[6,1,0],[0.3,3,3],1]]}]});
        let liquid = json!({"origin":[0,0,0],"size":[4,4,3],"fill":[[[0,0,0],[4,1,3]]],"flood_land":flood,"reflect_barriers":reflect,"reflection":0.6,"waves":[{"speed":1,"width":2,"height":1}]});
        Waves::load(&scene, &liquid)
    }
    #[test]
    fn independent_switches() {
        for flood in [true, false] {
            for reflect in [true, false] {
                let waves = setup(flood, reflect);
                let shore = Vec3::new(5., 1., 1.);
                let mut mesh = vec![];
                waves.flood_mesh(&mut mesh, 6.);
                assert_eq!(!mesh.is_empty(), flood);
                assert_eq!(waves.land_floor(shore).is_some(), flood);
                let point = Vec3::new(3., 1., 1.);
                assert_eq!(waves.sample(point, 4.).height, 1.);
                let back = waves.sample(point, if flood { 10. } else { 6. });
                assert_eq!(back.height, if reflect { 0.6 } else { 0. });
                assert_eq!(back.current.x < 0., reflect);
            }
        }
    }
    #[test]
    fn wall_blocks_transmission_and_land_drains() {
        let waves = setup(true, true);
        assert_eq!(waves.sample(Vec3::new(7., 1., 1.), 8.).height, 0.);
        let mut mesh = vec![];
        waves.flood_mesh(&mut mesh, 12.);
        assert!(mesh.is_empty());
        assert_eq!(waves.land_floor(Vec3::new(5., 1., 1.)), Some(1.));
    }
}
