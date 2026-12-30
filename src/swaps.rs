// Resolve files before encoding. Each track stores only changes for one atlas slot.
use crate::{pack, rig};
use serde_json::Value;
use std::{
    collections::{BTreeMap, HashMap},
    path::{Path, PathBuf},
    rc::Rc,
};

pub struct Track<T>(BTreeMap<usize, Rc<T>>);
impl<T> Track<T> {
    fn new(value: Rc<T>) -> Self {
        Self(BTreeMap::from([(0, value)]))
    }
    pub fn at(&self, frame: usize) -> &T {
        self.0.range(..=frame).next_back().unwrap().1.as_ref()
    }
    pub fn changed(&self, frame: usize) -> bool {
        self.0.contains_key(&frame)
    }
}
pub struct Timeline {
    pub materials: Vec<Track<pack::Sprite>>,
    pub skins: Vec<Track<Vec<u8>>>,
}
fn frame_at(seconds: f64, fps: u64) -> usize {
    assert!(seconds.is_finite() && seconds >= 0.);
    let n = (seconds * fps as f64).round() as usize;
    if (n as f64) / (fps as f64) < seconds {
        n + 1
    } else {
        n
    }
}
fn entries(v: &Value) -> impl Iterator<Item = (usize, &str)> {
    if !v.is_null() {
        assert!(v.is_object(), "expected slot to filename mapping")
    }
    v.as_object().into_iter().flatten().map(|(k, v)| {
        (
            k.parse().expect("slot index"),
            v.as_str().expect("asset name"),
        )
    })
}
impl Timeline {
    pub fn load(scene: &Value, base: &str, dir: &Path, actors: &[Value], fps: u64) -> Self {
        let mats = scene["materials"].as_array().unwrap();
        let mut cache = HashMap::new();
        let mut texture = |path: &Path, name: &str| {
            cache
                .entry((path.to_owned(), name.to_owned()))
                .or_insert_with(|| {
                    Rc::new(
                        pack::load(path.to_str().unwrap(), &[Value::from(name)])
                            .pop()
                            .unwrap(),
                    )
                })
                .clone()
        };
        let mut images = HashMap::new();
        let mut skin = |name: &str| {
            images
                .entry(dir.join(name))
                .or_insert_with_key(|p| Rc::new(rig::skin(p)))
                .clone()
        };
        let mut active = PathBuf::from(base);
        let mut materials: Vec<_> = mats
            .iter()
            .map(|m| Track::new(texture(&active, m.as_str().unwrap())))
            .collect();
        let mut skins: Vec<_> = actors
            .iter()
            .map(|a| Track::new(skin(a["skin"].as_str().unwrap())))
            .collect();
        let mut events = match scene.get("swaps") {
            None => vec![],
            Some(v) => v
                .as_array()
                .expect("swaps array")
                .iter()
                .collect::<Vec<_>>(),
        };
        let time = |e: &Value| e["at"].as_f64().expect("swap time in seconds");
        events.sort_by(|a, b| time(a).total_cmp(&time(b)));
        for event in events {
            let frame = frame_at(time(event), fps);
            if let Some(pack) = event.get("pack") {
                let path = pack.as_str().expect("pack ZIP path");
                active = if path == "@base" {
                    PathBuf::from(base)
                } else {
                    dir.join(path)
                };
                for (i, name) in mats.iter().enumerate() {
                    materials[i]
                        .0
                        .insert(frame, texture(&active, name.as_str().unwrap()));
                }
            }
            for (i, name) in entries(&event["textures"]) {
                materials[i].0.insert(frame, texture(&active, name));
            }
            for (i, name) in entries(&event["skins"]) {
                skins[i].0.insert(frame, skin(name));
            }
        }
        Self { materials, skins }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn boundaries() {
        assert_eq!(frame_at(0.07, 100), 7);
        assert_eq!(frame_at(1.001, 30), 31);
        let mut t = Track::new(Rc::new(1));
        t.0.insert(30, Rc::new(2));
        assert_eq!(*t.at(29), 1);
        assert_eq!(*t.at(30), 2);
        assert_eq!(*t.at(31), 2);
    }
    #[test]
    fn combined() {
        let scene = serde_json::json!({"materials":["stone","planks_oak"],"swaps":[{"at":2,"pack":"@base"},{"at":1,"textures":{"1":"prism"},"skins":{"0":"mint.png"}}]});
        let tl = Timeline::load(
            &scene,
            "demo.zip",
            Path::new("."),
            &[serde_json::json!({"skin":"robot.png"})],
            30,
        );
        assert!(!tl.materials[0].changed(30));
        assert!(tl.materials[1].at(30).animated());
        assert!(!tl.materials[1].at(60).animated());
        assert_ne!(tl.skins[0].at(29), tl.skins[0].at(30));
        assert_eq!(tl.skins[0].at(30), tl.skins[0].at(60));
    }
}
