use super::*;
use gltf::animation::{util::ReadOutputs, Interpolation};
impl Model {
    pub(super) fn obj(
        &mut self,
        path: &Path,
        a: &mut Atlas,
        out: &mut Vec<f32>,
        tex: Option<usize>,
    ) {
        self.nodes.push(Node::new());
        let (meshes, materials) =
            tobj::load_obj(path, &tobj::GPU_LOAD_OPTIONS).expect("OBJ import");
        let materials = materials.expect("OBJ material library");
        let mut cache = std::collections::HashMap::new();
        for obj in meshes {
            let m = obj.mesh;
            let mat = m.material_id.map(|i| &materials[i]);
            let tile = tex
                .or_else(|| {
                    mat.and_then(|m| m.diffuse_texture.as_ref()).map(|p| {
                        *cache.entry(p).or_insert_with(|| {
                            a.add(
                                image::open(path.parent().unwrap().join(p))
                                    .expect("OBJ diffuse texture"),
                            )
                        })
                    })
                })
                .unwrap_or(a.first);
            let [r, g, b] = mat.and_then(|m| m.diffuse).unwrap_or([1.; 3]);
            for idx in m.indices {
                let i = idx as usize;
                let uv = if m.texcoords.is_empty() {
                    [0., 0.]
                } else {
                    [m.texcoords[2 * i], 1. - m.texcoords[2 * i + 1]]
                };
                self.emit(
                    out,
                    Vec3::from_slice(&m.positions[3 * i..]),
                    0,
                    tile,
                    uv,
                    [r, g, b, 1.],
                );
            }
        }
    }
    pub(super) fn gltf(
        &mut self,
        path: &Path,
        s: &Value,
        a: &mut Atlas,
        out: &mut Vec<f32>,
        tex: Option<usize>,
    ) {
        let (doc, buffers, images) = gltf::import(path).expect("glTF import");
        let get = |b: gltf::Buffer| Some(buffers[b.index()].0.as_slice());
        let mut slots = std::collections::HashMap::new();
        self.nodes = doc
            .nodes()
            .map(|n| {
                let (p, r, d) = n.transform().decomposed();
                Node {
                    pos: p.into(),
                    rot: Quat::from_array(r),
                    scale: d.into(),
                    name: n.name().unwrap_or("").into(),
                    ..Node::new()
                }
            })
            .collect();
        for n in doc.nodes() {
            for c in n.children() {
                self.nodes[c.index()].parent = Some(n.index());
            }
        }
        let scene = doc
            .default_scene()
            .or_else(|| doc.scenes().next())
            .expect("glTF needs a scene");
        let mut stack: Vec<_> = scene.nodes().collect();
        let mut visited = std::collections::HashSet::new();
        while let Some(n) = stack.pop() {
            assert!(visited.insert(n.index()), "cyclic glTF");
            stack.extend(n.children());
            let Some(mesh) = n.mesh() else { continue };
            let base = self.nodes.len() + self.bind.len();
            if let Some(skin) = n.skin() {
                let inv = skin
                    .reader(get)
                    .read_inverse_bind_matrices()
                    .map(|it| it.map(|x| Mat4::from_cols_array_2d(&x)).collect::<Vec<_>>())
                    .unwrap_or_else(|| vec![Mat4::IDENTITY; skin.joints().len()]);
                self.bind.extend(skin.joints().map(|j| j.index()).zip(inv));
            }
            for p in mesh.primitives() {
                assert_eq!(
                    p.mode(),
                    gltf::mesh::Mode::Triangles,
                    "triangulate before export"
                );
                let r = p.reader(get);
                let pos: Vec<_> = r.read_positions().expect("positions").collect();
                let idx: Vec<_> = r
                    .read_indices()
                    .map(|i| i.into_u32().collect())
                    .unwrap_or_else(|| (0..pos.len() as u32).collect());
                let mat = p.material().pbr_metallic_roughness();
                let factor = Vec4::from_array(mat.base_color_factor());
                let info = mat.base_color_texture();
                let uv: Vec<_> = r
                    .read_tex_coords(info.as_ref().map_or(0, |x| x.tex_coord()))
                    .map(|i| i.into_f32().collect())
                    .unwrap_or_default();
                let tile = tex
                    .or_else(|| {
                        info.map(|x| {
                            let id = x.texture().source().index();
                            *slots.entry(id).or_insert_with(|| {
                                let im = &images[id];
                                let rgba = match im.format {
                                    gltf::image::Format::R8G8B8A8 => im.pixels.clone(),
                                    gltf::image::Format::R8G8B8 => im
                                        .pixels
                                        .chunks_exact(3)
                                        .flat_map(|p| [p[0], p[1], p[2], 255])
                                        .collect(),
                                    gltf::image::Format::R8 => {
                                        im.pixels.iter().flat_map(|&p| [p, p, p, 255]).collect()
                                    }
                                    gltf::image::Format::R8G8 => im
                                        .pixels
                                        .chunks_exact(2)
                                        .flat_map(|p| [p[0], p[0], p[0], p[1]])
                                        .collect(),
                                    _ => panic!("use 8-bit base color images"),
                                };
                                a.add(image::DynamicImage::ImageRgba8(
                                    image::RgbaImage::from_raw(im.width, im.height, rgba).unwrap(),
                                ))
                            })
                        })
                    })
                    .unwrap_or(a.first);
                let colors: Vec<_> = r
                    .read_colors(0)
                    .map(|i| i.into_rgba_f32().collect())
                    .unwrap_or_default();
                let joints: Vec<_> = r
                    .read_joints(0)
                    .map(|i| i.into_u16().collect())
                    .unwrap_or_default();
                let weights: Vec<_> = r
                    .read_weights(0)
                    .map(|i| i.into_f32().collect())
                    .unwrap_or_default();
                for index in idx {
                    let i = index as usize;
                    let c = Vec4::from_array(colors.get(i).copied().unwrap_or([1.; 4])) * factor;
                    let rgb = c.truncate().powf(1. / 2.2);
                    self.emit(
                        out,
                        pos[i].into(),
                        n.index(),
                        tile,
                        uv.get(i).copied().unwrap_or_default(),
                        rgb.extend(c.w).to_array(),
                    );
                    if n.skin().is_some() && !joints.is_empty() {
                        let pt = self.points.last_mut().unwrap();
                        let total = weights[i].iter().sum::<f32>();
                        if total > 0. {
                            pt.joints = joints[i].map(|j| base + j as usize);
                            pt.weights = weights[i].map(|w| w / total);
                        }
                    }
                }
            }
        }
        if s["clip"] == false {
            return;
        }
        let anim = doc.animations().find(|an| match s["clip"].as_str() {
            Some(name) => an.name() == Some(name),
            None => an.index() == s["clip"].as_u64().unwrap_or(0) as usize,
        });
        if !s["clip"].is_null() {
            assert!(anim.is_some(), "unknown glTF clip");
        }
        if let Some(anim) = anim {
            for ch in anim.channels() {
                let mode = ch.sampler().interpolation();
                let r = ch.reader(get);
                let (kind, values): (char, Vec<Vec4>) = match r.read_outputs().unwrap() {
                    ReadOutputs::Translations(v) => {
                        ('t', v.map(|x| Vec3::from(x).extend(0.)).collect())
                    }
                    ReadOutputs::Scales(v) => ('s', v.map(|x| Vec3::from(x).extend(0.)).collect()),
                    ReadOutputs::Rotations(v) => {
                        ('r', v.into_f32().map(Vec4::from_array).collect())
                    }
                    _ => continue,
                };
                let keys: Vec<_> = r
                    .read_inputs()
                    .unwrap()
                    .enumerate()
                    .map(|(i, t)| {
                        (
                            t,
                            values[if mode == Interpolation::CubicSpline {
                                3 * i + 1
                            } else {
                                i
                            }],
                        )
                    })
                    .collect();
                self.duration = self.duration.max(keys.last().unwrap().0);
                self.channels.push(Channel {
                    node: ch.target().node().index(),
                    kind,
                    keys,
                    step: mode == Interpolation::Step,
                });
            }
        }
    }
}
