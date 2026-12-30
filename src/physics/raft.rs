//! Pre-simulate a freely floating circular platform at 120 Hz. Only
//! deck-local animation is authored. Rapier computes the hull transform.
use super::*;
use glam::EulerRot;
use serde_json::json;
const DT: f32 = 1. / HZ as f32;
const G: f32 = 9.81;
fn point(p: Vec3) -> Point<f32> {
    rv(p).into()
}
fn pose(body: &RigidBody) -> Mat4 {
    Mat4::from_cols_slice(body.position().to_homogeneous().as_slice())
}
fn solve(scene: &Value) -> Vec<Mat4> {
    let cfg = &scene["raft"];
    let water = &scene["liquids"][0];
    let waves = crate::water::waves::Waves::load(scene, water);
    let fill = &water["fill"][0];
    let level = vec3(&fill[0]).y + vec3(&fill[1]).y;
    let radius = num(&cfg["radius"], 9.);
    let draft = num(&cfg["depth"], 1.1);
    let mass = num(&cfg["mass"], 75.);
    let load = num(&cfg["passenger_mass"], 2.);
    let density = num(&cfg["water_density"], 0.68);
    let samples: Vec<Vec3> = (-7..=7)
        .flat_map(|x| (-7..=7).map(move |z| Vec3::new(x as f32, 0., z as f32) / 7.5))
        .filter(|v| v.length_squared() < 1.)
        .map(|p| p * radius)
        .collect();
    let area = std::f32::consts::PI * radius * radius / samples.len() as f32;
    let dummy = json!({"physics":{"blocks":[]},"actors":[],"groups":[]});
    let mut w = World::new(&dummy, &mut vec![], &[], &[], 1).unwrap();
    let handle = w.bodies.insert(
        RigidBodyBuilder::dynamic()
            .translation(vector![0., -draft * 0.5, 0.])
            .linear_damping(0.09)
            .angular_damping(0.58)
            .can_sleep(false),
    );
    w.colliders.insert_with_parent(
        ColliderBuilder::cylinder(draft * 0.5, radius).mass(mass),
        handle,
        &mut w.bodies,
    );
    let deck = Mat4::from_translation(Vec3::Y * (draft * 0.5));
    let mut frames = vec![Mat4::IDENTITY];
    let actors = scene["actors"].as_array().unwrap();
    for step in 1..=(num(&scene["seconds"], 1.) * HZ as f32).round() as usize {
        let t = step as f32 * DT;
        let body = &mut w.bodies[handle];
        let transform = pose(body) * deck;
        let mut impulses = Vec::with_capacity(samples.len());
        for &sample in &samples {
            let keel = transform.transform_point3(sample - Vec3::Y * draft);
            let crest = waves.sample(keel, t);
            let immersion = (level + crest.height - keel.y).clamp(0., draft);
            if immersion == 0. {
                continue;
            }
            let application = point(keel + Vec3::Y * (immersion * 0.5));
            let velocity = Vec3::from_slice(body.velocity_at_point(&application).as_slice());
            let relative = crest.current - velocity;
            let displaced_mass = density * area * immersion;
            let force = (Vec3::Y * G + relative * Vec3::new(1.45, 2.35, 1.45)) * displaced_mass;
            impulses.push((rv(force * DT), application));
        }
        for (impulse, application) in impulses {
            body.apply_impulse_at_point(impulse, application, true);
        }
        for actor in actors {
            let rider = transform.transform_point3(track(&actor["position"], t));
            body.apply_impulse_at_point(rv(-Vec3::Y * G * DT * load), point(rider), true);
        }
        w.pipeline.step(
            &w.gravity,
            &w.settings,
            &mut w.islands,
            &mut w.broad,
            &mut w.narrow,
            &mut w.bodies,
            &mut w.colliders,
            &mut w.joints,
            &mut w.multi,
            &mut w.ccd,
            None,
            &(),
            &(),
        );
        frames.push(pose(&w.bodies[handle]) * deck);
    }
    frames
}
fn sample(frames: &[Mat4], time: f32) -> Mat4 {
    frames[((time * HZ as f32).round() as usize).min(frames.len() - 1)]
}
fn key(t: f32, p: Vec3) -> Value {
    json!([t, p.x, p.y, p.z])
}
fn attach(obj: &mut Value, frames: &[Mat4]) {
    let mut position = vec![];
    let mut rotation = vec![];
    for (i, &m) in frames.iter().enumerate().step_by(4) {
        let t = i as f32 * DT;
        let local = group(obj, t);
        let (_, q, p) = (m * local).to_scale_rotation_translation();
        let (yaw, pitch, roll) = q.to_euler(EulerRot::YXZ);
        position.push(key(t, p));
        rotation.push(key(
            t,
            Vec3::new(pitch, yaw, roll) * 180. / std::f32::consts::PI,
        ));
    }
    obj["position"] = Value::Array(position);
    obj["rotation"] = Value::Array(rotation);
}
pub fn simulate(scene: &mut Value) {
    let frames = solve(scene);
    if let Ok(file) = std::env::var("RAFT_LOG") {
        use std::io::Write;
        let mut f = std::fs::File::create(file).unwrap();
        writeln!(f, "seconds,x,y,z,pitch_deg,roll_deg").unwrap();
        for (i, m) in frames.iter().enumerate().step_by(4) {
            let (_, q, p) = m.to_scale_rotation_translation();
            let (_, pitch, roll) = q.to_euler(EulerRot::YXZ);
            writeln!(
                f,
                "{:.4},{:.4},{:.4},{:.4},{:.3},{:.3}",
                i as f32 * DT,
                p.x,
                p.y,
                p.z,
                pitch.to_degrees(),
                roll.to_degrees()
            )
            .unwrap();
        }
    }
    for g in scene["groups"].as_array_mut().unwrap() {
        if g["on_deck"] == true {
            attach(g, &frames)
        }
    }
    for a in scene["actors"].as_array_mut().unwrap() {
        attach(a, &frames)
    }
    for field in ["camera", "target"] {
        let mut keys = vec![];
        for (i, m) in frames.iter().enumerate().step_by(4) {
            let t = i as f32 * DT;
            let local = track(&scene[field], t);
            let offset = m.w_axis.truncate();
            let focus = track(&scene["target"], t);
            let close = (1. - (track(&scene["camera"], t) - focus).length() / 18.).clamp(0., 1.);
            let adjust = (m.transform_point3(focus) - offset - focus) * close;
            keys.push(key(t, local + offset + adjust));
        }
        scene[field] = Value::Array(keys);
    }
    for block in scene["physics"]["blocks"]
        .as_array_mut()
        .into_iter()
        .flatten()
    {
        for event in block["events"].as_array_mut().unwrap() {
            if event["action"] == "place" {
                let p = sample(&frames, num(&event["at"], 0.))
                    .transform_point3(vec3(&event["position"]));
                event["position"] = json!(p.to_array());
            }
        }
    }
    for burst in scene["particles"].as_array_mut().into_iter().flatten() {
        if burst["position"].is_array() {
            let p =
                sample(&frames, num(&burst["at"], 0.)).transform_point3(vec3(&burst["position"]));
            burst["position"] = json!(p.to_array());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn tank() -> Value {
        json!({"seconds":6,"raft":{},"actors":[],"liquids":[{"origin":[-14,-8.58,-14],"size":[28,10,28],"fill":[[[-14,-8.58,-14],[28,8,28]]]}]})
    }
    #[test]
    fn crest_lifts_and_transports_hull() {
        let mut scene = tank();
        let still = solve(&scene);
        assert!(still
            .iter()
            .all(|m| m.w_axis.x.abs() < 0.01 && m.w_axis.y.abs() < 0.2));
        scene["liquids"][0]["waves"] =
            json!([{"at":0,"height":1.8,"width":12,"speed":6,"push":2,"direction":[1,0,0]}]);
        let moving = solve(&scene);
        assert!(moving.iter().any(|m| m.w_axis.y > 0.5));
        assert!(moving.last().unwrap().w_axis.x > 0.5);
    }
    #[test]
    fn mirrored_loads_reverse_roll() {
        for x in [-5., 5.] {
            let mut scene = tank();
            scene["actors"] = json!([{"position":[[0,x,0,0],[6,x,0,0]]}]);
            let frames = solve(&scene);
            assert!(frames.last().unwrap().x_axis.y * x < -0.001);
        }
    }
}
