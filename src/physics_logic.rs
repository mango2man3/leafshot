// Native per-body controllers run before each Rapier step. Add names here.
use rapier3d::prelude::*;
use serde_json::Value;
pub fn tick(spec: &Value, body: &mut RigidBody, tick: u64, dt: f32) {
    if !body.is_dynamic() {
        return;
    }
    match spec["controller"].as_str() {
        None => (),
        Some("spinner") => {
            let torque = spec["torque"].as_f64().unwrap_or(0.25) as f32;
            body.apply_torque_impulse(vector![0., torque * dt, 0.], true)
        }
        Some("hop") => {
            if tick % 120 == 0 {
                body.apply_impulse(vector![0., body.mass() * 3., 0.], true)
            }
        }
        Some(name) => panic!("unknown physics controller {name}"),
    }
}
