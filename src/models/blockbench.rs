use super::*;
use base64::Engine;
use std::collections::HashMap;
fn xyz(v: &Value) -> Vec3 {
    if v.is_array() {
        vec3(v)
    } else {
        Vec3::ZERO
    }
}
fn node(v: &Value, parent: Option<usize>) -> Node {
    Node {
        parent,
        name: v["name"].as_str().unwrap_or("").into(),
        pivot: xyz(&v["origin"]) / 16.,
        rot: rotation(xyz(&v["rotation"])),
        ..Node::new()
    }
}
fn tree(
    model: &mut Model,
    doc: &Value,
    list: &Value,
    parent: Option<usize>,
    ids: &mut HashMap<String, usize>,
    parents: &mut HashMap<String, Option<usize>>,
) {
    for child in list.as_array().into_iter().flatten() {
        if let Some(id) = child.as_str() {
            parents.insert(id.into(), parent);
            continue;
        }
        let id = child["uuid"].as_str().unwrap();
        let def = doc["groups"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|g| g["uuid"] == id)
            .unwrap_or(child);
        let idx = model.nodes.len();
        ids.insert(id.into(), idx);
        model.nodes.push(node(def, parent));
        tree(model, doc, &child["children"], Some(idx), ids, parents);
    }
}
impl Model {
    pub(super) fn bb(
        &mut self,
        path: &Path,
        s: &Value,
        a: &mut Atlas,
        out: &mut Vec<f32>,
        tex: Option<usize>,
    ) {
        let doc: Value =
            serde_json::from_slice(&std::fs::read(path).unwrap()).expect("Blockbench JSON");
        let mut slots = vec![];
        for txt in doc["textures"].as_array().into_iter().flatten() {
            slots.push(tex.unwrap_or_else(|| {
                let source = txt["source"].as_str().unwrap_or("");
                let img = if let Some((_, data)) = source.split_once(";base64,") {
                    image::load_from_memory(
                        &base64::engine::general_purpose::STANDARD
                            .decode(data)
                            .unwrap(),
                    )
                    .unwrap()
                } else {
                    let p = txt["relative_path"]
                        .as_str()
                        .filter(|s| !s.is_empty())
                        .or_else(|| txt["name"].as_str())
                        .unwrap_or(source);
                    image::open(path.parent().unwrap().join(p)).expect("Blockbench texture")
                };
                a.add(img)
            }));
        }
        let mut ids = HashMap::new();
        let mut parents = HashMap::new();
        tree(self, &doc, &doc["outliner"], None, &mut ids, &mut parents);
        let w = num(&doc["resolution"]["width"], 16.);
        let h = num(&doc["resolution"]["height"], 16.);
        for el in doc["elements"].as_array().unwrap() {
            if el["visibility"] == false || el["export"] == false {
                continue;
            }
            if !el["from"].is_array() || !el["to"].is_array() {
                eprintln!("skipping non-cube Blockbench element");
                continue;
            }
            let id = el["uuid"].as_str().unwrap();
            let idx = self.nodes.len();
            ids.insert(id.into(), idx);
            self.nodes
                .push(node(el, parents.get(id).copied().flatten()));
            let pad = Vec3::splat(num(&el["inflate"], 0.));
            let min = (xyz(&el["from"]) - pad) / 16.;
            let max = (xyz(&el["to"]) + pad) / 16.;
            let mut cube = vec![];
            crate::cube(&mut cube, min, max - min, 0, 0);
            for (i, name) in ["south", "north", "east", "west", "up", "down"]
                .iter()
                .enumerate()
            {
                let face = &el["faces"][*name];
                if face.is_null()
                    || face["texture"] == Value::Null && !slots.is_empty() && tex.is_none()
                {
                    continue;
                }
                let tile = tex
                    .or_else(|| {
                        slots
                            .get(face["texture"].as_u64().unwrap_or(0) as usize)
                            .copied()
                    })
                    .unwrap_or(a.first);
                let uv = &face["uv"];
                let (u, v, r, b) = (
                    num(&uv[0], 0.) / w,
                    num(&uv[1], 0.) / h,
                    num(&uv[2], w) / w,
                    num(&uv[3], h) / h,
                );
                let turn = face["rotation"].as_u64().unwrap_or(0) as usize / 90 % 4;
                for (j, k) in [0, 1, 2, 0, 2, 3].into_iter().enumerate() {
                    let start = (i * 6 + j) * 15;
                    let p = &cube[start..];
                    self.emit(
                        out,
                        Vec3::new(p[0], -p[1], p[2]),
                        idx,
                        tile,
                        [[u, v], [r, v], [r, b], [u, b]][(k + 4 - turn) % 4],
                        [1.; 4],
                    );
                }
            }
        }
        if s["clip"] == false {
            return;
        }
        let anim = doc["animations"].as_array().and_then(|list| {
            if let Some(name) = s["clip"].as_str() {
                list.iter().find(|v| v["name"] == name)
            } else {
                list.get(s["clip"].as_u64().unwrap_or(0) as usize)
            }
        });
        if !s["clip"].is_null() {
            assert!(anim.is_some(), "unknown Blockbench clip")
        }
        if let Some(anim) = anim {
            self.duration = num(&anim["length"], 0.);
            for (id, animator) in anim["animators"].as_object().into_iter().flatten() {
                let Some(&joint) = ids.get(id) else { continue };
                for (name, kind) in [("position", 't'), ("rotation", 'e'), ("scale", 's')] {
                    let mut keys = vec![];
                    for key in animator["keyframes"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter(|k| k["channel"] == name)
                    {
                        let data = &key["data_points"][0];
                        let val = |axis: &str| {
                            let v = &data[axis];
                            v.as_str()
                                .map(|x| x.parse::<f32>().expect("numeric keyframes required"))
                                .unwrap_or_else(|| num(v, if kind == 's' { 1. } else { 0. }))
                        };
                        let mut v = Vec3::new(val("x"), val("y"), val("z"));
                        if kind == 't' {
                            v /= 16.;
                        }
                        let time = num(&key["time"], 0.);
                        self.duration = self.duration.max(time);
                        keys.push((time, v.extend(0.)));
                    }
                    if !keys.is_empty() {
                        keys.sort_by(|a, b| a.0.total_cmp(&b.0));
                        self.channels.push(Channel {
                            node: joint,
                            kind,
                            keys,
                            step: false,
                        });
                    }
                }
            }
        }
    }
}
