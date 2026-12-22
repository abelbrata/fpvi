//! The picture of an analog video link: grain, scan lines, a slow rolling band and now and then a
//! short burst of interference. Drawn over the game's picture, which itself stays as it is.

use crate::ui::Area;
use crate::ui::{self, Ui};

pub const LEVELS: [&str; 3] = ["Off", "Light", "Strong"];
pub const W: usize = 640;
pub const H: usize = 360;
/// Heights of the scan line picture: 4 rows a line, 240 lines like the real thing.
pub const LINES_H: usize = 960;
/// Pictures of grain, shown in random order.
pub const GRAINS: usize = 4;

/// The textures: grain, then the scan lines. None where ViceHook could not make one.
pub type Art = [Option<i32>; GRAINS + 1];

/// Seconds, for the animation.
pub fn now() -> f64 {
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    START.get_or_init(std::time::Instant::now).elapsed().as_secs_f64()
}

fn hash(n: u32) -> u32 {
    let n = (n ^ (n >> 16)).wrapping_mul(0x7feb352d);
    let n = (n ^ (n >> 15)).wrapping_mul(0x846ca68b);
    n ^ (n >> 16)
}

/// 0..1
fn rnd(n: u32) -> f32 {
    (hash(n) >> 8) as f32 / (1 << 24) as f32
}

/// Grain `n`, premultiplied BGRA: specks a few pixels wide, a few of them in colour.
pub fn grain(n: u32) -> Vec<u32> {
    let mut px = Vec::with_capacity(W * H);
    let mut seed = hash(n + 1);
    while px.len() < W * H {
        seed = seed.wrapping_add(0x9e3779b9);
        let r = hash(seed);
        let len = 1 + (r & 3) as usize;
        let a = rnd(seed ^ 0x55).powi(4) * 0.60;
        let v = if r & 0x10 != 0 { 255.0 } else { 0.0 };
        let mut c = [v; 3];
        if r >> 8 & 15 == 0 {
            c[(r >> 12) as usize % 3] = 255.0 - v;
        }
        let p = c.iter().enumerate().fold(((a * 255.0) as u32) << 24, |p, (i, c)| p | ((c * a) as u32) << (8 * i));
        px.extend(std::iter::repeat_n(p, len));
    }
    px.truncate(W * H);
    px
}

/// The dark gaps between the lines, 4 pixels wide.
pub fn lines() -> Vec<u32> {
    (0..LINES_H * 4).map(|i| [0, 0x18, 0x48, 0x18][i / 4 % 4] << 24).collect()
}

/// How strong the interference is at `t`, 0 most of the time.
fn burst(t: f64, level: i32) -> f32 {
    let slot = (t / 2.5) as u32;
    if rnd(slot ^ 0xb0b5) > if level > 1 { 0.55 } else { 0.25 } {
        return 0.0;
    }
    let (at, len) = (rnd(slot ^ 0x11) * 1.8, 0.12 + rnd(slot ^ 0x22) * 0.35);
    let k = ((t % 2.5) as f32 - at) / len;
    if (0.0..1.0).contains(&k) { (k * std::f32::consts::PI).sin() } else { 0.0 }
}

/// Draws it over `ar` at time `t`. `level` indexes `LEVELS`.
pub fn draw(ui: &Ui, ar: Area, art: &Art, t: f64, level: i32) {
    if level <= 0 {
        return;
    }
    let strong = level > 1;
    let frame = (t * 30.0) as u32;
    let pick = |k: u32| art[(frame as usize * 3 + hash(frame / 4 + k) as usize) % GRAINS];
    if let Some(id) = pick(0) {
        ui.image_a(id, ar.x, ar.y, ar.w, ar.h, if strong { 0.85 } else { 0.40 });
    }
    if let Some(id) = art[GRAINS] {
        ui.image_a(id, ar.x, ar.y, ar.w, ar.h, if strong { 0.9 } else { 0.5 });
    }
    // The band that rolls down.
    let h = ar.h * 0.16;
    let y = ar.y + (t / 7.0).fract() as f32 * (ar.h - h);
    let glow = ui::alpha(ui::TEXT, if strong { 0x16 } else { 0x0b });
    ui.fade(ar.x, y, ar.w, h / 2.0, 0.0, ui::alpha(glow, 0), glow);
    ui.fade(ar.x, y + h / 2.0, ar.w, h / 2.0, 0.0, glow, ui::alpha(glow, 0));
    // Interference: streaks, and torn bands of grain.
    let b = burst(t, level);
    let streaks = if strong { 3 } else { 1 } + (b * 14.0) as u32;
    for i in 0..streaks {
        let r = |k: u32| rnd(frame.wrapping_mul(64).wrapping_add(i * 4 + k));
        let w = ar.w * (0.03 + 0.22 * r(1) * (0.3 + b));
        let x = ar.x + (ar.w - w) * r(2);
        ui.rect(x, ar.y + ar.h * 0.995 * r(3), w, ar.h * 0.0025, ui::alpha(ui::TEXT, 0x30 + (r(0) * 96.0) as u8));
    }
    if b > 0.0 {
        for i in 0..3u32 {
            let r = |k: u32| rnd((frame / 2).wrapping_mul(32).wrapping_add(900 + i * 4 + k));
            let h = ar.h * (0.02 + 0.10 * r(0));
            if let Some(id) = pick(i + 1) {
                ui.image_a(id, ar.x, ar.y + (ar.h - h) * r(1), ar.w, h, b);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::Recorder;

    #[test]
    fn it_stays_in_its_area_and_off_means_nothing() {
        let art = [Some(1); GRAINS + 1];
        let ar = Area { x: 0.3, y: 0.2, w: 1.0, h: 0.5 };
        for level in 0..3 {
            for i in 0..600 {
                let rec = Recorder::new();
                draw(&Ui::with(&rec, 1.78), ar, &art, i as f64 / 30.0, level);
                assert_eq!(rec.outside(1.78, ar), None);
                assert_eq!(rec.rects.borrow().is_empty(), level == 0);
            }
        }
    }

    #[test]
    fn interference_is_short_and_rare() {
        for level in [1, 2] {
            let on = (0..60_000).filter(|i| burst(*i as f64 / 100.0, level) > 0.0).count();
            assert!((600..12_000).contains(&on), "{on}");
        }
    }

    #[test]
    fn pixels_are_premultiplied_and_never_solid() {
        for p in grain(0).into_iter().chain(lines()) {
            let a = p >> 24;
            assert!(a < 170 && (0..3).all(|i| p >> (8 * i) & 255 <= a), "{p:x}");
        }
        assert_eq!((grain(1).len(), lines().len()), (W * H, LINES_H * 4));
        assert_ne!(grain(0), grain(1));
    }
}
