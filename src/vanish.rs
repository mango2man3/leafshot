// Render-only visibility tracks. IDs match the rig's local matrix indices.
use crate::{block_logic::ease, Value};
use glow::*;
const HUMAN: [&str; 6] = [
    "torso",
    "head",
    "right_arm",
    "left_arm",
    "right_leg",
    "left_leg",
];
const MOB: [&str; 10] = [
    "body",
    "neck",
    "head",
    "front_right",
    "front_left",
    "back_right",
    "back_left",
    "tail",
    "right_ear",
    "left_ear",
];
pub fn joint(a: &Value, id: usize) -> &'static str {
    if a["rig"] == "quadruped" {
        MOB[id]
    } else {
        HUMAN[id]
    }
}
fn sample(v: &Value, t: f32) -> [f32; 4] {
    let mut fx = [0.; 4];
    for e in v.as_array().into_iter().flatten() {
        let at = e["at"].as_f64().unwrap_or(0.) as f32;
        if t < at {
            continue;
        }
        let duration = e["duration"].as_f64().unwrap_or(1.) as f32;
        let u = if duration <= 0. {
            1.
        } else {
            ((t - at) / duration).clamp(0., 1.)
        };
        let k = ease(e["easing"].as_str().unwrap_or("smoothstep"), u).clamp(0., 1.);
        let amount = if e["restore"] == true { 1. - k } else { k };
        let mode = match e["mode"].as_str().unwrap_or("erase") {
            "erase" => 1.,
            "dissolve" => 2.,
            "shrink" => 3.,
            "fade" => 4.,
            "disintegrate" => 5.,
            x => panic!("unknown vanish mode {x}"),
        };
        let axis = match e["axis"].as_str().unwrap_or("y") {
            "x" => 1.,
            "y" => 2.,
            "z" => 3.,
            "-x" => -1.,
            "-y" => -2.,
            "-z" => -3.,
            x => panic!("unknown axis {x}"),
        };
        fx = [
            amount,
            mode,
            axis,
            e["cells"].as_f64().unwrap_or(16.).clamp(2., 128.) as f32,
        ];
    }
    fx
}
pub fn rig_scale(a: &Value, t: f32) -> f32 {
    let f = sample(&a["vanish"], t);
    if f[1] == 3. {
        1. - f[0]
    } else {
        1.
    }
}
pub fn visibility(a: &Value, t: f32) -> f32 {
    1. - sample(&a["vanish"], t)[0]
}
pub struct Pass<'a> {
    pub effects: &'a crate::effects::Effects,
    pub gl: &'a Context,
    pub program: NativeProgram,
    pub vertices: &'a [f32],
    pub time: f32,
}
impl Pass<'_> {
    pub unsafe fn draw(&self, start: i32, count: i32, obj: &Value, rig: bool) {
        let active = self.effects.bind(self.gl, self.program, obj, self.time);
        let styles = ["glint", "emission", "cracks"]
            .map(|key| crate::effects::sample(&obj[key], self.time).clamp(0., 1.));
        let loc = self.gl.get_uniform_location(self.program, "surfaceStyle");
        self.gl
            .uniform_4_f32(loc.as_ref(), styles[0], styles[1], styles[2], self.time);
        if obj["armor"].is_object() {
            self.gl.uniform_1_f32(
                self.gl
                    .get_uniform_location(self.program, "armorGlint")
                    .as_ref(),
                crate::effects::sample(&obj["armor"]["glint"], self.time).clamp(0., 1.),
            );
        }
        let mask = self.gl.get_uniform_location(self.program, "emissionMask");
        if let Some(tile) = obj["emission_mask"].as_u64() {
            assert!(tile < 64);
            self.gl.uniform_1_i32(mask.as_ref(), tile as i32 + 1);
        }
        self.draw_inner(start, count, obj, rig);
        if obj["emission_mask"].is_u64() {
            self.gl.uniform_1_i32(mask.as_ref(), 0);
        }
        self.gl.uniform_4_f32(loc.as_ref(), 0., 0., 0., 0.);
        if active {
            self.gl.uniform_1_i32(
                self.gl
                    .get_uniform_location(self.program, "effectID")
                    .as_ref(),
                0,
            );
        }
    }
    unsafe fn draw_inner(&self, start: i32, count: i32, obj: &Value, rig: bool) {
        let g = self.gl;
        if obj["vanish"].is_null() && obj["limbs"].is_null() {
            g.draw_arrays(TRIANGLES, start, count);
            return;
        }
        let mut params = [0.; 40];
        let mut lo = [f32::MAX; 30];
        let mut hi = [f32::MIN; 30];
        let mut all = sample(&obj["vanish"], self.time);
        if rig && all[1] == 3. {
            all = [0.; 4]
        }
        let mut shards = false;
        let mut fade = false;
        for i in 0..10 {
            let mut f = all;
            if rig && i < if obj["rig"] == "quadruped" { 10 } else { 6 } {
                let part = sample(&obj["limbs"][joint(obj, i)], self.time);
                if part[0] > f[0] {
                    f = part
                }
            }
            params[4 * i..4 * i + 4].copy_from_slice(&f);
            if f[0] > 0. && f[0] < 1. {
                shards |= f[1] == 5.;
                fade |= f[1] == 4.;
            }
        }
        for v in self.vertices[start as usize * 15..(start + count) as usize * 15].chunks_exact(15)
        {
            let id = v[14].to_bits() as usize;
            for (j, n) in [v[0], -v[1], v[2]].into_iter().enumerate() {
                let k = 3 * id + j;
                lo[k] = lo[k].min(n);
                hi[k] = hi[k].max(n)
            }
        }
        let loc = |s| g.get_uniform_location(self.program, s);
        let fx = loc("vanish[0]");
        g.uniform_4_f32_slice(fx.as_ref(), &params);
        g.uniform_3_f32_slice(loc("boxLo[0]").as_ref(), &lo);
        g.uniform_3_f32_slice(loc("boxHi[0]").as_ref(), &hi);
        if fade {
            g.enable(BLEND);
            g.blend_func(SRC_ALPHA, ONE_MINUS_SRC_ALPHA)
        }
        g.draw_arrays(TRIANGLES, start, count);
        if fade {
            g.disable(BLEND)
        }
        if shards {
            let u = loc("pieces");
            g.uniform_1_i32(u.as_ref(), 1);
            g.draw_arrays_instanced(TRIANGLES, start, count, 192);
            g.uniform_1_i32(u.as_ref(), 0);
        }
        g.uniform_4_f32_slice(fx.as_ref(), &[0.; 40]);
    }
}
#[test]
fn timeline() {
    let v = serde_json::json!([{"at":1,"duration":2,"mode":"erase"},{"at":4,"duration":1,"restore":true}]);
    for (t, x) in [
        (0., 0.),
        (1., 0.),
        (2., 0.5),
        (3., 1.),
        (4., 1.),
        (4.5, 0.5),
        (5., 0.),
    ] {
        assert_eq!(sample(&v, t)[0], x)
    }
}
