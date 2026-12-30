use std::io::Write;
fn main() {
    let mut zip = zip::ZipWriter::new(std::fs::File::create("neon.zip").unwrap());
    for (k, name) in ["prism", "stone", "stonebrick", "planks_oak", "cobblestone"]
        .iter()
        .enumerate()
    {
        let mut pixels = vec![];
        for y in 0..128i32 {
            for x in 0..128i32 {
                let edge = (x.min(127 - x)).min(y.min(127 - y));
                let a = (x - 64).abs() + (y - 64).abs();
                let color: u32 = match k {
                    0 => {
                        if a % 16 < 4 {
                            0xfc69e9
                        } else {
                            0x631687
                        }
                    }
                    1 => {
                        if edge < 2 {
                            0x7552b8
                        } else {
                            0x28183e
                        }
                    }
                    2 => {
                        if edge < 3 {
                            0xff6098
                        } else if a % 32 < 4 {
                            0xa73e94
                        } else {
                            0x572669
                        }
                    }
                    3 => {
                        if edge < 2 {
                            0x38dfef
                        } else if edge < 6 {
                            0x0c4e84
                        } else if a % 32 < 2 {
                            0x264476
                        } else {
                            0x151b49
                        }
                    }
                    _ => {
                        if edge < 6 {
                            0xffda9b
                        } else {
                            0xe54696
                        }
                    }
                };
                pixels.extend(&color.to_be_bytes()[1..]);
            }
        }
        let mut bytes = vec![];
        let mut enc = png::Encoder::new(&mut bytes, 128, 128);
        enc.set_color(png::ColorType::Rgb);
        enc.set_depth(png::BitDepth::Eight);
        enc.write_header()
            .unwrap()
            .write_image_data(&pixels)
            .unwrap();
        zip.start_file(
            format!("assets/minecraft/textures/block/{name}.png"),
            zip::write::FileOptions::default(),
        )
        .unwrap();
        zip.write_all(&bytes).unwrap();
    }
    zip.finish().unwrap();
}
