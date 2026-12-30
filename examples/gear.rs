use std::io::Write;
fn main() {
    let mut z = zip::ZipWriter::new(std::fs::File::create("gear.zip").unwrap());
    for name in ["blade", "hammer"] {
        let mut p = vec![0u8; 32 * 32 * 4];
        for y in 0i32..32 {
            for x in 0i32..32 {
                let u = (2 * x - 31).abs() / 2;
                let mut color = 0;
                if u < 2 && y >= 8 && y < 31 {
                    color = if u == 1 {
                        0x241631
                    } else if y % 3 == 0 {
                        0xc25837
                    } else {
                        0x763249
                    }
                }
                if u < 3 && y >= 28 {
                    color = if y == 28 || y == 31 || u == 2 {
                        0x442347
                    } else {
                        0xffca40
                    }
                }
                if name == "blade" {
                    if y <= 20 && u <= 3 && u <= y / 2 {
                        color = if u == 3 || u == y / 2 {
                            0x11324b
                        } else if x == 14 {
                            0xcfffff
                        } else if x < 16 {
                            0x40fff3
                        } else if x == 16 {
                            0x047eae
                        } else {
                            0x10d2db
                        }
                    }
                    if u < 8 && (19..=22).contains(&(y + u / 4)) {
                        color = if u == 7 || y + u / 4 == 19 || y + u / 4 == 22 {
                            0x362047
                        } else if y + u / 4 == 20 {
                            0xffec78
                        } else {
                            0xfa823c
                        }
                    }
                    if u < 2 && (19..=22).contains(&y) {
                        color = if u == 1 { 0x58314f } else { 0x69ffed }
                    }
                } else if u < 13 && (3..=14).contains(&y) && u <= 10 + (y - 3).min(14 - y) {
                    color = if u == 12 || y == 3 || y == 14 || u == 7 {
                        0x19132f
                    } else if y == 4 {
                        0xffeba0
                    } else if u > 7 {
                        if y < 10 {
                            0xffae37
                        } else {
                            0xc44b27
                        }
                    } else if (y - 8).abs() + u <= 3 {
                        0xffef92
                    } else if y < 10 {
                        0xb570ff
                    } else {
                        0x7033ad
                    }
                }
                if color != 0 {
                    let i = ((y * 32 + x) * 4) as usize;
                    p[i..i + 4].copy_from_slice(&[
                        (color >> 16) as u8,
                        (color >> 8) as u8,
                        color as u8,
                        255,
                    ])
                }
            }
        }
        let mut data = vec![];
        let mut enc = png::Encoder::new(&mut data, 32, 32);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        enc.write_header().unwrap().write_image_data(&p).unwrap();
        z.start_file(
            format!("assets/custom/textures/items/{name}.png"),
            zip::write::FileOptions::default(),
        )
        .unwrap();
        z.write_all(&data).unwrap();
    }
    z.finish().unwrap();
}
