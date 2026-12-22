//! What the mod draws: the radio setup wizard, the radio check, the menu and the flight HUD.
//! All sizes are in window heights (see `ui.rs`). Text goes through `Ui::fit`, and the tests at the
//! bottom draw every screen at several window shapes and fail if anything leaves its card.

use crate::calib::{Step, Wizard};
use crate::fpv::{self, Frame};
use crate::game::View;
use crate::menu::{Kind, MODES, Menu, TABS};
use crate::rc::{self, Device, Snapshot, Source};
use crate::ui::{self, Area, Ui};

pub fn source_name(s: &Source) -> String {
    match s {
        Source::Axis(a, inv) => format!("{}axis{a}", if *inv { "-" } else { "" }),
        Source::Button(b) => format!("button{b}"),
        Source::None => "none".into(),
    }
}

/// Button chips that lit while pressed, as many as fit in `w` x `h`. Returns how many were left out.
fn draw_buttons(ui: &Ui, x: f32, y: f32, w: f32, h: f32, count: u32, pressed: u32) -> u32 {
    let n = count.min(32);
    if n == 0 {
        ui.fit("no buttons on this device", x, y, 0.016, ui::DIM, 0, w);
        return 0;
    }
    let (s, gap) = (0.028, 0.004);
    let per_row = (((w + gap) / (s + gap)) as u32).clamp(1, 16);
    let rows = (((h + gap) / (s + gap)) as u32).max(1);
    let shown = n.min(per_row * rows);
    for b in 0..shown {
        let (col, row) = ((b % per_row) as f32, (b / per_row) as f32);
        ui.chip(x + col * (s + gap), y + row * (s + gap), s, s, pressed & (1 << b) != 0, &(b + 1).to_string());
    }
    n - shown
}

pub fn draw_wizard(ui: &Ui, w: &Wizard, dev: &Device, snap: &Snapshot, count: usize) {
    let ar = ui.card(1.14, 0.70, 0.15);
    let pad = 0.03;
    let inner = ar.w - 2.0 * pad;
    ui.title("Radio setup", ar.x + pad, ar.y + 0.020, 0.034, ui::TEXT, 0, inner * 0.36);
    ui.fit(&dev.label(), ar.right() - pad, ar.y + 0.032, 0.017, ui::DIM, 2, inner * 0.6);

    let (n, total) = w.progress();
    let seg = (inner - 6.0 * 0.008) / total as f32;
    for i in 0..total {
        let c = if i < n { ui::ON } else if i == n { ui::ACCENT } else { ui::OFF };
        ui.rect(ar.x + pad + i as f32 * (seg + 0.008), ar.y + 0.078, seg, 0.008, c);
    }
    ui.fit(w.step.prompt(), ar.x + pad, ar.y + 0.105, 0.028, ui::TEXT, 0, inner);
    let hold = w.moving().map_or(0.0, |(_, p)| p);
    ui.bar(ar.x + pad, ar.y + 0.152, inner, 0.010, hold, false, ui::ACCENT);
    if w.waiting_for_rest() {
        ui.fit("Bring the sticks back to rest...", ar.x + pad, ar.y + 0.168, 0.017, ui::WARN, 0, inner);
    }

    let by = ar.y + 0.21;
    let lw = (inner - 0.03) * 0.42;
    let lx = ar.x + pad;
    let rx = lx + lw + 0.03;
    let rw = ar.right() - pad - rx;

    // Left: what was found for each control.
    let rows = [
        (Step::Roll, "ROLL"),
        (Step::Pitch, "PITCH"),
        (Step::Throttle, "THROTTLE"),
        (Step::Yaw, "YAW"),
        (Step::Arm, "ARM"),
        (Step::Angle, "ANGLE"),
    ];
    for (i, (step, name)) in rows.iter().enumerate() {
        let y = by + i as f32 * 0.056;
        let found = w.found().iter().find(|(s, _)| s == step).map(|(_, src)| *src);
        let current = w.step == *step;
        ui.round(lx, y, lw, 0.048, 0.010, if current { ui::alpha(ui::ACCENT, 0x22) } else { ui::BG_SOFT });
        if current {
            ui.ring(lx, y, lw, 0.048, 0.010, ui::ACCENT);
        }
        ui.fit(name, lx + 0.02, y + 0.012, 0.022, if current { ui::TEXT } else { ui::DIM }, 0, lw * 0.5);
        let (txt, col) = match found {
            Some(src) => (source_name(&src), ui::ON),
            None if current => ("...".to_string(), ui::WARN),
            None => ("-".to_string(), ui::DIM),
        };
        ui.fit(&txt, lx + lw - 0.02, y + 0.012, 0.022, col, 2, lw * 0.38);
    }

    // Right: every axis live. Moving ones show amber, found ones green.
    ui.text("AXES", rx, by, 0.016, ui::DIM, 0);
    let moving = w.moving().map(|(s, _)| s);
    for a in 0..dev.axes.min(rc::AXES as u32) as usize {
        let y = by + 0.03 + a as f32 * 0.046;
        let (lo, hi) = dev.ranges[a];
        let frac = ((snap.axes[a] - lo) / (hi - lo).abs().max(1.0)).clamp(0.0, 1.0);
        let owner = w.found().iter().find(|(_, src)| matches!(src, Source::Axis(n, _) if *n == a)).map(|(s, _)| *s);
        let is_moving = matches!(moving, Some(Source::Axis(n, _)) if n == a);
        let color = if is_moving { ui::WARN } else if owner.is_some() { ui::ON } else { ui::ACCENT };
        let label = match owner {
            Some(Step::Roll) => "ROLL".to_string(),
            Some(Step::Pitch) => "PITCH".to_string(),
            Some(Step::Throttle) => "THR".to_string(),
            Some(Step::Yaw) => "YAW".to_string(),
            Some(Step::Arm) => "ARM".to_string(),
            Some(Step::Angle) => "ANGLE".to_string(),
            _ => format!("AXIS {a}"),
        };
        ui.fit(&label, rx, y + 0.004, 0.018, if owner.is_some() { ui::ON } else { ui::TEXT }, 0, 0.11);
        let bw = (rw - 0.12 - 0.08).max(0.1);
        ui.bar(rx + 0.12, y + 0.006, bw, 0.020, frac, false, color);
        ui.rect(rx + 0.12 + bw / 2.0 - 0.0006, y + 0.002, 0.0012, 0.028, ui::DIM);
        ui.fit(&format!("{:.0}", frac * 200.0 - 100.0), rx + rw, y + 0.004, 0.018, ui::DIM, 2, 0.07);
    }
    let by2 = by + 0.03 + 6.0 * 0.046 + 0.012;
    ui.text("BUTTONS", rx, by2, 0.016, ui::DIM, 0);
    let gy = by2 + 0.024;
    let left = draw_buttons(ui, rx, gy, rw, ar.bottom() - 0.07 - gy, dev.buttons, snap.buttons);
    if left > 0 {
        ui.fit(&format!("+{left} more"), rx + rw, by2, 0.016, ui::DIM, 2, 0.15);
    }

    let hint = if count > 1 {
        format!("Enter: confirm / skip     Tab: next device ({count} found)     Esc: cancel")
    } else {
        "Enter: confirm / skip step     Esc: cancel".to_string()
    };
    ui.fit(&hint, ar.x + ar.w / 2.0, ar.bottom() - 0.045, 0.017, ui::DIM, 1, inner);
}

/// After the wizard: the new mapping live, so the pilot can see every stick and switch work.
pub fn draw_radio_check(ui: &Ui, dev: &Device, snap: &Snapshot, ch: &[f32; rc::CHANNELS]) {
    let ar = ui.card(1.0, 0.64, 0.18);
    let pad = 0.03;
    let inner = ar.w - 2.0 * pad;
    ui.title("Radio check", ar.x + pad, ar.y + 0.020, 0.034, ui::TEXT, 0, inner * 0.36);
    ui.fit(&dev.label(), ar.right() - pad, ar.y + 0.032, 0.017, ui::DIM, 2, inner * 0.6);
    ui.fit("Saved. Move everything: it must follow.", ar.x + pad, ar.y + 0.066, 0.018, ui::DIM, 0, inner);

    let sw = 0.34f32.min(inner * 0.4);
    let gz = ((inner - sw - 0.12) / 2.0).clamp(0.12, 0.27);
    let gy = ar.y + 0.12;
    ui.gimbal(ar.x + pad, gy, gz, ch[3], ch[2], "");
    ui.fit("YAW / THROTTLE", ar.x + pad + gz / 2.0, gy + gz + 0.004, 0.014, ui::DIM, 1, gz + 0.04);
    let g2 = ar.x + pad + gz + 0.06;
    ui.gimbal(g2, gy, gz, ch[0], ch[1], "");
    ui.fit("ROLL / PITCH", g2 + gz / 2.0, gy + gz + 0.004, 0.014, ui::DIM, 1, gz + 0.04);

    let sx = ar.right() - pad - sw;
    ui.text("SWITCHES", sx, gy, 0.016, ui::DIM, 0);
    let names = ["AUX1 ARM", "AUX2 ANGLE", "AUX3", "AUX4", "AUX5", "AUX6"];
    let cw = (sw - 0.01) / 2.0;
    for (i, name) in names.iter().enumerate() {
        let (col, row) = ((i % 2) as f32, (i / 2) as f32);
        ui.chip(sx + col * (cw + 0.01), gy + 0.03 + row * 0.052, cw, 0.042, ch[4 + i] > 0.0, name);
    }
    let by = ar.bottom() - 0.145;
    ui.text("BUTTONS", ar.x + pad, by - 0.026, 0.016, ui::DIM, 0);
    draw_buttons(ui, ar.x + pad, by, inner, ar.bottom() - 0.07 - by, dev.buttons, snap.buttons);
    ui.fit("Enter or Esc: close", ar.x + ar.w / 2.0, ar.bottom() - 0.045, 0.017, ui::DIM, 1, inner);
}

