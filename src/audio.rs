//! Spatial cues follow the final actor poses. FFmpeg handles only codecs and muxing.
use crate::{effects::sample, lens, track, vec3};
use glam::{Vec2, Vec3};
use serde_json::Value;
use std::{
    collections::HashMap,
    fs,
    io::{BufWriter, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    rc::Rc,
};

const RATE: usize = 48_000;
fn samples(seconds: f64) -> usize {
    assert!(
        seconds.is_finite() && seconds >= 0.,
        "audio times must be nonnegative"
    );
    (seconds * RATE as f64).round() as usize
}
fn decode(file: &Path) -> Vec<f32> {
    let result = Command::new("ffmpeg")
        .args([
            "-nostdin",
            "-v",
            "error",
            "-protocol_whitelist",
            "file,pipe",
            "-i",
        ])
        .arg(file)
        .args([
            "-map",
            "0:a:0",
            "-ac",
            "1",
            "-ar",
            &RATE.to_string(),
            "-f",
            "f32le",
            "pipe:1",
        ])
        .output()
        .expect("ffmpeg audio decode");
    assert!(
        result.status.success() && !result.stdout.is_empty(),
        "Cannot decode {}: {}",
        file.display(),
        String::from_utf8_lossy(&result.stderr)
    );
    result
        .stdout
        .chunks_exact(4)
        .map(|b| f32::from_le_bytes(b.try_into().unwrap()))
        .collect()
}
// Equal-power stereo. Local X is positive to the listener's right.
fn gains(relative: Vec3, radius: f32) -> Vec2 {
    let pan = relative.normalize_or_zero().x.clamp(-1., 1.);
    let attenuation = 1. / (1. + relative.length_squared() / radius.powi(2)).sqrt();
    Vec2::new(((1. - pan) * 0.5).sqrt(), ((1. + pan) * 0.5).sqrt()) * attenuation
}
struct Cue {
    spec: Value,
    pcm: Rc<Vec<f32>>,
    start: usize,
    end: usize,
    offset: usize,
    levels: Vec<Vec2>,
}
impl Cue {
    fn new(spec: &Value, pcm: Rc<Vec<f32>>, total: usize) -> Self {
        let start = samples(spec["at"].as_f64().unwrap_or(0.));
        let offset = samples(spec["offset"].as_f64().unwrap_or(0.));
        assert!(offset < pcm.len(), "audio offset must be inside the clip");
        let duration = spec["duration"].as_f64().map(samples).unwrap_or(total);
        let count = if spec["loop"] == true {
            duration
        } else {
            duration.min(pcm.len() - offset)
        };
        Self {
            spec: spec.clone(),
            pcm,
            start,
            end: total.min(start.saturating_add(count)),
            offset,
            levels: Vec::new(),
        }
    }
    fn frame(&mut self, view: glam::Mat4, actors: &[Value], t: f32) {
        let spec = &self.spec;
        let position = if let Some(id) = spec["actor"].as_u64() {
            Some(track(
                &actors.get(id as usize).expect("unknown audio actor")["position"],
                t,
            ))
        } else if spec["position"][0].is_number() {
            Some(vec3(&spec["position"]))
        } else if spec["position"].is_array() {
            Some(track(&spec["position"], t))
        } else {
            None
        };
        let gain = if spec["gain"].is_null() {
            1.
        } else {
            sample(&spec["gain"], t).max(0.)
        };
        let level = position
            .map(|point| {
                gains(
                    view.transform_point3(point),
                    spec["radius"].as_f64().unwrap_or(8.).max(0.001) as f32,
                )
            })
            .unwrap_or(Vec2::splat(std::f32::consts::FRAC_1_SQRT_2));
        self.levels.push(level * gain);
    }
    fn mix(&self, output: &mut [Vec2], fps: u64) {
        for index in self.start..self.end {
            let frame = index as f64 * fps as f64 / RATE as f64;
            let left = (frame as usize).min(self.levels.len() - 1);
            let right = (left + 1).min(self.levels.len() - 1);
            let level = self.levels[left].lerp(self.levels[right], frame.fract() as f32);
            let sample =
                self.pcm[self.offset + (index - self.start) % (self.pcm.len() - self.offset)];
            output[index] += level * sample;
        }
    }
}
pub struct Mix {
    cues: Vec<Cue>,
    video: String,
    output: String,
    total: usize,
    fps: u64,
    temporary: Option<PathBuf>,
}
impl Mix {
    pub fn new(scene: &Value, scene_file: &str, output: &str, frames: usize, fps: u64) -> Self {
        let total = samples(frames as f64 / fps as f64);
        let mut result = Self {
            cues: Vec::new(),
            video: output.into(),
            output: output.into(),
            total,
            fps,
            temporary: None,
        };
        if scene["audio"].is_null() {
            return result;
        }
        let sources = scene["audio"]
            .as_array()
            .expect("audio must be an array of cues");
        if sources.is_empty() {
            return result;
        }
        assert!(!Path::new(output).exists(), "choose a fresh output path");
        let base = Path::new(scene_file).parent().unwrap();
        let mut clips = HashMap::new();
        for source in sources {
            let path = base.join(source["file"].as_str().expect("audio cue needs file"));
            let file = path
                .canonicalize()
                .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
            assert!(file.is_file(), "audio must be a local file");
            let clip = clips
                .entry(file)
                .or_insert_with_key(|key| Rc::new(decode(key)));
            result.cues.push(Cue::new(source, clip.clone(), total));
        }
        let temporary = std::env::temp_dir().join(format!(
            "leafshot-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&temporary).expect("create audio workspace");
        result.video = temporary.join("video.mp4").to_str().unwrap().into();
        result.temporary = Some(temporary);
        result
    }
    pub fn video(&self) -> &str {
        &self.video
    }
    pub fn frame(&mut self, scene: &Value, actors: &[Value], t: f32) {
        if self.cues.is_empty() {
            return;
        }
        let listener = lens::view(scene, t);
        for cue in &mut self.cues {
            cue.frame(listener, actors, t);
        }
    }
    pub fn finish(self) {
        if self.cues.is_empty() {
            return;
        }
        let mut stereo = vec![Vec2::ZERO; self.total];
        for cue in &self.cues {
            cue.mix(&mut stereo, self.fps);
        }
        let peak = stereo
            .iter()
            .map(|pair| pair.abs().max_element())
            .fold(0_f32, f32::max);
        let scale = 0.95 / peak.max(0.95);
        let mut mux = Command::new("ffmpeg")
            .args([
                "-v",
                "error",
                "-n",
                "-i",
                &self.video,
                "-f",
                "f32le",
                "-ar",
                &RATE.to_string(),
                "-ac",
                "2",
                "-i",
                "pipe:0",
                "-map",
                "0:v:0",
                "-map",
                "1:a:0",
                "-c:v",
                "copy",
                "-c:a",
                "aac",
                "-b:a",
                "192k",
                "-movflags",
                "+faststart",
                &self.output,
            ])
            .stdin(Stdio::piped())
            .spawn()
            .expect("spawn ffmpeg mux");
        let mut writer = BufWriter::new(mux.stdin.take().unwrap());
        for pair in stereo {
            for value in pair.to_array() {
                writer
                    .write_all(&(value * scale).to_le_bytes())
                    .expect("write stereo audio");
            }
        }
        writer.flush().unwrap();
        drop(writer);
        assert!(mux.wait().unwrap().success(), "ffmpeg audio mux failed");
    }
}
impl Drop for Mix {
    fn drop(&mut self) {
        if let Some(path) = &self.temporary {
            let _ = fs::remove_file(&self.video);
            let _ = fs::remove_dir(path);
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn pan_and_distance() {
        assert_eq!(gains(Vec3::X, 1.).x, 0.);
        assert_eq!(gains(-Vec3::X, 1.).y, 0.);
        let center = gains(Vec3::ZERO, 1.);
        assert_eq!(center.x, center.y);
        assert!(gains(Vec3::Z * 5., 1.).length() < 0.2);
    }
    #[test]
    fn sample_timing_and_loop() {
        let mut cue = Cue::new(
            &json!({"at":0.001,"duration":0.002,"loop":true}),
            Rc::new(vec![1., -1.]),
            200,
        );
        cue.levels.push(Vec2::ONE);
        let mut out = [Vec2::ZERO; 200];
        cue.mix(&mut out, 30);
        assert_eq!(out[47], Vec2::ZERO);
        assert_eq!(out[48], Vec2::ONE);
        assert_eq!(out[143], -Vec2::ONE);
        assert_eq!(out[144], Vec2::ZERO);
    }
    #[test]
    fn actor_follow_and_interpolation() {
        let mut cue = Cue::new(&json!({"actor":0}), Rc::new(vec![1.; 48000]), 48000);
        let actors = [json!({"position":[[0,-1,0,0],[1,1,0,0]]})];
        for t in [0., 1.] {
            cue.frame(glam::Mat4::IDENTITY, &actors, t);
        }
        let mut out = vec![Vec2::ZERO; 48000];
        cue.mix(&mut out, 1);
        assert!(out[0].x > out[0].y);
        assert_eq!(out[24000].x, out[24000].y);
        assert!(out[47999].y > out[47999].x);
    }
}
