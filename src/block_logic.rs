// Add compiled controllers here. Returning true powers the block this tick.
use glam::Vec2;
use serde_json::Value;
pub fn active(name: &str, time: f32, center: Vec2, actors: &[Vec2], spec: &Value) -> bool {
    match name {
        "pulse" => {
            let period = spec["period"].as_f64().unwrap_or(2.) as f32;
            assert!(period > 0.);
            time % period < period / 2.
        }
        "pair" => actors.iter().filter(|p| p.distance(center) < 2.).count() >= 2,
        _ => panic!("unknown block controller {name}"),
    }
}

/// Time remapping for moving blocks. Add custom named curves here.
pub fn ease(name: &str, x: f32) -> f32 {
    if x <= 0. || x >= 1. {
        return x.clamp(0., 1.);
    }
    match name {
        "smoothstep" => x * x * (3. - 2. * x),
        "linear" => x,
        "chomp" => {
            let z = x * 3.;
            let k = ((z.fract() - 0.35) * 2.5).clamp(0., 1.);
            (z.floor() + k * k * (3. - 2. * k)) / 3.
        }
        "easeIn" => x * x,
        "easeOut" => x * (2. - x),
        "instant" => 1.,
        "elastic" => 1. - 2f32.powf(-10. * x) * (x * std::f32::consts::TAU / 0.3).cos(),
        "bounce" => {
            let (a, b) = if x < 1. / 2.75 {
                (0., 0.)
            } else if x < 2. / 2.75 {
                (1.5 / 2.75, 0.75)
            } else if x < 2.5 / 2.75 {
                (2.25 / 2.75, 0.9375)
            } else {
                (2.625 / 2.75, 0.984375)
            };
            7.5625 * (x - a).powi(2) + b
        }
        _ => panic!("unknown easing {name}"),
    }
}

#[test]
fn curves() {
    for name in [
        "smoothstep",
        "linear",
        "easeIn",
        "easeOut",
        "bounce",
        "elastic",
        "instant",
    ] {
        assert_eq!(ease(name, 0.), 0.);
        assert_eq!(ease(name, 1.), 1.);
        assert!(ease(name, 0.45).is_finite())
    }
}
