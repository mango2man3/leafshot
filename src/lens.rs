//! Camera-local effects evaluated from absolute scene time, including for seeks.
use crate::{effects::sample, track};
use glam::{Mat4, Vec3};
use serde_json::Value;
use std::f32::consts::TAU;

/// Vertical field of view in radians. Keep the legacy projection exactly.
pub fn fov(scene: &Value, t: f32) -> f32 {
    let field = &scene["lens"]["fov"];
    if field.is_null() {
        return 0.85;
    }
    sample(field, t).clamp(5., 160.).to_radians()
}

pub fn view(scene: &Value, t: f32) -> Mat4 {
    let eye = track(&scene["camera"], t);
    let target = track(&scene["target"], t);
    let delta = target - eye;
    // Give an overhead shot a stable up axis. A collapsed track faces -Z.
    let base = if delta.length_squared() < 1e-12 {
        Mat4::from_translation(-eye)
    } else {
        let up = if delta.cross(Vec3::Y).length_squared() < 1e-10 * delta.length_squared() {
            Vec3::NEG_Z
        } else {
            Vec3::Y
        };
        Mat4::look_at_rh(eye, target, up)
    };
    let lens = &scene["lens"];
    if !lens.is_object() {
        return base;
    }
    let roll = sample(&lens["roll"], t).to_radians();
    let bob = sample(&lens["bob"], t);
    let shake = sample(&lens["shake"], t).to_radians();
    if roll == 0. && bob == 0. && shake == 0. {
        return base;
    }
    let pace = lens["pace"].as_f64().unwrap_or(1.8).clamp(0., 12.) as f32;
    let stride = TAU * pace * t;
    let offset = Vec3::new(0.65 * (stride * 0.5).sin(), stride.sin(), 0.) * bob;
    // A layered vibration avoids frame-rate-dependent random offsets.
    let wave = |hz: f32| (TAU * hz * t).sin();
    let pitch = shake * (0.64 * wave(6.3) + 0.36 * wave(10.1));
    let yaw = shake * (0.7 * wave(5.4) - 0.3 * wave(9.3));
    Mat4::from_rotation_z(roll)
        * Mat4::from_rotation_x(pitch)
        * Mat4::from_rotation_y(yaw)
        * Mat4::from_translation(-offset)
        * base
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn scene() -> Value {
        json!({"camera":[[0,0,0,3]], "target":[[0,0,0,0]]})
    }
    #[test]
    fn legacy_camera_and_vertical_shots() {
        let mut shot = scene();
        assert_eq!(fov(&shot, 1.), 0.85);
        assert_eq!(
            view(&shot, 1.),
            Mat4::look_at_rh(Vec3::Z * 3., Vec3::ZERO, Vec3::Y)
        );
        shot["camera"] = json!([[0, 0, 5, 0]]);
        assert!(view(&shot, 1.).is_finite());
        shot["camera"] = json!([[0, 0, 0, 0]]);
        assert!(view(&shot, 1.).is_finite());
    }
    #[test]
    fn animated_zoom_and_local_roll() {
        let mut shot = scene();
        shot["lens"] = json!({"fov":[[0,0],[2,180]], "roll":90});
        for (time, deg) in [(0., 5_f32), (1., 90.), (2., 160.)] {
            assert!((fov(&shot, time) - deg.to_radians()).abs() < 1e-5);
        }
        assert!(view(&shot, 1.)
            .transform_vector3(Vec3::X)
            .abs_diff_eq(Vec3::Y, 1e-5));
    }
    #[test]
    fn independent_bob_and_shake_return_to_base() {
        for effect in ["bob", "shake"] {
            let mut shot = scene();
            let base = view(&shot, 0.);
            shot["lens"] = json!({(effect):[[0,0],[0.3,0.1],[1,0]]});
            let moving = view(&shot, 0.3);
            assert_ne!(moving, base);
            assert_eq!(view(&shot, 1.), base);
            assert_eq!(moving, view(&shot, 0.3));
        }
    }
}
