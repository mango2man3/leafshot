// Surface nets over a compact density field. The padded boundary keeps
// all sign-changing edges inside the grid, even at the tank floor.
use super::*;
impl particles::Fluid {
    pub(super) fn mesh(&self, out: &mut Vec<Vertex>) {
        let step = self.dx * 0.56;
        let lo = self.domain.lo - 4. * step;
        let g = Grid::new(((self.domain.hi - self.domain.lo) / step).ceil().as_ivec3() + 9);
        let mut f = vec![-0.56f32; g.len()];
        for &p in &self.p {
            let x = (p - lo) / step;
            let c = x.as_ivec3();
            for z in -2..=3 {
                for y in -2..=3 {
                    for a in -2..=3 {
                        let q = c + IVec3::new(a, y, z);
                        let k = 1. - q.as_vec3().distance_squared(x) * (0.56f32 / 1.48).powi(2);
                        if k > 0. {
                            f[g.id(q)] += k * k * k;
                        }
                    }
                }
            }
        }
        let stride = [1, g.dims.x as usize, (g.dims.x * g.dims.y) as usize];
        let corners = [0, 1, 2, 3, 4, 5, 6, 7]
            .map(|k| Vec3::new((k & 1) as f32, ((k >> 1) & 1) as f32, (k >> 2) as f32));
        let offsets = corners.map(|v| g.id(v.as_ivec3()));
        let mut ids = vec![usize::MAX; g.len()];
        let mut positions = vec![];
        let mut normals = vec![];
        let mut triangles = vec![];
        for c in g.coords() {
            if (c + IVec3::ONE).cmpge(g.dims).any() {
                continue;
            }
            let i = g.id(c);
            let values = offsets.map(|o| f[i + o]);
            if values.iter().all(|&x| x <= 0.) || values.iter().all(|&x| x > 0.) {
                continue;
            }
            let mut center = Vec3::ZERO;
            let mut normal = Vec3::ZERO;
            let mut count = 0.;
            for axis in 0..3 {
                let bit = 1 << axis;
                for u in 0..8 {
                    if u & bit != 0 {
                        continue;
                    }
                    let (a, b) = (values[u], values[u + bit]);
                    normal[axis] += a - b;
                    if (a > 0.) != (b > 0.) {
                        center += corners[u].lerp(corners[u + bit], a / (a - b));
                        count += 1.;
                    }
                }
            }
            ids[i] = positions.len();
            positions.push(lo + (c.as_vec3() + center / count) * step);
            normals.push(normal.normalize_or_zero());
            for axis in 0..3 {
                if (f[i] > 0.) == (f[i + stride[axis]] > 0.) {
                    continue;
                }
                let (u, v) = (stride[(axis + 1) % 3], stride[(axis + 2) % 3]);
                let [a, b, d, e] = [i, i - u, i - u - v, i - v].map(|k| ids[k]);
                triangles.push([a, b, d, e]);
            }
        }
        // Smooth lightly across neighboring surface cells, preserving detached drops.
        let mut sums = vec![(Vec3::ZERO, Vec3::ZERO, 0.); positions.len()];
        for face in &triangles {
            for j in 0..4 {
                let s = &mut sums[face[j]];
                for k in [face[(j + 1) % 4], face[(j + 3) % 4]] {
                    s.0 += positions[k];
                    s.1 += normals[k];
                    s.2 += 1.;
                }
            }
        }
        for (i, (p, n, total)) in sums.into_iter().enumerate() {
            if total > 0. {
                positions[i] = positions[i]
                    .lerp(p / total, 0.32)
                    .clamp(self.domain.lo, self.domain.hi);
                normals[i] = (normals[i] + n / total).normalize_or_zero();
            }
        }
        for [a, b, c, d] in triangles {
            for k in [a, b, c, a, c, d] {
                out.push(vertex(positions[k], normals[k]));
            }
        }
    }
}
