//! Small drawing toolkit on top of ViceHook's overlay (rectangles and text, coordinates 0..1 of
//! the window). Everything here is measured in *window heights*, so a square stays square on any
//! screen; `Ui` converts x by the window's aspect ratio.

use crate::hook::Hook;
use windows_sys::Win32::Foundation::RECT;
use windows_sys::Win32::UI::WindowsAndMessaging::{GetClientRect, GetForegroundWindow};

pub const PANEL_TOP: u32 = 0x151c26f2;
pub const PANEL_BOTTOM: u32 = 0x0a0e13f2;
pub const BG_SOFT: u32 = 0x0b0f1499;
pub const LINE: u32 = 0x2b3644ff;
pub const OFF: u32 = 0x1c2530ff;
pub const ACCENT: u32 = 0x2ee6c8ff;
pub const ON: u32 = 0x4cff9aff;
pub const WARN: u32 = 0xffb84cff;
pub const DANGER: u32 = 0xff5c5cff;
pub const TEXT: u32 = 0xe6edf3ff;
pub const DIM: u32 = 0x8b98a5ff;

/// Width over height of the game window (16:9 when it cannot be read).
pub fn aspect() -> f32 {
    unsafe {
        let hwnd = GetForegroundWindow();
        if !hwnd.is_null() {
            let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 };
            if GetClientRect(hwnd, &mut r) != 0 && r.bottom > 0 && r.right > 0 {
                return (r.right as f32 / r.bottom as f32).clamp(1.0, 4.0);
            }
        }
    }
    16.0 / 9.0
}

/// True when Windows shows its own cursor, so the menu does not draw a second one.
pub fn system_cursor() -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{CURSOR_SHOWING, CURSORINFO, GetCursorInfo};
    let mut c: CURSORINFO = unsafe { std::mem::zeroed() };
    c.cbSize = std::mem::size_of::<CURSORINFO>() as u32;
    unsafe { GetCursorInfo(&mut c) != 0 && c.flags & CURSOR_SHOWING != 0 }
}

/// Where drawing goes: ViceHook's overlay in the game, a recorder in tests.
pub trait Sink {
    fn rect(&self, x: f32, y: f32, w: f32, h: f32, c: u32);
    fn text(&self, s: &str, x: f32, y: f32, size: f32, c: u32, align: i32);
    /// A rounded rectangle fading top to bottom, or its outline when `line` > 0. Radius and line are
    /// in window heights. False when it cannot be drawn (the caller then uses plain rectangles).
    #[allow(clippy::too_many_arguments)]
    fn gradient(&self, x: f32, y: f32, w: f32, h: f32, top: u32, bottom: u32, radius: f32, line: f32) -> bool;
    /// `text` in one of ViceHook's fonts (2 bold condensed, 3 semibold semicondensed).
    #[allow(clippy::too_many_arguments)]
    fn text_font(&self, s: &str, x: f32, y: f32, size: f32, c: u32, align: i32, font: i32);
    /// A filled polygon. False when it cannot be drawn.
    fn poly(&self, _xy: &[[f32; 2]], _c: u32) -> bool {
        false
    }
    /// A texture made earlier.
    fn image(&self, id: i32, x: f32, y: f32, w: f32, h: f32, alpha: f32);
}

impl Sink for Hook {
    fn rect(&self, x: f32, y: f32, w: f32, h: f32, c: u32) {
        Hook::rect(self, x, y, w, h, c)
    }
    fn text(&self, s: &str, x: f32, y: f32, size: f32, c: u32, align: i32) {
        Hook::text(self, s, x, y, size, c, align)
    }
    fn gradient(&self, x: f32, y: f32, w: f32, h: f32, top: u32, bottom: u32, radius: f32, line: f32) -> bool {
        Hook::gradient(self, x, y, w, h, top, bottom, radius, line)
    }
    fn text_font(&self, s: &str, x: f32, y: f32, size: f32, c: u32, align: i32, font: i32) {
        Hook::text_font(self, s, x, y, size, c, align, font)
    }
    fn poly(&self, xy: &[[f32; 2]], c: u32) -> bool {
        Hook::poly(self, xy, c)
    }
    fn image(&self, id: i32, x: f32, y: f32, w: f32, h: f32, alpha: f32) {
        Hook::image(self, id, x, y, w, h, alpha)
    }
}

