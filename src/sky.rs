//! Procedural, camera-relative celestial sky. See SKY.md.
use crate::{effects::sample, lens};
use glam::{Mat4, Vec3};
use serde_json::Value;
use std::f32::consts::TAU;

fn setting(config: &Value, key: &str, time: f32, default: f32) -> f32 {
    if config[key].is_null() {
        default
    } else {
        sample(&config[key], time)
    }
}

fn angle(config: &Value, time: f32) -> f32 {
    (setting(config, "hour", time, 12.).rem_euclid(24.) - 12.) * TAU / 24.
}

fn smooth(value: f32) -> f32 {
    let unit = value.clamp(0., 1.);
    unit * unit * (3. - 2. * unit)
}

pub fn daylight(scene: &Value, time: f32) -> f32 {
    if !scene["celestial"].is_object() {
        return 1.;
    }
    smooth((angle(&scene["celestial"], time).cos() + 0.23) / 0.55)
}

fn orbit(angle: f32, bearing: f32) -> Vec3 {
    Vec3::new(
        bearing.sin() * angle.sin(),
        angle.cos(),
        -bearing.cos() * angle.sin(),
    )
}

fn star(ray: Vec3) -> f32 {
    // Sparse seeded cells on the unit sphere. Fade the edge of each point.
    let point = ray * 104.;
    let cell = point.round();
    let squared = (point - cell).length_squared();
    if squared >= 0.045 {
        return 0.;
    }
    let mut bits = (cell.x as i32 as u32).wrapping_mul(0x5bd1e995)
        ^ (cell.y as i32 as u32).wrapping_mul(0x27d4eb2d)
        ^ (cell.z as i32 as u32).wrapping_mul(0x9e3779b9);
    bits = (bits ^ (bits >> 13)).wrapping_mul(0x85ebca6b);
    if bits & 7 != 0 {
        return 0.;
    }
    smooth(1. - squared / 0.045) * (0.5 + ((bits >> 8) & 255) as f32 / 510.)
}

fn lunar_color(ray: Vec3, moon: Vec3, phase: f32, radius: f32) -> Option<Vec3> {
    if ray.dot(moon) < 0.98 {
        return None;
    }
    let tangent = if moon.y.abs() > 0.9999 {
        Vec3::X
    } else {
        moon.cross(Vec3::Y).normalize()
    };
    let vertical = tangent.cross(moon);
    let x = ((ray.dot(tangent) / radius * 9.).floor() + 0.5) / 9.;
    let y = ((ray.dot(vertical) / radius * 9.).floor() + 0.5) / 9.;
    let depth = 1. - x * x - y * y;
    if depth < 0. {
        return None;
    }
    let mask = smooth((depth.sqrt() * phase.cos() - x * phase.sin()) * 8. + 0.5);
    let crater = if (x + 0.29).powi(2) + (y - 0.32).powi(2) < 0.07
        || (x - 0.44).powi(2) + (y + 0.24).powi(2) < 0.04
    {
        0.78
    } else {
        1.
    };
    Some(Vec3::new(0.047, 0.067, 0.14).lerp(Vec3::new(0.87, 0.94, 1.) * crater, mask))
}

/// Decoded once when the scene loads. The panorama wraps only at the longitude seam.
pub struct Skybox(image::RgbaImage);

