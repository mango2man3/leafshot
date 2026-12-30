use crate::behavior::{Behavior, Context, Intent};
use glam::Vec2;

/// Circle a moving target and optionally reverse direction every few seconds.
/// The reversal clock pauses while another rule has priority.
#[derive(Default)]
pub struct Orbit {
    active_ticks: u64,
}
impl Behavior for Orbit {
    fn tick(&mut self, c: &Context<'_>) -> Intent {
        let Some(center) = c.target_position() else {
            return Intent::default();
        };
        let offset = c.position() - center;
        let outward = offset.try_normalize().unwrap_or(Vec2::X);
        let radius = c.number("distance", 2.).max(0.1);
        let period = c.number("reverse_every", 0.);
        let reverse = period > 0.
            && (self.active_ticks as f64 * c.dt as f64 / period as f64).floor() as u64 % 2 == 1;
        self.active_ticks += 1;
        let sign = if reverse ^ c.rule["reverse"].as_bool().unwrap_or(false) {
            -1.
        } else {
            1.
        };
        let tangent = Vec2::new(-outward.y, outward.x) * sign;
        let correction = (radius - offset.length()) * c.number("gain", 2.);
        let velocity = (tangent + outward * correction).normalize_or_zero() * c.default_speed;
        Intent {
            velocity,
            look_at: Some(center),
        }
    }
}