/// Average glyph width over text height, measured from the game's overlay font (a little generous,
/// so text that "fits" here also fits on screen).
pub const CHAR_W: f32 = 0.66;

pub fn text_w(s: &str, size: f32) -> f32 {
    s.chars().count() as f32 * size * CHAR_W
}

/// A rectangle in window heights.
#[derive(Clone, Copy, Debug)]
pub struct Area {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Area {
    pub fn right(&self) -> f32 {
        self.x + self.w
    }
    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }
}

pub struct Ui<'a> {
    sink: &'a dyn Sink,
    /// Window width in heights.
    pub a: f32,
}

/// A colour with its alpha replaced.
pub fn alpha(c: u32, a: u8) -> u32 {
    (c & 0xffff_ff00) | a as u32
}

impl<'a> Ui<'a> {
    pub fn new(h: &'a Hook) -> Self {
        Ui { sink: h, a: aspect() }
    }

    pub fn with(sink: &'a dyn Sink, a: f32) -> Self {
        Ui { sink, a }
    }

    pub fn rect(&self, x: f32, y: f32, w: f32, hh: f32, c: u32) {
        self.sink.rect(x / self.a, y, w / self.a, hh, c);
    }

    /// A filled rounded rectangle (square corners on an old ViceHook).
    pub fn round(&self, x: f32, y: f32, w: f32, hh: f32, r: f32, c: u32) {
        self.fade(x, y, w, hh, r, c, c);
    }

    /// The same, fading from `top` to `bottom`.
    #[allow(clippy::too_many_arguments)]
    pub fn fade(&self, x: f32, y: f32, w: f32, hh: f32, r: f32, top: u32, bottom: u32) {
        if w <= 0.0 || hh <= 0.0 {
            return;
        }
        let r = r.min(w / 2.0).min(hh / 2.0);
        if !self.sink.gradient(x / self.a, y, w / self.a, hh, top, bottom, r, 0.0) {
            self.rect(x, y, w, hh, top);
        }
    }

    /// A rounded outline.
    pub fn ring(&self, x: f32, y: f32, w: f32, hh: f32, r: f32, c: u32) {
        let r = r.min(w / 2.0).min(hh / 2.0);
        if !self.sink.gradient(x / self.a, y, w / self.a, hh, c, c, r, 0.0014) {
            self.outline(x, y, w, hh, 0.0012, c);
        }
    }

    /// Headline text in the condensed font. It runs narrower than `text`, so `fit` still holds.
    pub fn title(&self, s: &str, x: f32, y: f32, size: f32, c: u32, align: i32, max_w: f32) {
        let size = if text_w(s, size) > max_w { (size * max_w / text_w(s, size)).max(size * 0.5) } else { size };
        self.sink.text_font(s, x / self.a, y, size, c, align, 3);
    }

    pub fn image(&self, id: i32, x: f32, y: f32, w: f32, hh: f32) {
        self.image_a(id, x, y, w, hh, 1.0);
    }

    pub fn image_a(&self, id: i32, x: f32, y: f32, w: f32, hh: f32, alpha: f32) {
        self.sink.image(id, x / self.a, y, w / self.a, hh, alpha);
    }

    /// A filled polygon, nothing on an old ViceHook.
    pub fn poly(&self, p: &[[f32; 2]], c: u32) {
        let q: Vec<[f32; 2]> = p.iter().map(|[x, y]| [x / self.a, *y]).collect();
        self.sink.poly(&q, c);
    }

