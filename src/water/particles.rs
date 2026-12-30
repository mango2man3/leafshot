// Position-based fluids. Constraints use particle-spacing units so the
// kernel and its rest density stay the same at different resolutions.
use super::*;
const REST: f32 = 5.15625;
const DT: f32 = 1. / 90.;
pub(super) struct Fluid {
    pub(super) domain: Bounds,
    pub(super) dx: f32,
    pub(super) p: Vec<Vec3>,
    v: Vec<Vec3>,
    gravity: f32,
    viscosity: f32,
    iterations: usize,
    bins: Grid,
    heads: Vec<usize>,
    next: Vec<usize>,
    neighbors: Vec<Vec<usize>>,
}
fn project(p: &mut Vec3, d: Bounds, walls: &[Bounds], r: f32) {
    *p = p.clamp(d.lo + r, d.hi - r);
    for b in walls {
        let a = *p - b.lo + r;
        let c = b.hi - *p + r;
        if a.min_element() <= 0. || c.min_element() <= 0. {
            continue;
        }
        let mut depth = f32::INFINITY;
        let mut change = Vec3::ZERO;
        for k in 0..3 {
            for delta in [-a[k], c[k]] {
                let dst = p[k] + delta;
                if delta.abs() < depth && dst >= d.lo[k] + r && dst <= d.hi[k] - r {
                    depth = delta.abs();
                    change = Vec3::ZERO;
                    change[k] = delta;
                }
            }
        }
        *p += change;
    }
}
impl Fluid {
    pub(super) fn new(domain: Bounds, fill: &[Bounds], walls: &[Bounds], s: &Value) -> Self {
        let dx = val(&s["spacing"], 0.25);
        let span = domain.hi - domain.lo;
        assert!(dx > 0. && span.min_element() >= dx);
        let seeds = Grid::new((span / dx + 0.00001).floor().as_ivec3());
        let mut p = vec![];
        for c in seeds.coords() {
            let x = domain.lo + (c.as_vec3() + 0.5) * dx;
            if fill.iter().any(|b| b.contains(x)) && !walls.iter().any(|b| b.contains(x)) {
                p.push(x);
            }
        }
        let n = p.len();
        assert!((1..=50000).contains(&n), "need 1 to 50000 water particles");
        let bins = Grid::new((span / (2. * dx)).ceil().as_ivec3());
        let velocity = if s["velocity"].is_array() {
            vec3(&s["velocity"])
        } else {
            Vec3::ZERO
        };
        Self {
            domain,
            dx,
            p,
            v: vec![velocity; n],
            gravity: val(&s["gravity"], 9.81),
            viscosity: val(&s["viscosity"], 0.025).clamp(0., 1.),
            iterations: s["iterations"].as_u64().unwrap_or(4).clamp(1, 12) as usize,
            heads: vec![usize::MAX; bins.len()],
            bins,
            next: vec![0; n],
            neighbors: vec![vec![]; n],
        }
    }
    fn find_neighbors(&mut self) {
        let grid = &self.bins;
        let radius = 2. * self.dx;
        let locate = |p: Vec3| ((p - self.domain.lo) / radius).as_ivec3();
        self.heads.fill(usize::MAX);
        for (i, &x) in self.p.iter().enumerate() {
            let id = grid.id(locate(x));
            self.next[i] = self.heads[id];
            self.heads[id] = i;
        }
        for (i, &x) in self.p.iter().enumerate() {
            let c = locate(x);
            let list = &mut self.neighbors[i];
            list.clear();
            for z in -1..=1 {
                for y in -1..=1 {
                    for xx in -1..=1 {
                        let bin = c + IVec3::new(xx, y, z);
                        if !grid.inside(bin) {
                            continue;
                        }
                        let mut j = self.heads[grid.id(bin)];
                        while j != usize::MAX {
                            if i != j && x.distance_squared(self.p[j]) < radius * radius {
                                list.push(j)
                            }
                            j = self.next[j];
                        }
                    }
                }
            }
        }
    }
    pub(super) fn step(&mut self, walls: &[Bounds]) {
        let old = self.p.clone();
        let n = old.len();
        let dx = self.dx;
        let mut lambda = vec![0.; n];
        let mut delta = vec![Vec3::ZERO; n];
        for (x, v) in self.p.iter_mut().zip(&mut self.v) {
            v.y -= self.gravity * DT;
            *x += (*v * DT).clamp_length_max(dx * 0.65);
            project(x, self.domain, walls, dx * 0.46);
        }
        for _ in 0..self.iterations {
            self.find_neighbors();
            for (i, &x) in self.p.iter().enumerate() {
                let mut density = 1.;
                let mut grad = Vec3::ZERO;
                let mut denom = 0.;
                for &j in &self.neighbors[i] {
                    let d = (x - self.p[j]) / dx;
                    let q = 1. - 0.25 * d.length_squared();
                    density += q * q * q;
                    let g = d * (-1.5 * q * q / REST);
                    grad += g;
                    denom += g.length_squared();
                }
                // Only compressive pressure, so the fluid can separate into drops.
                lambda[i] = -(density / REST - 1.).max(0.) / (denom + grad.length_squared() + 0.03);
            }
            for (i, &x) in self.p.iter().enumerate() {
                let mut dp = Vec3::ZERO;
                for &j in &self.neighbors[i] {
                    let d = (x - self.p[j]) / dx;
                    let q = 1. - 0.25 * d.length_squared();
                    let dist = d.length().max(0.0001);
                    let repel = (0.92 - dist).max(0.) * 0.22 / dist;
                    dp += d * ((lambda[i] + lambda[j]) * (-1.5 * q * q / REST) + repel);
                }
                delta[i] = dp.clamp_length_max(0.16) * dx;
            }
            for (x, dp) in self.p.iter_mut().zip(&delta) {
                *x += *dp;
                project(x, self.domain, walls, dx * 0.46);
            }
        }
        for i in 0..n {
            delta[i] = (self.p[i] - old[i]) / DT;
        }
        for i in 0..n {
            let mut change = Vec3::ZERO;
            let mut sum = 0.;
            for &j in &self.neighbors[i] {
                let q = (1. - 0.25 * self.p[i].distance_squared(self.p[j]) / (dx * dx)).max(0.);
                let w = q * q * q;
                sum += w;
                change += (delta[j] - delta[i]) * w;
            }
            self.v[i] = (delta[i] + change * (self.viscosity / sum.max(1.))) * 0.999;
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn release() {
        let domain = Bounds::new(Vec3::ZERO, Vec3::new(4., 3., 2.));
        let fill = Bounds::new(Vec3::ZERO, Vec3::new(1., 2., 2.));
        let gate = Bounds::new(Vec3::X, Vec3::new(0.5, 3., 2.));
        let mut f = Fluid::new(domain, &[fill], &[gate], &Value::Null);
        let n = f.p.len();
        for _ in 0..30 {
            f.step(&[gate]);
        }
        assert!(f.p.iter().all(|p| p.x < 1.));
        for _ in 0..100 {
            f.step(&[]);
        }
        assert_eq!(f.p.len(), n);
        assert!(f.p.iter().all(|&p| p.is_finite() && domain.contains(p)));
        assert!(f.p.iter().any(|p| p.x > 2.));
    }
}
