// Local space is in skin pixels, +Z faces the camera. Joint order is also the
// index into the Leafish model matrix array for one actor draw call.
use super::{cube, track};
use glam::{EulerRot, Mat4, Vec3};
use serde_json::Value;
use std::path::Path;

pub(crate) const PARTS: [&str; 6] = [
    "torso",
    "head",
    "right_arm",
    "left_arm",
    "right_leg",
    "left_leg",
];
const BASE: [[usize; 2]; 6] = [[16, 16], [0, 0], [40, 16], [32, 48], [0, 16], [16, 48]];
const OUTER: [[usize; 2]; 6] = [[16, 32], [32, 0], [40, 32], [48, 48], [0, 32], [0, 48]];
pub fn skin(path: &Path) -> Vec<u8> {
    let mut d = png::Decoder::new(std::fs::File::open(path).expect("skin PNG"));
    d.set_transformations(png::Transformations::normalize_to_color8());
    let mut r = d.read_info().unwrap();
    assert_eq!(
        (r.info().width, r.info().height),
        (64, 64),
        "use a 64x64 skin"
    );
    let mut raw = vec![0; r.output_buffer_size()];
    let info = r.next_frame(&mut raw).unwrap();
    let mut rgba = vec![];
    for p in raw[..info.buffer_size()].chunks(info.color_type.samples()) {
        rgba.extend_from_slice(&match *p {
            [x] => [x, x, x, 255],
            [x, a] => [x, x, x, a],
            [r, g, b] => [r, g, b, 255],
            [r, g, b, a] => [r, g, b, a],
            _ => unreachable!(),
        })
    }
    rgba
}
fn arm(a: &Value) -> usize {
    if a["slim"] == true {
        3
    } else {
        4
    }
}
pub fn mesh(out: &mut Vec<f32>, a: &Value, tile: usize) {
    for i in 0..6 {
        let (w, h, d) = match i {
            0 => (8, 12, 4),
            1 => (8, 8, 8),
            2 | 3 => (arm(a), 12, 4),
            _ => (4, 12, 4),
        };
        let size = Vec3::new(w as f32, h as f32, d as f32);
        let min = Vec3::new(
            -size.x / 2.,
            [0., 0., -10., -10., -12., -12.][i],
            -size.z / 2.,
        );
        for layer in 0..=1 {
            if layer == 1 && a["outer"] == false {
                continue;
            }
            let pad = Vec3::splat(if layer == 0 {
                0.
            } else if i == 1 {
                0.5
            } else {
                0.25
            });
            let [u, v] = if layer == 0 { BASE[i] } else { OUTER[i] };
            let faces = [
                [d, d, w, h],
                [2 * d + w, d, w, h],
                [d + w, d, d, h],
                [0, d, d, h],
                [d, 0, w, d],
                [d + w, 0, w, d],
            ];
            let start = out.len();
            cube(out, min - pad, size + 2. * pad, tile, i as u32);
            for (n, vert) in out[start..].chunks_exact_mut(15).enumerate() {
                let [x, y, s, t] = faces[n / 6];
                vert[3] += (u + x) as f32;
                vert[4] += (v + y) as f32;
                vert[5] = s as f32;
                vert[6] = t as f32;
                vert[7] = f32::from_bits(vert[7].to_bits() / 256 * s as u32);
                vert[8] = f32::from_bits(vert[8].to_bits() / 256 * t as u32);
            }
        }
    }
}
fn rot(v: Vec3) -> Mat4 {
    let r = v * std::f32::consts::PI / 180.;
    Mat4::from_euler(EulerRot::YXZ, r.y, r.x, r.z)
}
fn tr(x: f32, y: f32, z: f32) -> Mat4 {
    Mat4::from_translation(Vec3::new(x, y, z))
}
pub fn pose(a: &Value, t: f32) -> [Mat4; 6] {
    let t = crate::horizon::pose_time(a, t);
    let scale = a["scale"].as_f64().unwrap_or(1.) as f32 / 16.;
    if let Some(p) = a["_physical_pose"].as_array() {
        return std::array::from_fn(|i| {
            Mat4::from_cols_array(&std::array::from_fn(|j| p[i][j].as_f64().unwrap() as f32))
        });
    }
    let root = Mat4::from_translation(track(&a["position"], t))
        * rot(track(&a["rotation"], t))
        * Mat4::from_scale(Vec3::splat(scale));
    // Phase, peak degrees and bob in pixels are keyframed together.
    let gait = track(&a["gait"], t);
    let offsets = crate::leaf_motion::offsets(a, t);
    let swing = if offsets.is_some() {
        0.
    } else {
        gait.x.to_radians().sin() * gait.y
    };
    let hips = root * tr(0., 12. + gait.z * gait.x.to_radians().cos().powi(2), 0.);
    let joint = |i: usize, angle: f32| {
        let local = rot(track(&a[PARTS[i]], t) + Vec3::X * angle);
        if i >= 2 {
            if let Some(m) = offsets {
                return local * m[i - 2];
            }
        }
        local
    };
    let body = hips * joint(0, 0.);
    let dx = 4. + arm(a) as f32 / 2.;
    [
        body,
        body * tr(0., 12., 0.) * joint(1, 0.),
        body * tr(-dx, 10., 0.) * joint(2, -swing * 0.84),
        body * tr(dx, 10., 0.) * joint(3, swing * 0.84),
        hips * tr(-2., 0., 0.) * joint(4, swing),
        hips * tr(2., 0., 0.) * joint(5, -swing),
    ]
}
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn joints() {
        let a = json!({"position":[[0,1,0,2]],"torso":[[0,0,90,0]],"right_arm":[[0,0,0,-150]],"head":[[0,0,-90,0]]});
        let m = pose(&a, 0.);
        assert!(m[1]
            .transform_vector3(Vec3::Z)
            .abs_diff_eq(Vec3::Z / 16., 1e-5));
        assert!(m[2]
            .transform_point3(Vec3::ZERO)
            .abs_diff_eq(Vec3::new(1., 22. / 16., 2.375), 1e-5));
        assert_eq!(m[4].transform_point3(-12. * Vec3::Y).y, 0.)
    }
    #[test]
    fn uv_bounds() {
        for slim in [true, false] {
            let mut v = vec![];
            mesh(&mut v, &json!({"slim":slim}), 0);
            assert_eq!(v.len(), 12 * 36 * 15);
            for x in v.chunks_exact(15) {
                assert!(x[3] + x[5] <= 64. && x[4] + x[6] <= 64.);
                assert!(x[7].to_bits() <= 16 * x[5] as u32 && x[8].to_bits() <= 16 * x[6] as u32)
            }
        }
    }
}