    /// A line of thickness `w`.
    pub fn line(&self, a: [f32; 2], b: [f32; 2], w: f32, c: u32) {
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let l = dx.hypot(dy).max(1e-6);
        let (nx, ny) = (-dy / l * w / 2.0, dx / l * w / 2.0);
        self.poly(&[[a[0] + nx, a[1] + ny], [b[0] + nx, b[1] + ny], [b[0] - nx, b[1] - ny], [a[0] - nx, a[1] - ny]], c);
    }

    /// The menu's mouse pointer: a white arrow with a dark edge, its tip at (`x`, `y`).
    pub fn pointer(&self, x: f32, y: f32) {
        const EDGE: [[f32; 2]; 7] = [[-0.0015, -0.0035], [-0.0015, 0.0290], [0.0060, 0.0225], [0.0100, 0.0325], [0.0160, 0.0300], [0.0118, 0.0205], [0.0215, 0.0200]];
        const FILL: [[f32; 2]; 7] = [[0.0, 0.0], [0.0, 0.0255], [0.0065, 0.0198], [0.0108, 0.0302], [0.0140, 0.0288], [0.0096, 0.0186], [0.0180, 0.0182]];
        let at = |p: [[f32; 2]; 7]| p.map(|[px, py]| [(x + px) / self.a, y + py]);
        if !self.sink.poly(&at(EDGE), 0x0b0f14ff) || !self.sink.poly(&at(FILL), TEXT) {
            self.round(x - 0.005, y - 0.005, 0.010, 0.010, 0.005, TEXT);
        }
    }

    /// `align`: 0 left, 1 centre, 2 right of `x`.
    pub fn text(&self, s: &str, x: f32, y: f32, size: f32, c: u32, align: i32) {
        self.sink.text(s, x / self.a, y, size, c, align);
    }

    /// Text that never runs wider than `max_w`: the size shrinks (down to 60 %), then it is cut with "..".
    pub fn fit(&self, s: &str, x: f32, y: f32, size: f32, c: u32, align: i32, max_w: f32) {
        let mut size = size;
        if text_w(s, size) > max_w {
            size = (size * max_w / text_w(s, size)).max(size * 0.6);
        }
        if text_w(s, size) <= max_w {
            return self.text(s, x, y, size, c, align);
        }
        let keep = ((max_w / (size * CHAR_W)) as usize).saturating_sub(2).max(1);
        let cut: String = s.chars().take(keep).collect();
        self.text(&format!("{cut}.."), x, y, size, c, align);
    }

    /// A centred card no wider than the window, and the area inside it.
    pub fn card(&self, w: f32, h: f32, top: f32) -> Area {
        let w = w.min(self.a - 0.04);
        let ar = Area { x: (self.a - w) / 2.0, y: top, w, h };
        self.panel(ar.x, ar.y, ar.w, ar.h);
        ar
    }

    pub fn outline(&self, x: f32, y: f32, w: f32, hh: f32, t: f32, c: u32) {
        self.rect(x, y, w, t, c);
        self.rect(x, y + hh - t, w, t, c);
        self.rect(x, y + t, t, hh - 2.0 * t, c);
        self.rect(x + w - t, y + t, t, hh - 2.0 * t, c);
    }

    /// A dark rounded card with a thin border.
    pub fn panel(&self, x: f32, y: f32, w: f32, hh: f32) {
        self.fade(x, y, w, hh, 0.022, PANEL_TOP, PANEL_BOTTOM);
        self.ring(x, y, w, hh, 0.022, LINE);
    }

