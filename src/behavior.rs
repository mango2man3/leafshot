//! Native behaviors run at the fixed simulation rate, before local avoidance.
use glam::Vec2;
use serde_json::Value;

/// Immutable view of the start of this tick. Vec2 coordinates are world X,Z.
#[allow(dead_code)]
pub struct Context<'a> {
    pub actor: usize,
    pub tick: u64,
    pub dt: f32,
    pub entered: bool,
    pub rule: &'a Value,
    pub actors: &'a [Value],
    pub positions: &'a [Vec2],
    pub radii: &'a [f32],
    pub obstacles: &'a [(Vec2, f32)],
    /// Center limits already inset by this actor's radius.
    pub bounds: (Vec2, Vec2),
    pub yaw_degrees: f32,
    pub speed: f32,
    pub target: Option<usize>,
    pub default_speed: f32,
}
impl Context<'_> {
    pub fn position(&self) -> Vec2 {
        self.positions[self.actor]
    }
    pub fn target_position(&self) -> Option<Vec2> {
        self.target.map(|j| self.positions[j])
    }
    pub fn number(&self, key: &str, default: f32) -> f32 {
        self.rule[key].as_f64().map(|n| n as f32).unwrap_or(default)
    }
}
/// Desired velocity in blocks/second and optional absolute gaze point.
/// The engine applies bounds, steering, turn limits and gait after this.
#[derive(Default, Debug)]
pub struct Intent {
    pub velocity: Vec2,
    pub look_at: Option<Vec2>,
}
/// One instance per actor and rule. Inactive rules retain their private state.
pub trait Behavior {
    fn tick(&mut self, ctx: &Context<'_>) -> Intent;
}