impl Skybox {
    pub fn load(scene: &Value, base: &std::path::Path) -> Option<Self> {
        let config = &scene["skybox"];
        if !config.is_object() {
            return None;
        }
        let path = base.join(
            config["image"]
                .as_str()
                .expect("skybox.image needs a panorama filename"),
        );
        let pixels = image::open(&path)
            .unwrap_or_else(|err| panic!("skybox {}: {err}", path.display()))
            .into_rgba8();
        assert!(
            pixels.width() > 0 && pixels.height() > 0,
            "empty skybox image"
        );
        Some(Self(pixels))
    }
    fn lookup(&self, ray: Vec3, rotation: f32) -> glam::Vec4 {
        let (width, height) = self.0.dimensions();
        let u = (0.5 + ray.x.atan2(-ray.z) / TAU - rotation).rem_euclid(1.);
        let v = 0.5 - ray.y.clamp(-1., 1.).asin() * 2. / TAU;
        let x = u * width as f32 - 0.5;
        let y = v * height as f32 - 0.5;
        let left = x.floor() as i32;
        let top = y.floor() as i32;
        let fetch = |x: i32, y: i32| {
            let pixel = self.0.get_pixel(
                x.rem_euclid(width as i32) as u32,
                y.clamp(0, height as i32 - 1) as u32,
            );
            let rgba = glam::Vec4::from_array(pixel.0.map(|v| v as f32 / 255.));
            rgba * glam::Vec4::new(rgba.w, rgba.w, rgba.w, 1.)
        };
        let row = |r| fetch(left, r).lerp(fetch(left + 1, r), x - left as f32);
        row(top).lerp(row(top + 1), y - top as f32)
    }
}

