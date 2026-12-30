// Scene-local, trusted GLSL fragment snippets. One program, per-draw selection.
use glow::*;
use serde_json::Value;
use std::{collections::BTreeMap, path::Path};
pub struct Effects {
    files: BTreeMap<String, i32>,
    names: Vec<String>,
    pub source: String,
}
pub fn sample(v: &Value, t: f32) -> f32 {
    if let Some(n) = v.as_f64() {
        return n as f32;
    }
    let Some(keys) = v.as_array() else { return 0. };
    let mut previous = None;
    for k in keys {
        let x = k[0].as_f64().expect("uniform time") as f32;
        let y = k[1].as_f64().expect("uniform value") as f32;
        if t < x {
            return match previous {
                Some((a, b)) => b + (y - b) * (t - a) / (x - a),
                None => y,
            };
        }
        previous = Some((x, y));
    }
    previous.map_or(0., |(_, b)| b)
}
fn selected(v: &Value, t: f32) -> Option<&str> {
    if let Some(keys) = v.as_array() {
        keys.iter()
            .rev()
            .find(|k| k[0].as_f64().expect("shader time") as f32 <= t)?
            .get(1)?
            .as_str()
    } else {
        v.as_str()
    }
}
impl Effects {
    pub fn load(scene: &Value, scene_path: &str) -> Self {
        let root = Path::new(scene_path)
            .canonicalize()
            .unwrap()
            .parent()
            .unwrap()
            .to_owned();
        let mut files = BTreeMap::new();
        let mut names = Vec::new();
        for list in ["groups", "actors", "blocks", "models", "props", "images"]
            .iter()
            .map(|k| &scene[*k])
            .chain([&scene["physics"]["blocks"]])
        {
            for obj in list.as_array().into_iter().flatten() {
                let v = &obj["shader"];
                if v.is_null() {
                    continue;
                }
                let paths = if let Some(keys) = v.as_array() {
                    keys.iter()
                        .filter_map(|k| k[1].as_str())
                        .collect::<Vec<_>>()
                } else {
                    vec![v.as_str().expect("shader file")]
                };
                for name in paths {
                    let next = files.len() as i32 + 1;
                    files.entry(name.to_string()).or_insert(next);
                }
                for name in obj["uniforms"]
                    .as_object()
                    .into_iter()
                    .flat_map(|m| m.keys())
                {
                    assert!(
                        !name.is_empty()
                            && !name.starts_with("gl_")
                            && name
                                .bytes()
                                .enumerate()
                                .all(|(i, c)| c.is_ascii_alphabetic()
                                    || c == b'_'
                                    || i > 0 && c.is_ascii_digit()),
                        "bad uniform name {name}"
                    );
                    if !names.contains(name) {
                        names.push(name.clone());
                    }
                }
            }
        }
        let mut source = String::from(
            "uniform int effectID, effectPart;\nuniform float effectTime;\nin vec3 meshPoint;\n",
        );
        for name in &names {
            source.push_str(&format!("uniform float {name};\n"));
        }
        source.push_str("vec4 applyEffect(vec4 color, vec3 world, vec3 local, vec2 uv, float time, int part){\nif(effectPart>=0 && part!=effectPart)return color;\n");
        for (name, id) in &files {
            let path = root
                .join(name)
                .canonicalize()
                .unwrap_or_else(|_| panic!("shader missing: {name}"));
            assert!(
                path.starts_with(&root)
                    && path.extension().and_then(|x| x.to_str()) == Some("glsl"),
                "use a scene-local .glsl file"
            );
            let body = std::fs::read_to_string(path).unwrap();
            eprintln!("GLSL source {id} = {name}");
            source.push_str(&format!(
                "if(effectID=={id}){{\n#line 1 {id}\n{body}\n#line 1 0\n}}\n"
            ));
        }
        source.push_str("return color;\n}\n");
        Self {
            files,
            names,
            source,
        }
    }
    pub fn inject(&self, kind: u32, src: String) -> String {
        if self.files.is_empty() {
            return src;
        }
        if kind == VERTEX_SHADER {
            return format!(
                "out vec3 meshPoint;\n{}",
                src.replace(" worldPos=", " meshPoint=pos; worldPos=")
            );
        }
        format!("{}\n{}\nvoid main(){{baseShade(); if(effectID>0){{fragColor=applyEffect(fragColor,worldPos,meshPoint,vTextureOffset/256.,effectTime,int(vID));if(fragColor.a<=0.05)discard;}}}}",self.source,src.replace("void main() {","void baseShade() {")).replace("void main(){baseShade","void main() {baseShade")
    }
    pub unsafe fn bind(&self, g: &Context, p: NativeProgram, obj: &Value, t: f32) -> bool {
        let Some(name) = selected(&obj["shader"], t) else {
            return false;
        };
        let u = |key: &str| g.get_uniform_location(p, key);
        let part = match &obj["shader_part"] {
            Value::String(s) => (0..if obj["rig"] == "quadruped" { 10 } else { 6 })
                .find(|i| crate::vanish::joint(obj, *i) == s)
                .expect("unknown shader_part") as i32,
            Value::Null => -1,
            n => n.as_u64().expect("shader_part index") as i32,
        };
        g.uniform_1_i32(u("effectID").as_ref(), self.files[name]);
        g.uniform_1_i32(u("effectPart").as_ref(), part);
        g.uniform_1_f32(u("effectTime").as_ref(), t);
        for n in &self.names {
            g.uniform_1_f32(u(n).as_ref(), sample(&obj["uniforms"][n], t));
        }
        true
    }
}
#[test]
fn tracks() {
    let k = serde_json::json!([[1, 0], [3, 1]]);
    assert_eq!(sample(&k, 2.), 0.5);
    assert_eq!(sample(&k, 0.), 0.);
    assert_eq!(sample(&k, 4.), 1.);
    let v = serde_json::json!([[1, "a"], [2, "b"], [3, null]]);
    assert_eq!(selected(&v, 0.), None);
    assert_eq!(selected(&v, 2.), Some("b"));
    assert_eq!(selected(&v, 3.), None);
}
