//! Optional camera-space filters, applied to bottom-up RGBA after weather.
use crate::effects::sample;
use glam::{Vec2, Vec3};
use serde_json::Value;

fn hash(x: i32, y: i32) -> f32 {
    let mut n = (x as u32).wrapping_mul(0x9e3779b1) ^ (y as u32).wrapping_mul(0x85ebca77);
    n = (n ^ (n >> 16)).wrapping_mul(0x7feb352d);
    ((n ^ (n >> 15)) >> 8) as f32 / 16777216.
}
fn read(buf: &[u8], width: usize, height: usize, x: f32, y: f32) -> Vec3 {
    let i =
        ((y.round() as usize).min(height - 1) * width + (x.round() as usize).min(width - 1)) * 4;
    Vec3::new(buf[i] as f32, buf[i + 1] as f32, buf[i + 2] as f32)
}
pub fn apply(scene: &Value, t: f32, pixels: &mut [u8]) {
    let cfg = &scene["screen"];
    if !cfg.is_object() {
        return;
    }
    let [water, fire, frost, portal, vignette, scope] = [
        "underwater",
        "fire",
        "frost",
        "portal",
        "vignette",
        "spyglass",
    ]
    .map(|key| sample(&cfg[key], t).clamp(0., 1.));
    if water + fire + frost + portal + vignette + scope == 0. {
        return;
    }
    let width = scene["width"].as_u64().unwrap() as usize;
    let height = pixels.len() / 4 / width;
    let center = Vec2::new(width as f32, height as f32) * 0.5;
    let scale = center.min_element();
    let source = pixels.to_vec();
    for (index, pixel) in pixels.chunks_exact_mut(4).enumerate() {
        let pos = Vec2::new((index % width) as f32, (index / width) as f32);
        let uv = (pos + Vec2::splat(0.5) - center) / center;
        let local = uv * center / scale;
        let radius = local.length();
        let edge = uv.abs().max_element();
        let mut point = pos;
        if portal > 0. {
            let angle = portal * (1.6 - (radius * 1.2).min(1.6)).powi(2) * (t * 2.7).sin();
            point += (Vec2::from_angle(angle).rotate(local) - local) * scale;
        }
        if water > 0. {
            point += Vec2::new((uv.y * 19. + t * 3.).sin(), (uv.x * 14. - t * 2.3).cos())
                * water
                * scale
                * 0.021;
        }
        let mut rgb = read(&source, width, height, point.x, point.y);
        if water > 0. {
            let glint = ((uv.x * 24. + t * 2.).sin() + (uv.y * 25. + t * 3. + uv.x * 13.).cos())
                .max(0.)
                .powi(5);
            rgb = rgb.lerp(
                rgb * Vec3::new(0.32, 0.75, 0.94) + Vec3::new(0., 30., 56. + glint),
                water,
            );
        }
        if portal > 0. {
            let ripple = (radius * 29. - t * 6. + 3. * (uv.y * 9.).sin()).cos();
            rgb = rgb.lerp(
                Vec3::new(149. + 45. * ripple, 42., 252.),
                portal * (0.32 + 0.18 * ripple),
            );
        }
        if frost > 0. && edge > 0.46 {
            let cell = (local * 57.).floor();
            let crystal = hash(cell.x as i32, cell.y as i32);
            let ridge = hash((cell.x / 4.).floor() as i32, (cell.y / 4.).floor() as i32);
            let ice =
                ((edge - 1. + frost * (0.14 + 0.18 * ridge + 0.2 * crystal)) * 10.).clamp(0., 1.);
            rgb = rgb.lerp(
                Vec3::new(140. + 100. * crystal, 212. + 40. * ridge, 255.),
                ice * frost,
            );
        }
        if fire > 0. && uv.y < 0.32 {
            let x = (local.x * 38.).floor();
            let y = ((uv.y + 1.) * 38.).floor();
            let fuel = hash(x as i32, (y * 0.22 - t * 9.).floor() as i32);
            let tongue = 0.31 + uv.x.abs() * 0.48 + (x * 0.52 + t * 6.).sin() * 0.12 + 0.27 * fuel;
            let heat = (tongue * fire - y / 38.).clamp(0., 1.);
            let flame = Vec3::new(255., 68. + heat * 306., (heat - 0.45).max(0.) * 470.);
            rgb = rgb.lerp(flame, (heat * 10.).min(0.86) * fire);
        }
        rgb *= 1. - vignette * 0.58 * uv.length_squared().min(1.6);
        if scope > 0. {
            let mask = if radius > 0.94 {
                Vec3::splat(5.)
            } else if radius > 0.91 {
                Vec3::new(187., 131., 65.)
            } else if radius > 0.86 {
                Vec3::new(38., 25., 24.)
            } else {
                rgb
            };
            rgb = rgb.lerp(mask, scope);
        }
        pixel[..3].copy_from_slice(&rgb.to_array().map(|v| v as u8));
    }
}
#[test]
fn filters_are_timed_deterministic_and_preserve_alpha() {
    for key in [
        "underwater",
        "fire",
        "frost",
        "portal",
        "vignette",
        "spyglass",
    ] {
        let scene = serde_json::json!({"width":53,"screen":{(key):[[0,0],[1,1]]}});
        let original = vec![108; 53 * 37 * 4];
        let mut a = original.clone();
        apply(&scene, 0., &mut a);
        assert_eq!(a, original);
        let mut b = a.clone();
        apply(&scene, 1., &mut a);
        apply(&scene, 1., &mut b);
        assert!(a != original, "{key}");
        assert_eq!(a, b);
        assert!(a.chunks_exact(4).all(|p| p[3] == 108));
    }
}