/// The radio as the menu shows it, live.
pub struct RadioLive {
    pub dev: Device,
    pub snap: Snapshot,
    pub ch: [f32; rc::CHANNELS],
}

/// Rows the left column is laid out for; no tab has more (see `menu::MAX_ROWS`).
const ROWS: usize = crate::menu::MAX_ROWS;
const ROW_H: f32 = 0.056;

/// The menu's inner margin, and where its tabs and rows start below its top.
const PAD: f32 = 0.032;
const TABS_Y: f32 = 0.086;

/// Where tab `i` starts and how wide it is, in a row `inner` wide. A gap parts the ways to fly from the rest.
fn tab_x(inner: f32, i: usize) -> (f32, f32) {
    let gap = 0.026;
    let w = (inner - gap) / TABS.len() as f32;
    (w * i as f32 + if i >= MODES { gap } else { 0.0 }, w)
}

const ROWS_Y: f32 = 0.152;
const SLIDER_W: f32 = 0.15;
pub const MENU_W: f32 = 1.44;
pub const MENU_H: f32 = 0.70;
pub const MENU_TOP: f32 = 0.15;

/// The big button that starts it all, under the right column: x, y, w, h.
fn start_box(ar: Area) -> Area {
    let inner = ar.w - 2.0 * PAD;
    let x = ar.x + PAD + inner * 0.5 + 0.024;
    Area { x, y: ar.y + ROWS_Y + ROWS as f32 * ROW_H + 0.009, w: ar.right() - PAD - x, h: 0.070 }
}

/// Cuts `s` into lines no wider than `max_w`, at spaces.
fn wrap(s: &str, size: f32, max_w: f32) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    let mut cur = String::new();
    for word in s.split_whitespace() {
        let try_ = if cur.is_empty() { word.to_string() } else { format!("{cur} {word}") };
        if !cur.is_empty() && ui::text_w(&try_, size) > max_w {
            lines.push(std::mem::take(&mut cur));
            cur = word.to_string();
        } else {
            cur = try_;
        }
    }
    if !cur.is_empty() {
        lines.push(cur);
    }
    lines
}

/// The on/off switch: a pill with a knob that sits left (off) or right (on).
fn toggle(ui: &Ui, right: f32, y: f32, on: bool) {
    let (w, h) = (0.058, 0.028);
    let x = right - w;
    ui.round(x, y, w, h, h / 2.0, if on { ui::ACCENT } else { 0x323d4bff });
    let k = h - 0.008;
    ui.round(if on { x + w - k - 0.004 } else { x + 0.004 }, y + 0.004, k, k, k / 2.0, if on { DARK } else { ui::DIM });
}

/// A 0..10 bar with its value to the left.
fn slider(ui: &Ui, right: f32, y: f32, v: i32, text: &str) {
    let (w, h) = (SLIDER_W, 0.008);
    let x = right - w;
    let at = w * v.clamp(0, 10) as f32 / 10.0;
    ui.round(x, y + 0.010, w, h, h / 2.0, 0x323d4bff);
    ui.round(x, y + 0.010, at, h, h / 2.0, ui::ACCENT);
    let k = 0.018;
    ui.round(x + (at - k / 2.0).clamp(0.0, w - k), y + 0.005, k, k, k / 2.0, ui::TEXT);
    ui.text(text, x - 0.014, y + 0.001, 0.020, ui::TEXT, 2);
}

/// Dark text on an accent background.
const DARK: u32 = 0x0b0f14ff;

/// The logo as premultiplied BGRA (made by `tools/logo.py`).
pub static LOGO: &[u8] = include_bytes!("logo.bgra");
pub const LOGO_W: usize = 640;
pub const LOGO_H: usize = LOGO.len() / 4 / LOGO_W;

/// The menu's drone picture: a texture of it, or None when this ViceHook cannot show one.
#[derive(Default)]
pub struct DroneView {
    pub texture: Option<i32>,
    /// The FPVI logo, `LOGO_W` x `LOGO_H`. None: the name in letters.
    pub logo: Option<i32>,
    /// Shows the analog goggles over the drone, while they are being chosen.
    pub analog: Option<crate::analog::Art>,
    /// The best lap in the arena the menu shows.
    pub best: Option<f64>,
}

/// The chosen arena: its course from above, and the best lap.
fn draw_arena_panel(ui: &Ui, ar: Area, menu: &Menu, best: Option<f64>) {
    let ip = 0.018;
    let inner = ar.w - 2.0 * ip;
    let a = crate::race::arena(menu.value(crate::menu::Id::Arena));

    if menu.current().id == crate::menu::Id::Gates {
        // The gate instead of the course while its shape is chosen.
        let shape = menu.value(crate::menu::Id::Gates).clamp(0, crate::race::GATES.len() as i32 - 1);
        let (cx, cy, k) = (ar.x + ar.w / 2.0, ar.y + ar.h * 0.52, ar.h * 0.19);
        let color = 0xff5fb8ff;
        // The game's rings, as they stand in the world.
        let hoop = |x: f32, y: f32, r: f32| gate_art(ui, 2, (0.012 / (k * r)).min(0.4), color, false, &|[u, v]| Some([cx + (x + u * r) * k, cy - (y + v * r) * k]));
        match crate::race::beads(shape) {
            Some(b) => b.iter().for_each(|p| hoop(p[0], p[1], crate::race::BEAD * 0.9)),
            None => hoop(0.0, 0.0, 1.0),
        }
        if shape == 0 {
            for d in [0.0, 0.3] {
                for s in [-1.0, 1.0] {
                    ui.poly(&[[s * 0.4, d - 0.35], [0.0, d], [0.0, d - 0.16], [s * 0.4, d - 0.51]].map(|[x, y]| [cx + x * k, cy - y * k]), color);
                }
            }
        }
        let who = "Made of the game's own rings";
        ui.title(crate::race::GATES[shape as usize], ar.x + ip, ar.y + 0.012, 0.030, ui::TEXT, 0, inner);
        ui.fit(who, cx, ar.bottom() - 0.034, 0.0165, ui::DIM, 1, inner);
        return;
    }
    ui.title(a.name, ar.x + ip, ar.y + 0.012, 0.030, ui::TEXT, 0, inner * 0.72);
    ui.fit(a.kind, ar.right() - ip, ar.y + 0.020, 0.013, ui::ACCENT, 2, inner * 0.26);

    let p: Vec<[f32; 2]> = crate::race::places(a, [0.0, 0.0]).iter().map(|p| [p[0], p[1]]).collect();
    let (mut lo, mut hi) = ([f32::MAX; 2], [f32::MIN; 2]);
    for q in &p {
        for i in 0..2 {
            lo[i] = lo[i].min(q[i]);
            hi[i] = hi[i].max(q[i]);
        }
    }
    let spec_h = 0.052;
    let map = Area { x: ar.x + ip + 0.02, y: ar.y + 0.072, w: inner - 0.04, h: ar.h - spec_h - 0.110 };
    let k = (map.w / (hi[0] - lo[0]).max(1.0)).min(map.h / (hi[1] - lo[1]).max(1.0));
    let at = |q: [f32; 2]| [map.x + map.w / 2.0 + (q[0] - (lo[0] + hi[0]) / 2.0) * k, map.y + map.h / 2.0 - (q[1] - (lo[1] + hi[1]) / 2.0) * k];
    let mut length = 0.0;
    for (i, j) in crate::race::legs(p.len(), a.circuit) {
        ui.line(at(p[i]), at(p[j]), 0.0045, ui::alpha(ui::ACCENT, 0x70));
        length += (p[i][0] - p[j][0]).hypot(p[i][1] - p[j][1]);
    }
    for (i, q) in p.iter().enumerate() {
        let [x, y] = at(*q);
        let start = i == 0;
        let r = if start { 0.009 } else { 0.006 };
        ui.round(x - r, y - r, 2.0 * r, 2.0 * r, r, if start { ui::ON } else { ui::TEXT });
    }

    let y = ar.bottom() - spec_h - 0.004;
    ui.rect(ar.x + ip, y, inner, 0.0012, ui::LINE);
    let cells = [
        ("GATES", p.len().to_string()),
        ("LENGTH", format!("{length:.0} m")),
        ("COURSE", if a.circuit { "Laps" } else { "One run" }.to_string()),
        (if a.circuit { "BEST LAP" } else { "BEST RUN" }, best.map_or("-".into(), crate::race::clock)),
    ];
    for (i, (name, value)) in cells.iter().enumerate() {
        let (x, w) = (ar.x + ip + inner * 0.25 * i as f32, inner * 0.25);
        ui.fit(name, x, y + 0.009, 0.0115, ui::DIM, 0, w - 0.008);
        ui.fit(value, x, y + 0.024, 0.0165, ui::TEXT, 0, w - 0.008);
    }
}

