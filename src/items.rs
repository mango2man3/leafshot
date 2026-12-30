use crate::{cube, rig, track};
use glam::{EulerRot, Mat4, Vec3};
use serde_json::Value;
use std::{collections::HashMap, io::Read, path::Path};

pub struct Mesh {
    pub start: i32,
    pub count: i32,
    pub tile: usize,
    pub side: i32,
    pub pixels: Vec<u8>,
    grip: Vec3,
}
pub type Catalog = HashMap<String, Mesh>;
fn num(v: &Value, d: f32) -> f32 {
    v.as_f64().map(|x| x as f32).unwrap_or(d)
}
fn load(def: &Value, dir: &Path, base: &str) -> (usize, Vec<u8>) {
    let bytes = if let Some(p) = def["png"].as_str() {
        std::fs::read(dir.join(p)).unwrap()
    } else {
        let path = def["pack"]
            .as_str()
            .map(|s| dir.join(s))
            .unwrap_or_else(|| base.into());
        let mut z = zip::ZipArchive::new(std::fs::File::open(path).unwrap()).unwrap();
        let name = def["texture"].as_str().expect("item texture");
        let key = z
            .file_names()
            .find(|k| {
                ["item", "items"]
                    .iter()
                    .any(|folder| k.ends_with(&format!("textures/{folder}/{name}.png")))
            })
            .unwrap_or_else(|| panic!("missing item {name}"))
            .to_owned();
        let mut data = Vec::new();
        z.by_name(&key)
            .unwrap()
            .take(8 << 20)
            .read_to_end(&mut data)
            .unwrap();
        data
    };
    let mut d = png::Decoder::new(&bytes[..]);
    d.set_transformations(png::Transformations::normalize_to_color8());
    let mut r = d.read_info().unwrap();
    let n = r.info().width as usize;
    assert!(
        n > 0 && n <= 256 && r.info().height as usize == n,
        "items need square PNGs up to 256"
    );
    let mut buf = vec![0; r.output_buffer_size()];
    let info = r.next_frame(&mut buf).unwrap();
    let mut rgba = vec![];
    for p in buf[..info.buffer_size()].chunks(info.color_type.samples()) {
        rgba.extend_from_slice(&match *p {
            [x] => [x, x, x, 255],
            [x, a] => [x, x, x, a],
            [r, g, b] => [r, g, b, 255],
            [r, g, b, a] => [r, g, b, a],
            _ => unreachable!(),
        })
    }
    (n, rgba)
}
// Two cutout planes plus walls only where a solid pixel touches transparency.
// Coordinates span -0.5..0.5 regardless of the source resolution.
fn extrude(out: &mut Vec<f32>, tile: usize, n: usize, rgba: &[u8], depth: f32) {
    let start = out.len();
    cube(
        out,
        Vec3::new(-0.5, -0.5, -depth / 2.),
        Vec3::new(1., 1., depth),
        tile,
        0,
    );
    out.truncate(start + 12 * 15);
    for (i, v) in out[start..].chunks_exact_mut(15).enumerate() {
        v[5] = n as f32;
        v[6] = n as f32;
        let u = v[7].to_bits() / 256;
        v[7] = f32::from_bits((if i >= 6 { 16 - u } else { u }) * n as u32);
        v[8] = f32::from_bits(v[8].to_bits() / 256 * n as u32);
    }
    let solid = |x: i32, y: i32| {
        x >= 0
            && y >= 0
            && x < n as i32
            && y < n as i32
            && rgba[4 * (y as usize * n + x as usize) + 3] > 12
    };
    let size = 1. / n as f32;
    let mut temp = Vec::new();
    for y in 0..n as i32 {
        for x in 0..n as i32 {
            if !solid(x, y) {
                continue;
            }
            for (k, (dx, dy)) in [(1, 0), (-1, 0), (0, -1), (0, 1)].into_iter().enumerate() {
                if solid(x + dx, y + dy) {
                    continue;
                }
                temp.clear();
                cube(
                    &mut temp,
                    Vec3::new(
                        x as f32 * size - 0.5,
                        0.5 - (y + 1) as f32 * size,
                        -depth / 2.,
                    ),
                    Vec3::new(size, size, depth),
                    tile,
                    0,
                );
                for v in temp[(k + 2) * 90..(k + 3) * 90].chunks_exact_mut(15) {
                    v[3] += x as f32;
                    v[4] += y as f32;
                    v[5] = 1.;
                    v[6] = 1.;
                    v[7] = f32::from_bits(8);
                    v[8] = v[7];
                    out.extend_from_slice(v)
                }
            }
        }
    }
}
pub fn build(scene: &Value, dir: &Path, base: &str, first: usize, out: &mut Vec<f32>) -> Catalog {
    let mut cat = Catalog::new();
    for (name, def) in scene["items"].as_object().into_iter().flatten() {
        let tile = first + cat.len();
        assert!(tile < 64, "atlas full");
        let (n, pixels) = load(def, dir, base);
        let start = (out.len() / 15) as i32;
        extrude(out, tile, n, &pixels, num(&def["depth"], 1. / 16.));
        let grip = Vec3::new(
            num(&def["grip"][0], 0.5) - 0.5,
            0.5 - num(&def["grip"][1], 0.5),
            0.,
        );
        cat.insert(
            name.clone(),
            Mesh {
                tile,
                pixels,
                start,
                count: (out.len() / 15) as i32 - start,
                side: n as i32,
                grip,
            },
        );
    }
    cat
}
fn chosen(v: &Value, t: f32) -> Option<&str> {
    if let Some(name) = v.as_str() {
        return Some(name);
    }
    v.as_array()?.iter().rev().find(|k| num(&k[0], 0.) <= t)?[1].as_str()
}
fn rot(r: Vec3) -> Mat4 {
    let a = r * std::f32::consts::PI / 180.;
    Mat4::from_euler(EulerRot::YXZ, a.y, a.x, a.z)
}
pub fn draw(
    scene: &Value,
    actors: &[Value],
    cat: &Catalog,
    t: f32,
    view: bool,
    mut emit: impl FnMut(&Value, &Mesh, Mat4),
) {
    for obj in scene["props"].as_array().into_iter().flatten() {
        let mode = obj["mode"].as_str().expect("prop mode");
        if view != (mode == "view") {
            continue;
        }
        let Some(name) = chosen(&obj["item"], t) else {
            continue;
        };
        let m = cat
            .get(name)
            .unwrap_or_else(|| panic!("unknown item {name}"));
        let mut pos = track(&obj["position"], t);
        let mut angles = track(&obj["rotation"], t);
        let (parent, scale, pivot) = match mode {
            "hand" => {
                let a = &actors[obj["actor"].as_u64().unwrap_or(0) as usize];
                if t > num(&a["hide"], f32::INFINITY) {
                    continue;
                }
                let arm = if obj["hand"] == "left" { 3 } else { 2 };
                (
                    rig::pose(a, t)[arm] * Mat4::from_translation(Vec3::new(0., -8., 0.)),
                    14.,
                    m.grip,
                )
            }
            "drop" => {
                pos.y += num(&obj["bob"], 0.07) * (t * 4.).sin();
                angles.y += t * num(&obj["spin"], 100.);
                (Mat4::IDENTITY, 0.55, Vec3::ZERO)
            }
            "view" => {
                let action = track(&obj["action"], t);
                let s = action.x;
                let b = action.y;
                pos += Vec3::new(-0.36 * s - 0.15 * b, -0.06 * s + 0.06 * b, -0.12 * s);
                angles += Vec3::new(-35. * s, 10. * s, 84. * s + 78. * b);
                (Mat4::IDENTITY, 0.6, m.grip)
            }
            _ => panic!("unknown prop mode"),
        };
        emit(
            obj,
            m,
            parent
                * Mat4::from_translation(pos)
                * rot(angles)
                * Mat4::from_scale(Vec3::splat(num(&obj["scale"], scale)))
                * Mat4::from_translation(-pivot),
        )
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn edges() {
        let mut v = vec![];
        extrude(&mut v, 0, 2, &[255; 16], 0.1);
        assert_eq!(v.len() / 15, 12 + 8 * 6);
        let mut p = [0u8; 16];
        p[3] = 255;
        v.clear();
        extrude(&mut v, 0, 2, &p, 0.1);
        assert_eq!(v.len() / 15, 12 + 4 * 6)
    }
    #[test]
    fn swaps() {
        let seq = json!([[1, "a"], [2, "b"], [3, null]]);
        assert_eq!(chosen(&seq, 0.), None);
        assert_eq!(chosen(&seq, 1.9), Some("a"));
        assert_eq!(chosen(&seq, 2.), Some("b"));
        assert_eq!(chosen(&seq, 3.), None)
    }
}
