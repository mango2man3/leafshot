//! Render-only, additive local lighting. Positions and radii are in blocks.
use crate::{effects::sample, track, vec3};
use glam::Vec3;
use glow::*;
use serde_json::Value;

pub fn daylight(scene: &Value, t: f32) -> f32 {
    let scale = scene["sun"].as_f64().unwrap_or(1.) as f32;
    if scene["celestial"].is_object() {
        scale * (0.34 + 0.66 * crate::sky::daylight(scene, t))
    } else {
        scale
    }
}

fn sources(scene: &Value, actors: &[Value], t: f32) -> Vec<(f32, [f32; 4], [f32; 3])> {
    let eye = track(&scene["camera"], t);
    let mut lamps = Vec::new();
    for lamp in scene["lights"].as_array().into_iter().flatten() {
        let position = track(&lamp["position"], t);
        let center = match lamp["actor"].as_u64() {
            Some(index) => {
                let Some(actor) = actors.get(index as usize) else {
                    continue;
                };
                if t < actor["appear"].as_f64().unwrap_or(0.) as f32
                    || t >= actor["hide"].as_f64().unwrap_or(f64::INFINITY) as f32
                {
                    continue;
                }
                track(&actor["position"], t) + position
            }
            None => position,
        };
        let intensity = if lamp["intensity"].is_null() {
            1.
        } else {
            sample(&lamp["intensity"], t)
        };
        let radius = lamp["radius"].as_f64().unwrap_or(5.) as f32;
        if radius <= 0. || intensity <= 0. {
            continue;
        }
        let color = if lamp["color"].is_array() {
            vec3(&lamp["color"])
        } else {
            Vec3::ONE
        };
        lamps.push((
            center.distance_squared(eye),
            center.extend(radius).to_array(),
            (color * intensity).to_array(),
        ));
    }
    lamps.sort_by(|a, b| a.0.total_cmp(&b.0));
    lamps.truncate(8);
    lamps
}
pub unsafe fn bind(gl: &Context, p: NativeProgram, scene: &Value, actors: &[Value], t: f32) {
    let lamps = sources(scene, actors, t);
    let loc = |name| gl.get_uniform_location(p, name);
    gl.uniform_1_i32(loc("lampCount").as_ref(), lamps.len() as i32);
    if lamps.is_empty() {
        return;
    }
    gl.uniform_4_f32_slice(
        loc("lampPos[0]").as_ref(),
        &lamps.iter().flat_map(|l| l.1).collect::<Vec<_>>(),
    );
    gl.uniform_3_f32_slice(
        loc("lampTint[0]").as_ref(),
        &lamps.iter().flat_map(|l| l.2).collect::<Vec<_>>(),
    );
}
#[test]
fn moving_and_nearest() {
    use serde_json::json;
    let mut scene =
        json!({"lights":[{"actor":0,"position":[[0,0,1,0]],"intensity":[[0,0],[1,1]]}]});
    let actors = [json!({"position":[[0,2,0,0],[1,4,0,0]],"hide":2})];
    assert!(sources(&scene, &actors, 0.).is_empty());
    assert_eq!(sources(&scene, &actors, 1.)[0].1, [4., 1., 0., 5.]);
    assert!(sources(&scene, &actors, 2.).is_empty());
    scene["lights"] = Value::Array(
        (1..=12)
            .rev()
            .map(|i| json!({"position":[[0,i,0,0]]}))
            .collect(),
    );
    let result = sources(&scene, &[], 0.);
    assert_eq!(result.len(), 8);
    assert_eq!(result.last().unwrap().1[0], 8.);
}