/// The chosen drone, moving with the sticks, with its numbers.
fn draw_drone_panel(ui: &Ui, ar: Area, menu: &Menu, view: &DroneView, radio: Option<&RadioLive>) {
    let ip = 0.018;
    let inner = ar.w - 2.0 * ip;
    let n = menu.shown_drone();
    let d = crate::drones::get(n);
    let in_use = menu.value(crate::menu::Id::Drone(n as u8)) != 0;
    ui.title(d.name, ar.x + ip, ar.y + 0.012, 0.030, ui::TEXT, 0, inner * 0.72);
    let tag = if in_use { "IN USE" } else { "PREVIEW" };
    ui.fit(tag, ar.right() - ip, ar.y + 0.020, 0.013, if in_use { ui::ACCENT } else { ui::WARN }, 2, inner * 0.26);

    // The picture is 3:2 and fills the middle.
    let spec_h = 0.052;
    let (top, bottom) = (ar.y + 0.046, ar.bottom() - spec_h - 0.012);
    let h = (bottom - top).min(ar.w / 1.5);
    let w = h * 1.5;
    let (ix, iy) = (ar.x + (ar.w - w) / 2.0, top + (bottom - top - h) / 2.0);
    match view.texture {
        Some(t) => ui.image(t, ix, iy, w, h),
        None => ui.fit("The preview needs ViceHook 0.15 or newer", ar.x + ar.w / 2.0, iy + h / 2.0, 0.017, ui::DIM, 1, inner),
    }
    if let Some(art) = &view.analog {
        let area = Area { x: ar.x + ip, y: iy, w: inner, h };
        crate::analog::draw(ui, area, art, crate::analog::now(), menu.value(crate::menu::Id::Analog));
    }
    // The sticks that move it, in the lower corners.
    let g = (ar.w * 0.115).clamp(0.05, 0.078);
    let gy = bottom - g - 0.004;
    match radio {
        Some(r) => {
            ui.gimbal(ar.x + ip, gy, g, r.ch[3], r.ch[2], "");
            ui.gimbal(ar.right() - ip - g, gy, g, r.ch[0], r.ch[1], "");
        }
        None => ui.fit("Plug in a radio to move it", ar.x + ar.w / 2.0, bottom - 0.016, 0.014, ui::DIM, 1, inner),
    }

    // Numbers.
    let cells = [("MOTOR", d.motor.to_string()), ("PROP", format!("{} in", d.prop_inch)), ("BATTERY", d.battery.to_string()), ("SIZE", format!("{:.0} mm", d.wheelbase_mm()))];
    let widths = [0.31, 0.17, 0.32, 0.20];
    let y = ar.bottom() - spec_h - 0.004;
    ui.rect(ar.x + ip, y, inner, 0.0012, ui::LINE);
    let mut x = ar.x + ip;
    for ((name, value), share) in cells.iter().zip(widths) {
        let w = inner * share;
        ui.fit(name, x, y + 0.009, 0.0115, ui::DIM, 0, w - 0.008);
        ui.fit(value, x, y + 0.024, 0.0165, ui::TEXT, 0, w - 0.008);
        x += w;
    }
}

/// The radio: both sticks, the switches and the buttons.
fn draw_radio_panel(ui: &Ui, ar: Area, radio: Option<&RadioLive>) {
    let Area { x: rx, y: top, w: rw, h: rh } = ar;
    let ip = 0.018;
    ui.title("Live radio", rx + ip, top + 0.012, 0.026, ui::TEXT, 0, rw * 0.34);
    let Some(r) = radio else {
        ui.fit("No radio found", rx + rw / 2.0, top + rh / 2.0 - 0.03, 0.026, ui::WARN, 1, rw - 2.0 * ip);
        ui.fit("Plug it in, set USB mode to Joystick", rx + rw / 2.0, top + rh / 2.0 + 0.008, 0.017, ui::DIM, 1, rw - 2.0 * ip);
        return;
    };
    ui.fit(&r.dev.label(), rx + rw - ip, top + 0.019, 0.013, ui::DIM, 2, rw * 0.58);
    let gz = ((rw - 2.0 * ip - 0.04) / 2.0).clamp(0.08, 0.17);
    let gy = top + 0.05;
    let gx = rx + (rw - 2.0 * gz - 0.04) / 2.0;
    ui.gimbal(gx, gy, gz, r.ch[3], r.ch[2], "");
    ui.fit("YAW / THR", gx + gz / 2.0, gy + gz + 0.004, 0.013, ui::DIM, 1, gz + 0.03);
    ui.gimbal(gx + gz + 0.04, gy, gz, r.ch[0], r.ch[1], "");
    ui.fit("ROLL / PITCH", gx + gz + 0.04 + gz / 2.0, gy + gz + 0.004, 0.013, ui::DIM, 1, gz + 0.03);
    let sy = gy + gz + 0.03;
    let names = ["ARM", "ANGLE", "AUX3", "TURTLE", "AUX5", "AUX6"];
    let cw = (rw - 2.0 * ip - 0.02) / 3.0;
    for (i, name) in names.iter().enumerate() {
        let (col, row) = ((i % 3) as f32, (i / 3) as f32);
        ui.chip(rx + ip + col * (cw + 0.01), sy + row * 0.04, cw, 0.032, r.ch[4 + i] > 0.0, name);
    }
    let by = sy + 0.088;
    let left = (top + rh - 0.012) - by;
    if left > 0.03 {
        let more = draw_buttons(ui, rx + ip, by, rw - 2.0 * ip, left, r.dev.buttons, r.snap.buttons);
        if more > 0 {
            ui.fit(&format!("+{more}"), rx + rw - ip, by + left - 0.02, 0.014, ui::DIM, 2, 0.1);
        }
    }
}

/// What the mouse points at in the menu.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Hit {
    Nothing,
    Tab(usize),
    /// A row; `back` on the `<` side of a choice, `slide` the value under the mouse on a slider's bar.
    Row { n: usize, back: bool, slide: Option<i32> },
    Close,
    Fly,
    /// The big button.
    Start,
}

/// Finds what is at (`x`, `y`), in window heights, on a window `a` heights wide. Same measures as `draw_menu`.
pub fn menu_hit(a: f32, menu: &Menu, x: f32, y: f32) -> Hit {
    let w = MENU_W.min(a - 0.04);
    let (lx, inner) = ((a - w) / 2.0 + PAD, w - 2.0 * PAD);
    if x < lx || x >= lx + inner {
        return Hit::Nothing;
    }
    let dy = y - MENU_TOP;
    if (TABS_Y..TABS_Y + 0.044).contains(&dy) {
        for i in 0..TABS.len() {
            let (at, w) = tab_x(inner, i);
            if (at..at + w).contains(&(x - lx)) {
                return Hit::Tab(i);
            }
        }
    }
    let b = start_box(Area { x: (a - w) / 2.0, y: MENU_TOP, w, h: MENU_H });
    if (b.x..b.right()).contains(&x) && (b.y..b.bottom()).contains(&y) {
        return Hit::Start;
    }
    if (MENU_H - 0.060..MENU_H - 0.020).contains(&dy) {
        return match ((x - lx) / inner * 5.0) as usize {
            3 => Hit::Close,
            4 => Hit::Fly,
            _ => Hit::Nothing,
        };
    }
    let lw = inner * 0.5;
    let n = (dy - ROWS_Y) / ROW_H;
    let rows = menu.rows();
    if x >= lx + lw || n < 0.0 || n as usize >= rows.len() {
        return Hit::Nothing;
    }
    let n = n as usize;
    let from_right = lx + lw - 0.016 - x;
    let (mut back, mut slide) = (false, None);
    match rows[n].kind() {
        Kind::Choice => {
            // The text is a little narrower than text_w says, so its middle is right of the half.
            let tw = ui::text_w(&format!("<  {}  >", rows[n].text()), 0.020).min(lw * 0.46);
            back = from_right > tw * 0.45 && from_right < tw + 0.01;
        }
        Kind::Slider if from_right > -0.012 && from_right < SLIDER_W + 0.012 => {
            slide = Some(((1.0 - from_right / SLIDER_W) * 10.0).round().clamp(0.0, 10.0) as i32);
        }
        _ => {}
    }
    Hit::Row { n, back, slide }
}

