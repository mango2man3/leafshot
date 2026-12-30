//! Ordered image filters for final RGBA frames in display space.
use crate::effects::sample;
use glam::Vec3;
use serde_json::Value;

fn rgb(p: &[u8]) -> Vec3 {
    Vec3::new(p[0] as f32, p[1] as f32, p[2] as f32)
}
fn luma(p: Vec3) -> f32 {
    p.dot(Vec3::new(0.2126, 0.7152, 0.0722))
}
fn parameter(pass: &Value, key: &str, t: f32, default: f32) -> f32 {
    if pass[key].is_null() {
        default
    } else {
        sample(&pass[key], t)
    }
}

// Sliding windows along either axis, with repeated border samples.
fn smooth(src: &[Vec3], dst: &mut [Vec3], width: usize, radius: usize, vertical: bool) {
    let height = src.len() / width;
    let (lines, length, stride, step) = if vertical {
        (width, height, 1, width)
    } else {
        (height, width, width, 1)
    };
    for line in 0..lines {
        let base = line * stride;
        let at = |n: usize| src[base + n.min(length - 1) * step];
        let mut sum = at(0) * (radius + 1) as f32;
        for n in 1..=radius {
            sum += at(n);
        }
        for pos in 0..length {
            dst[base + pos * step] = sum / (radius * 2 + 1) as f32;
            sum += at(pos + radius + 1) - at(pos.saturating_sub(radius));
        }
    }
}

pub fn apply(scene: &Value, t: f32, pixels: &mut [u8]) {
    let Some(chain) = scene["post"].as_array() else {
        return;
    };
    let width = scene["width"].as_u64().unwrap_or(0) as usize;
    if width == 0 || pixels.is_empty() || pixels.len() / 4 % width != 0 {
        return;
    }
    let height = pixels.len() / 4 / width;
    let mut source = Vec::new();
    let mut scratch = Vec::new();
    for pass in chain {
        let mix = parameter(pass, "amount", t, 1.).clamp(0., 1.);
        if mix <= 0. {
            continue;
        }
        let radius = parameter(pass, "radius", t, 4.).round().clamp(0., 128.) as usize;
        let kind = pass["type"].as_str().unwrap_or("");
        if matches!(
            kind,
            "bloom" | "blur" | "chromatic" | "pixelate" | "outline"
        ) {
            source.clear();
            source.extend(pixels.chunks_exact(4).map(rgb));
        }
        if matches!(kind, "blur" | "bloom") {
            if kind == "bloom" {
                let threshold = parameter(pass, "threshold", t, 0.7).clamp(0., 1.) * 255.;
                for color in &mut source {
                    *color *= ((luma(*color) - threshold) / 40.).clamp(0., 1.);
                }
            }
            scratch.resize(source.len(), Vec3::ZERO);
            smooth(&source, &mut scratch, width, radius, false);
            smooth(&scratch, &mut source, width, radius, true);
        }
        for (i, pixel) in pixels.chunks_exact_mut(4).enumerate() {
            let color = rgb(pixel);
            let (x, y) = (i % width, i / width);
            let at = |x: usize, y: usize| source[y.min(height - 1) * width + x.min(width - 1)];
            let filtered = match kind {
                "grayscale" => Vec3::splat(luma(color)),
                "invert" => Vec3::splat(255.) - color,
                "sepia" => Vec3::new(
                    color.dot(Vec3::new(0.393, 0.769, 0.189)),
                    color.dot(Vec3::new(0.349, 0.686, 0.168)),
                    color.dot(Vec3::new(0.272, 0.534, 0.131)),
                ),
                "pixelate" => {
                    let block = radius.max(1);
                    at(x / block * block + block / 2, y / block * block + block / 2)
                }
                "chromatic" => Vec3::new(
                    at(x.saturating_sub(radius), y).x,
                    color.y,
                    at(x + radius, y).z,
                ),
                "outline" => {
                    let dx = at(x.saturating_sub(1), y) - at(x + 1, y);
                    let dy = at(x, y.saturating_sub(1)) - at(x, y + 1);
                    color * (1. - ((dx.abs() + dy.abs()).max_element() / 100.).min(1.))
                }
                "blur" => source[i],
                "bloom" => color + source[i],
                _ => break,
            };
            for (channel, value) in pixel[..3]
                .iter_mut()
                .zip(color.lerp(filtered, mix).to_array())
            {
                *channel = value.round() as u8;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn opacity_keys_and_alpha() {
        let mut pixel = [10, 50, 190, 77];
        let scene = json!({"width":1,"post":[{"type":"invert","amount":[[0,0],[1,1]]}]});
        apply(&scene, 0., &mut pixel);
        assert_eq!(pixel, [10, 50, 190, 77]);
        apply(&scene, 1., &mut pixel);
        assert_eq!(pixel, [245, 205, 65, 77]);
    }
    #[test]
    fn order_is_observable() {
        let mut a = [255, 0, 0, 255];
        let mut b = a;
        let mut scene = json!({"width":1,"post":[{"type":"sepia"},{"type":"invert"}]});
        apply(&scene, 0., &mut a);
        scene["post"].as_array_mut().unwrap().reverse();
        apply(&scene, 0., &mut b);
        assert_ne!(a, b);
    }
    #[test]
    fn blur_clamps_borders() {
        let mut pixels = [0u8; 12];
        pixels[0] = 255;
        apply(
            &json!({"width":3,"post":[{"type":"blur","radius":1}]}),
            0.,
            &mut pixels,
        );
        assert_eq!([pixels[0], pixels[4], pixels[8]], [170, 85, 0]);
    }
    #[test]
    fn highlight_bleeds_into_dark_neighbors() {
        let mut pixels = [0u8; 36];
        pixels[16..19].fill(255);
        apply(
            &json!({"width":3,"post":[{"type":"bloom","radius":1}]}),
            0.,
            &mut pixels,
        );
        assert_eq!(pixels[0], 28);
        assert_eq!(pixels[16], 255);
        assert_eq!(pixels[35], 0);
    }
}
