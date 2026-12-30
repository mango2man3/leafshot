// One fixed-tick timeline for the editor showcase.
use crate::behavior::{Behavior, Context, Intent};
use glam::Vec2;

pub struct Stretch;

impl Behavior for Stretch {
    fn tick(&mut self, context: &Context<'_>) -> Intent {
        let Some(orbit_center) = context.target_position() else {
            return Intent::default();
        };
        let elapsed_seconds = context.tick as f32 * context.dt;
        let move_speed = if elapsed_seconds < 17. {
            1.6
        } else if elapsed_seconds < 32. {
            4.8
        } else {
            2.2
        };
        let turn_direction = if elapsed_seconds < 22. { 1.0 } else { -1.0 };
        let orbit_radius = if elapsed_seconds < 27. {
            1.8
        } else if elapsed_seconds < 35. {
            3.2
        } else {
            1.5
        };
        let offset_from_center = context.position() - orbit_center;
        let outward_direction = offset_from_center.try_normalize().unwrap_or(Vec2::X);
        let tangent_direction = Vec2::new(-outward_direction.y, outward_direction.x);
        let radius_error = orbit_radius - offset_from_center.length();
        let steering_vector =
            tangent_direction * turn_direction + outward_direction * radius_error * 2.0;
        Intent {
            velocity: steering_vector.normalize_or_zero() * move_speed,
            look_at: Some(orbit_center),
        }
    }
}
