//! Mesh-time four-neighbour texture variants for unit cubes within a group.
use serde_json::Value;
use std::collections::HashSet;
type Cell = [i32; 3];
fn center(vertices: &[f32]) -> Option<Cell> {
    let mut lo = [f32::INFINITY; 3];
    let mut hi = [f32::NEG_INFINITY; 3];
    for vertex in vertices.chunks_exact(15) {
        for i in 0..3 {
            lo[i] = lo[i].min(vertex[i]);
            hi[i] = hi[i].max(vertex[i]);
        }
    }
    if (0..3).any(|i| (hi[i] - lo[i] - 1.).abs() > 0.0001) {
        return None;
    }
    Some(lo.map(|v| (v * 1024.).round() as i32))
}
fn slot(cube: &[f32]) -> usize {
    cube[3] as usize / 256 + 8 * (cube[4] as usize / 256)
}
fn offset(mut cell: Cell, axis: i32) -> Cell {
    cell[axis.unsigned_abs() as usize - 1] += axis.signum() * 1024;
    cell
}
pub fn map(scene: &Value, starts: &[i32], vertices: &mut [f32]) {
    let end = vertices.len() / 15;
    for (i, group) in scene["groups"].as_array().into_iter().flatten().enumerate() {
        let Some(rules) = group["connected"].as_object() else {
            continue;
        };
        let cubes = &mut vertices
            [starts[i] as usize * 15..starts.get(i + 1).map_or(end, |n| *n as usize) * 15];
        let cells: HashSet<_> = cubes
            .chunks_exact(540)
            .filter_map(|cube| Some((slot(cube), center(cube)?)))
            .collect();
        for cube in cubes.chunks_exact_mut(540) {
            let base = slot(cube);
            let Some(table) = rules.get(&base.to_string()) else {
                continue;
            };
            let Some(cell) = center(cube) else { continue };
            for (face, (right, down)) in
                cube.chunks_exact_mut(90)
                    .zip([(1, 2), (-1, 2), (-3, 2), (3, 2), (1, 3), (1, -3)])
            {
                let mut mask = 0usize;
                for (bit, axis) in [-right, right, -down, down].into_iter().enumerate() {
                    if cells.contains(&(base, offset(cell, axis))) {
                        mask |= 1 << bit;
                    }
                }
                let Some(tile) = table[mask].as_u64() else {
                    continue;
                };
                assert!(
                    (tile as usize) < scene["materials"].as_array().unwrap().len(),
                    "connected tile is outside material slots"
                );
                for vertex in face.chunks_exact_mut(15) {
                    vertex[3] = (tile % 8 * 256) as f32;
                    vertex[4] = (tile / 8 * 256) as f32;
                }
            }
        }
    }
}
#[test]
fn opposite_sides() {
    let scene =
        serde_json::json!({"materials":["a","b","c"],"groups":[{"connected":{"0":[0,1,2]}}]});
    let mut mesh = vec![];
    for x in [0., 1.] {
        crate::cube(&mut mesh, glam::Vec3::X * x, glam::Vec3::ONE, 0, 0);
    }
    map(&scene, &[0], &mut mesh);
    assert_eq!(slot(&mesh), 2);
    assert_eq!(slot(&mesh[90..]), 1);
    assert_eq!(slot(&mesh[540..]), 1);
}