pub fn draw_menu(ui: &Ui, menu: &Menu, flying: bool, radio: Option<&RadioLive>, drone: &DroneView) {
    let ar = ui.card(MENU_W, MENU_H, MENU_TOP);
    let pad = PAD;
    let inner = ar.w - 2.0 * pad;
    let lx = ar.x + pad;

    // Header: the name, and whether the drone flies.
    match drone.logo {
        Some(t) => {
            let w = 0.340f32.min(inner * 0.6);
            let h = w * LOGO_H as f32 / LOGO_W as f32;
            ui.image(t, lx - 0.006, ar.y + 0.045 - h / 2.0, w, h);
        }
        None => ui.title("FPVI", lx, ar.y + 0.020, 0.044, ui::TEXT, 0, inner * 0.3),
    }
    let (state, sc) = if flying { ("PAUSED", ui::WARN) } else { ("ON FOOT", ui::DIM) };
    let sw = ui::text_w(state, 0.015) + 0.044;
    let sx = ar.right() - pad - sw;
    ui.round(sx, ar.y + 0.029, sw, 0.030, 0.015, ui::alpha(sc, 0x24));
    ui.round(sx + 0.013, ar.y + 0.040, 0.008, 0.008, 0.004, sc);
    ui.text(state, sx + 0.029, ar.y + 0.0365, 0.015, sc, 0);

    // Tabs: pills in two tracks, the ways to fly and the settings for all of them.
    let ty = ar.y + TABS_Y;
    let (modes_w, rest) = (tab_x(inner, MODES - 1), tab_x(inner, MODES).0);
    ui.round(lx, ty, modes_w.0 + modes_w.1, 0.044, 0.022, 0x0a0e13cc);
    ui.round(lx + rest, ty, inner - rest, 0.044, 0.022, 0x0a0e1380);
    for (i, name) in TABS.iter().enumerate() {
        let (x, tw) = tab_x(inner, i);
        let x = lx + x;
        let sel = i == menu.tab;
        if sel {
            ui.fade(x + 0.004, ty + 0.004, tw - 0.008, 0.036, 0.018, 0x46f5d9ff, 0x22c9aeff);
        }
        ui.fit(name, x + tw / 2.0, ty + 0.0125, 0.019, if sel { DARK } else if i < MODES { ui::TEXT } else { ui::DIM }, 1, tw - 0.02);
    }

    // Left column: the rows of this tab.
    let top = ar.y + ROWS_Y;
    let lw = inner * 0.5;
    let rh = ROW_H - 0.007;
    for (i, it) in menu.rows().iter().enumerate() {
        let y = top + i as f32 * ROW_H;
        let sel = i == menu.sel;
        let off = it.id == crate::menu::Id::Radio && flying;
        if sel {
            ui.fade(lx, y, lw, rh, 0.012, 0x2ee6c838, 0x2ee6c822);
            ui.ring(lx, y, lw, rh, 0.012, ui::ACCENT);
        } else {
            ui.round(lx, y, lw, rh, 0.012, 0x1c2530aa);
        }
        let ty = y + (rh - 0.021) / 2.0 - 0.001;
        ui.fit(it.label, lx + 0.018, ty, 0.021, if off { ui::DIM } else { ui::TEXT }, 0, lw * 0.5);
        let right = lx + lw - 0.016;
        if off {
            ui.fit("Land first", right, ty, 0.019, ui::DIM, 2, lw * 0.4);
            continue;
        }
        match it.kind() {
            Kind::Toggle => toggle(ui, right, y + (rh - 0.028) / 2.0, it.value != 0),
            Kind::Slider => slider(ui, right, ty, it.value, &it.text()),
            Kind::Choice => {
                let t = if sel { format!("<  {}  >", it.text()) } else { it.text() };
                ui.fit(&t, right, ty, 0.020, if sel { ui::ACCENT } else { ui::TEXT }, 2, lw * 0.46);
            }
            Kind::Pick if it.value == 0 && !sel => {}
            Kind::Action | Kind::Pick => {
                // A button: filled for the main action and the drone in use.
                let t = it.text();
                let w = (ui::text_w(&t, 0.017) + 0.030).min(lw * 0.4);
                let main = it.kind() == Kind::Pick && it.value != 0;
                let (bg, fg) = if main { (ui::ACCENT, DARK) } else { (0x323d4bff, ui::TEXT) };
                ui.round(right - w, y + (rh - 0.031) / 2.0, w, 0.031, 0.0155, bg);
                ui.fit(&t, right - w / 2.0, y + (rh - 0.017) / 2.0 - 0.001, 0.017, fg, 1, w - 0.016);
            }
        }
    }
    // What the selected row does.
    let panel_h = ROWS as f32 * ROW_H - 0.007;
    let hint_y = top + panel_h + 0.016;
    for (n, line) in wrap(menu.current().hint(), 0.0165, lw).iter().take(3).enumerate() {
        ui.fit(line, lx, hint_y + n as f32 * 0.025, 0.0165, ui::DIM, 0, lw);
    }

    // The way in: one big button, the same on every tab.
    let b = start_box(ar);
    let (_, label) = menu.start();
    let (hi, lo) = if label.starts_with("START") { (0x46f5d9ff, 0x22c9aeff) } else { (0xffc96bff, 0xf0a030ff) };
    ui.fade(b.x, b.y, b.w, b.h, 0.018, hi, lo);
    let kw = ui::text_w("SPACE", 0.0135) + 0.022;
    ui.title(label, b.x + (b.w - kw - 0.018) / 2.0, b.y + 0.016, 0.036, DARK, 1, b.w - kw - 0.06);
    ui.round(b.right() - kw - 0.018, b.y + 0.021, kw, 0.028, 0.007, ui::alpha(DARK, 0x30));
    ui.fit("SPACE", b.right() - kw / 2.0 - 0.018, b.y + 0.0278, 0.0135, DARK, 1, kw);

    // Right column: the drone where it is chosen and flown, the radio elsewhere.
    let right = Area { x: lx + lw + 0.024, y: top, w: inner - lw - 0.024, h: panel_h };
    ui.fade(right.x, right.y, right.w, right.h, 0.016, 0x1b2430ff, 0x0d1218ff);
    ui.ring(right.x, right.y, right.w, right.h, 0.016, ui::LINE);
    if menu.tab == crate::menu::TAB_RACE {
        draw_arena_panel(ui, right, menu, drone.best);
    } else if menu.shows_drone() {
        draw_drone_panel(ui, right, menu, drone, radio);
    } else {
        draw_radio_panel(ui, right, radio);
    }

    // Keys.
    let fy = ar.bottom() - 0.054;
    let cell = inner / 5.0;
    let fly = if flying { "Land" } else { "Take off" };
    for (i, (key, what)) in [("CLICK", "Select"), ("WHEEL", "Move"), ("Q E", "Tabs"), ("ESC", "Close"), ("CTRL+ALT+F", fly)].iter().enumerate() {
        let x = lx + cell * i as f32;
        let size = if cell < 0.24 { 0.010 } else { 0.0135 };
        let kw = ui::text_w(key, size) + 0.018;
        ui.round(x, fy, kw, 0.028, 0.007, ui::OFF);
        ui.ring(x, fy, kw, 0.028, 0.007, ui::LINE);
        ui.text(key, x + kw / 2.0, fy + 0.013 - size / 2.0, size, ui::DIM, 1);
        ui.fit(what, x + kw + 0.010, fy + 0.0055, 0.016, ui::TEXT, 0, cell - kw - 0.014);
    }
}

/// Where a point of the world is on screen: x and y in window heights, and metres ahead of the camera.
pub fn project(c: &fpv::Camera, fov: f32, a: f32, p: [f32; 3]) -> Option<([f32; 2], f32)> {
    let [x, y, z] = to_camera(c, p);
    let k = 0.5 / (fov.to_radians() / 2.0).tan();
    (z > 0.3).then(|| ([a / 2.0 + x / z * k, 0.5 - y / z * k], z))
}

/// Right, up and ahead of the camera.
fn to_camera(c: &fpv::Camera, p: [f32; 3]) -> [f32; 3] {
    let d = [p[0] - c.position[0], p[1] - c.position[1], p[2] - c.position[2]];
    let dot = |v: [f32; 3]| d[0] * v[0] + d[1] * v[1] + d[2] * v[2];
    [dot(c.right), dot(c.up), dot(c.forward)]
}

