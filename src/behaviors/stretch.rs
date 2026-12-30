// One fixed-tick timeline for the editor showcase.
use crate::behavior::{Behavior, Context, Intent};
use glam::Vec2;

pub struct Stretch;

impl Behavior for Stretch {
    fn tick(&mut self, c: &Context<'_>) -> Intent {
        let Some(center) = c.target_position() else {
            return Intent::default();
        };
        let t = c.tick as f32 * c.dt;
        let speed = if t < 17. {
            1.6
        } else if t < 32. {
            4.8
        } else {
            2.2
        };
        let turn = if t < 22. { 1.0 } else { -1.0 };
        let radius = if t < 27. {
            1.8
        } else if t < 35. {
            3.2
        } else {
            1.5
        };
        let delta = c.position() - center;
        let dir = delta.try_normalize().unwrap_or(Vec2::X);
        let side = Vec2::new(-dir.y, dir.x);
        let error = radius - delta.length();
        let steer = side * turn + dir * error * 2.0;
        Intent {
            velocity: steer.normalize_or_zero() * speed,
            look_at: Some(center),
        }
    }
}
