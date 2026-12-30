// Original pixel-art skin for the rig example.
fn main() {
    draw(false);
    draw(true)
}
fn draw(mint: bool) {
    let mut buf = vec![0u8; 64 * 64 * 4];
    let mut rect = |x: usize, y: usize, w: usize, h: usize, c: u32| {
        for j in y..y + h {
            for i in x..x + w {
                let k = 4 * (j * 64 + i);
                buf[k..k + 4].copy_from_slice(&[(c >> 16) as u8, (c >> 8) as u8, c as u8, 255])
            }
        }
    };
    let ink = 0x10172e;
    let dark = 0x253658;
    let amber = 0xffa41c;
    let gold = 0xffdf62;
    let orange = 0xdc5a12;
    let teal = 0x45ffe0;
    let white = 0xfff4d8;
    let (amber, gold, orange, teal, dark, white) = if mint {
        (0x23e2c1, 0xb8fff8, 0x008caa, 0xff78df, 0x422469, 0xff86e3)
    } else {
        (amber, gold, orange, teal, dark, white)
    };
    rect(0, 0, 32, 16, amber);
    rect(0, 8, 32, 1, gold);
    rect(0, 14, 32, 2, orange);
    rect(8, 9, 8, 6, dark);
    rect(8, 10, 8, 4, ink);
    for x in [9, 13] {
        rect(x, 10, 2, 3, teal);
        rect(x, 10, 1, 1, white)
    }
    rect(11, 13, 2, 1, teal);
    for x in [2, 18] {
        rect(x, 10, 4, 4, dark);
        rect(x + 1, 11, 2, 2, teal)
    }
    rect(40, 8, 8, 1, gold);
    rect(32, 0, 32, 8, amber);
    rect(43, 6, 2, 2, gold);
    rect(16, 16, 24, 16, dark);
    rect(16, 21, 24, 7, amber);
    rect(16, 27, 24, 1, orange);
    rect(16, 29, 24, 2, ink);
    rect(21, 37, 6, 5, orange);
    rect(22, 37, 4, 4, dark);
    rect(23, 38, 2, 2, teal);
    rect(23, 45, 2, 2, gold);
    for (x, y) in [(40, 16), (32, 48)] {
        rect(x, y, 16, 16, dark);
        rect(x, y, 16, 7, amber);
        rect(x, y + 4, 16, 1, gold);
        rect(x, y + 7, 16, 1, orange);
        rect(x, y + 10, 16, 3, amber);
        rect(x, y + 13, 16, 1, teal);
        rect(x, y + 15, 16, 1, ink)
    }
    for (x, y) in [(0, 16), (16, 48)] {
        rect(x, y, 16, 16, dark);
        rect(x, y + 8, 16, 2, ink);
        rect(x + 4, y + 8, 4, 2, amber);
        rect(x, y + 12, 16, 4, ink);
        rect(x, y + 13, 16, 1, orange);
        rect(x, y + 15, 16, 1, white)
    }
    let mut enc = png::Encoder::new(
        std::fs::File::create(if mint { "mint.png" } else { "robot.png" }).unwrap(),
        64,
        64,
    );
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header().unwrap().write_image_data(&buf).unwrap();
}