    /// A stick square: crosshair, a dot at (`vx`, `vy`) with both in -1..1 and +1 meaning right/up.
    pub fn gimbal(&self, x: f32, y: f32, size: f32, vx: f32, vy: f32, label: &str) {
        self.round(x, y, size, size, size * 0.12, BG_SOFT);
        self.ring(x, y, size, size, size * 0.12, LINE);
        self.rect(x + size / 2.0 - 0.0005, y + 0.004, 0.001, size - 0.008, LINE);
        self.rect(x + 0.004, y + size / 2.0 - 0.0005, size - 0.008, 0.001, LINE);
        let (vx, vy) = (vx.clamp(-1.0, 1.0), vy.clamp(-1.0, 1.0));
        let d = (size * 0.09).max(0.008);
        let cx = x + size * (0.5 + vx * 0.5);
        let cy = y + size * (0.5 - vy * 0.5);
        let c = if vx.abs() > 0.97 || vy.abs() > 0.97 { WARN } else { ACCENT };
        // The dot stays inside the square at full deflection.
        let half = d / 2.0 + 0.002;
        let cx = cx.clamp(x + half, x + size - half);
        let cy = cy.clamp(y + half, y + size - half);
        self.round(cx - half, cy - half, 2.0 * half, 2.0 * half, half, alpha(c, 0x55));
        self.round(cx - d / 2.0, cy - d / 2.0, d, d, d / 2.0, c);
        if !label.is_empty() {
            self.text(label, x + size / 2.0, y + size + 0.004, 0.014, DIM, 1);
        }
    }

    /// A horizontal bar showing `v` (0..1), or from the middle when `bipolar` (v in -1..1).
    pub fn bar(&self, x: f32, y: f32, w: f32, hh: f32, v: f32, bipolar: bool, c: u32) {
        self.round(x, y, w, hh, hh / 2.0, OFF);
        if bipolar {
            let v = v.clamp(-1.0, 1.0);
            let mid = x + w / 2.0;
            if v >= 0.0 {
                self.rect(mid, y, w / 2.0 * v, hh, c);
            } else {
                self.rect(mid + w / 2.0 * v, y, -w / 2.0 * v, hh, c);
            }
            self.rect(mid - 0.0006, y - 0.002, 0.0012, hh + 0.004, DIM);
        } else {
            self.round(x, y, w * v.clamp(0.0, 1.0), hh, hh / 2.0, c);
        }
    }

    /// A small lit or dark box with a label inside, for switches and buttons.
    pub fn chip(&self, x: f32, y: f32, w: f32, hh: f32, on: bool, label: &str) {
        self.round(x, y, w, hh, 0.007, if on { alpha(ON, 0x40) } else { OFF });
        self.ring(x, y, w, hh, 0.007, if on { ON } else { LINE });
        self.text(label, x + w / 2.0, y + hh * 0.5 - 0.0085, 0.017, if on { ON } else { DIM }, 1);
    }
}

/// Collects what is drawn, in window fractions as ViceHook receives it. For layout tests.
#[cfg(test)]
pub struct Recorder {
    pub rects: std::cell::RefCell<Vec<(f32, f32, f32, f32)>>,
    /// (text, x, y, size, align) with x in window fractions.
    pub texts: std::cell::RefCell<Vec<(String, f32, f32, f32, i32)>>,
}

#[cfg(test)]
impl Recorder {
    pub fn new() -> Self {
        Recorder { rects: Default::default(), texts: Default::default() }
    }

    /// Everything drawn must lie inside `area` (window heights, given the window aspect `a`).
    /// Returns the first offender so a failing test says what ran over.
    pub fn outside(&self, a: f32, area: Area) -> Option<String> {
        let eps = 0.002;
        for &(x, y, w, h) in self.rects.borrow().iter() {
            let (x, w) = (x * a, w * a);
            if x < area.x - eps || y < area.y - eps || x + w > area.right() + eps || y + h > area.bottom() + eps {
                return Some(format!("rect x {x:.3} y {y:.3} w {w:.3} h {h:.3}"));
            }
        }
        for (s, x, y, size, align) in self.texts.borrow().iter() {
            let w = text_w(s, *size);
            let x = x * a;
            let (l, r) = match align {
                1 => (x - w / 2.0, x + w / 2.0),
                2 => (x - w, x),
                _ => (x, x + w),
            };
            if l < area.x - eps || r > area.right() + eps || *y < area.y - eps || y + size > area.bottom() + eps {
                return Some(format!("text '{s}' from {l:.3} to {r:.3} at y {y:.3} size {size:.3}"));
            }
        }
        None
    }
}

