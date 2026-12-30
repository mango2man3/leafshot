use super::*;
pub(super) struct Fluid {
    grid: Grid,
    lo: Vec3,
    dx: f32,
    mass: Vec<f32>,
    flow: f32,
}
impl Fluid {
    pub(super) fn new(d: Bounds, fill: &[Bounds], walls: &[Bounds], s: &Value) -> Self {
        let dx = val(&s["cell"], 0.5);
        assert!(dx > 0.);
        let size = (d.hi - d.lo) / dx;
        assert!(
            (size - size.round()).abs().max_element() < 0.0001,
            "use whole voxel counts"
        );
        let grid = Grid::new(size.round().as_ivec3());
        let mut mass = vec![0.; grid.len()];
        for c in grid.coords() {
            let p = d.lo + (c.as_vec3() + 0.5) * dx;
            if fill.iter().any(|b| b.contains(p)) && !walls.iter().any(|b| b.contains(p)) {
                mass[grid.id(c)] = 1.;
            }
        }
        Self {
            grid,
            mass,
            dx,
            lo: d.lo,
            flow: val(&s["flow"], 0.4).clamp(0., 0.5),
        }
    }
    pub(super) fn step(&mut self, walls: &[Bounds], tick: u64) {
        let g = &self.grid;
        let m = &mut self.mass;
        let mut blocked = vec![false; g.len()];
        for c in g.coords() {
            let p = self.lo + (c.as_vec3() + 0.5) * self.dx;
            blocked[g.id(c)] = walls.iter().any(|b| b.contains(p));
        }
        // Bottom first: a falling packet travels at most one cell per tick.
        for c in g.coords() {
            let i = g.id(c);
            if m[i] <= 0. {
                continue;
            }
            if blocked[i] {
                // Displace water up a column. Keep trapped volume until the wall moves.
                for y in c.y + 1..g.dims.y {
                    let j = g.id(IVec3::new(c.x, y, c.z));
                    if !blocked[j] {
                        let a = m[i].min(1. - m[j]);
                        m[i] -= a;
                        m[j] += a;
                        if m[i] <= 0. {
                            break;
                        }
                    }
                }
            } else if c.y > 0 {
                let j = g.id(c - IVec3::Y);
                if !blocked[j] {
                    let a = m[i].min(1. - m[j]);
                    m[i] -= a;
                    m[j] += a;
                }
            }
        }
        // Alternating disjoint pairs prevent a row from draining in one sweep.
        for k in 0..4 {
            let axis = if (k / 2 + tick) % 2 == 0 { 0 } else { 2 };
            for c in g.coords() {
                if c[axis] % 2 != ((k + tick) % 2) as i32 || c[axis] + 1 >= g.dims[axis] {
                    continue;
                }
                let mut b = c;
                b[axis] += 1;
                let (i, j) = (g.id(c), g.id(b));
                if blocked[i] || blocked[j] {
                    continue;
                }
                let a = (m[i] - m[j]) * self.flow;
                m[i] -= a;
                m[j] += a;
            }
        }
    }
    pub(super) fn mesh(&self, out: &mut Vec<Vertex>) {
        let level = |c| {
            if self.grid.inside(c) {
                self.mass[self.grid.id(c)]
            } else {
                0.
            }
        };
        for c in self.grid.coords() {
            let h = level(c);
            if h < 0.002 {
                continue;
            }
            let p = self.lo + c.as_vec3() * self.dx;
            let mut face = |base: Vec3, u: Vec3, v: Vec3, n: Vec3| {
                for d in [base, base + u, base + u + v, base, base + u + v, base + v] {
                    out.push(vertex(p + d * self.dx, n))
                }
            };
            if h < 0.9999 || level(c + IVec3::Y) < 0.002 {
                face(Vec3::Y * h, Vec3::X, Vec3::Z, Vec3::Y);
            }
            if level(c - IVec3::Y) < 0.9999 {
                face(Vec3::ZERO, Vec3::X, Vec3::Z, -Vec3::Y);
            }
            for n in [Vec3::X, -Vec3::X, Vec3::Z, -Vec3::Z] {
                let low = level(c + n.as_ivec3());
                if low >= h {
                    continue;
                }
                let u = if n.x == 0. { Vec3::X } else { Vec3::Z };
                face(n.max(Vec3::ZERO) + Vec3::Y * low, u, Vec3::Y * (h - low), n);
            }
        }
    }
}
#[test]
fn volume_and_gate() {
    let d = Bounds::new(Vec3::ZERO, Vec3::new(6., 4., 2.));
    let fill = Bounds::new(Vec3::ZERO, Vec3::new(2., 3., 2.));
    let gate = Bounds::new(Vec3::X * 2., Vec3::new(1., 4., 2.));
    let mut f = Fluid::new(d, &[fill], &[gate], &serde_json::json!({"cell":1}));
    for t in 1..20 {
        f.step(&[gate], t)
    }
    assert_eq!(f.mass[f.grid.id(IVec3::new(4, 0, 0))], 0.);
    for t in 20..100 {
        f.step(&[], t)
    }
    assert!(f.mass[f.grid.id(IVec3::new(4, 0, 0))] > 0.7);
    assert!((f.mass.iter().sum::<f32>() - 12.).abs() < 0.0001);
    assert!(f.mass.iter().all(|m| (0.0..=1.0).contains(m)));
}
