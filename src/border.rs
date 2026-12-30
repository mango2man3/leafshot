//! A finite square perimeter, depth tested in camera space.
use crate::{effects::sample, lens, vec3};
use glam::Vec3;
use serde_json::Value;
fn crossing(eye: Vec3, ray: Vec3, r: f32) -> Option<f32> {
    let mut near = f32::NEG_INFINITY;
    let mut far = f32::INFINITY;
    for (p, d) in [(eye.x, ray.x), (eye.z, ray.z)] {
        if d.abs() < 1e-7 {
            if p.abs() > r {
                return None;
            }
            continue;
        }
        let a = (-r - p) / d;
        let b = (r - p) / d;
        near = near.max(a.min(b));
        far = far.min(a.max(b));
    }
    let hit = if near > 0.05 { near } else { far };
    (near <= far && hit > 0.05 && hit < 500.).then_some(hit)
}
pub fn draw(scene: &Value, t: f32, pixels: &mut [u8], depth: &[f32], width: i32, height: i32) {
    let config = &scene["border"];
    let radius = sample(&config["radius"], t);
    if radius <= 0. {
        return;
    }
    let color = if config["color"].is_array() {
        vec3(&config["color"])
    } else {
        Vec3::new(0.12, 0.79, 1.)
    };
    let center = if config["center"].is_array() {
        vec3(&config["center"])
    } else {
        Vec3::ZERO
    };
    let opacity = if config["opacity"].is_null() {
        0.54
    } else {
        sample(&config["opacity"], t).clamp(0., 1.)
    };
    let camera = lens::view(scene, t).inverse();
    let eye = camera.transform_point3(Vec3::ZERO) - center;
    let scale = 2. * (lens::fov(scene, t) * 0.5).tan() / height as f32;
    let height_limit = config["height"].as_f64().unwrap_or(256.) as f32;
    for (i, (pixel, z)) in pixels.chunks_exact_mut(4).zip(depth).enumerate() {
        let ray = camera.transform_vector3(Vec3::new(
            (i as i32 % width) as f32 + 0.5 - width as f32 * 0.5,
            (i as i32 / width) as f32 + 0.5 - height as f32 * 0.5,
            -1. / scale,
        )) * scale;
        let Some(hit) = crossing(eye, ray, radius) else {
            continue;
        };
        if hit * (1. - *z * (1. - 0.05 / 500.)) >= 0.05 {
            continue;
        }
        let p = eye + ray * hit;
        if p.y < 0. || p.y > height_limit {
            continue;
        }
        let stripe = ((p.x + p.z - p.y) * 1.4 + t * 0.85).rem_euclid(1.);
        let alpha = opacity * (if stripe < 0.33 { 1. } else { 0.18 }) * (1. - hit / 96.).max(0.);
        for (c, target) in pixel.iter_mut().zip(color.to_array()) {
            *c = (*c as f32 * (1. - alpha) + target * 255. * alpha) as u8;
        }
    }
}
#[test]
fn perimeter() {
    assert_eq!(crossing(Vec3::ZERO, Vec3::X, 4.), Some(4.));
    assert_eq!(crossing(Vec3::X * 8., -Vec3::X, 3.), Some(5.));
    assert_eq!(crossing(Vec3::X * 8., Vec3::Z, 3.), None);
}
