// Fixed-step steering. Read a snapshot of targets, then reserve each move
// against both remaining and already updated actor footprints.
use crate::{
    behavior::{Behavior, Context},
    behaviors, track,
};
use glam::Vec2;
use serde_json::{json, Value};
const DT: f32 = 1. / 60.;
fn num(v: &Value, d: f32) -> f32 {
    v.as_f64().map(|n| n as f32).unwrap_or(d)
}
fn xy(v: &Value) -> Vec2 {
    Vec2::new(v[0].as_f64().unwrap() as f32, v[1].as_f64().unwrap() as f32)
}
fn yaw(v: Vec2) -> f32 {
    v.x.atan2(v.y).to_degrees()
}
fn wrap(a: f32) -> f32 {
    (a + 180.).rem_euclid(360.) - 180.
}
fn pos(a: &Value, t: f32) -> Vec2 {
    let p = track(&a["position"], t);
    Vec2::new(p.x, p.z)
}
struct State {
    p: Vec2,
    angle: f32,
    phase: f32,
    speed: f32,
    look: f32,
    seed: u32,
    goal: Option<Vec2>,
    next: f32,
    waypoint: usize,
    rule: usize,
}
impl State {
    fn random(&mut self) -> f32 {
        self.seed = self.seed.wrapping_mul(1664525).wrapping_add(1013904223);
        (self.seed >> 8) as f32 / 16777216.
    }
}
pub struct Brain {
    pub blocks: crate::blocks::Blocks,
    fixed: usize,
    custom: Vec<Vec<Option<Box<dyn Behavior>>>>,
    tick: u64,
    states: Vec<State>,
    output: Vec<Value>,
    lo: Vec2,
    hi: Vec2,
    radii: Vec<f32>,
    obstacles: Vec<(Vec2, f32)>,
}
impl Brain {
    pub fn new(scene: &Value, actors: &[Value]) -> Self {
        let arena = &scene["arena"];
        let (lo, hi) = if arena["bounds"].is_array() {
            (xy(&arena["bounds"][0]), xy(&arena["bounds"][1]))
        } else {
            (Vec2::splat(-5.), Vec2::splat(5.))
        };
        let obstacles: Vec<_> = arena["obstacles"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|o| (xy(o), num(&o[2], 0.5)))
            .collect();
        let states = actors
            .iter()
            .enumerate()
            .map(|(i, a)| State {
                p: pos(a, 0.),
                angle: track(&a["rotation"], 0.).y,
                phase: 0.,
                speed: 0.,
                look: 0.,
                seed: a["ai"]["seed"].as_u64().unwrap_or(7831 + 7919 * i as u64) as u32,
                goal: None,
                next: 0.,
                waypoint: 0,
                rule: usize::MAX,
            })
            .collect();
        let radii = actors
            .iter()
            .map(|a| num(&a["ai"]["radius"], num(&a["radius"], 0.45)))
            .collect();
        let custom = actors
            .iter()
            .enumerate()
            .map(|(i, a)| {
                a["ai"]["rules"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(|r| {
                        if let Some(target) = r.get("target") {
                            assert!(
                                target.as_u64().is_some_and(|j| j < actors.len() as u64),
                                "invalid target for actor {i}"
                            )
                        }
                        if r["mode"] == "rust" {
                            Some(behaviors::create(
                                r["behavior"].as_str().expect("Rust rule needs behavior"),
                            ))
                        } else {
                            None
                        }
                    })
                    .collect()
            })
            .collect();
        Self {
            blocks: crate::blocks::Blocks::new(scene),
            fixed: obstacles.len(),
            custom,
            tick: 0,
            states,
            output: actors.to_vec(),
            lo,
            hi,
            radii,
            obstacles,
        }
    }
    fn step(&mut self, actors: &[Value]) {
        let t = self.tick as f32 * DT;
        let initial: Vec<_> = actors
            .iter()
            .enumerate()
            .map(|(i, a)| {
                if a["ai"].is_object() {
                    self.states[i].p
                } else {
                    pos(a, t)
                }
            })
            .collect();
        self.obstacles.truncate(self.fixed);
        self.blocks.tick(t, DT, &initial, &mut self.obstacles);
        let mut occupied = initial.clone();
        for (i, a) in actors.iter().enumerate() {
            let ai = &a["ai"];
            if !ai.is_object() {
                continue;
            }
            let s = &mut self.states[i];
            let radius = self.radii[i];
            let lo = self.lo + radius;
            let hi = self.hi - radius;
            assert!(
                radius >= 0. && lo.cmplt(hi).all() && s.p.cmpge(lo).all() && s.p.cmple(hi).all(),
                "actor {i} outside arena"
            );
            let rules = ai["rules"].as_array().expect("ai.rules array");
            let selected = rules.iter().enumerate().find(|(_, r)| {
                if t < num(&r["after"], 0.) || t >= num(&r["until"], f32::INFINITY) {
                    return false;
                }
                if let Some(j) = r["target"].as_u64() {
                    let d = s.p.distance(initial[j as usize]);
                    d <= num(&r["within"], f32::INFINITY) && d >= num(&r["beyond"], 0.)
                } else {
                    true
                }
            });
            let (index, rule) = selected.unwrap_or((usize::MAX, &Value::Null));
            let entered = index != s.rule;
            if entered {
                s.rule = index;
                s.goal = None;
                s.next = t;
                s.waypoint = 0;
            }
            let target = rule["target"].as_u64().map(|j| initial[j as usize] - s.p);
            let mut stop = 0.;
            let mut gaze = None;
            let mut speed = num(&rule["speed"], num(&ai["speed"], 1.6)).clamp(0., 12.);
            let delta = match rule["mode"].as_str().unwrap_or("idle") {
                "idle" => {
                    gaze = target;
                    Vec2::ZERO
                }
                "follow" => {
                    let d = target.expect("follow target");
                    stop = num(&rule["stop"], 1.25);
                    gaze = Some(d);
                    d
                }
                "flee" => {
                    let away = -target.expect("flee target");
                    let ahead = s.p + away.normalize_or_zero() * 0.95;
                    // Hold a lateral escape direction long enough to turn around a corner.
                    if t >= s.next {
                        s.goal = None;
                    }
                    if s.goal.is_none() && ahead != ahead.clamp(lo, hi) {
                        let mut best = f32::NEG_INFINITY;
                        for k in 0..16 {
                            let dir = Vec2::from_angle(k as f32 * std::f32::consts::TAU / 16.);
                            let end = s.p + dir * 2.6;
                            let room = (end.clamp(lo, hi) - s.p).length();
                            let score = room - 2. * end.distance(end.clamp(lo, hi))
                                + dir.dot(away.normalize_or_zero());
                            if score > best {
                                best = score;
                                s.goal = Some(dir)
                            }
                        }
                        s.next = t + 1.05;
                    }
                    s.goal.unwrap_or(away)
                }
                "wander" => {
                    if s.goal.is_none() && t >= s.next {
                        s.goal = Some(lo + (hi - lo) * Vec2::new(s.random(), s.random()));
                        s.next = t + num(&rule["timeout"], 4.)
                    }
                    let d = s.goal.unwrap_or(s.p) - s.p;
                    if s.goal.is_some() && (d.length() < 0.15 || t >= s.next) {
                        s.goal = None;
                        s.next = t + num(&rule["pause"], 0.65);
                        Vec2::ZERO
                    } else {
                        d
                    }
                }
                "patrol" => {
                    let path = rule["points"].as_array().expect("patrol points");
                    let d = xy(&path[s.waypoint]) - s.p;
                    if d.length() < 0.16 {
                        s.waypoint = (s.waypoint + 1) % path.len()
                    }
                    d
                }
                "rust" => {
                    let ctx = Context {
                        actor: i,
                        tick: self.tick,
                        dt: DT,
                        entered,
                        rule,
                        actors,
                        positions: &initial,
                        radii: &self.radii,
                        obstacles: &self.obstacles,
                        bounds: (lo, hi),
                        yaw_degrees: s.angle,
                        speed: s.speed,
                        target: rule["target"].as_u64().map(|j| j as usize),
                        default_speed: speed,
                    };
                    let cmd = self.custom[i][index].as_mut().unwrap().tick(&ctx);
                    assert!(
                        cmd.velocity.length().is_finite()
                            && cmd.look_at.is_none_or(|p| p.is_finite()),
                        "non-finite Rust intent for actor {i}"
                    );
                    speed = cmd.velocity.length().min(12.);
                    gaze = cmd.look_at.map(|p| p - s.p);
                    cmd.velocity
                }
                other => panic!("unknown AI mode {other}"),
            };

            let distance = (delta.length() - stop).max(0.);
            let step = (speed * DT).min(distance);
            let mut movement = Vec2::ZERO;
            if step > 0.00001 {
                let dir = delta.normalize_or_zero();
                let mut best = f32::NEG_INFINITY;
                for deg in [
                    0f32, 20., -20., 45., -45., 70., -70., 88., -88., 110., -110.,
                ] {
                    let forward = Vec2::from_angle(deg.to_radians()).rotate(dir);
                    let p = s.p + forward * step;
                    if !p.cmpge(lo).all() || !p.cmple(hi).all() {
                        continue;
                    }
                    let mut clearance = 1f32;
                    for (q, r) in occupied
                        .iter()
                        .enumerate()
                        .filter(|(j, _)| *j != i)
                        .map(|(j, q)| (*q, self.radii[j]))
                        .chain(self.obstacles.iter().copied())
                    {
                        let gap = p.distance(q) - radius - r;
                        if gap < 0. && p.distance(q) <= s.p.distance(q) {
                            clearance = -1.;
                            break;
                        }
                        clearance = clearance.min(gap.max(0.));
                    }
                    if clearance < 0. {
                        continue;
                    }
                    let score = forward.dot(dir) - wrap(yaw(forward) - s.angle).abs() * 0.002
                        + clearance * 0.2;
                    if score > best {
                        best = score;
                        movement = forward * step
                    }
                }
            }
            let facing = if movement.length_squared() > 0. {
                movement
            } else {
                gaze.unwrap_or(delta)
            };
            if facing.length_squared() > 0.00001 {
                let turn = num(&ai["turn"], 270.).max(0.) * DT;
                s.angle += wrap(yaw(facing) - s.angle).clamp(-turn, turn);
            }
            if movement != Vec2::ZERO {
                movement *= wrap(yaw(movement) - s.angle).to_radians().cos().max(0.)
            }
            s.p += movement;
            occupied[i] = s.p;
            s.phase += 360. * movement.length() / num(&ai["stride"], 1.2).max(0.05);
            s.speed += (movement.length() / DT - s.speed) * 0.25;
            let look = gaze.unwrap_or(facing);
            let aim = if look.length_squared() > 0.0001 {
                wrap(yaw(look) - s.angle).clamp(-45., 45.)
            } else {
                0.
            };
            s.look += (aim - s.look) * 0.2;
        }
        self.tick += 1
    }
    pub fn actors(&self) -> &[Value] {
        &self.output
    }
    pub fn frame(&mut self, actors: &[Value], frame: usize, fps: u64) -> &[Value] {
        while self.tick < (frame as u64) * 60 / fps {
            self.step(actors)
        }
        let t = frame as f32 / fps as f32;
        for (i, a) in actors.iter().enumerate() {
            let ai = &a["ai"];
            if !ai.is_object() {
                continue;
            }
            let s = &self.states[i];
            let o = &mut self.output[i];
            let amount = (s.speed / 1.5).min(1.);
            o["position"] = json!([[0, s.p.x, track(&a["position"], t).y, s.p.y]]);
            let rot = track(&a["rotation"], t);
            o["rotation"] = json!([[0, rot.x, s.angle, rot.z]]);
            o["gait"] = json!([[0, s.phase, amount * num(&ai["swing"], 28.), amount * 0.24]]);
            if a["head"].is_null() {
                o["head"] = json!([[0, (t * 3. + i as f32).sin() * 3., s.look, 0]])
            }
            if a["tail"].is_null() {
                o["tail"] = json!([[0, 22., (t * 4. + s.phase.to_radians()).sin() * 26., 0]])
            }
        }
        &self.output
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn same_motion_at_different_fps() {
        let actors = [json!({"ai":{"seed":78,"rules":[{"mode":"wander"}]}})];
        let mut a = Brain::new(&Value::Null, &actors);
        let mut b = Brain::new(&Value::Null, &actors);
        for frame in 0..300 {
            let x = &a.frame(&actors, frame, 30)[0];
            let y = &b.frame(&actors, frame * 2, 60)[0];
            assert_eq!(x, y);
            assert!(pos(x, 0.).abs().max_element() <= 4.55)
        }
    }
    #[test]
    fn switches_and_manual_pose() {
        let actors = [
            json!({"position":[[0,0,0,4],[1,0,0,1]]}),
            json!({"head":[[0,10,0,0]],"ai":{"turn":720,"rules":[{"mode":"flee","target":0,"within":2},{"mode":"follow","target":0}]}}),
        ];
        let mut a = Brain::new(&Value::Null, &actors);
        let out = a.frame(&actors, 15, 30);
        assert!(pos(&out[1], 0.).y > 0.);
        assert_eq!(out[1]["head"], actors[1]["head"]);
        assert_eq!(out[0], actors[0]);
        assert!(pos(&a.frame(&actors, 60, 30)[1], 0.).y < 0.);
    }
    #[test]
    fn escape_corner() {
        let actors = [
            json!({"position":[[0,2.9,0,4.3]]}),
            json!({"position":[[0,4.4,0,4.4]],"rotation":[[0,0,90,0]],"ai":{"rules":[{"mode":"flee","target":0}]}}),
        ];
        let mut a = Brain::new(&Value::Null, &actors);
        let end = pos(&a.frame(&actors, 60, 30)[1], 0.);
        assert!(end.y < 3. && end.x <= 4.55);
    }
    #[test]
    fn patrol_and_avoidance() {
        let scene = json!({"arena":{"obstacles":[[0,0,0.6]]}});
        let actors = [
            json!({"position":[[0,0,0,-3]],"ai":{"rules":[{"mode":"patrol","points":[[0,3],[3,3]]}]}}),
        ];
        let mut a = Brain::new(&scene, &actors);
        for i in 0..180 {
            let p = pos(&a.frame(&actors, i, 30)[0], 0.);
            assert!(p.length() >= 1.049);
        }
        assert!(a.states[0].p.y > 2.);
    }
}

#[cfg(test)]
mod native_tests {
    use super::*;
    #[test]
    fn custom_orbit_is_frame_rate_independent() {
        let actors = [
            json!({}),
            json!({"position":[[0,2,0,0]],"ai":{"rules":[{"mode":"rust","behavior":"orbit","target":0,"distance":2,"speed":2}]}}),
        ];
        let mut a = Brain::new(&Value::Null, &actors);
        let mut b = Brain::new(&Value::Null, &actors);
        for f in 0..241 {
            let x = &a.frame(&actors, f, 30)[1];
            let y = &b.frame(&actors, 2 * f, 60)[1];
            assert_eq!(x, y);
            let p = pos(x, 0.);
            assert!((p.length() - 2.).abs() < 0.06);
            if f == 45 {
                assert!(p.y > 1.9)
            }
        }
    }
    #[test]
    fn state_is_private_and_pauses_during_an_override() {
        let actors = [
            json!({}),
            json!({"position":[[0,2,0,0]],"ai":{"turn":10800,"rules":[{"mode":"idle","after":0.25,"until":0.75},{"mode":"rust","behavior":"orbit","target":0,"reverse_every":1}]}}),
            json!({"position":[[0,-2,0,0]],"rotation":[[0,0,180,0]],"ai":{"turn":10800,"rules":[{"mode":"rust","behavior":"orbit","target":0,"reverse_every":1}]}}),
        ];
        let mut a = Brain::new(&Value::Null, &actors);
        let sample = |a: &mut Brain, f| {
            let v = a.frame(&actors, f, 60);
            [pos(&v[1], 0.), pos(&v[2], 0.)]
        };
        let start = sample(&mut a, 15);
        let paused = sample(&mut a, 45);
        assert_eq!(start[0], paused[0]);
        assert_ne!(start[1], paused[1]);
        let x = sample(&mut a, 65);
        let y = sample(&mut a, 75);
        assert!(x[0].perp_dot(y[0]) > 0. && x[1].perp_dot(y[1]) < 0.);
        let x = sample(&mut a, 95);
        let y = sample(&mut a, 105);
        assert!(x[0].perp_dot(y[0]) < 0.);
    }
}
