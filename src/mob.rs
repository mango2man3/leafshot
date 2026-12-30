// A quadruped with adjustable local dimensions in sixteenths of a block.
// Joint scales affect the mesh only. Children inherit the unscaled joint.
use crate::{cube, track, vec3};
use glam::{EulerRot, Mat4, Vec3};
use serde_json::Value;

fn part(
    out: &mut Vec<f32>,
    tile: usize,
    id: u32,
    min: [f32; 3],
    size: [f32; 3],
    front: usize,
    other: usize,
) {
    let start = out.len();
    cube(out, Vec3::from_array(min), Vec3::from_array(size), tile, id);
    for (i, v) in out[start..].chunks_exact_mut(15).enumerate() {
        let cell = if i < 6 { front } else { other };
        v[3] += (cell % 4 * 16) as f32;
        v[4] += (cell / 4 * 16) as f32;
        v[5] = 16.;
        v[6] = 16.;
        for k in [7, 8] {
            v[k] = f32::from_bits(v[k].to_bits() / 16)
        }
    }
}
pub fn mesh(out: &mut Vec<f32>, tile: usize, cow: bool) {
    let unit = [1.; 3];
    let base = [-0.5, 0., -0.5];
    part(out, tile, 0, base, unit, 0, 0);
    part(out, tile, 1, base, unit, 1, 1);
    part(out, tile, 2, base, unit, 2, 3);
    if cow {
        part(out, tile, 2, [-0.425, 0.28, 0.48], [0.85, 0.33, 0.36], 4, 5);
        part(
            out,
            tile,
            7,
            [-0.41, -0.155, 0.],
            [0.82, 0.155, 0.405],
            5,
            5,
        );
        part(
            out,
            tile,
            7,
            [-0.389, 0., 0.01],
            [0.778, 0.04, 0.375],
            10,
            10,
        );
        for x in [-0.41, 0.26] {
            part(out, tile, 2, [x, 0.95, -0.18], [0.15, 0.23, 0.16], 9, 9);
        }
        part(out, tile, 0, [-0.04, 0.12, -0.57], [0.08, 0.77, 0.08], 1, 1);
        part(out, tile, 0, [-0.07, 0.03, -0.6], [0.14, 0.22, 0.1], 3, 3);
    } else {
        part(out, tile, 2, [-0.24, 0.08, 0.49], [0.48, 0.31, 0.2], 4, 5);
        for x in [-0.25, 0.13] {
            part(out, tile, 2, [x, 0.97, -0.05], [0.12, 0.28, 0.12], 5, 5);
            part(
                out,
                tile,
                2,
                [x - 0.025, 1.2, -0.075],
                [0.17, 0.13, 0.17],
                9,
                9,
            );
        }
    }
    for i in 3..7 {
        part(out, tile, i, [-0.5, -1., -0.5], unit, 6, 6)
    }
    if !cow {
        part(out, tile, 7, [-0.5, -0.5, -1.], unit, 7, 7);
    }
    for i in 8..10 {
        part(out, tile, i, base, unit, 8, 3)
    }
}
fn tr(v: Vec3) -> Mat4 {
    Mat4::from_translation(v)
}
fn scale(v: Vec3) -> Mat4 {
    Mat4::from_scale(v)
}
fn rot(deg: Vec3) -> Mat4 {
    let v = deg * std::f32::consts::PI / 180.;
    Mat4::from_euler(EulerRot::YXZ, v.y, v.x, v.z)
}
fn dim(a: &Value, name: &str, t: f32, default: [f32; 3]) -> Vec3 {
    let v = &a["dimensions"][name];
    let d = if v.is_null() {
        Vec3::from_array(default)
    } else if v[0].is_array() {
        track(v, t)
    } else {
        vec3(v)
    };
    assert!(
        d.is_finite() && d.min_element() > 0.,
        "invalid {name} dimensions"
    );
    d
}
pub fn pose(a: &Value, t: f32) -> [Mat4; 10] {
    if let Some(parts) = a["_physical_pose"].as_array() {
        return std::array::from_fn(|i| {
            Mat4::from_cols_array(&std::array::from_fn(|j| {
                parts[i][j].as_f64().unwrap() as f32
            }))
        });
    }
    let t = crate::horizon::pose_time(a, t);
    let mut m = [Mat4::IDENTITY; 10];
    let b = dim(a, "body", t, [12., 10., 18.]);
    let leg = dim(a, "legs", t, [3., 9., 3.]);
    let neck = dim(a, "neck", t, [5., 5., 5.]);
    let head = dim(a, "head", t, [10., 9., 10.]);
    let ear = dim(a, "ears", t, [2., 4., 2.]);
    let tail = dim(a, "tail", t, [2., 2., 8.]);
    let root = tr(track(&a["position"], t))
        * rot(track(&a["rotation"], t))
        * scale(Vec3::splat(a["scale"].as_f64().unwrap_or(1.) as f32 / 16.));
    let gait = track(&a["gait"], t);
    let phase = gait.x.to_radians();
    let swing = phase.sin() * gait.y;
    let rad = swing.to_radians();
    let height = leg.y * rad.cos() + leg.z * 0.5 * rad.sin().abs() + gait.z * phase.cos().powi(2);
    let hips = root * tr(Vec3::Y * height);
    let body = hips * rot(track(&a["torso"], t));
    m[0] = body * scale(b);
    let stem = body * tr(Vec3::new(0., b.y * 0.91, b.z * 0.36)) * rot(track(&a["neck"], t));
    m[1] = stem * scale(neck);
    let skull = stem * tr(Vec3::Y * (neck.y * 0.97)) * rot(track(&a["head"], t));
    m[2] = skull * scale(head);
    for (j, key) in ["front_right", "front_left", "back_right", "back_left"]
        .iter()
        .enumerate()
    {
        let x = if j % 2 == 0 { -1. } else { 1. };
        let z = if j < 2 { 1. } else { -1. };
        let off = Vec3::new(x * (b.x - leg.x) * 0.44, 0., z * (b.z - leg.z) * 0.44);
        m[3 + j] = hips * tr(off) * rot(track(&a[*key], t) + Vec3::X * (x * z * swing)) * scale(leg)
    }
    m[7] =
        body * tr(Vec3::new(0., b.y * 0.68, -b.z * 0.46)) * rot(track(&a["tail"], t)) * scale(tail);
    if a["cow"] == true {
        m[7] = skull
            * tr(Vec3::new(0., 0.22 * head.y, 0.43 * head.z))
            * rot(track(&a["jaw"], t))
            * scale(head);
    }
    for j in 0..2 {
        let side = if j == 0 { -1. } else { 1. };
        let mut angles = track(&a["ears"], t);
        angles.z *= side;
        m[8 + j] = skull
            * tr(Vec3::new(
                head.x * 0.34 * side,
                head.y * 0.94,
                -head.z * 0.19,
            ))
            * rot(angles)
            * scale(ear)
    }
    m
}
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn stretches_without_detaching() {
        let a = json!({"dimensions":{"neck":[[0,3,4,3],[2,3,60,3]],"legs":[4,2,4]},"neck":[[0,12,0,0]]});
        for t in [0., 1., 2.] {
            let p = pose(&a, t);
            assert!(p[1]
                .transform_point3(Vec3::Y * 0.97)
                .abs_diff_eq(p[2].transform_point3(Vec3::ZERO), 1e-5));
            assert_eq!(p[3].transform_point3(-Vec3::Y).y, 0.);
            assert!((p[2].transform_vector3(Vec3::Y).length() - 9. / 16.).abs() < 1e-5)
        }
    }
    #[test]
    fn diagonal_stride() {
        let p = pose(&json!({"gait":[[0,90,30,0]]}), 0.);
        assert_eq!(
            p[3].transform_vector3(Vec3::Y),
            p[6].transform_vector3(Vec3::Y)
        );
        assert!(p[3].transform_vector3(Vec3::Y).z * p[4].transform_vector3(Vec3::Y).z < 0.)
    }
}
