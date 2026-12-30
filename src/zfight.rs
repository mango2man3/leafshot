// Dual depth tests. LESS keeps the first fragment at the minimum depth,
// LEQUAL the last. IDs are absolute triangle indices in the shared VBO + 1.
use glow::*;
use serde_json::{json, Value};
use std::collections::BTreeMap;

pub fn shader(kind: u32, source: String) -> String {
    if kind == VERTEX_SHADER {
        format!(
            "flat out int tri;\n{}",
            source.replace("void main() {", "void main() {tri=1+gl_VertexID/3;")
        )
    } else {
        format!(
            "flat in int tri; uniform int audit; uniform int pieces;\n{}\n{}",
            source.replace("void main() {", "void shade() {"),
            r#"
 void main(){
   shade();
   if(audit!=0){
     if(pieces!=0 || fragColor.a<0.05) discard;
     fragColor=vec4(vec3(tri&255,(tri>>8)&255,(tri>>16)&255)/255.,1.);
   }
 }"#
        )
    }
}
fn id(p: &[u8]) -> usize {
    p[0] as usize | ((p[1] as usize) << 8) | ((p[2] as usize) << 16)
}
#[derive(Default)]
struct Hit {
    count: usize,
    first: usize,
    last: usize,
    peak: usize,
    frame: usize,
    pixel: [usize; 2],
    tri: [usize; 2],
}
pub struct Scan {
    w: i32,
    h: i32,
    first: Vec<u8>,
    last: Vec<u8>,
    labels: BTreeMap<usize, String>,
    hits: BTreeMap<(usize, usize), Hit>,
    minimum: usize,
    overlay: bool,
    frames: usize,
}
impl Scan {
    pub fn new(w: i32, h: i32, cfg: &Value) -> Self {
        let size = (w * h * 4) as usize;
        Self {
            w,
            h,
            first: vec![0; size],
            last: vec![0; size],
            labels: BTreeMap::new(),
            hits: BTreeMap::new(),
            minimum: cfg["min_pixels"].as_u64().unwrap_or(4).max(1) as usize,
            overlay: cfg["overlay"] != false,
            frames: 0,
        }
    }
    pub fn label(&mut self, vertex: usize, name: String) {
        self.labels.insert(vertex / 3 + 1, name);
    }
    pub unsafe fn capture(&mut self, gl: &Context, pass: i32) {
        let buf = if pass == 1 {
            &mut self.first
        } else {
            &mut self.last
        };
        gl.read_pixels(
            0,
            0,
            self.w,
            self.h,
            RGBA,
            UNSIGNED_BYTE,
            PixelPackData::Slice(buf),
        );
    }
    fn key(&self, k: usize) -> usize {
        *self.labels.range(..=k).next_back().unwrap().0
    }
    pub fn finish(&mut self, pixels: &mut [u8], frame: usize) {
        let mut pairs = BTreeMap::new();
        for (i, (a, b)) in self
            .first
            .chunks_exact(4)
            .zip(self.last.chunks_exact(4))
            .enumerate()
        {
            if a == b {
                continue;
            }
            let (a, b) = (id(a), id(b));
            if a == 0 || b == 0 || a == b {
                continue;
            }
            let (x, y) = if a < b { (a, b) } else { (b, a) };
            let key = (self.key(x), self.key(y));
            let entry = pairs
                .entry(key)
                .or_insert_with(|| (Vec::new(), [x - 1, y - 1]));
            entry.0.push(i);
        }
        let mut flagged = false;
        for (key, (indices, tri)) in pairs {
            if indices.len() < self.minimum {
                continue;
            }
            flagged = true;
            let hit = self.hits.entry(key).or_insert(Hit {
                first: frame,
                ..Hit::default()
            });
            hit.last = frame;
            hit.count += 1;
            if indices.len() > hit.peak {
                hit.peak = indices.len();
                hit.frame = frame;
                hit.tri = tri;
                let i = indices[0];
                hit.pixel = [
                    i % self.w as usize,
                    self.h as usize - 1 - i / self.w as usize,
                ];
            }
            if self.overlay {
                for i in indices {
                    pixels[i * 4..i * 4 + 3].copy_from_slice(&[255, 0, 158]);
                }
            }
        }
        self.frames += flagged as usize;
    }
    pub fn report(&self, path: &str, fps: u64, n: usize) {
        let mut hits:Vec<_>=self.hits.iter().map(|(&(a,b),v)|json!({
 "objects":[self.labels[&a],self.labels[&b]], "first_frame":v.first,"last_frame":v.last,
 "first_seconds":v.first as f64/fps as f64,"affected_frames":v.count,"peak_pixels":v.peak,
 "peak_frame":v.frame,"sample_pixel_xy":v.pixel,"sample_triangles":v.tri
 })).collect();
        hits.sort_by_key(|v| std::cmp::Reverse(v["peak_pixels"].as_u64().unwrap()));
        eprintln!(
            "z-fighting: {} pairs in {}/{} frames. {}",
            hits.len(),
            self.frames,
            n,
            path
        );
        let report = json!({"fps":fps,"frames":n,"flagged_frames":self.frames,"min_pixels":self.minimum,"resolution":[self.w,self.h],"pairs":hits});
        use std::io::Write;
        std::fs::File::create_new(path)
            .expect("fresh report path")
            .write_all(&serde_json::to_vec_pretty(&report).unwrap())
            .unwrap();
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ids_threshold_and_orientation() {
        let mut z = Scan::new(2, 2, &json!({"min_pixels":2}));
        z.label(0, "a".into());
        z.label(3 * 256, "b".into());
        z.first[0] = 1;
        z.last[1] = 1;
        z.last[0] = 1;
        let mut p = [0; 16];
        z.finish(&mut p, 1);
        assert!(z.hits.is_empty());
        z.first[4] = 1;
        z.last[5] = 1;
        z.last[4] = 1;
        z.finish(&mut p, 2);
        assert_eq!(z.hits[&(1, 257)].pixel, [0, 1]);
        assert_eq!(p[0], 255);
        z.last = z.first.clone();
        z.finish(&mut p, 3);
        assert_eq!(z.frames, 1);
    }
}
