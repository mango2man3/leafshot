// Apply one texture period per block. Fractional lengths crop a tile.
// The third offset is negative for tiled faces, positive for mesh shading.
use glam::Vec3;
pub fn tile(vertices: &mut [f32], size: Vec3) {
    assert_eq!(vertices.len(), 36 * 15);
    let [x, y, z] = size.to_array();
    for (face, [w, h]) in
        vertices
            .chunks_exact_mut(6 * 15)
            .zip([[x, y], [x, y], [z, y], [z, y], [x, z], [x, z]])
    {
        for v in face.chunks_exact_mut(15) {
            for (slot, length) in [(7, w), (8, h)] {
                let units = (v[slot].to_bits() as f32 * length).round();
                assert!(units >= 0. && units < i32::MAX as f32, "invalid tiled face");
                v[slot] = f32::from_bits(units as u32);
            }
            v[9] = f32::from_bits((-1_i32) as u32);
        }
    }
}
#[test]
fn six_face_scale() {
    let mut buf = vec![];
    let size = Vec3::new(104., 0.15, 115.);
    crate::cube(&mut buf, Vec3::ZERO, size, 0, 0);
    tile(&mut buf, size);
    let extent = |i: usize| [7, 8].map(|s| buf[(i * 6 + 2) * 15 + s].to_bits() as f32 / 4096.);
    assert_eq!(extent(4), [104., 115.]);
    assert_eq!(extent(5), [104., 115.]);
    for i in 0..4 {
        assert_eq!(extent(i)[0], if i < 2 { 104. } else { 115. });
        assert!((extent(i)[1] - 0.15).abs() < 0.0002);
    }
}
