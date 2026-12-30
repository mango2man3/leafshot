use serde_json::Value;
use std::{fs::File, io::Read};
pub struct Sprite {
    pixels: Vec<u8>,
    side: usize,
    seq: Vec<(usize, u64)>,
    blend: bool,
}
fn read(zip: &mut zip::ZipArchive<File>, path: &str) -> Option<Vec<u8>> {
    let mut entry = zip.by_name(path).ok()?;
    assert!(entry.size() <= 64 << 20);
    let mut out = vec![];
    (&mut entry)
        .take((64 << 20) + 1)
        .read_to_end(&mut out)
        .unwrap();
    assert!(out.len() <= 64 << 20);
    Some(out)
}
pub fn load(path: &str, names: &[Value]) -> Vec<Sprite> {
    let mut z = zip::ZipArchive::new(File::open(path).unwrap()).unwrap();
    names
        .iter()
        .map(|v| {
            let name = v.as_str().unwrap();
            let suffix = format!("/{name}.png");
            let key = z
                .file_names()
                .find(|s| {
                    s.ends_with(&suffix)
                        && (s.contains("textures/block/") || s.contains("textures/blocks/"))
                })
                .unwrap_or_else(|| panic!("missing {name}"))
                .to_owned();
            let bytes = read(&mut z, &key).unwrap();
            let meta: Value = read(&mut z, &format!("{key}.mcmeta"))
                .map(|b| serde_json::from_slice(&b).unwrap())
                .unwrap_or_default();
            let mut dec = png::Decoder::new(&bytes[..]);
            dec.set_transformations(png::Transformations::normalize_to_color8());
            let mut r = dec.read_info().unwrap();
            assert!(r.output_buffer_size() <= 64 << 20);
            let mut raw = vec![0; r.output_buffer_size()];
            let info = r.next_frame(&mut raw).unwrap();
            let side = info.width as usize;
            assert!(
                side <= 2048 && info.height as usize % side == 0,
                "expected square or vertical strip"
            );
            let mut pixels = Vec::new();
            for p in raw[..info.buffer_size()].chunks(info.color_type.samples()) {
                pixels.extend_from_slice(&match *p {
                    [x] => [x, x, x, 255],
                    [x, a] => [x, x, x, a],
                    [r, g, b] => [r, g, b, 255],
                    [r, g, b, a] => [r, g, b, a],
                    _ => unreachable!(),
                })
            }
            // Adapted from Leafish src/render/mod.rs load_animation, with Java's per-frame time field.
            let a = &meta["animation"];
            let time = a["frametime"].as_u64().unwrap_or(1);
            let count = if a.is_object() {
                info.height as usize / side
            } else {
                1
            };
            let seq: Vec<_> = match a["frames"].as_array() {
                Some(frames) if !frames.is_empty() => frames
                    .iter()
                    .map(|f| {
                        (
                            f.as_u64().or_else(|| f["index"].as_u64()).unwrap() as usize,
                            f["time"].as_u64().unwrap_or(time),
                        )
                    })
                    .collect(),
                _ => (0..count).map(|i| (i, time)).collect(),
            };
            assert!(seq.iter().all(|&(i, d)| i < count && d > 0 && d <= 1000000));
            Sprite {
                pixels,
                side,
                seq,
                blend: a["interpolate"].as_bool().unwrap_or(false),
            }
        })
        .collect()
}
impl Sprite {
    pub fn sample(&self, tick: f64) -> Vec<u8> {
        let mut t = tick % self.seq.iter().map(|x| x.1).sum::<u64>() as f64;
        let mut i = 0;
        while t >= self.seq[i].1 as f64 {
            t -= self.seq[i].1 as f64;
            i += 1
        }
        let (a, d) = self.seq[i];
        let b = self.seq[(i + 1) % self.seq.len()].0;
        let f = if self.blend { t / d as f64 } else { 0. };
        let mut buf = Vec::with_capacity(256 * 256 * 4);
        for y in 0..256 {
            for x in 0..256 {
                let offset = |frame: usize| {
                    ((frame * self.side + y * self.side / 256) * self.side + x * self.side / 256)
                        * 4
                };
                let (u, v) = (offset(a), offset(b));
                for c in 0..4 {
                    buf.push(
                        (self.pixels[u + c] as f64 * (1. - f) + self.pixels[v + c] as f64 * f)
                            .round() as u8,
                    )
                }
            }
        }
        buf
    }
    pub fn animated(&self) -> bool {
        self.seq.len() > 1
    }
}
#[test]
fn timing() {
    let s = Sprite {
        pixels: vec![0, 0, 0, 255, 200, 0, 0, 255],
        side: 1,
        seq: vec![(1, 1), (0, 3)],
        blend: true,
    };
    for (t, v) in [(0., 200), (0.5, 100), (1., 0), (2.5, 100), (4., 200)] {
        assert_eq!(s.sample(t)[0], v)
    }
}
