//! Optional segmented gear attached to the human rig's existing joints.
use crate::cube;
use glam::Vec3;
use serde_json::Value;
pub fn mesh(out: &mut Vec<f32>, actor: &Value, slots: usize) {
    let gear = &actor["armor"];
    if !gear.is_object() || actor["rig"] == "quadruped" {
        return;
    }
    let mut part = |key: &str, id: u32, center: [f32; 3], extents: [f32; 3]| {
        let Some(tile) = gear[key].as_u64() else {
            return;
        };
        assert!((tile as usize) < slots, "armor material index out of range");
        let size = Vec3::from(extents);
        let start = out.len();
        cube(
            out,
            Vec3::from(center) - size * 0.5,
            size,
            tile as usize,
            id,
        );
        for v in out[start..].chunks_exact_mut(15) {
            v[9] = f32::from_bits((-2i32) as u32);
        }
    };
    part("helmet", 1, [0., 7.9, 0.], [9.6, 1.8, 9.6]);
    part("helmet", 1, [0., 3.9, -4.65], [9.5, 6.2, 0.5]);
    for sign in [-1., 1.] {
        part("helmet", 1, [4.64 * sign, 4., 0.], [0.42, 6., 9.]);
    }
    part("chest", 0, [0., 7., 0.], [8.85, 9., 5.2]);
    for joint in [2, 3] {
        part(
            "chest",
            joint,
            [0., 0., 0.],
            [if actor["slim"] == true { 4. } else { 5. }, 5.2, 5.12],
        );
    }
    for joint in [4, 5] {
        let outside = if joint == 4 { -0.26 } else { 0.26 };
        part("legs", joint, [outside, -4., 0.], [4.48, 7.6, 4.94]);
        part("boots", joint, [outside, -10., 0.36], [4.49, 4.1, 5.82]);
    }
}
#[test]
fn follows_joints() {
    let mut mesh = vec![];
    self::mesh(&mut mesh, &serde_json::json!({"armor":{"boots":0}}), 1);
    assert_eq!(mesh.len(), 1080);
    assert_eq!(mesh[14].to_bits(), 4);
    assert_eq!(mesh[554].to_bits(), 5);
}
