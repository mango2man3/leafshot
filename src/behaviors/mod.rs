// Register new compiled behaviors here. No changes to the renderer are needed.
mod orbit;
mod stretch;
use crate::behavior::Behavior;

pub fn create(name: &str) -> Box<dyn Behavior> {
    match name {
        "orbit" => Box::new(orbit::Orbit::default()),
        "stretch" => Box::new(stretch::Stretch),
        _ => panic!("unregistered Rust behavior '{name}' in src/behaviors/mod.rs"),
    }
}