/// Points at something: a label on it, or an arrow at the edge towards it when it is out of view.
fn draw_pointer(ui: &Ui, c: &fpv::Camera, fov: f32, p: [f32; 3], label: &str, color: u32, tag: bool) {
    let seen = project(c, fov, ui.a, p).filter(|([x, y], _)| (0.06..ui.a - 0.06).contains(x) && (0.12..0.86).contains(y));
    if let Some(([x, y], _)) = seen {
        if !tag {
            return;
        }
        ui.fit(label, x, (y - 0.055).max(0.10), 0.018, color, 1, 0.2);
        return;
    }
    let [x, y, _] = to_camera(c, p);
    let l = x.hypot(y).max(1e-3);
    // Straight behind: turn round, so point down.
    let (dx, dy) = if x.hypot(y) < 0.01 { (0.0, 1.0) } else { (x / l, -y / l) };
    let (cx, cy) = (ui.a / 2.0 + dx * 0.24, 0.48 + dy * 0.24);
    let (sx, sy) = (-dy, dx);
    ui.poly(&[[cx + dx * 0.035, cy + dy * 0.035], [cx + sx * 0.020, cy + sy * 0.020], [cx - sx * 0.020, cy - sy * 0.020]], color);
    ui.fit(label, cx - dx * 0.03, cy - dy * 0.03 - 0.009, 0.018, color, 1, 0.2);
}

/// The keys that matter now, under the box at the top.
fn key_pill(ui: &Ui, text: &str, y: f32) {
    let w = (ui::text_w(text, 0.016) + 0.040).min(ui.a * 0.34);
    ui.round((ui.a - w) / 2.0, y, w, 0.030, 0.015, ui::BG_SOFT);
    ui.fit(text, ui.a / 2.0, y + 0.0065, 0.016, ui::TEXT, 1, w - 0.02);
}

/// The drone lies on its back: what to press, or that it is being flipped.
pub fn draw_turtle(ui: &Ui, flipping: bool) {
    let (title, text, color) = if flipping {
        ("TURTLE MODE", "Flipping over. Hold a stick to choose the side, T stops", ui::ACCENT)
    } else {
        ("UPSIDE DOWN", "T flips it over (turtle mode), R starts again", ui::WARN)
    };
    let w = 0.66f32.min(ui.a * 0.8);
    let x = (ui.a - w) / 2.0;
    ui.round(x, 0.53, w, 0.088, 0.016, ui::BG_SOFT);
    ui.fit(title, ui.a / 2.0, 0.543, 0.030, color, 1, w - 0.04);
    ui.fit(text, ui.a / 2.0, 0.583, 0.019, ui::TEXT, 1, w - 0.04);
}

/// Where the drone is, for the outside cameras.
pub fn draw_spotter(ui: &Ui, c: &fpv::Camera, pos: [f32; 3], metres: f32) {
    draw_pointer(ui, c, c.fov_y_degrees, pos, &format!("DRONE {metres:.0} m"), ui::ACCENT, true);
}

/// Race gate `shape`: a frame on legs, marked in white, with arrows on top that point the way.
fn draw_gate(ui: &Ui, c: &fpv::Camera, fov: f32, g: &crate::race::Gate, color: u32, next: bool) {
    let shape = crate::settings::GATES.load(std::sync::atomic::Ordering::Relaxed);
    let w = (0.12 / g.radius).max(0.08);
    gate_art(ui, shape, w, color, next, &|[x, y]| {
        let ([x, y], _) = project(c, fov, ui.a, g.at(x * g.radius, y * g.radius))?;
        ((-0.5..ui.a + 0.5).contains(&x) && (-0.5..1.5).contains(&y)).then_some([x, y])
    });
}

/// The drawing of a gate of radius 1 and bars of `w`; `on` puts its points on the screen.
fn gate_art(ui: &Ui, shape: i32, w: f32, color: u32, next: bool, on: &dyn Fn([f32; 2]) -> Option<[f32; 2]>) {
    // In short pieces, so a bar that leaves the screen only loses its end.
    let bar = |a: [f32; 2], b: [f32; 2], a2: [f32; 2], b2: [f32; 2], color: u32| {
        let n = ((b[0] - a[0]).hypot(b[1] - a[1]) / 0.34).ceil().max(1.0) as usize;
        let mix = |p: [f32; 2], q: [f32; 2], k: f32| [p[0] + (q[0] - p[0]) * k, p[1] + (q[1] - p[1]) * k];
        for i in 0..n {
            let (k, l) = (i as f32 / n as f32, (i + 1) as f32 / n as f32);
            if let [Some(p), Some(q), Some(s), Some(t)] = [mix(a, b, k), mix(a, b, l), mix(a2, b2, l), mix(a2, b2, k)].map(on) {
                ui.poly(&[p, q, s, t], color);
            }
        }
    };
    let p = crate::race::outline(shape);
    let n = p.len();
    let edge = |i: usize| (p[i % n], p[(i + 1) % n]);
    // Moved in by `d`, square to the two sides that meet there.
    let inset = |i: usize, d: f32| {
        let normal = |(a, b): ([f32; 2], [f32; 2])| {
            let (x, y) = (b[0] - a[0], b[1] - a[1]);
            let l = x.hypot(y);
            [-y / l, x / l]
        };
        let (u, v) = (normal(edge(i + n - 1)), normal(edge(i)));
        let k = d / (1.0 + u[0] * v[0] + u[1] * v[1]);
        let q = p[i % n];
        [q[0] + (u[0] + v[0]) * k, q[1] + (u[1] + v[1]) * k]
    };
    for i in 0..n {
        bar(p[i], p[(i + 1) % n], inset(i, w), inset(i + 1, w), color);
    }
    if !next {
        return;
    }
    // White tape outside: around sharp corners, or at even steps along a curve.
    for i in 0..n {
        let (a, b) = edge(i);
        let l = (b[0] - a[0]).hypot(b[1] - a[1]);
        let (c, d) = (inset(i, -w), inset(i + 1, -w));
        let mix = |p: [f32; 2], q: [f32; 2], k: f32| [p[0] + (q[0] - p[0]) * k, p[1] + (q[1] - p[1]) * k];
        if l < 0.5 {
            if i % 4 == 1 {
                bar(a, b, c, d, ui::TEXT);
            }
        } else {
            let k = 0.36 / l;
            bar(a, mix(a, b, k), c, mix(c, d, k), ui::TEXT);
            bar(mix(a, b, 1.0 - k), b, mix(c, d, 1.0 - k), d, ui::TEXT);
        }
    }
    // Where the legs stand: x, and where they start.
    let legs: &[(f32, f32)] = match shape {
        2 => &[(-0.55, -0.95), (0.55, -0.95)],
        3 => &[(-0.575, -1.0), (0.575, -1.0)],
        4 => &[(0.0, -1.35)],
        _ => &[(-1.0 + w / 2.0, -1.0), (1.0 - w / 2.0, -1.0)],
    };
    for &(x, y) in legs {
        let h = w / 2.0;
        bar([x - h, y], [x - h, -1.6], [x + h, y], [x + h, -1.6], ui::alpha(color, 0x90));
    }
    // Two chevrons above the frame.
    let top = p.iter().map(|q| q[1]).fold(0.0, f32::max);
    for n in 0..2 {
        let (b, h) = (top + 0.20 + 0.22 * n as f32, 0.20);
        for s in [-1.0, 1.0] {
            if let [Some(p), Some(q), Some(t), Some(u)] = [[s * h * 1.6, b], [0.0, b + h], [0.0, b + h * 0.45], [s * h * 1.6, b - h * 0.55]].map(on) {
                ui.poly(&[p, q, t, u], color);
            }
        }
    }
}

/// The race: the next two gates (`gates`: unless the game shows them), the way to the next one, and the clock.
pub fn draw_race(ui: &Ui, r: &crate::race::Race, c: &fpv::Camera, t: f64, gates: bool, text: bool) {
    let fov = c.fov_y_degrees;
    if let Some(g) = r.after().filter(|_| gates) {
        draw_gate(ui, c, fov, g, ui::alpha(ui::ACCENT, 0x80), false);
    }
    if let Some(g) = r.target().filter(|_| gates) {
        draw_gate(ui, c, fov, g, 0xffd23fe6, true);
    }
    if let Some(g) = r.target() {
        let d = crate::spawn::distance(g.pos, c.position);
        draw_pointer(ui, c, fov, g.pos, &format!("{d:.0} m"), 0xffd23fff, gates);
    }
    if !text {
        return;
    }
    let w = 0.46f32.min(ui.a * 0.34);
    let x = (ui.a - w) / 2.0;
    ui.round(x, 0.03, w, 0.086, 0.016, ui::BG_SOFT);
    let now = r.finished.unwrap_or_else(|| r.started.map_or(0.0, |s| t - s));
    let left = match (r.finished, r.started) {
        (Some(_), _) => "FINISHED".to_string(),
        (_, None) => "FLY THROUGH THE GATE".to_string(),
        _ if r.circuit => format!("LAP {} / {}", r.lap + 1, r.laps),
        _ => "RUN".to_string(),
    };
    ui.fit(&left, x + 0.018, 0.040, 0.0145, if r.finished.is_some() { ui::ON } else { ui::DIM }, 0, w * 0.52);
    let gate = if r.finished.is_some() { r.gates.len() } else if r.started.is_some() && r.next == 0 { r.gates.len() } else { r.next };
    let far = r.target().map_or(String::new(), |g| format!("{:.0} m    ", crate::spawn::distance(g.pos, c.position)));
    ui.fit(&format!("{far}GATE {gate} / {}", r.gates.len()), x + w - 0.018, 0.040, 0.0145, ui::DIM, 2, w * 0.40);
    let flash = t - r.passed_at < 0.35 && r.finished.is_none();
    ui.fit(&crate::race::clock(now), x + 0.018, 0.064, 0.036, if flash { ui::ACCENT } else { ui::TEXT }, 0, w * 0.48);
    let row = |label: &str, v: Option<f64>, y: f32, col: u32| ui.fit(&format!("{label} {}", v.map_or("-".into(), crate::race::clock)), x + w - 0.018, y, 0.0155, col, 2, w * 0.44);
    row("LAST", r.last_lap, 0.066, if r.record { ui::ON } else { ui::TEXT });
    row("BEST", r.best, 0.088, ui::WARN);
    if r.finished.is_none() {
        key_pill(ui, "STOP [K]", 0.122);
    }
    if r.finished.is_some() {
        let head = if r.record { "NEW RECORD" } else { "FINISH" };
        ui.fit(head, ui.a / 2.0, 0.26, 0.05, if r.record { ui::ON } else { ui::TEXT }, 1, ui.a * 0.8);
        ui.fit("R: race again     K: fly freely     L: back to the game     M: another arena", ui.a / 2.0, 0.325, 0.020, ui::TEXT, 1, ui.a * 0.8);
    }
}

