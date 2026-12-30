// Adapted from Bevy v0.15.3 crates/bevy_pbr/src/light/mod.rs (MIT).
// Leafshot uses standard OpenGL depth and reserves extra space toward the sun.
use glam::{Mat4, Vec3};
pub fn splits(count: usize, first: f32, last: f32) -> Vec<f32> {
    assert!((2..=4).contains(&count) && first > 0.05 && last > first && last <= 500.);
    let ratio = (last / first).powf(1. / (count - 1) as f32);
    (0..count).map(|i| first * ratio.powi(i as i32)).collect()
}
fn corners(near: f32, far: f32, aspect: f32, fov: f32) -> [Vec3; 8] {
    std::array::from_fn(|i| {
        let z = if i < 4 { near } else { far };
        let y = z * (fov / 2.).tan();
        Vec3::new(
            if i & 1 == 0 { -y * aspect } else { y * aspect },
            if i & 2 == 0 { -y } else { y },
            -z,
        )
    })
}
pub fn fit(view: Mat4, light: Mat4, aspect: f32, near: f32, far: f32, res: i32, fov: f32) -> Mat4 {
    let c = corners(near, far, aspect, fov);
    let world_to_light = light * view.inverse();
    let mut lo = Vec3::splat(f32::MAX);
    let mut hi = -lo;
    for p in c {
        let v = world_to_light.transform_point3(p);
        lo = lo.min(v);
        hi = hi.max(v);
    }
    let width = c[7].distance(c[0]).max(c[7].distance(c[4])).ceil();
    let span = width * res as f32 / (res - 4) as f32;
    let texel = span / res as f32;
    let center = ((lo + hi) * 0.5 / texel).floor() * texel;
    let r = span * 0.5;
    let shift = Vec3::new(center.x, center.y, (lo.z + hi.z) * 0.5 + 2. * span);
    Mat4::orthographic_rh_gl(-r, r, -r, r, 0., 4. * span) * Mat4::from_translation(-shift) * light
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn geometric_bounds() {
        assert_eq!(splits(3, 6., 54.), vec![6., 18., 54.]);
    }
    #[test]
    fn coverage() {
        for aspect in [0.5625, 1., 16. / 9.] {
            let v = Mat4::look_at_rh(Vec3::new(-8., 2., 7.), Vec3::X, Vec3::Y);
            let l = Mat4::look_at_rh(Vec3::ZERO, Vec3::new(1., -2., 1.), Vec3::Y);
            let clip = fit(v, l, aspect, 4., 16., 1024, 0.85) * v.inverse();
            for c in corners(4., 16., aspect, 0.85) {
                assert!(clip.transform_point3(c).abs().max_element() < 1.);
            }
        }
    }
}
