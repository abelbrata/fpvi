//! Renders every drone of the menu's preview into one BMP and times it.
//!   cargo run --release --example preview -- out.bmp
use fpvi::{drones::DRONES, preview::{H, Preview, W}};

fn main() {
    let out = std::env::args().nth(1).expect("usage: preview <out.bmp>");
    let (cols, rows) = (3, 3);
    let mut sheet = vec![0x12171eu32; W * cols * H * rows];
    let mut p = Preview::default();
    let t = std::time::Instant::now();
    for n in 0..cols * rows {
        let s = [[0.0, 0.0, -1.0, 0.0], [0.6, 0.0, 0.0, 0.0], [0.0, 0.7, 0.3, 0.0], [0.0, 0.0, 0.0, 0.8], [0.0, 0.0, -0.5, 0.0], [-0.8, 0.3, 0.5, 0.0], [0.0, -0.6, 0.0, -0.5], [1.0, 1.0, 1.0, 1.0], [0.0, 0.0, 1.0, 0.0]][n];
        for _ in 0..40 { p.motion.update(0.03, Some(s)); }
        p.render(&DRONES[n % DRONES.len()]);
        for y in 0..H { for x in 0..W {
            let v = p.pixels[y * W + x];
            let d = &mut sheet[(n / cols * H + y) * W * cols + n % cols * W + x];
            let inv = 255 - (v >> 24);
            let ch = |s: u32| (v >> s & 255) + (*d >> s & 255) * inv / 255;
            *d = ch(16) << 16 | ch(8) << 8 | ch(0);
        } }
    }
    println!("{:.2} ms a frame (with compositing)", t.elapsed().as_secs_f32() * 1000.0 / 9.0);
    let t = std::time::Instant::now();
    for _ in 0..100 { p.motion.update(0.016, None); p.render(&DRONES[4]); }
    println!("{:.2} ms a frame", t.elapsed().as_secs_f32() * 10.0);
    let (w, h) = ((W * cols) as u32, (H * rows) as u32);
    let mut b = Vec::from(*b"BM");
    for v in [54 + w * h * 4, 0, 54, 40, w, (h as i32).wrapping_neg() as u32, 1 | 32 << 16, 0, w * h * 4, 2835, 2835, 0, 0] { b.extend(v.to_le_bytes()); }
    for v in sheet { b.extend((v | 0xff00_0000).to_le_bytes()); }
    std::fs::write(out, b).unwrap();
}