/// The camera angle, for a moment after it was changed.
pub fn draw_angle(ui: &Ui, degrees: i32) {
    let w = 0.30;
    let x = (ui.a - w) / 2.0;
    ui.round(x, 0.70, w, 0.056, 0.016, ui::BG_SOFT);
    ui.fit("CAMERA ANGLE", x + 0.018, 0.7205, 0.0145, ui::DIM, 0, w * 0.6);
    ui.fit(&format!("{degrees}°"), x + w - 0.018, 0.712, 0.030, ui::ACCENT, 2, w * 0.35);
}

/// Kamikaze mode in flight: the state of the charge, the target and the score.
pub struct StrikeView {
    pub live: bool,
    /// Where it is and what it is.
    pub target: Option<([f32; 3], &'static str)>,
    pub hits: u32,
    pub runs: u32,
}

/// Thick red corners round the target and a tag with what and how far it is, all with a dark edge so they show
/// on bright sand too. Out of view: a big arrow towards it.
fn draw_target(ui: &Ui, c: &fpv::Camera, p: [f32; 3], label: &str) {
    const EDGE: u32 = 0x0b0f14d8;
    let fov = c.fov_y_degrees;
    let tag_w = ui::text_w(label, 0.024) + 0.036;
    let tag = |x: f32, y: f32| {
        let x = x.clamp(tag_w / 2.0 + 0.02, ui.a - tag_w / 2.0 - 0.02);
        ui.round(x - tag_w / 2.0, y, tag_w, 0.040, 0.010, EDGE);
        ui.fit(label, x, y + 0.0085, 0.024, ui::DANGER, 1, tag_w - 0.02);
    };
    let top = [p[0], p[1], p[2] + 0.6];
    let seen = project(c, fov, ui.a, top).filter(|([x, y], _)| (0.10..ui.a - 0.10).contains(x) && (0.19..0.84).contains(y));
    let Some(([x, y], z)) = seen else {
        let [x, y, _] = to_camera(c, top);
        let l = x.hypot(y).max(1e-3);
        let (dx, dy) = if x.hypot(y) < 0.01 { (0.0, 1.0) } else { (x / l, -y / l) };
        let (cx, cy) = (ui.a / 2.0 + dx * 0.24, 0.48 + dy * 0.24);
        let arrow = |long: f32, wide: f32, back: f32, color: u32| {
            ui.poly(&[[cx + dx * long, cy + dy * long], [cx - dx * back - dy * wide, cy - dy * back + dx * wide], [cx - dx * back + dy * wide, cy - dy * back - dx * wide]], color);
        };
        arrow(0.074, 0.048, 0.008, EDGE);
        arrow(0.058, 0.034, 0.0, ui::DANGER);
        tag(cx - dx * (0.03 + tag_w / 2.0 * dx.abs()), cy - dy * 0.05 - 0.02);
        return;
    };
    // About the size of a car, never too small to see, and inside the picture.
    let room = (x - 0.02).min(ui.a - x - 0.02).min(y - 0.13).min(0.90 - y);
    let r = (3.0 / z * 0.5 / (fov.to_radians() / 2.0).tan()).clamp(0.034, 0.20).min(room);
    for (w, l, color) in [(0.0115, r * 0.55 + 0.003, EDGE), (0.0065, r * 0.55, ui::DANGER)] {
        for (sx, sy) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
            // Both arms reach round the corner, so it is closed.
            let (cx, cy, h) = (x + sx * r, y + sy * r, w / 2.0);
            ui.rect(if sx < 0.0 { cx - h } else { cx - l }, cy - h, l + h, w, color);
            ui.rect(cx - h, if sy < 0.0 { cy - h } else { cy - l }, w, l + h, color);
        }
    }
    ui.round(x - 0.006, y - 0.006, 0.012, 0.012, 0.006, EDGE);
    ui.round(x - 0.004, y - 0.004, 0.008, 0.008, 0.004, ui::DANGER);
    let above = y - r - 0.054;
    tag(x, if above > 0.13 { above } else { y + r + 0.014 });
}

pub fn draw_strike(ui: &Ui, s: &StrikeView, c: &fpv::Camera, text: bool) {
    if let Some((p, name)) = s.target {
        draw_target(ui, c, p, &format!("{name}  {:.0} m", crate::spawn::distance(p, c.position)));
    }
    if !text {
        return;
    }
    let w = 0.40f32.min(ui.a * 0.34);
    let x = (ui.a - w) / 2.0;
    ui.round(x, 0.03, w, 0.052, 0.016, ui::BG_SOFT);
    let (label, col) = if s.live { ("CHARGE LIVE", ui::DANGER) } else { ("CHARGE SAFE", ui::ON) };
    ui.round(x + 0.016, 0.051, 0.010, 0.010, 0.005, col);
    ui.fit(label, x + 0.036, 0.047, 0.018, col, 0, w * 0.46);
    ui.fit(&format!("HITS {} / {}", s.hits, s.runs), x + w - 0.018, 0.048, 0.0165, ui::TEXT, 2, w * 0.36);
    key_pill(ui, "DETONATE [X]   STOP [K]", 0.088);
}

/// After the blast, over the view from outside. `age`: seconds since it went off.
pub fn draw_blast(ui: &Ui, hit: &crate::strike::Hit, age: f32) {
    if age < 0.16 {
        // The video link dies with the drone.
        ui.rect(0.0, 0.0, ui.a, 1.0, 0x0b0f14ff);
        ui.fit("NO SIGNAL", ui.a / 2.0, 0.47, 0.04, ui::TEXT, 1, ui.a * 0.8);
        return;
    }
    let (head, col) = if hit.on_target() { ("TARGET HIT", ui::ON) } else { ("DETONATED", ui::WARN) };
    ui.fit(head, ui.a / 2.0, 0.12, 0.05, col, 1, ui.a * 0.8);
    let miss = match hit.miss {
        Some(m) if !hit.on_target() => format!("     {m:.0} m from the target"),
        _ => String::new(),
    };
    ui.fit(&format!("Impact at {:.0} km/h{miss}", hit.speed_kmh), ui.a / 2.0, 0.185, 0.022, ui::TEXT, 1, ui.a * 0.8);
}

/// Something loads: what, and how far it is.
pub fn draw_loading(ui: &Ui, what: &str, done: f32) {
    let w = 0.56f32.min(ui.a - 0.08);
    let x = (ui.a - w) / 2.0;
    ui.panel(x, 0.40, w, 0.120);
    ui.title(what, ui.a / 2.0, 0.418, 0.034, ui::TEXT, 1, w - 0.06);
    ui.bar(x + 0.03, 0.472, w - 0.06, 0.012, done.clamp(0.0, 1.0), false, ui::ACCENT);
    ui.fit("Loading the map", ui.a / 2.0, 0.490, 0.015, ui::DIM, 1, w - 0.06);
}

/// What the flight mode flags say: acro is simply "neither angle nor horizon".
pub fn mode_name(flags: u32) -> &'static str {
    if flags & fpv::DRONE_TURTLE != 0 {
        "TURTLE"
    } else if flags & fpv::DRONE_MODE_ANGLE != 0 {
        "ANGLE"
    } else if flags & fpv::DRONE_MODE_HORIZON != 0 {
        "HORIZON"
    } else {
        "ACRO"
    }
}

/// Frame rate and what the drone's collision checks cost, for the corner readout.
#[derive(Clone, Copy)]
pub struct Perf {
    pub fps: f32,
    pub probes: u32,
    pub probe_ms: f32,
}

