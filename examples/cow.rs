use std::fs::File;
fn save(name: &str, paint: impl Fn(usize, usize) -> u32) {
    let mut raw = vec![];
    for y in 0..64 {
        for x in 0..64 {
            let c = paint(x, y);
            raw.extend_from_slice(&[(c >> 16) as u8, (c >> 8) as u8, c as u8, 255])
        }
    }
    let mut e = png::Encoder::new(File::create(name).unwrap(), 64, 64);
    e.set_color(png::ColorType::Rgba);
    e.set_depth(png::BitDepth::Eight);
    e.write_header().unwrap().write_image_data(&raw).unwrap();
}
fn main() {
    let seed=633852686u32;
    println!("noise seed {seed}");
    let hash = |x: usize, y: usize| {
        let mut n = ((x as u32) * 89341 + (y as u32) * 31223) ^ seed;
        n = (n ^ (n >> 16)).wrapping_mul(0x7feb352d);
        n = (n ^ (n >> 15)).wrapping_mul(0x846ca68b);
        (n ^ (n >> 16)) as usize
    };
    for face in 0..3 {save(["noise.png","blank.png","sad.png"][face], |x, y| {
        let palette = [
            0x131431, 0x222153, 0x2c3292, 0x524bd4, 0xa855e5, 0xe952b3, 0x36dfdb, 0x68faed,
        ];
        if (8..16).contains(&x) && (9..15).contains(&y) {
            if face>0 {
 if [10,13].contains(&x)&&(10..12).contains(&y){return 0x72ffec;}
 if [11,12].contains(&x)&&y==13||face==2&&[10,13].contains(&x)&&y==14{return 0x78fff3;}
 return 0x0a1029;
 }
 if [10, 13].contains(&x) && (10..13).contains(&y) {
                return 0x72ffec;
            }
            if [11, 12].contains(&x) && y == 13 {
                return 0x78fff3;
            }
            return 0x0a1029;
        }
        let i = (hash(x / 4, y / 4) % 5 + hash(x / 2 + 44, y / 2) % 3 + hash(x, y) % 3).min(7);
        palette[i]
    });
    }save("cow.png", |x, y| {
        let cell = y / 16 * 4 + x / 16;
        let (x, y) = (x % 16, y % 16);
        let d = (2 * x as i32 - 15).abs();
        let black = 0x292334;
        let cream = 0xfff4dc;
        let patch =
            ((x as f32 * 0.65).cos() + (y as f32 * 0.52).sin() + ((x + y) as f32 * 0.45).cos())
                > 0.15;
        match cell {
            2 => {
                if (4..8).contains(&y) && d >= 7 && d <= 13 {
                    if d == 13 || y == 4 {
                        0xffffff
                    } else {
                        0x080718
                    }
                } else if d < 5 || y < 2 {
                    cream
                } else {
                    black
                }
            }
            3 => {
                if (4..8).contains(&y) && x < 4 {
                    if x == 3 || y == 4 {
                        cream
                    } else {
                        0x080718
                    }
                } else if x > 9 && y < 10 {
                    cream
                } else {
                    black
                }
            }
            4 => {
                if (5..10).contains(&y) && d >= 5 && d < 11 {
                    0x773b4e
                } else {
                    0xf79c9d
                }
            }
            5 => {
                if y > 12 {
                    0xd77880
                } else {
                    0xf79c9d
                }
            }
            6 => {
                if y > 11 {
                    black
                } else if y > 6 {
                    cream
                } else {
                    0x403647
                }
            }
            8 => {
                if d < 11 && y > 2 {
                    0xc47e83
                } else {
                    black
                }
            }
            9 => 0xdeb577,
            10 => 0x5c293a,
            _ => {
                if patch {
                    black
                } else {
                    cream
                }
            }
        }
    });
}