#[cfg(test)]
impl Sink for Recorder {
    fn rect(&self, x: f32, y: f32, w: f32, h: f32, _c: u32) {
        self.rects.borrow_mut().push((x, y, w, h));
    }
    fn text(&self, s: &str, x: f32, y: f32, size: f32, _c: u32, align: i32) {
        self.texts.borrow_mut().push((s.to_string(), x, y, size, align));
    }
    fn gradient(&self, x: f32, y: f32, w: f32, h: f32, _t: u32, _b: u32, _r: f32, _l: f32) -> bool {
        self.rects.borrow_mut().push((x, y, w, h));
        true
    }
    fn text_font(&self, s: &str, x: f32, y: f32, size: f32, c: u32, align: i32, _font: i32) {
        self.text(s, x, y, size, c, align);
    }
    fn image(&self, _id: i32, x: f32, y: f32, w: f32, h: f32, _alpha: f32) {
        self.rects.borrow_mut().push((x, y, w, h));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fit_shrinks_then_cuts() {
        let rec = Recorder::new();
        let ui = Ui::with(&rec, 1.78);
        ui.fit("short", 0.1, 0.1, 0.03, TEXT, 0, 1.0);
        ui.fit("a fairly long line of text that cannot fit", 0.1, 0.2, 0.03, TEXT, 0, 0.3);
        ui.fit("a fairly long line of text that cannot fit", 0.1, 0.3, 0.03, TEXT, 0, 0.12);
        let t = rec.texts.borrow();
        assert_eq!(t[0].3, 0.03); // fits as is
        assert!(t[1].3 < 0.03 && text_w(&t[1].0, t[1].3) <= 0.3 + 1e-4); // shrunk
        assert!(t[2].0.ends_with("..") && text_w(&t[2].0, t[2].3) <= 0.12 + 1e-4); // cut
    }

    #[test]
    fn the_recorder_really_catches_overflow() {
        let area = Area { x: 0.2, y: 0.1, w: 1.0, h: 0.5 };
        let rec = Recorder::new();
        let ui = Ui::with(&rec, 1.78);
        ui.text("inside", 0.3, 0.2, 0.02, TEXT, 0);
        ui.rect(0.3, 0.2, 0.5, 0.2, TEXT);
        assert_eq!(rec.outside(1.78, area), None);
        ui.text("a line that is much too long for this card to hold", 0.3, 0.2, 0.03, TEXT, 0);
        assert!(rec.outside(1.78, area).unwrap().contains("too long"));
        let rec = Recorder::new();
        let ui = Ui::with(&rec, 1.78);
        ui.rect(1.0, 0.2, 0.5, 0.2, TEXT); // runs past the right edge
        assert!(rec.outside(1.78, area).unwrap().contains("rect"));
        let rec = Recorder::new();
        let ui = Ui::with(&rec, 1.78);
        ui.text("right aligned", 0.3, 0.2, 0.03, TEXT, 2); // grows left past the card's edge
        assert!(rec.outside(1.78, area).is_some());
    }

    #[test]
    fn card_never_wider_than_the_window() {
        let rec = Recorder::new();
        let ui = Ui::with(&rec, 1.0);
        let ar = ui.card(1.14, 0.5, 0.1);
        assert!(ar.w <= 0.96 + 1e-4 && ar.x >= 0.0);
    }

    #[test]
    fn alpha_replaces_only_the_alpha_byte() {
        assert_eq!(alpha(0x11223344, 0x99), 0x11223399);
        assert_eq!(alpha(ACCENT, 0x55), 0x2ee6c855);
    }
}
