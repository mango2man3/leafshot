//! Prescribed travelling crests shared by the surface mesh and Rapier.
use super::{val, vec3, Value, Vec3, Vertex};
#[derive(Clone)]
struct Crest {
    direction: Vec3,
    edge: f32,
    at: f32,
    until: f32,
    period: f32,
    height: f32,
    width: f32,
    speed: f32,
    push: f32,
}
#[derive(Clone, Default)]
pub(crate) struct Waves {
    crests: Vec<Crest>,
    bottom: f32,
    depth: f32,
}
#[derive(Default)]
pub(crate) struct Sample {
    pub height: f32,
    pub current: Vec3,
    slope: Vec3,
}
impl Waves {
    pub fn enabled(&self) -> bool {
        !self.crests.is_empty()
    }
    pub fn load(liquid: &Value) -> Self {
        let Some(events) = liquid.get("waves") else {
            return Self::default();
        };
        let origin = vec3(&liquid["origin"]);
        let size = vec3(&liquid["size"]);
        let mut bottom = f32::INFINITY;
        let mut top = f32::NEG_INFINITY;
        for region in liquid["fill"].as_array().into_iter().flatten() {
            let y = vec3(&region[0]).y;
            bottom = bottom.min(y);
            top = top.max(y + vec3(&region[1]).y);
        }
        let mut crests = vec![];
        for event in events.as_array().expect("waves must be an array") {
            assert!(top > bottom, "waves require filled water");
            let direction = if event["direction"].is_array() {
                (vec3(&event["direction"]) * Vec3::new(1., 0., 1.)).normalize()
            } else {
                Vec3::X
            };
            let edge = origin.dot(direction) + size.dot(direction.min(Vec3::ZERO));
            let at = val(&event["at"], 0.);
            let until = val(&event["until"], f32::INFINITY);
            let period = val(&event["period"], 0.);
            let speed = val(&event["speed"], 3.);
            let width = val(&event["width"], 3.);
            let height = val(&event["height"], 0.6);
            let push = val(&event["push"], speed * 0.8);
            assert!(
                direction.is_finite()
                    && at >= 0.
                    && until >= at
                    && speed > 0.
                    && width > 0.
                    && height >= 0.
                    && period >= 0.
                    && [speed, width, height, period, push]
                        .iter()
                        .all(|v| v.is_finite()),
                "invalid wave geometry or timing"
            );
            assert!(
                period == 0. || speed * period >= width,
                "wave period must allow one crest to pass"
            );
            crests.push(Crest {
                direction,
                edge,
                at,
                until,
                period,
                speed,
                width,
                height,
                push,
            });
        }
        Self {
            crests,
            bottom,
            depth: top - bottom,
        }
    }
    pub fn sample(&self, point: Vec3, time: f32) -> Sample {
        let mut result = Sample::default();
        for wave in &self.crests {
            let distance = point.dot(wave.direction) - wave.edge;
            let age = time - wave.at - distance.max(0.) / wave.speed;
            if age < 0. {
                continue;
            }
            let launch = if wave.period > 0. {
                (age / wave.period).floor() * wave.period
            } else {
                0.
            };
            if wave.at + launch > wave.until {
                continue;
            }
            let phase = (age - launch) * wave.speed / wave.width;
            if !(0.0..1.0).contains(&phase) {
                continue;
            }
            let (sin, cos) = (phase * std::f32::consts::TAU).sin_cos();
            let weight = 0.5 * (1. - cos);
            let slope = std::f32::consts::PI * wave.height * sin / wave.width;
            result.height += wave.height * weight;
            result.slope -= wave.direction * slope;
            result.current +=
                wave.direction * (wave.push * weight) + Vec3::Y * (slope * wave.speed);
        }
        result
    }
    pub(super) fn deform(&self, vertices: &mut [Vertex], time: f32) {
        if !self.enabled() {
            return;
        }
        for v in vertices {
            let p = Vec3::from_slice(v);
            let sample = self.sample(p, time);
            if sample.height == 0. {
                continue;
            }
            let fraction = ((p.y - self.bottom) / self.depth).clamp(0., 1.);
            v[1] += fraction * sample.height;
            // Inverse transpose of the vertical displacement, preserving AO magnitude.
            let mut n = Vec3::from_slice(&v[3..]);
            let length = n.length();
            if p.y >= self.bottom && p.y <= self.bottom + self.depth {
                n.y /= 1. + sample.height / self.depth;
            }
            n -= sample.slope * (fraction * n.y);
            v[3..].copy_from_slice(&(n.normalize_or_zero() * length).to_array());
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn train() -> Waves {
        Waves::load(
            &json!({"origin":[0,0,0],"size":[8,5,4],"fill":[[[0,0,0],[8,1,4]]],"waves":[{"at":1,"direction":[-1,0,0],"height":2,"speed":2,"width":2,"period":2,"until":3}]}),
        )
    }
    #[test]
    fn delayed_travel_and_final_crest() {
        let w = train();
        let p = Vec3::new(4., 1., 2.);
        assert_eq!(w.sample(p, 2.9).height, 0.);
        for t in [3.5, 5.5] {
            let s = w.sample(p, t);
            assert_eq!(s.height, 2.);
            assert!(s.current.x < 0.);
        }
        assert_eq!(w.sample(p, 7.5).height, 0.);
    }
    #[test]
    fn fixed_bottom_and_moving_normal() {
        let mut v = [[4., 0., 2., 0., 1., 0.], [4., 1., 2., 0., 1., 0.]];
        train().deform(&mut v, 3.25);
        assert_eq!(v[0][1], 0.);
        assert!((v[1][1] - 2.).abs() < 0.001);
        assert!(v[1][3].abs() > 0.1);
    }
}
