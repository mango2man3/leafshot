// Sponge schematic placement. Landed blocks form one contiguous draw range.
use crate::{block_logic::ease, cube, vec3};
use fastnbt::Value as N;
use flate2::read::GzDecoder;
use glam::{Mat4, Vec3};
use serde_json::Value;
use std::{collections::HashMap, io::Read, path::Path};
fn compound(n: &N) -> &HashMap<String, N> {
    let N::Compound(m) = n else {
        panic!("expected schematic compound")
    };
    m
}
fn varint(bytes: &mut impl Iterator<Item = i8>) -> u32 {
    let mut id = 0;
    for shift in (0..35).step_by(7) {
        let byte = bytes.next().expect("truncated schematic block data") as u8;
        assert!(shift != 28 || byte < 8, "invalid palette index");
        id |= ((byte & 127) as u32) << shift;
        if byte < 128 {
            return id;
        }
    }
    panic!("bad varint")
}
fn num(v: &Value, d: f32) -> f32 {
    v.as_f64().map_or(d, |x| x as f32)
}
pub struct Build {
    base: Mat4,
    first: i32,
    blocks: Vec<(f32, Vec3)>,
    mode: String,
    duration: f32,
    lift: f32,
    easing: String,
}
fn read(path: &Path) -> N {
    let file = std::fs::File::open(path).expect("schematic file");
    let mut reader = std::io::BufReader::new(file);
    let gz = std::io::BufRead::fill_buf(&mut reader)
        .unwrap()
        .starts_with(&[31, 139]);
    let input: Box<dyn Read> = if gz {
        Box::new(GzDecoder::new(reader))
    } else {
        Box::new(reader)
    };
    let mut buf = vec![];
    input.take((64 << 20) + 1).read_to_end(&mut buf).unwrap();
    assert!(buf.len() <= 64 << 20, "schematic exceeds 64 MiB");
    fastnbt::from_bytes(&buf).expect("invalid schematic NBT")
}
pub fn load(scene: &mut Value, dir: &Path, out: &mut Vec<f32>) -> Vec<Build> {
    let specs = scene["schematics"].as_array().cloned().unwrap_or_default();
    let mats = scene["materials"].as_array_mut().unwrap();
    specs
        .iter()
        .map(|s| {
            let root = read(&dir.join(s["file"].as_str().expect("schematic file")));
            build(&root, s, mats, out)
        })
        .collect()
}
fn build(root: &N, s: &Value, mats: &mut Vec<Value>, out: &mut Vec<f32>) -> Build {
    let doc = compound(compound(root).get("Schematic").unwrap_or(root));
    let version = doc["Version"].as_i64().unwrap();
    assert!((2..=3).contains(&version), "expected Sponge v2 or v3");
    let [w, h, l] = ["Width", "Height", "Length"].map(|k| doc[k].as_i64().unwrap() as u16 as usize);
    assert!(
        w * h * l > 0 && w * h * l <= 16777216,
        "invalid or oversized schematic"
    );
    let (blocks, key) = if version == 3 {
        (compound(&doc["Blocks"]), "Data")
    } else {
        (doc, "BlockData")
    };
    let palette: HashMap<u32, &str> = compound(&blocks["Palette"])
        .iter()
        .map(|(state, id)| (id.as_i64().unwrap() as u32, state.as_str()))
        .collect();
    let N::ByteArray(data) = &blocks[key] else {
        panic!("expected block bytes")
    };
    let mut bytes = data.iter().copied();
    let mut tiles = HashMap::new();
    let mut cells = vec![];
    for i in 0..w * h * l {
        let id = varint(&mut bytes);
        let tile = *tiles.entry(id).or_insert_with(|| {
            let state = palette[&id];
            let full = state.split('[').next().unwrap();
            let name = full.split(':').last().unwrap();
            if matches!(name, "air" | "cave_air" | "void_air" | "structure_void") {
                return None;
            }
            let entry = [state, full, name]
                .into_iter()
                .find_map(|k| s["palette"].get(k));
            if let Some(v) = entry {
                if v.is_null() {
                    return None;
                }
                if let Some(index) = v.as_u64() {
                    assert!((index as usize) < mats.len());
                    return Some(index as usize);
                }
            }
            let texture = entry.and_then(Value::as_str).unwrap_or(name);
            Some(mats.iter().position(|m| m == texture).unwrap_or_else(|| {
                assert!(
                    mats.len() < 64,
                    "too many materials, remap the schematic palette"
                );
                mats.push(texture.into());
                mats.len() - 1
            }))
        });
        if let Some(tile) = tile {
            assert!(cells.len() < 100000, "over 100000 solid blocks");
            cells.push((
                Vec3::new((i % w) as f32, (i / (w * l)) as f32, (i / w % l) as f32),
                tile,
            ));
        }
    }
    assert!(bytes.next().is_none(), "extra schematic block data");
    let order = s["order"].as_str().unwrap_or("bottom_up");
    match order {
        "bottom_up" | "layers" => (),
        "top_down" => cells.sort_by_key(|(p, _)| -(p.y as i32)),
        "radial" => cells.sort_by_key(|(p, _)| {
            ((p.x * 2. + 1. - w as f32).powi(2) + (p.z * 2. + 1. - l as f32).powi(2)) as u64
        }),
        "random" => {
            let mut seed = s["seed"].as_u64().unwrap_or(17);
            for i in (1..cells.len()).rev() {
                seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
                cells.swap(i, (seed >> 32) as usize % (i + 1));
            }
        }
        _ => panic!("unknown schematic order"),
    }
    let mut origin = if s["position"].is_array() {
        vec3(&s["position"])
    } else {
        Vec3::ZERO
    };
    let yaw = Mat4::from_rotation_y(num(&s["yaw"], 0.).to_radians());
    if s["use_offset"] == true {
        if let Some(N::IntArray(v)) = doc.get("Offset") {
            origin += yaw.transform_vector3(Vec3::new(v[0] as f32, v[1] as f32, v[2] as f32));
        }
    }
    let at = num(&s["at"], 0.);
    let interval = num(&s["interval"], 0.05);
    assert!(interval >= 0.);
    let first = (out.len() / 15) as i32;
    let mut blocks = vec![];
    let mut rank = 0;
    for (i, (p, tile)) in cells.iter().enumerate() {
        if i > 0 && (order != "layers" || cells[i - 1].0.y != p.y) {
            rank += 1;
        }
        cube(out, *p, Vec3::ONE, *tile, 0);
        blocks.push((at + rank as f32 * interval, *p));
    }
    let mode = s["mode"].as_str().unwrap_or("drop");
    assert!(matches!(mode, "drop" | "grow" | "instant"));
    Build {
        base: Mat4::from_translation(origin) * yaw,
        first,
        blocks,
        mode: mode.into(),
        duration: if mode == "instant" {
            0.
        } else {
            num(&s["duration"], 0.35).max(0.)
        },
        lift: num(&s["lift"], 3.),
        easing: s["easing"].as_str().unwrap_or("smoothstep").into(),
    }
}
impl Build {
    pub fn draw(&self, t: f32, mut emit: impl FnMut(i32, i32, Mat4)) {
        let landed = self
            .blocks
            .partition_point(|(at, _)| at + self.duration <= t);
        if landed > 0 {
            emit(self.first, landed as i32 * 36, self.base);
        }
        for (i, &(at, p)) in self.blocks.iter().enumerate().skip(landed) {
            if t < at {
                break;
            }
            let f = ease(&self.easing, (t - at) / self.duration);
            let pivot = p + Vec3::splat(0.5);
            let m = if self.mode == "grow" {
                Mat4::from_translation(pivot)
                    * Mat4::from_scale(Vec3::splat(f))
                    * Mat4::from_translation(-pivot)
            } else {
                Mat4::from_translation(Vec3::Y * self.lift * (1. - f))
            };
            emit(self.first + i as i32 * 36, 36, self.base * m);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn multibyte() {
        let mut bytes = [-84, 2, 3].into_iter();
        assert_eq!(varint(&mut bytes), 300);
        assert_eq!(varint(&mut bytes), 3);
    }
    #[test]
    fn equivalent_versions_and_placement() {
        let mut results = vec![];
        for file in ["cabin2.schem", "cabin3.schem"] {
            let mut scene: Value =
                serde_json::from_str(include_str!("../construction.json")).unwrap();
            scene["schematics"][0]["file"] = json!(file);
            let mut out = vec![];
            let b = load(&mut scene, Path::new(env!("CARGO_MANIFEST_DIR")), &mut out);
            let build = &b[0];
            assert!(build.blocks.len() > 100);
            build.draw(0., |_, _, _| panic!("premature placement"));
            let mut y = None;
            build.draw(0.65, |_, n, m| {
                assert_eq!(n, 36);
                y = Some(m.w_axis.y);
            });
            assert_eq!(y, Some(3.25));
            let mut calls = 0;
            build.draw(10., |_, n, m| {
                calls += 1;
                assert_eq!(n, build.blocks.len() as i32 * 36);
                assert_eq!(m.w_axis.y, 0.);
            });
            assert_eq!(calls, 1);
            results.push(out);
        }
        assert_eq!(results[0], results[1]);
    }
    #[test]
    fn layered_growth() {
        let doc = read(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("cabin3.schem")
                .as_path(),
        );
        let b = build(
            &doc,
            &json!({"order":"layers","interval":1,"mode":"grow","duration":1,"easing":"linear"}),
            &mut vec![],
            &mut vec![],
        );
        let mut count = 0;
        b.draw(0.5, |_, _, m| {
            count += 1;
            assert_eq!(m.x_axis.x, 0.5);
        });
        assert_eq!(count, 36);
    }
}
