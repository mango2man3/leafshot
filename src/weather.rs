//! Original CPU atmosphere pass for Leafshot. See WEATHER.md for references.
use crate::{effects::sample, track, vec3};
use glam::{Mat4, Vec3};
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
pub struct Weather {
    depth: Vec<f32>,
    width: i32,
    height: i32,
}
impl Weather {
    pub fn new(w: i32, h: i32) -> Self {
        Self {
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
        let view = Mat4::look_at_rh(eye, track(&scene["target"], t), Vec3::Y);
        let inverse = view.inverse();
        let (width, height) = (self.width, self.height);
        let focal = height as f32 / (2. * 0.425_f32.tan());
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
                                Vec3::splat(0.99 - value * 0.21),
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
    fn fog_depth() {
        assert!((distance(0.) - 0.05).abs() < 0.001);
        assert!((distance(1.) - 500.).abs() < 1.);
    }
}
