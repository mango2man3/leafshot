//! Original CPU atmosphere pass for Leafshot. See WEATHER.md for references.
use crate::{effects::sample, track, vec3};
use glam::{EulerRot, Quat, Vec3};
use glow::*;
use serde_json::Value;

fn random(x: i32, z: i32, seed: u32) -> f32 {
    let mut bits = (x as u32).wrapping_mul(73856093) ^ (z as u32).wrapping_mul(19349663) ^ seed;
    bits = (bits ^ (bits >> 16)).wrapping_mul(0x7feb352d);
    bits = (bits ^ (bits >> 15)).wrapping_mul(0x846ca68b);
    ((bits ^ (bits >> 16)) >> 8) as f32 / 16777216.
}
fn distance(depth: f32) -> f32 {
    0.05 / (1. - depth * (1. - 0.05 / 500.))
}
fn blend(pixel: &mut [u8], color: Vec3, alpha: f32) {
    for (channel, target) in pixel.iter_mut().zip(color.to_array()) {
        *channel = (*channel as f32 + (target * 255. - *channel as f32) * alpha) as u8;
    }
}

// Test a vertical sky ray against the transformed box, even if its roof
// is off camera. The outer bounds reject most drops without divisions.
struct Roof {
    center: Vec3,
    extent: Vec3,
    half_size: Vec3,
    inverse: Quat,
    up: Vec3,
}
impl Roof {
    fn collect(scene: &Value, t: f32, floor: f32) -> Vec<Self> {
        let mut roofs = Vec::new();
        if scene["weather"]["roofs"] != true {
            return roofs;
        }
        for group in scene["groups"].as_array().into_iter().flatten() {
            if group["blocks_weather"] == false || crate::vanish::visibility(group, t) <= 0. {
                continue;
            }
            let angles = track(&group["rotation"], t) * std::f32::consts::PI / 180.;
            let rotation = Quat::from_euler(EulerRot::YXZ, angles.y, angles.x, angles.z);
            let inverse = rotation.conjugate();
            let position = track(&group["position"], t);
            for block in group["boxes"].as_array().into_iter().flatten() {
                let repeats = if block[3].is_array() {
                    vec3(&block[3]).as_uvec3().as_vec3()
                } else {
                    Vec3::ONE
                };
                let size = vec3(&block[1]) * repeats;
                let center = position + rotation * (vec3(&block[0]) + size * 0.5);
                let half_size = size.abs() * 0.5;
                let extent = (rotation * Vec3::X).abs() * half_size.x
                    + (rotation * Vec3::Y).abs() * half_size.y
                    + (rotation * Vec3::Z).abs() * half_size.z;
                if center.y + extent.y > floor && half_size.min_element() > 0. {
                    roofs.push(Self {
                        center,
                        extent,
                        half_size,
                        inverse,
                        up: inverse * Vec3::Y,
                    });
                }
            }
        }
        roofs
    }
    fn covers(&self, point: Vec3) -> bool {
        let delta = point - self.center;
        if delta.y > self.extent.y || delta.x.abs() > self.extent.x || delta.z.abs() > self.extent.z
        {
            return false;
        }
        let offset = self.inverse * delta;
        let mut enter = 0_f32;
        let mut exit = f32::INFINITY;
        for axis in 0..3 {
            let slope = self.up[axis];
            let radius = self.half_size[axis];
            if slope.abs() < 1e-6 {
                if offset[axis].abs() > radius {
                    return false;
                }
                continue;
            }
            let a = (-radius - offset[axis]) / slope;
            let b = (radius - offset[axis]) / slope;
            enter = enter.max(a.min(b));
            exit = exit.min(a.max(b));
            if enter > exit {
                return false;
            }
        }
        true
    }
}
pub struct Weather {
    pub skybox: Option<crate::sky::Skybox>,
    depth: Vec<f32>,
    width: i32,
    height: i32,
}
impl Weather {
    pub fn new(w: i32, h: i32) -> Self {
        Self {
            skybox: None,
            depth: vec![1.; (w * h) as usize],
            width: w,
            height: h,
        }
    }
    pub unsafe fn capture(&mut self, gl: &Context) {
        let bytes = std::slice::from_raw_parts_mut(
            self.depth.as_mut_ptr().cast::<u8>(),
            self.depth.len() * 4,
        );
        gl.read_pixels(
            0,
            0,
            self.width,
            self.height,
            DEPTH_COMPONENT,
            FLOAT,
            PixelPackData::Slice(bytes),
        );
    }
    pub fn draw(&self, scene: &Value, t: f32, pixels: &mut [u8]) {
        let daylight = if scene["celestial"].is_object() || self.skybox.is_some() {
            crate::sky::draw(
                scene,
                t,
                pixels,
                &self.depth,
                self.width,
                self.height,
                self.skybox.as_ref(),
            );
            crate::sky::daylight(scene, t)
        } else {
            1.
        };
        crate::border::draw(scene, t, pixels, &self.depth, self.width, self.height);
        let weather = &scene["weather"];
        let intensity = |name: &str| sample(&weather[name], t).clamp(0., 1.);
        let rain = intensity("rain");
        let snow = intensity("snow");
        let clouds = intensity("clouds");
        let fog = sample(&weather["fog"], t).max(0.);
        let tint = if weather["color"].is_array() {
            vec3(&weather["color"])
        } else {
            Vec3::new(0.66, 0.75, 0.84)
        };
        let flash = intensity("flash");
        let wind = sample(&weather["wind"], t);
        let eye = track(&scene["camera"], t);
        let view = crate::lens::view(scene, t);
        let inverse = view.inverse();
        let (width, height) = (self.width, self.height);
        let focal = height as f32 / (2. * (crate::lens::fov(scene, t) * 0.5).tan());
        let cx = width as f32 * 0.5;
        let cy = height as f32 * 0.5;
        for (i, pixel) in pixels.chunks_exact_mut(4).enumerate() {
            let depth = self.depth[i];
            if depth >= 1. {
                if clouds > 0. {
                    let ray = inverse.transform_vector3(Vec3::new(
                        (i as i32 % width) as f32 - cx,
                        (i as i32 / width) as f32 - cy,
                        -focal,
                    ));
                    if ray.y > 0. {
                        let point = eye + ray * (28. / ray.y);
                        let x = ((point.x - t * 1.6) / 6.).floor() as i32;
                        let z = (point.z / 6.).floor() as i32;
                        let value = random(x.div_euclid(3), z.div_euclid(2), 17) * 0.7
                            + random(x, z, 12) * 0.3;
                        if value < clouds {
                            blend(
                                pixel,
                                Vec3::new(0.11, 0.15, 0.26).lerp(Vec3::ONE, daylight)
                                    * (0.99 - value * 0.21),
                                (ray.y / focal * 5.).min(0.91),
                            );
                        }
                    }
                }
                blend(pixel, tint, (fog * 18.).min(0.95));
            } else if fog > 0. {
                blend(pixel, tint, 1. - (-fog * distance(depth)).exp());
            }
            if flash > 0. {
                blend(pixel, Vec3::ONE, flash);
            }
        }
        let floor = weather["floor"].as_f64().unwrap_or(0.) as f32;
        if rain == 0. && snow == 0. {
            return;
        }
        let roofs = Roof::collect(scene, t, floor);
        for (flakes, amount) in [(false, rain), (true, snow)] {
            if amount <= 0. {
                continue;
            }
            for x in (eye.x.floor() as i32 - 16)..=(eye.x.floor() as i32 + 16) {
                for z in (eye.z.floor() as i32 - 16)..=(eye.z.floor() as i32 + 16) {
                    let seed = if flakes { 100 } else { 0 };
                    let phase = random(x, z, seed + 1);
                    let fade =
                        (16. - (Vec3::new(x as f32, eye.y, z as f32) - eye).length()).clamp(0., 1.);
                    if fade <= 0. {
                        continue;
                    }
                    for j in 0..10 {
                        let offset = random(x, z, seed + 2 + j);
                        let speed = if flakes {
                            1.2 + phase
                        } else {
                            14. + phase * 4.
                        };
                        let y = ((j as f32 + phase) * 2. + offset - speed * t - eye.y + 10.)
                            .rem_euclid(20.)
                            + eye.y
                            - 10.;
                        if y < floor {
                            continue;
                        }
                        let drift = if flakes {
                            (t * 1.6 + offset * 42.).sin() * 0.28
                        } else {
                            0.
                        };
                        let world = Vec3::new(
                            x as f32 + offset + drift - wind * y / speed,
                            y,
                            z as f32 + random(x, z, seed + 41 + j),
                        );
                        let point = view.transform_point3(world);
                        let d = -point.z;
                        if d < 0.65 {
                            continue;
                        }
                        let scale = focal / d;
                        let sx = (cx + point.x * scale) as i32;
                        let sy = (cy + point.y * scale) as i32;
                        let size = if flakes {
                            (scale * 0.022).clamp(1., 4.) as i32
                        } else {
                            0
                        };
                        let length = if flakes {
                            size
                        } else {
                            (scale * 0.26).clamp(2., 32.) as i32
                        };
                        if sy < -length || sy >= height + size {
                            continue;
                        }
                        if roofs.iter().any(|roof| roof.covers(world)) {
                            continue;
                        }
                        let color = if flakes {
                            Vec3::ONE
                        } else {
                            Vec3::new(0.63, 0.81, 1.)
                        };
                        let alpha = amount * fade * if flakes { 0.89 } else { 0.54 };
                        for dy in -size..=length {
                            let py = sy + dy;
                            if !(0..height).contains(&py) {
                                continue;
                            }
                            let slope = if flakes {
                                0
                            } else {
                                (dy as f32 * wind * view.x_axis.x / speed) as i32
                            };
                            for dx in -size..=size {
                                let px = sx + dx - slope;
                                if !(0..width).contains(&px) {
                                    continue;
                                }
                                let index = (py * width + px) as usize;
                                if distance(self.depth[index]) > d {
                                    blend(&mut pixels[index * 4..][..3], color, alpha);
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn precipitation_depth_and_replay() {
        let mut pass = Weather::new(128, 96);
        for kind in ["rain", "snow"] {
            let scene = json!({"camera":[[0,0,3,4]],"target":[[0,0,2,0]],"weather":{(kind):1}});
            let render = |p: &Weather, t| {
                let mut bytes = vec![0; 128 * 96 * 4];
                p.draw(&scene, t, &mut bytes);
                bytes
            };
            pass.depth.fill(1.);
            assert_eq!(render(&pass, 1.), render(&pass, 1.));
            assert_ne!(render(&pass, 1.), render(&pass, 1.1));
            pass.depth.fill(0.);
            assert!(render(&pass, 1.).iter().all(|v| *v == 0));
        }
    }
    #[test]
    fn moving_repeated_roof_and_group_opt_out() {
        let mut scene = json!({"weather":{"roofs":true},"groups":[{
          "boxes":[[[0,4,0],[1,1,1],0,[3,1,1]]],
          "position":[[0,0,0,0],[2,8,0,0]],
          "rotation":[[0,0,0,0],[2,0,90,0]]
        }]});
        let roof = &Roof::collect(&scene, 0., 0.)[0];
        assert!(roof.covers(Vec3::new(2.5, 0., 0.5)));
        assert!(!roof.covers(Vec3::new(2.5, 5.2, 0.5)));
        assert!(!roof.covers(Vec3::new(3.1, 0., 0.5)));
        let moved = &Roof::collect(&scene, 2., 0.)[0];
        assert!(!moved.covers(Vec3::new(2.5, 0., 0.5)));
        assert!(moved.covers(Vec3::new(8.5, 0., -2.5)));
        let diagonal = &Roof::collect(&scene, 1., 0.)[0];
        assert!(!diagonal.covers(Vec3::new(4.1, 0., -2.)));
        scene["groups"][0]["blocks_weather"] = json!(false);
        assert!(Roof::collect(&scene, 0., 0.).is_empty());
    }
    #[test]
    fn overhead_cover_blocks_precipitation_without_camera_visibility() {
        let pass = Weather::new(128, 96);
        for kind in ["rain", "snow"] {
            let mut scene = json!({"groups":[{"boxes":[[[-25,15,-25],[50,1,50],0]]}],
                "camera":[[0,0,3,4]], "target":[[0,0,2,0]],"weather":{(kind):1}});
            let mut open = vec![0; 128 * 96 * 4];
            pass.draw(&scene, 1., &mut open);
            assert!(open.iter().any(|value| *value != 0));
            scene["weather"]["roofs"] = json!(true);
            let mut sheltered = vec![0; 128 * 96 * 4];
            pass.draw(&scene, 1., &mut sheltered);
            assert!(sheltered.iter().all(|value| *value == 0));
        }
    }
    #[test]
    fn fog_depth() {
        assert!((distance(0.) - 0.05).abs() < 0.001);
        assert!((distance(1.) - 500.).abs() < 1.);
    }
}
