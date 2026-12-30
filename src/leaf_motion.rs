// Adapted from Leafish src/entity/player.rs, 784d76f (MIT).
// Evaluate on the timeline, so physics substeps and repeated draws agree.
use glam::Mat4;
use serde_json::Value;
fn stride(t: f32) -> f32 {
    let x = (t * 6.).rem_euclid(4.);
    (1. - (x - 1.).abs()).max(-1. + (x - 3.)) * 45.
}
fn step(a: &Value, t: f32, rate: f32) -> f32 {
    if a["ai"].is_object() {
        let g = crate::track(&a["gait"], t);
        return stride(g.x / 540. * rate) * (g.y / 28.).clamp(0., 1.);
    }
    let Some(keys) = a["position"].as_array() else {
        return 0.;
    };
    let mut elapsed = 0.;
    let mut end = None;
    for k in keys.windows(2) {
        let start = k[0][0].as_f64().unwrap() as f32;
        let stop = k[1][0].as_f64().unwrap() as f32;
        if t <= start {
            break;
        }
        if stop <= start || (1..4).all(|i| k[0][i].as_f64() == k[1][i].as_f64()) {
            continue;
        }
        if end.is_some_and(|e: f32| start - e > 0.21) {
            elapsed = 0.;
        }
        elapsed += (stop.min(t) - start) * rate;
        end = Some(stop);
    }
    let Some(stop) = end else { return 0. };
    let rest = (t - stop).max(0.);
    let hold = 2. / 60.;
    let angle = stride(elapsed + rest.min(hold) * rate);
    angle.signum() * (angle.abs() - (rest - hold).max(0.) * 270.).max(0.)
}
pub fn offsets(a: &Value, t: f32) -> Option<[Mat4; 4]> {
    let cfg = &a["leafish"];
    if !cfg.is_object() && cfg != true {
        return None;
    }
    let rate = cfg["speed"].as_f64().unwrap_or(1.) as f32;
    let angle = step(a, t, rate).to_radians();
    let time = t * 1.2 + cfg["phase"].as_f64().unwrap_or(0.) as f32;
    let idle = cfg["idle"].as_f64().unwrap_or(1.) as f32 * 0.06;
    let hit = cfg["swings"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|v| {
            let u = (t - v.as_f64().expect("swing time") as f32) * 8.;
            (1. - (u - 1.).abs()).max(0.)
        })
        .fold(0., f32::max);
    let x = Mat4::from_rotation_x;
    let z = Mat4::from_rotation_z;
    let roll = (time.cos() - 1.) * idle;
    let pitch = time.sin() * idle;
    let mut right = x(-angle * 0.75) * z(roll) * x(pitch - hit);
    if cfg["zombie"] == true {
        right = right * x(-1. / 15.);
    }
    Some([
        right,
        x(angle * 0.75) * z(-roll) * x(-pitch),
        x(angle),
        x(-angle),
    ])
}
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn walk_and_settle() {
        let a = json!({"position":[[0,0,0,0],[1,2,0,0],[2,2,0,0]]});
        for (t, v) in [
            (0., 0.),
            (1. / 6., 45.),
            (0.5, -45.),
            (5. / 6., 45.),
            (1.3, 0.),
        ] {
            assert!((step(&a, t, 1.) - v).abs() < 0.001);
        }
    }
    #[test]
    fn swing() {
        let a = json!({"leafish":{"idle":0,"swings":[2]}});
        assert_eq!(offsets(&a, 2.125).unwrap()[0], Mat4::from_rotation_x(-1.));
        assert_eq!(offsets(&a, 2.25).unwrap()[0], Mat4::IDENTITY);
        assert!(offsets(&json!({}), 1.).is_none());
    }
}