pub fn draw(
    scene: &Value,
    t: f32,
    pixels: &mut [u8],
    depth: &[f32],
    width: i32,
    height: i32,
    skybox: Option<&Skybox>,
) {
    let config = &scene["celestial"];
    if !config.is_object() && skybox.is_none() {
        return;
    }
    let panorama_rotation = setting(&scene["skybox"], "rotation", t, 0.) / 360.;
    let opacity = setting(&scene["skybox"], "opacity", t, 1.).clamp(0., 1.);
    let orbit_angle = angle(config, t);
    let azimuth = setting(config, "azimuth", t, 0.).to_radians();
    let moon_offset = setting(config, "moon_azimuth", t, 0.).to_radians();
    let sun = orbit(orbit_angle, azimuth);
    let moon = -orbit(orbit_angle, azimuth + moon_offset);
    let phase = setting(config, "phase", t, 0.) * TAU / 8.;
    let day = daylight(scene, t);
    let twilight = 1. - smooth(sun.y.abs() / 0.39);
    let stars = setting(config, "stars", t, 1.).clamp(0., 1.) * (1. - day);
    let sun_radius = setting(config, "sun_size", t, 0.054).clamp(0., 0.18);
    let moon_radius = setting(config, "moon_size", t, 0.048).clamp(0., 0.18);
    let sky_top = Vec3::new(0.013, 0.018, 0.069).lerp(Vec3::new(0.19, 0.53, 0.94), day);
    let horizon = Vec3::new(0.085, 0.13, 0.26)
        .lerp(Vec3::new(0.77, 0.89, 1.), day)
        .lerp(Vec3::new(1., 0.4, 0.23), twilight * 0.72);
    let focal = height as f32 / (2. * (lens::fov(scene, t) * 0.5).tan());
    let camera = lens::view(scene, t).inverse();
    let rotation = Mat4::from_rotation_z(azimuth) * Mat4::from_rotation_x(orbit_angle) * camera;
    // Translucent water, cards and labels may not write depth.
    let background = scene["sky"]
        .as_array()
        .map(|_| (crate::vec3(&scene["sky"]) * 255.).round().to_array());
    for (index, (pixel, &buffer_depth)) in pixels.chunks_exact_mut(4).zip(depth).enumerate() {
        if buffer_depth < 1.
            || background.is_some_and(|rgb| {
                rgb.iter()
                    .zip(&pixel[..3])
                    .any(|(expected, actual)| (expected - *actual as f32).abs() > 1.)
            })
        {
            continue;
        }
        let x = (index as i32 % width) as f32 + 0.5 - width as f32 * 0.5;
        let y = (index as i32 / width) as f32 + 0.5 - height as f32 * 0.5;
        let direction = Vec3::new(x, y, -focal).normalize();
        let ray = camera.transform_vector3(direction);
        let elevation = ray.y.max(0.);
        let toward_sun = ray.dot(sun).max(0.);
        let mut rgb = horizon.lerp(sky_top, smooth((elevation * 1.45).sqrt()));
        rgb += Vec3::new(0.65, 0.32, 0.08) * twilight * toward_sun.powi(8) * (1. - elevation);
        if ray.y > 0. {
            if stars > 0. {
                rgb += Vec3::new(0.8, 0.89, 1.)
                    * stars
                    * star(rotation.transform_vector3(direction))
                    * smooth(elevation * 6.);
            }
            if sun_radius > 0. && sun.y > -sun_radius {
                rgb += Vec3::new(0.47, 0.35, 0.17) * toward_sun.powi(90);
                if (ray - sun).length_squared() < sun_radius * sun_radius {
                    rgb = Vec3::new(1., 0.99, 0.73);
                }
            }
            if moon_radius > 0. {
                if let Some(lunar) = lunar_color(ray, moon, phase, moon_radius) {
                    rgb = rgb.lerp(lunar, (1. - day) * smooth(elevation * 20.));
                }
            }
        }
        if let Some(panorama) = skybox {
            if !config.is_object() {
                rgb = Vec3::new(pixel[0] as f32, pixel[1] as f32, pixel[2] as f32) / 255.;
            }
            let texel = panorama.lookup(ray, panorama_rotation);
            rgb = rgb * (1. - opacity * texel.w) + texel.truncate() * opacity;
        }
        for (out, value) in pixel.iter_mut().zip(rgb.to_array()) {
            *out = (value * 255.) as u8;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn clock_wraps_through_midnight() {
        let scene = json!({"celestial":{"hour":[[0,12],[12,24],[24,36]]}});
        assert_eq!(daylight(&scene, 0.), 1.);
        assert_eq!(daylight(&scene, 12.), 0.);
        assert_eq!(daylight(&scene, 24.), 1.);
        assert_eq!(daylight(&Value::Null, 4.), 1.);
    }

    #[test]
    fn lunar_phases_change_brightness() {
        let front = -Vec3::Z;
        let full = lunar_color(front, front, 0., 0.05).unwrap();
        let new = lunar_color(front, front, TAU / 2., 0.05).unwrap();
        assert!(full.length() > new.length() * 3.);
    }

    #[test]
    fn foreground_and_alpha_survive() {
        let mut pixels = [7; 8];
        let scene = json!({"celestial":{},"camera":[[0,0,0,0]],"target":[[0,0,0,-1]]});
        draw(&scene, 0., &mut pixels, &[0.6, 1.], 2, 1, None);
        assert_eq!(&pixels[..4], &[7; 4]);
        assert_ne!(&pixels[4..7], &[7; 3]);
        assert_eq!(pixels[7], 7);
    }

    #[test]
    fn panorama_wraps_and_rotates() {
        let panorama = Skybox(image::RgbaImage::from_fn(4, 2, |x, y| {
            image::Rgba([(x * 80) as u8, (y * 200) as u8, 0, 255])
        }));
        let center = panorama.lookup(Vec3::NEG_Z, 0.);
        assert!((center.x * 255. - 120.).abs() < 0.01);
        assert_eq!(center, panorama.lookup(Vec3::X, 0.25));
        let seam = panorama.lookup(Vec3::Z, 0.);
        assert!((seam.x * 255. - 120.).abs() < 0.01);
        assert_eq!(panorama.lookup(Vec3::Y, 0.).y, 0.);
        assert!(panorama.lookup(Vec3::NEG_Y, 0.).y > 0.75);
    }

    #[test]
    fn transparent_texture_and_scene_occlusion() {
        let panorama = Skybox(image::RgbaImage::from_pixel(
            2,
            1,
            image::Rgba([255, 0, 0, 128]),
        ));
        let mut pixels = [0; 8];
        let scene =
            json!({"skybox":{"opacity":[[0,0],[2,1]]},"camera":[[0,0,0,0]],"target":[[0,0,0,-1]]});
        draw(&scene, 1., &mut pixels, &[0.3, 1.], 2, 1, Some(&panorama));
        assert_eq!(pixels, [0, 0, 0, 0, 64, 0, 0, 0]);
    }
}
