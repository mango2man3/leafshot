mod ai;
mod armor;
mod audio;
mod behavior;
mod behaviors;
mod block_logic;
mod blocks;
mod border;
mod cascade;
mod connected;
mod effects;
mod egl;
mod horizon;
mod images;
mod items;
mod leaf_motion;
mod lens;
mod lighting;
mod mob;
mod models;
mod pack;
mod physics;
mod physics_logic;
mod post;
mod rig;
mod schem;
mod screen;
mod sky;
mod sun;
mod surface;
mod swaps;
mod tags;
mod vanish;
mod water;
mod weather;
mod zfight;
use glam::{Mat4, Vec3};
use glow::*;
use serde_json::Value;
use std::io::Write;
use std::process::{Command, Stdio};
fn vec3(v: &Value) -> Vec3 {
    Vec3::from_array(std::array::from_fn(|i| v[i].as_f64().unwrap() as f32))
}
// Track keys are [seconds,x,y,z]. Positions outside the track hold their last pose.
fn track(v: &Value, t: f32) -> Vec3 {
    let Some(keys) = v.as_array() else {
        return Vec3::ZERO;
    };
    let val =
        |k: &Value| Vec3::from_array(std::array::from_fn(|i| k[i + 1].as_f64().unwrap() as f32));
    let at = |k: &Value| k[0].as_f64().unwrap() as f32;
    for pair in keys.windows(2) {
        let (a, b) = (&pair[0], &pair[1]);
        if t <= at(b) {
            return val(a).lerp(val(b), ((t - at(a)) / (at(b) - at(a))).clamp(0., 1.));
        }
    }
    keys.last().map(val).unwrap_or_default()
}
// Adapted from Leafish append_box_texture_scale. Vertex offsets are in sixteenths of a pixel.
fn cube(out: &mut Vec<f32>, p: Vec3, size: Vec3, tile: usize, id: u32) {
    let [x, y, z] = p.to_array();
    let [r, u, b] = (p + size).to_array();
    let mut face = |corners: [[f32; 3]; 4], shade: f32| {
        for i in [0, 1, 2, 0, 2, 3] {
            let [x, y, z] = corners[i];
            let (s, t) = [(0, 0), (4096, 0), (4096, 4096), (0, 4096)][i];
            out.extend([
                x,
                -y,
                z,
                (tile % 8 * 256) as f32,
                (tile / 8 * 256) as f32,
                256.,
                256.,
                f32::from_bits(s),
                f32::from_bits(t),
                0.,
                shade,
                shade,
                shade,
                1.,
                f32::from_bits(id),
            ])
        }
    };
    face([[x, u, b], [r, u, b], [r, y, b], [x, y, b]], 0.92);
    face([[r, u, z], [x, u, z], [x, y, z], [r, y, z]], 0.92);
    face([[r, u, b], [r, u, z], [r, y, z], [r, y, b]], 0.8);
    face([[x, u, z], [x, u, b], [x, y, b], [x, y, z]], 0.8);
    face([[x, u, z], [r, u, z], [r, u, b], [x, u, b]], 1.);
    face([[x, y, b], [r, y, b], [r, y, z], [x, y, z]], 0.65);
}
fn main() {
    let args: Vec<_> = std::env::args().collect();
    assert!(
        args.len() == 4 || (args.len() == 5 && args[4] == "--zfight"),
        "leafshot scene.json pack.zip output.mp4 [--zfight]"
    );
    let mut scene: Value = serde_json::from_slice(&std::fs::read(&args[1]).unwrap()).unwrap();
    if scene["raft"].is_object() {
        physics::raft::simulate(&mut scene);
        if std::env::var_os("RAFT_ONLY").is_some() {
            return;
        }
    }
    let mut vertices = vec![];
    let builds = schem::load(
        &mut scene,
        std::path::Path::new(&args[1]).parent().unwrap(),
        &mut vertices,
    );
    let schematic_end = vertices.len() / 15;
    let mats = scene["materials"].as_array().unwrap();
    assert!(mats.len() <= 64);

    let (w, h) = (
        scene["width"].as_i64().unwrap() as i32,
        scene["height"].as_i64().unwrap() as i32,
    );
    assert!(w > 0 && h > 0 && w <= 4096 && h <= 4096 && w % 2 == 0 && h % 2 == 0);
    let fps = scene["fps"].as_u64().unwrap_or(30);
    assert!((1..=240).contains(&fps));
    let frames = (scene["seconds"].as_f64().unwrap() * fps as f64).round() as usize;
    let cfg = &scene["zfight"];
    let checking = args.len() == 5 || cfg == true || cfg.is_object();
    let report = format!("{}.zfight.json", args[3]);
    if checking {
        assert!(
            !std::path::Path::new(&report).exists(),
            "choose a fresh report path"
        );
    }
    let mut scan = checking.then(|| zfight::Scan::new(w, h, cfg));
    let groups = scene["groups"].as_array().unwrap();
    assert!(groups.len() <= 10);
    let mut ranges = vec![];
    for (i, obj) in groups.iter().enumerate() {
        ranges.push((vertices.len() / 15) as i32);
        for (j, block) in obj["boxes"].as_array().unwrap().iter().enumerate() {
            if let Some(z) = &mut scan {
                z.label(vertices.len() / 15, format!("groups[{i}].boxes[{j}]"));
            }
            let tile = block[2].as_u64().unwrap() as usize;
            assert!(tile < mats.len());
            let counts = if block[3].is_array() {
                vec3(&block[3]).as_uvec3()
            } else {
                glam::UVec3::ONE
            };
            let size = vec3(&block[1]);
            let tiled = match block[4].as_str() {
                Some("fit") => false,
                Some("tile") => true,
                None => scene["tile_textures"] == true,
                Some(other) => panic!("unknown surface mapping {other}"),
            };
            for x in 0..counts.x {
                for y in 0..counts.y {
                    for z in 0..counts.z {
                        let first = vertices.len();
                        cube(
                            &mut vertices,
                            vec3(&block[0]) + size * Vec3::new(x as f32, y as f32, z as f32),
                            size,
                            tile,
                            i as u32,
                        );
                        if tiled {
                            surface::tile(&mut vertices[first..], size);
                        }
                    }
                }
            }
        }
    }
    connected::map(&scene, &ranges, &mut vertices);
    let world_count = (vertices.len() / 15) as i32;
    ranges.push(world_count);
    let shadow = world_count + 24;
    cube(
        &mut vertices,
        Vec3::new(-0.5, -0.01, -0.5),
        Vec3::new(1., 0.01, 1.),
        0,
        0,
    );
    for v in vertices[world_count as usize * 15..].chunks_mut(15) {
        v[3] = -1.;
    }
    let actors = scene["actors"].as_array().map(Vec::as_slice).unwrap_or(&[]);
    assert!(mats.len() + actors.len().div_ceil(16) <= 64);
    let timeline = swaps::Timeline::load(
        &scene,
        &args[2],
        std::path::Path::new(&args[1]).parent().unwrap(),
        actors,
        fps,
    );
    let mut draws = vec![];
    for (i, a) in actors.iter().enumerate() {
        let start = (vertices.len() / 15) as i32;
        if a["rig"] == "quadruped" {
            mob::mesh(&mut vertices, mats.len() + i / 16, a["cow"] == true)
        } else {
            rig::mesh(&mut vertices, a, mats.len() + i / 16);
        }
        for v in vertices[start as usize * 15..].chunks_exact_mut(15) {
            v[3] += (i % 4 * 64) as f32;
            v[4] += (i / 4 % 4 * 64) as f32;
        }
        armor::mesh(&mut vertices, a, mats.len());
        draws.push((start, (vertices.len() / 15) as i32 - start));
    }
    if let Some(z) = &mut scan {
        for v in (0..schematic_end).step_by(36) {
            z.label(v, format!("schematic box {}", v / 36));
        }
        for (i, &(start, count)) in draws.iter().enumerate() {
            let mut prev = None;
            for v in (start..start + count).step_by(3) {
                let id = vertices[v as usize * 15 + 14].to_bits() as usize;
                if prev != Some(id) {
                    z.label(
                        v as usize,
                        format!("actors[{i}].{}", vanish::joint(&actors[i], id)),
                    );
                    prev = Some(id);
                }
            }
        }
    }
    let mut brain = ai::Brain::new(&scene, actors);
    brain.blocks.mesh(&mut vertices, mats.len());
    let mut physics = physics::World::new(&scene, &mut vertices, actors, groups, mats.len());
    let catalog = items::build(
        &scene,
        std::path::Path::new(&args[1]).parent().unwrap(),
        &args[2],
        mats.len() + actors.len().div_ceil(16),
        &mut vertices,
    );
    let specs = scene["models"].as_array().map(Vec::as_slice).unwrap_or(&[]);
    let mut atlas = models::Atlas {
        first: mats.len() + actors.len().div_ceil(16) + catalog.len(),
        tiles: vec![],
    };
    let imports: Vec<_> = specs
        .iter()
        .enumerate()
        .map(|(i, spec)| {
            if let Some(z) = &mut scan {
                z.label(vertices.len() / 15, format!("models[{i}]"));
            }
            models::load(
                spec,
                std::path::Path::new(&args[1]).parent().unwrap(),
                &mut atlas,
                &mut vertices,
            )
        })
        .collect();
    unsafe {
        if checking {
            assert!(vertices.len() / 45 <= 0xffffff, "24-bit triangle ID limit");
        }
        let gl = egl::open(w, h);
        eprintln!("{}", gl.get_parameter_string(RENDERER));
        let effects = effects::Effects::load(&scene, &args[1]);
        let p = gl.create_program().unwrap();
        for (kind, src) in [
            (VERTEX_SHADER, include_str!("shaders/model_vertex.glsl")),
            (FRAGMENT_SHADER, include_str!("shaders/model_frag.glsl")),
        ] {
            let sh = gl.create_shader(kind).unwrap();
            let expanded = src
                .replace("#include get_light", include_str!("shaders/get_light.glsl"))
                .replace(
                    "#include lookup_texture",
                    include_str!("shaders/lookup_texture.glsl"),
                );
            let expanded = effects.inject(kind, expanded);
            let expanded = if checking {
                zfight::shader(kind, expanded)
            } else {
                expanded
            };
            gl.shader_source(sh, &format!("#version 330 core\n{expanded}"));
            gl.compile_shader(sh);
            assert!(
                gl.get_shader_compile_status(sh),
                "{}",
                gl.get_shader_info_log(sh)
            );
            gl.attach_shader(p, sh)
        }
        gl.link_program(p);
        assert!(
            gl.get_program_link_status(p),
            "{}",
            gl.get_program_info_log(p)
        );
        gl.use_program(Some(p));
        let mut liquids = water::Water::load(&scene);
        let mut painter = (!liquids.is_empty()).then(|| water::Painter::new(&gl));
        let vao = gl.create_vertex_array().unwrap();
        let vbo = gl.create_buffer().unwrap();
        gl.bind_vertex_array(Some(vao));
        gl.bind_buffer(ARRAY_BUFFER, Some(vbo));
        gl.buffer_data_u8_slice(
            ARRAY_BUFFER,
            std::slice::from_raw_parts(vertices.as_ptr().cast(), vertices.len() * 4),
            STATIC_DRAW,
        );
        for (name, n, o, int) in [
            ("aPosition", 3, 0, false),
            ("aTextureInfo", 4, 3, false),
            ("aTextureOffset", 3, 7, true),
            ("aColor", 4, 10, false),
            ("id", 1, 14, true),
        ] {
            let loc = gl.get_attrib_location(p, name).unwrap();
            gl.enable_vertex_attrib_array(loc);
            if int {
                gl.vertex_attrib_pointer_i32(loc, n, INT, 60, o * 4)
            } else {
                gl.vertex_attrib_pointer_f32(loc, n, FLOAT, false, 60, o * 4)
            }
        }
        let uniform = |s: &str| gl.get_uniform_location(p, s);
        let matrix = |s: &str, m: Mat4| {
            gl.uniform_matrix_4_f32_slice(uniform(s).as_ref(), false, &m.to_cols_array())
        };
        matrix(
            "perspectiveMatrix",
            Mat4::perspective_rh_gl(0.85, w as f32 / h as f32, 0.05, 500.),
        );
        gl.uniform_1_f32(uniform("lightLevel").as_ref(), 0.8);
        gl.uniform_1_f32(
            uniform("skyOffset").as_ref(),
            scene["sun"].as_f64().unwrap_or(1.) as f32,
        );
        gl.uniform_2_f32(uniform("lighting").as_ref(), 2., 15.);
        gl.uniform_4_f32_slice(uniform("colorMul[0]").as_ref(), &[1.; 40]);
        let target = TEXTURE_2D_ARRAY;
        gl.bind_texture(target, Some(gl.create_texture().unwrap()));
        gl.tex_image_3d(
            target,
            0,
            RGBA8 as i32,
            2048,
            2048,
            1,
            0,
            RGBA,
            UNSIGNED_BYTE,
            None,
        );
        for param in [TEXTURE_MAG_FILTER, TEXTURE_MIN_FILTER] {
            gl.tex_parameter_i32(target, param, NEAREST as i32)
        }
        for m in catalog.values() {
            gl.tex_sub_image_3d(
                target,
                0,
                (m.tile % 8 * 256) as i32,
                (m.tile / 8 * 256) as i32,
                0,
                m.side,
                m.side,
                1,
                RGBA,
                UNSIGNED_BYTE,
                PixelUnpackData::Slice(&m.pixels),
            );
        }
        for (i, data) in atlas.tiles.iter().enumerate() {
            let tile = atlas.first + i;
            gl.tex_sub_image_3d(
                target,
                0,
                (tile % 8 * 256) as i32,
                (tile / 8 * 256) as i32,
                0,
                256,
                256,
                1,
                RGBA,
                UNSIGNED_BYTE,
                PixelUnpackData::Slice(data),
            );
        }
        gl.enable(DEPTH_TEST);
        gl.viewport(0, 0, w, h);
        let bg = vec3(&scene["sky"]);
        gl.clear_color(bg.x, bg.y, bg.z, 1.);
        let mut cards = images::Images::new(&gl, &scene, &args[1], &effects);
        let tags = tags::Tags::new(
            &gl,
            &scene,
            std::path::Path::new(&args[1]).parent().unwrap(),
        );
        let mut soundtrack = audio::Mix::new(&scene, &args[1], &args[3], frames, fps);
        let mut movie = Command::new("ffmpeg")
            .args([
                "-loglevel",
                "error",
                "-n",
                "-f",
                "rawvideo",
                "-pixel_format",
                "rgba",
                "-video_size",
                &format!("{w}x{h}"),
                "-framerate",
                &fps.to_string(),
                "-i",
                "-",
                "-vf",
                "vflip",
                "-c:v",
                "libx264",
                "-crf",
                "17",
                "-pix_fmt",
                "yuv420p",
                "-movflags",
                "+faststart",
                soundtrack.video(),
            ])
            .stdin(Stdio::piped())
            .spawn()
            .unwrap();

        gl.uniform_1_i32(uniform("sunDepth").as_ref(), 2);
        let sun = sun::Sun::new(&gl, &scene["shadows"]);
        let mut painted = vec![None; mats.len()];
        let mut deaths = horizon::Deaths::default();
        let mut pixels = vec![0; (w * h * 4) as usize];
        let mut atmosphere = (scene["weather"].is_object()
            || scene["celestial"].is_object()
            || scene["skybox"].is_object()
            || scene["border"].is_object())
        .then(|| weather::Weather::new(w, h));
        if let Some(layer) = &mut atmosphere {
            layer.skybox =
                sky::Skybox::load(&scene, std::path::Path::new(&args[1]).parent().unwrap());
        }
        for frame in 0..frames {
            let t = frame as f32 / fps as f32;
            if let Some(w) = &mut physics {
                w.advance(&mut brain, actors, groups, frame, fps)
            }
            brain.frame(actors, frame, fps);
            let actors = brain.actors();
            let mut displaced;
            let actors = if let Some(w) = &physics {
                if w.has_dolls() || (0..actors.len()).any(|i| w.offset(i) != Vec3::ZERO) {
                    displaced = actors.to_vec();
                    for (i, a) in displaced.iter_mut().enumerate() {
                        let p = track(&a["position"], t) + w.offset(i);
                        a["position"] = serde_json::json!([[0, p.x, p.y, p.z]]);
                    }
                    w.render_poses(&mut displaced);
                    &displaced[..]
                } else {
                    actors
                }
            } else {
                actors
            };
            let rendered = deaths.frame(actors, t);
            let actors = rendered.as_ref();
            soundtrack.frame(&scene, actors, t);
            for (i, track) in timeline.skins.iter().enumerate() {
                if !track.changed(frame) {
                    continue;
                }
                let skin = track.at(frame);
                let tile = (mats.len() + i / 16) as i32;
                gl.tex_sub_image_3d(
                    target,
                    0,
                    tile % 8 * 256 + (i % 4 * 64) as i32,
                    tile / 8 * 256 + (i / 4 % 4 * 64) as i32,
                    0,
                    64,
                    64,
                    1,
                    RGBA,
                    UNSIGNED_BYTE,
                    PixelUnpackData::Slice(skin),
                );
            }
            // Trail cells own distinct atlas slots. Only upload a tile on contact.
            for cell in scene["trail_cells"].as_array().into_iter().flatten() {
                let slot = cell["slot"].as_u64().unwrap() as usize;
                if painted[slot].is_some() {
                    continue;
                }
                let actor = &actors[cell["actor"].as_u64().unwrap() as usize];
                if t < actor["appear"].as_f64().unwrap_or(0.) as f32
                    || t > actor["hide"].as_f64().unwrap_or(f64::INFINITY) as f32
                {
                    continue;
                }
                let delta = (track(&actor["position"], t) - vec3(&cell["center"])).abs();
                if delta.x <= 0.5 && delta.z <= 0.5 && delta.y <= 0.2 {
                    painted[slot] = Some((cell["tile"].as_u64().unwrap() as usize, frame));
                }
            }
            for (i, material) in timeline.materials.iter().enumerate() {
                let (source, fresh) = painted[i].map_or((material, false), |(tile, start)| {
                    (&timeline.materials[tile], start == frame)
                });
                let s = source.at(frame);
                if fresh || source.changed(frame) || s.animated() {
                    let data = s.sample(frame as f64 * 20. / fps as f64);
                    gl.tex_sub_image_3d(
                        target,
                        0,
                        (i % 8 * 256) as i32,
                        (i / 8 * 256) as i32,
                        0,
                        256,
                        256,
                        1,
                        RGBA,
                        UNSIGNED_BYTE,
                        PixelUnpackData::Slice(&data),
                    )
                }
            }
            for (spec, m) in specs.iter().zip(&imports) {
                m.update(&gl, spec, t, &mut vertices);
            }
            let pass = vanish::Pass {
                effects: &effects,
                gl: &gl,
                program: p,
                vertices: &vertices,
                time: t,
            };
            let pixel = &scene["pixel_shadow"];
            let circles = pixel == true || pixel.is_object();
            let mut footprints = Vec::new();
            if circles {
                let camera = track(&scene["camera"], t);
                gl.uniform_3_f32(uniform("shadowEye").as_ref(), camera.x, camera.y, camera.z);
                gl.uniform_1_i32(
                    uniform("softContact").as_ref(),
                    i32::from(pixel["mode"] == "horizon"),
                );
                for a in actors {
                    if t < a["appear"].as_f64().unwrap_or(0.) as f32
                        || t > a["hide"].as_f64().unwrap_or(f64::INFINITY) as f32
                        || a["pixel_shadow"] == false
                    {
                        continue;
                    }
                    let pos = track(&a["position"], t);
                    let width = a["shadow_width"]
                        .as_f64()
                        .unwrap_or(if a["rig"] == "quadruped" { 1.8 } else { 1.25 })
                        as f32
                        * a["scale"].as_f64().unwrap_or(1.) as f32;
                    if width > 0. && vanish::visibility(a, t) > 0. {
                        footprints.extend([pos.x, pos.y, pos.z, width * vanish::visibility(a, t)]);
                    }
                }
                assert!(
                    footprints.len() <= 256,
                    "pixel shadows support 64 visible actors"
                );
                gl.uniform_2_f32(
                    uniform("pixelStyle").as_ref(),
                    pixel["pixels"].as_u64().unwrap_or(16).clamp(4, 64) as f32,
                    pixel["opacity"].as_f64().unwrap_or(0.42).clamp(0., 1.) as f32,
                );
                if !footprints.is_empty() {
                    gl.uniform_4_f32_slice(uniform("feet[0]").as_ref(), &footprints);
                }
            }
            if scene["lens"].is_object() {
                matrix(
                    "perspectiveMatrix",
                    Mat4::perspective_rh_gl(lens::fov(&scene, t), w as f32 / h as f32, 0.05, 500.),
                );
            }
            gl.uniform_1_f32(uniform("skyOffset").as_ref(), lighting::daylight(&scene, t));
            lighting::bind(&gl, p, &scene, actors, t);
            for pass_id in &[-1, -2, -3, -4, 1, 2, 0] {
                let cast = *pass_id < 0;
                if (cast && -pass_id > sun.as_ref().map_or(0, |v| v.layers()))
                    || (*pass_id > 0 && !checking)
                {
                    continue;
                }
                if let Some(light) = &sun {
                    light.setup(&gl, p, &scene, t, *pass_id, w, h);
                }
                let audit = *pass_id > 0;
                if checking {
                    gl.uniform_1_i32(uniform("audit").as_ref(), (*pass_id).max(0));
                    gl.depth_func(if *pass_id == 2 { LEQUAL } else { LESS });
                    if audit {
                        gl.disable(DITHER);
                        gl.clear_color(0., 0., 0., 1.)
                    } else {
                        gl.enable(DITHER);
                        gl.clear_color(bg.x, bg.y, bg.z, 1.)
                    }
                }
                matrix("cameraMatrix", crate::lens::view(&scene, t));
                for (i, obj) in groups.iter().enumerate() {
                    let rot = track(&obj["rotation"], t) * std::f32::consts::PI / 180.;
                    matrix(
                        &format!("modelMatrix[{i}]"),
                        Mat4::from_translation(track(&obj["position"], t))
                            * Mat4::from_euler(glam::EulerRot::YXZ, rot.y, rot.x, rot.z),
                    )
                }
                gl.uniform_1_i32(
                    uniform("footCount").as_ref(),
                    if *pass_id == 0 {
                        (footprints.len() / 4) as i32
                    } else {
                        0
                    },
                );
                gl.clear(COLOR_BUFFER_BIT | DEPTH_BUFFER_BIT);
                for (obj, range) in groups.iter().zip(ranges.windows(2)) {
                    pass.draw(range[0], range[1] - range[0], obj, false)
                }
                for build in &builds {
                    build.draw(t, |first, count, m| {
                        matrix("modelMatrix[0]", m);
                        gl.draw_arrays(TRIANGLES, first, count);
                    });
                }
                gl.uniform_1_i32(uniform("footCount").as_ref(), 0);
                if !audit && sun.is_none() {
                    gl.enable(BLEND);
                    gl.blend_func(SRC_ALPHA, ONE_MINUS_SRC_ALPHA);
                    gl.depth_mask(false);
                    for a in actors {
                        if circles {
                            break;
                        }
                        if t < a["appear"].as_f64().unwrap_or(0.) as f32
                            || t > a["hide"].as_f64().unwrap_or(f64::INFINITY) as f32
                        {
                            continue;
                        }
                        let mut p = track(&a["position"], t);
                        p.y = 0.018;
                        let size = if a["rig"] == "quadruped" {
                            Vec3::new(1.6, 1., 2.1)
                        } else {
                            Vec3::new(1.4, 1., 1.)
                        };
                        matrix(
                            "modelMatrix[0]",
                            Mat4::from_translation(p)
                                * Mat4::from_scale(size * vanish::visibility(a, t)),
                        );
                        gl.draw_arrays(TRIANGLES, shadow, 6);
                    }
                    for (spec, m) in specs.iter().zip(&imports) {
                        if let Some(width) = spec["shadow"].as_f64() {
                            m.draw(spec, t, actors, |_, _, transform| {
                                let mut pos = transform.transform_point3(Vec3::ZERO);
                                pos.y = 0.018;
                                let size = width as f32 * vanish::visibility(spec, t);
                                matrix(
                                    "modelMatrix[0]",
                                    Mat4::from_translation(pos)
                                        * Mat4::from_scale(Vec3::new(size, 1., size * 0.8)),
                                );
                                gl.draw_arrays(TRIANGLES, shadow, 6);
                            });
                        }
                    }
                    gl.depth_mask(true);
                    gl.disable(BLEND);
                }
                if let Some(w) = &physics {
                    w.draw(|start, m| {
                        if w.spec_at(start)["image_only"] == true {
                            return;
                        }
                        if *pass_id == 1 {
                            scan.as_mut().unwrap().label(
                                start as usize,
                                format!("physics.blocks[{}]", w.block_index(start)),
                            );
                        }

                        gl.uniform_1_f32(uniform("flash").as_ref(), w.flash(start));
                        matrix("modelMatrix[0]", m);
                        pass.draw(start, 36, w.spec_at(start), false);
                    })
                }
                gl.uniform_1_f32(uniform("flash").as_ref(), 0.);
                let mut bi = 0;
                brain.blocks.draw(|first, count, base, part| {
                    if *pass_id == 1 {
                        scan.as_mut()
                            .unwrap()
                            .label(first as usize, format!("blocks[{bi}]"));
                    }
                    matrix("modelMatrix[0]", base);
                    matrix("modelMatrix[1]", part);
                    pass.draw(first, count, &scene["blocks"][bi], false);
                    bi += 1;
                });
                for (actor, (start, count)) in actors.iter().zip(&draws) {
                    if t < actor["appear"].as_f64().unwrap_or(0.) as f32
                        || t > actor["hide"].as_f64().unwrap_or(999.) as f32
                    {
                        continue;
                    }
                    let factor = vanish::rig_scale(actor, t);
                    if factor == 0. {
                        continue;
                    }
                    let root = track(&actor["position"], t);
                    let collapse = Mat4::from_translation(root)
                        * Mat4::from_scale(Vec3::splat(factor))
                        * Mat4::from_translation(-root);
                    let upload =
                        |i: usize, m: Mat4| matrix(&format!("modelMatrix[{i}]"), collapse * m);
                    if actor["rig"] == "quadruped" {
                        for (i, m) in mob::pose(actor, t).into_iter().enumerate() {
                            upload(i, m)
                        }
                    } else {
                        for (i, m) in rig::pose(actor, t).into_iter().enumerate() {
                            upload(i, m);
                        }
                    }
                    let dying = actor["_dying"] == true;
                    if dying {
                        gl.uniform_1_f32(uniform("hurtTint").as_ref(), 0.3);
                    }
                    pass.draw(*start, *count, actor, true);
                    if dying {
                        gl.uniform_1_f32(uniform("hurtTint").as_ref(), 0.0);
                    }
                }
                if !audit && !cast {
                    if let Some(w) = &physics {
                        gl.enable(BLEND);
                        gl.blend_func(SRC_ALPHA, ONE_MINUS_SRC_ALPHA);
                        gl.depth_mask(false);
                        let mul = uniform("colorMul[0]");
                        w.particles(track(&scene["camera"], t), |start, m, color| {
                            matrix("modelMatrix[0]", m);
                            gl.uniform_4_f32_slice(mul.as_ref(), &color);
                            gl.draw_arrays(TRIANGLES, start, 36);
                        });
                        gl.uniform_4_f32_slice(mul.as_ref(), &[1.; 4]);
                        gl.depth_mask(true);
                        gl.disable(BLEND);
                    }
                }
                for (spec, m) in specs.iter().zip(&imports) {
                    m.draw(spec, t, actors, |first, count, transform| {
                        matrix("modelMatrix[0]", transform);
                        pass.draw(first, count, spec, false);
                    });
                }
                if audit {
                    scan.as_mut().unwrap().capture(&gl, *pass_id);
                }
            }
            for view in [false, true] {
                if view {
                    if let Some(renderer) = &mut painter {
                        for liquid in &mut liquids {
                            liquid.advance(&scene, frame, fps, physics.as_ref());
                            renderer.draw(&gl, liquid, &scene, t);
                        }
                        gl.use_program(Some(p));
                        gl.bind_vertex_array(Some(vao));
                        gl.bind_buffer(ARRAY_BUFFER, Some(vbo));
                    }
                    if let Some(layer) = &mut atmosphere {
                        layer.capture(&gl);
                    }
                    if let Some(c) = &mut cards {
                        c.draw(&gl, p, &scene, actors, physics.as_ref(), &effects, t);
                    }
                    if let Some(tags) = &tags {
                        tags.draw(&gl, p, &scene, actors, &imports, &vertices, t);
                    }
                }
                let mut first = true;
                items::draw(&scene, actors, &catalog, t, view, |prop, m, transform| {
                    if view && first {
                        gl.uniform_1_i32(uniform("sunPass").as_ref(), 0);
                        gl.clear(DEPTH_BUFFER_BIT);
                        matrix("cameraMatrix", Mat4::IDENTITY);
                        first = false
                    }
                    matrix("modelMatrix[0]", transform);
                    pass.draw(m.start, m.count, prop, false);
                });
            }
            gl.read_pixels(
                0,
                0,
                w,
                h,
                RGBA,
                UNSIGNED_BYTE,
                PixelPackData::Slice(&mut pixels),
            );
            assert_eq!(gl.get_error(), NO_ERROR);
            if let Some(layer) = &atmosphere {
                layer.draw(&scene, t, &mut pixels);
            }
            screen::apply(&scene, t, &mut pixels);
            post::apply(&scene, t, &mut pixels);
            if let Some(z) = &mut scan {
                z.finish(&mut pixels, frame);
            }
            movie.stdin.as_mut().unwrap().write_all(&pixels).unwrap();
        }
        assert!(movie.wait().unwrap().success());
        soundtrack.finish();
        if let Some(z) = scan {
            z.report(&report, fps, frames);
        }
    }
}
