// Original 4-by-4 tile sheets for the two demo animals.
fn main() {
    for (file, coat, spot, trim, nose) in [
        ("sprout.png", 0xffc54e, 0x98481c, 0xffefaa, 0x77422b),
        ("puff.png", 0xff8eae, 0xce4c81, 0xffd3c1, 0x832954),
    ] {
        let mut buf = vec![0u8; 64 * 64 * 4];
        for cell in 0..10 {
            for y in 0i32..16 {
                for x in 0i32..16 {
                    let eye = (2 * x - 15).abs();
                    let ink = 0x231c36;
                    let patch = (x - 4).pow(2) + (y - 4).pow(2) < 10
                        || (x - 13).pow(2) + (y - 10).pow(2) < 13;
                    let c = match cell {
                        9 => nose,
                        0 => {
                            if y > 12 {
                                trim
                            } else if (x + y / 5 * 3) % 7 < 5 && y % 6 < 4 {
                                spot
                            } else {
                                coat
                            }
                        }
                        1 => {
                            if (x + y / 3 * 6) % 10 < 7 && y % 3 < 2 {
                                spot
                            } else {
                                coat
                            }
                        }
                        2 => {
                            if eye == 9 && y == 6 {
                                0xffffff
                            } else if (7..=11).contains(&eye) && (5..=8).contains(&y) {
                                ink
                            } else if eye >= 9 && (9..=10).contains(&y) {
                                0xff7463
                            } else if y < 2 && eye <= 5 {
                                spot
                            } else {
                                coat
                            }
                        }
                        3 => {
                            if patch {
                                spot
                            } else {
                                coat
                            }
                        }
                        4 => {
                            if eye <= 5 && (3..=7).contains(&y) {
                                nose
                            } else if eye <= 1 && (8..=10).contains(&y) || eye <= 7 && y == 11 {
                                ink
                            } else {
                                trim
                            }
                        }
                        5 => trim,
                        6 => {
                            if y >= 12 {
                                nose
                            } else if y >= 9 {
                                trim
                            } else {
                                coat
                            }
                        }
                        7 => {
                            if x < 4 || y < 4 {
                                spot
                            } else {
                                coat
                            }
                        }
                        _ => {
                            if eye < 10 && y > 2 {
                                0xff646f
                            } else {
                                coat
                            }
                        }
                    };
                    let i = 4 * ((cell / 4 * 16 + y) * 64 + cell % 4 * 16 + x) as usize;
                    buf[i..i + 4].copy_from_slice(&[(c >> 16) as u8, (c >> 8) as u8, c as u8, 255]);
                }
            }
        }
        let mut enc = png::Encoder::new(std::fs::File::create(file).unwrap(), 64, 64);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        enc.write_header().unwrap().write_image_data(&buf).unwrap();
    }
}
