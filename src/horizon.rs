//! Independent presentation of Horizon-style living entity deaths.
//! Snapshot the rendered rig on first contact. AI and physics keep their own clocks.
use crate::track;
use serde_json::{json, Value};
use std::borrow::Cow;

#[derive(Default)]
pub struct Deaths(Vec<Option<(f32, Value)>>);
fn number(value: &Value, default: f32) -> f32 {
    value.as_f64().map_or(default, |n| n as f32)
}
fn visible(actor: &Value, time: f32) -> bool {
    time >= number(&actor["appear"], 0.) && time <= number(&actor["hide"], f32::INFINITY)
}
fn touches(actor: &Value, other: &Value, time: f32) -> bool {
    let delta = track(&actor["position"], time) - track(&other["position"], time);
    let distance = number(&actor["death"]["distance"], 0.85).max(0.);
    let height = number(&actor["death"]["vertical_range"], 1.).max(0.);
    delta.y.abs() <= height && delta.x.hypot(delta.z) <= distance
}
impl Deaths {
    pub fn frame<'a>(&mut self, actors: &'a [Value], time: f32) -> Cow<'a, [Value]> {
        let mut output = Cow::Borrowed(actors);
        self.0.resize_with(actors.len(), || None);
        for (index, actor) in actors.iter().enumerate() {
            let config = &actor["death"];
            if !config.is_object() {
                continue;
            }
            if self.0[index].is_none() && visible(actor, time) {
                let scheduled = number(&config["at"], f32::INFINITY);
                let contact = config["on_touch"]
                    .as_u64()
                    .map(|id| id as usize)
                    .is_some_and(|other| {
                        other != index
                            && self.0.get(other).is_some_and(Option::is_none)
                            && actors.get(other).is_some_and(|source| {
                                visible(source, time) && touches(actor, source, time)
                            })
                    });
                if time >= scheduled || contact {
                    self.0[index] = Some((time.min(scheduled), actor.clone()));
                }
            }
            let Some((start, snapshot)) = &self.0[index] else {
                continue;
            };
            let elapsed = time - start;
            let result = &mut output.to_mut()[index];
            if elapsed >= 1. {
                result["hide"] = json!(-1.);
                continue;
            }
            *result = snapshot.clone();
            result["_dying"] = json!(true);
            result["_pose_time"] = json!(start);
            let position = track(&snapshot["position"], *start);
            let mut rotation = track(&snapshot["rotation"], *start);
            let progress = (elapsed / 0.625).clamp(0., 1.).sqrt();
            let angle = number(&config["angle"], 90.) * progress;
            rotation.z += angle;
            let lift = angle.to_radians().sin().abs()
                * number(&actor["scale"], 1.)
                * number(&config["lift"], 0.45);
            result["position"] = json!([[0, position.x, position.y + lift, position.z]]);
            result["rotation"] = json!([[0, rotation.x, rotation.y, rotation.z]]);
        }
        output
    }
}
pub fn pose_time(actor: &Value, time: f32) -> f32 {
    number(&actor["_pose_time"], time)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn contact_latches_once_and_expires() {
        let mut actors = vec![
            json!({"death":{"on_touch":1}}),
            json!({"position":[[0,0,3,0]]}),
        ];
        let mut deaths = Deaths::default();
        assert!(deaths.frame(&actors, 0.)[0]["_dying"].is_null());
        actors[1]["position"] = json!([[0, 0, 0, 0]]);
        assert_eq!(deaths.frame(&actors, 1.)[0]["_dying"], true);
        actors[1]["position"] = json!([[0, 8, 0, 0]]);
        assert_eq!(
            track(&deaths.frame(&actors, 1.625)[0]["rotation"], 1.625).z,
            90.
        );
        assert!(!visible(&deaths.frame(&actors, 2.)[0], 2.));
    }
    #[test]
    fn scheduled_roll_at_different_rates() {
        for fps in [24, 30, 60] {
            let actors = [json!({"death":{"at":1,"angle":-90}})];
            let mut deaths = Deaths::default();
            for frame in 0..=fps * 2 {
                let t = frame as f32 / fps as f32;
                let pose = deaths.frame(&actors, t);
                if frame == fps * 3 / 2 {
                    assert!((track(&pose[0]["rotation"], t).z + 80.49845).abs() < 0.001);
                }
            }
        }
    }
}