pub fn draw_hud(ui: &Ui, fr: &Frame, view: View, first: f64, scale: f32, sticks: bool, stick_arm: bool, perf: Option<Perf>) {
    let s = scale.clamp(0.5, 1.5);
    let armed = fr.armed();
    let crashed = fr.flags & fpv::DRONE_CRASHED != 0;
    let failsafe = fr.flags & fpv::DRONE_FAILSAFE != 0;
    let (label, color) = if crashed {
        ("CRASHED", ui::DANGER)
    } else if failsafe {
        ("FAILSAFE", ui::DANGER)
    } else if armed {
        ("ARMED", ui::ON)
    } else {
        ("DISARMED", ui::WARN)
    };

    // Status chip, top left.
    let cw = (ui::text_w(label, 0.026 * s) + 0.075).min(ui.a * 0.4);
    ui.round(0.03, 0.03, cw, 0.05, 0.025, ui::BG_SOFT);
    ui.round(0.052, 0.047, 0.016, 0.016, 0.008, color);
    ui.fit(label, 0.08, 0.037, 0.026 * s, color, 0, cw - 0.06);
    let line_w = (ui.a * 0.5).min(0.8);
    if !armed && !crashed {
        let why = fr.arming_text();
        let mut y = 0.088;
        if !why.is_empty() {
            ui.fit(&why, 0.03, y, 0.016 * s, ui::DIM, 0, line_w);
            y += 0.02;
        }
        if stick_arm {
            ui.fit("Arm: throttle down, yaw right, pitch down, roll left, hold 1 s", 0.03, y, 0.016 * s, ui::DIM, 0, line_w);
        }
    }
    let cam = match view {
        View::Fpv => "FPV",
        View::Chase => "CHASE",
        View::Los => "LOS",
    };
    let tw = 0.52f32.min(ui.a * 0.30);
    ui.round(ui.a - 0.03 - tw, 0.03, tw, 0.036, 0.018, ui::BG_SOFT);
    ui.fit(&format!("{cam} [C]   HUD [H]   MENU [M]   LAND [L]"), ui.a - 0.03 - tw / 2.0, 0.039, 0.016 * s, ui::TEXT, 1, tw - 0.024);
    if let Some(p) = perf {
        let col = if p.fps >= 50.0 { ui::TEXT } else if p.fps >= 30.0 { ui::WARN } else { ui::DANGER };
        ui.fit(&format!("{:.0} FPS", p.fps), ui.a - 0.03, 0.076, 0.02 * s, col, 2, ui.a * 0.3);
        ui.fit(&format!("collision: {} probes, {:.1} ms", p.probes, p.probe_ms), ui.a - 0.03, 0.101, 0.016 * s, ui::DIM, 2, ui.a * 0.3);
    }
    if crashed {
        ui.fit("CRASHED", ui.a / 2.0, 0.40, 0.05 * s, ui::DANGER, 1, ui.a * 0.8);
        ui.fit("R: back to the start   P: new propellers", ui.a / 2.0, 0.46, 0.022 * s, ui::TEXT, 1, ui.a * 0.8);
    }

    // Bottom bar: the numbers a pilot reads off the OSD.
    let cell = fr.battery.cell_voltage;
    let level = ((cell - 3.3) / (4.2 - 3.3)).clamp(0.0, 1.0);
    let bat_color = if cell > 3.7 { ui::ON } else if cell > 3.5 { ui::WARN } else { ui::DANGER };
    let secs = (fr.sim_time - first).max(0.0) as u32;
    let slots: [(&str, String, u32); 7] = [
        ("BATTERY", format!("{:.1} V", fr.battery.voltage), bat_color),
        ("USED", format!("{:.0} mAh", fr.battery.mah_drawn), ui::TEXT),
        ("SPEED", format!("{:.0} km/h", fr.speed_kmh), ui::TEXT),
        ("ALTITUDE", format!("{:.0} m", fr.position[2]), ui::TEXT),
        ("TIME", format!("{}:{:02}", secs / 60, secs % 60), ui::TEXT),
        ("LINK", format!("{:.0} %", fr.video.signal_strength * 100.0), if fr.video.signal_strength > 0.3 { ui::TEXT } else { ui::DANGER }),
        ("MODE", mode_name(fr.flags).to_string(), ui::ACCENT),
    ];
    let bw = (ui.a - 0.1).min(1.5);
    let bx = (ui.a - bw) / 2.0;
    let by = 0.925;
    ui.round(bx, by, bw, 0.058, 0.014, ui::BG_SOFT);
    let slot = bw / slots.len() as f32;
    for (i, (name, value, c)) in slots.iter().enumerate() {
        let cx = bx + slot * (i as f32 + 0.5);
        ui.fit(name, cx, by + 0.006, 0.012 * s, ui::DIM, 1, slot - 0.01);
        ui.fit(value, cx, by + 0.021, 0.024 * s, *c, 1, slot - 0.012);
        if i > 0 {
            ui.rect(bx + slot * i as f32, by + 0.01, 0.0008, 0.038, ui::LINE);
        }
    }
    ui.bar(bx + 0.014, by + 0.051, slot - 0.028, 0.004, level, false, bat_color);

    // Sticks and switches, bottom corners.
    if sticks {
        let ch = &fr.channels;
        let size = 0.13;
        let gy = by - size - 0.03;
        ui.gimbal(0.03, gy, size, ch[3], ch[2], "");
        ui.gimbal(ui.a - 0.03 - size, gy, size, ch[0], ch[1], "");
        for i in 0..6 {
            let x = 0.03 + size + 0.012 + (i % 3) as f32 * 0.046;
            let y = gy + (i / 3) as f32 * 0.032;
            ui.chip(x, y, 0.042, 0.026, ch[4 + i] > 0.0, &format!("A{}", i + 1));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::Recorder;

    /// Window shapes from a square-ish 4:3 to a triple-monitor strip.
    const ASPECTS: [f32; 6] = [1.0, 4.0 / 3.0, 16.0 / 10.0, 16.0 / 9.0, 21.0 / 9.0, 32.0 / 9.0];

    fn radio(buttons: u32) -> (Device, Snapshot) {
        let dev = Device { id: 1, name: "Microsoft PC-joystick driver".into(), vid: 0x2CA3, pid: 0x1021, axes: 6, buttons, ranges: [(0.0, 65535.0); rc::AXES] };
        (dev, Snapshot { axes: [32767.0, 65535.0, 0.0, 32767.0, 0.0, 65535.0], buttons: 0b1010 })
    }

    fn screen(a: f32) -> Area {
        Area { x: 0.0, y: 0.0, w: a, h: 1.0 }
    }

    #[test]
    fn wizard_stays_inside_its_card_at_every_window_shape() {
        for a in ASPECTS {
            for buttons in [0, 12, 32] {
                let (dev, snap) = radio(buttons);
                let mut w = Wizard::new(&dev);
                w.confirm(&snap); // past the rest step
                let rec = Recorder::new();
                let ui = Ui::with(&rec, a);
                draw_wizard(&ui, &w, &dev, &snap, 2);
                let width = 1.14f32.min(a - 0.04);
                let card = Area { x: (a - width) / 2.0, y: 0.15, w: width, h: 0.70 };
                assert_eq!(rec.outside(a, card), None, "aspect {a}, {buttons} buttons");
            }
        }
    }

    #[test]
    fn radio_check_stays_inside_its_card() {
        for a in ASPECTS {
            for buttons in [0, 12, 32] {
                let (dev, snap) = radio(buttons);
                let rec = Recorder::new();
                let ui = Ui::with(&rec, a);
                draw_radio_check(&ui, &dev, &snap, &[0.5, -1.0, 1.0, 0.0, 1.0, -1.0, 1.0, -1.0, 1.0, -1.0]);
                let width = 1.0f32.min(a - 0.04);
                let card = Area { x: (a - width) / 2.0, y: 0.18, w: width, h: 0.64 };
                assert_eq!(rec.outside(a, card), None, "aspect {a}, {buttons} buttons");
            }
        }
    }

    #[test]
    fn the_mouse_finds_what_is_drawn_at_every_window_shape() {
        for a in ASPECTS {
            let mut m = Menu::new(&|_| 1);
            for t in 0..TABS.len() {
                for n in 0..m.rows().len() {
                    m.hover(n);
                    let rec = Recorder::new();
                    draw_menu(&Ui::with(&rec, a), &m, false, None, &DroneView::default());
                    let texts = rec.texts.borrow();
                    let find = |s: &str| texts.iter().find(|t| t.0 == s).map(|t| (t.1 * a, t.2 + t.3 / 2.0)).unwrap_or_else(|| panic!("no {s}"));
                    for (i, name) in TABS.iter().enumerate() {
                        let (x, y) = find(name);
                        assert_eq!(menu_hit(a, &m, x, y), Hit::Tab(i), "aspect {a}");
                    }
                    if a > 1.3 {
                        let (x, y) = find("SPACE");
                        assert_eq!(menu_hit(a, &m, x, y), Hit::Start);
                        assert!(wrap(m.current().hint(), 0.0165, (MENU_W.min(a - 0.04) - 2.0 * PAD) * 0.5).len() <= 3 || a < 1.7, "{}", m.current().hint());
                        let (x, y) = find("Close");
                        assert_eq!(menu_hit(a, &m, x + 0.01, y), Hit::Close);
                        let (x, y) = find("Take off");
                        let hit = menu_hit(a, &m, x + 0.01, y);
                        assert!(hit == Hit::Fly || matches!(hit, Hit::Row { n: 0, .. }), "{hit:?}");
                        let (x, y) = find(m.current().label);
                        assert!(matches!(menu_hit(a, &m, x + 0.01, y), Hit::Row { n: r, back: false, slide: None } if r == n), "aspect {a} tab {t} row {n}");
                    }
                }
                m.tab_by(1);
            }
            assert_eq!(menu_hit(a, &m, a / 2.0, 0.05), Hit::Nothing);
        }
    }

    #[test]
    fn clicks_step_choices_both_ways_and_drag_the_volume() {
        let a = 16.0 / 9.0;
        let mut m = Menu::new(&|_| 1);
        let right = (a - MENU_W) / 2.0 + PAD + (MENU_W - 2.0 * PAD) * 0.5 - 0.016;
        let row = |n: usize| MENU_TOP + ROWS_Y + (n as f32 + 0.4) * ROW_H;
        assert_eq!(menu_hit(a, &m, right - 0.005, row(1)), Hit::Row { n: 1, back: false, slide: None });
        let w = ui::text_w(&format!("<  {}  >", m.rows()[1].text()), 0.020);
        assert_eq!(menu_hit(a, &m, right - w * 0.8, row(1)), Hit::Row { n: 1, back: true, slide: None });
        m.select(crate::menu::Id::Volume);
        for (x, v) in [(right, 10), (right - SLIDER_W / 2.0, 5), (right - SLIDER_W, 0)] {
            assert_eq!(menu_hit(a, &m, x, row(m.sel)), Hit::Row { n: m.sel, back: false, slide: Some(v) });
        }
        assert_eq!(m.slide(5), crate::menu::Event::Changed(crate::menu::Id::Volume));
        assert_eq!(m.slide(5), crate::menu::Event::None);
    }

    #[test]
    fn menu_stays_inside_its_card_and_on_screen() {
        let (dev, snap) = radio(0);
        for a in ASPECTS {
            for flying in [false, true] {
                for buttons in [0u32, 12, 32] {
                    let live = RadioLive { dev: Device { buttons, ..dev.clone() }, snap, ch: [0.5, -1.0, 1.0, 0.0, 1.0, -1.0, 1.0, -1.0, 1.0, -1.0] };
                    for with_radio in [true, false] {
                        let mut m = Menu::new(&|_| 1);
                        for _ in 0..TABS.len() {
                            for _ in 0..m.rows().len() {
                                // every row selected in turn: the hint and the "< value >" brackets change
                                let rec = Recorder::new();
                                let ui = Ui::with(&rec, a);
                                draw_menu(&ui, &m, flying, with_radio.then_some(&live), &DroneView { texture: with_radio.then_some(1), logo: with_radio.then_some(2), analog: with_radio.then_some([Some(1); 5]), best: with_radio.then_some(83.45) });
                                let width = MENU_W.min(a - 0.04);
                                let card = Area { x: (a - width) / 2.0, y: MENU_TOP, w: width, h: MENU_H };
                                let at = format!("aspect {a}, tab {}, row {}, {buttons} buttons, radio {with_radio}", m.tab, m.sel);
                                assert_eq!(rec.outside(a, screen(a)), None, "{at}");
                                assert_eq!(rec.outside(a, card), None, "{at}");
                                m.down();
                            }
                            m.tab_by(1);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn hints_wrap_into_few_lines() {
        let m = Menu::new(&|_| 0);
        for it in m.items.iter().filter(|i| i.tab < TABS.len()) {
            let lines = wrap(it.hint(), 0.0175, 0.5);
            assert!(!lines.is_empty() && lines.len() <= 3, "{}: {} lines", it.label, lines.len());
        }
        assert_eq!(wrap("aaa bbb", 0.02, 10.0), vec!["aaa bbb".to_string()]);
        assert_eq!(wrap("", 0.02, 1.0), Vec::<String>::new());
    }

    #[test]
    fn hud_stays_on_screen() {
        let mut fr = Frame::zeroed();
        fr.battery.voltage = 25.2;
        fr.battery.cell_voltage = 4.2;
        fr.battery.mah_drawn = 1234.0;
        fr.speed_kmh = 187.0;
        fr.position = [0.0, 0.0, 123.0];
        fr.sim_time = 1000.0;
        fr.video.signal_strength = 0.9;
        fr.flags = fpv::DRONE_MODE_HORIZON;
        for a in ASPECTS {
            for (flags, sticks) in [(0, true), (fpv::DRONE_ARMED, false), (fpv::DRONE_CRASHED, true), (fpv::DRONE_FAILSAFE, true)] {
                let mut f = Frame { flags: flags | fr.flags, ..fr };
                f.arming_disable_text[..21].copy_from_slice(b"THROTTLE RXLOSS ANGLE");
                let rec = Recorder::new();
                let ui = Ui::with(&rec, a);
                draw_hud(&ui, &f, View::Chase, 0.0, 1.0, sticks, true, Some(Perf { fps: 144.0, probes: 15, probe_ms: 12.3 }));
                assert_eq!(rec.outside(a, screen(a)), None, "aspect {a}, flags {flags}");
            }
        }
    }

    fn camera() -> fpv::Camera {
        let mut c: fpv::Camera = unsafe { std::mem::zeroed() };
        (c.forward, c.right, c.up, c.fov_y_degrees) = ([0.0, 1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0], 90.0);
        c
    }

    #[test]
    fn the_world_lands_where_the_camera_sees_it() {
        let c = camera();
        let ([x, y], z) = project(&c, 90.0, 1.6, [0.0, 10.0, 0.0]).unwrap();
        assert!((x - 0.8).abs() < 1e-5 && (y - 0.5).abs() < 1e-5 && z == 10.0);
        // 45 degrees up is the top edge of a 90 degree picture, and right is right
        let ([x, y], _) = project(&c, 90.0, 1.6, [5.0, 10.0, 10.0]).unwrap();
        assert!((x - 1.05).abs() < 1e-5 && y.abs() < 1e-5);
        assert!(project(&c, 90.0, 1.6, [0.0, -10.0, 0.0]).is_none());
    }

    #[test]
    fn race_and_strike_text_stays_on_screen_wherever_the_target_is() {
        let c = camera();
        for a in ASPECTS {
            for p in [[0.0, 30.0, 0.0], [90.0, 30.0, 4.0], [0.0, -30.0, 0.0], [-40.0, 41.0, 39.0], [0.1, 2.0, -3.0]] {
                let gates = crate::race::aim(&[p, [p[0], p[1] + 30.0, p[2]], [p[0] + 30.0, p[1], p[2]]], true, 3.0);
                let mut r = crate::race::Race::new(0, gates, true, 10, Some(599.99));
                for done in [None, Some(3599.0)] {
                    r.finished = done;
                    r.started = done;
                    let rec = Recorder::new();
                    draw_race(&Ui::with(&rec, a), &r, &c, 1.0, true, true);
                    draw_angle(&Ui::with(&rec, a), 70);
                    assert_eq!(rec.outside(a, screen(a)), None, "aspect {a}, gate {p:?}");
                }
                let rec = Recorder::new();
                draw_strike(&Ui::with(&rec, a), &StrikeView { live: false, target: Some((p, "AIRCRAFT")), hits: 99, runs: 100 }, &c, true);
                draw_blast(&Ui::with(&rec, a), &crate::strike::Hit { speed_kmh: 188.0, miss: Some(388.0), reach: 7.0 }, 1.0);
                assert_eq!(rec.outside(a, screen(a)), None, "aspect {a}, target {p:?}");
            }
        }
    }

    #[test]
    fn turtle_card_stays_on_screen() {
        for a in ASPECTS {
            for flipping in [false, true] {
                let rec = Recorder::new();
                draw_turtle(&Ui::with(&rec, a), flipping);
                assert_eq!(rec.outside(a, screen(a)), None);
            }
        }
    }

    #[test]
    fn mode_names_follow_the_flags() {
        assert_eq!(mode_name(0), "ACRO");
        assert_eq!(mode_name(fpv::DRONE_MODE_ANGLE), "ANGLE");
        assert_eq!(mode_name(fpv::DRONE_MODE_HORIZON | fpv::DRONE_ARMED), "HORIZON");
        assert_eq!(mode_name(fpv::DRONE_TURTLE | fpv::DRONE_MODE_ANGLE), "TURTLE");
    }
}
