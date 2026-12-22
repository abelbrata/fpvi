//! What the mod draws: the radio setup wizard, the radio check, the menu and the flight HUD.
//! All sizes are in window heights (see `ui.rs`). Text goes through `Ui::fit`, and the tests at the
//! bottom draw every screen at several window shapes and fail if anything leaves its card.

use crate::calib::{Step, Wizard};
use crate::fpv::{self, Frame};
use crate::game::View;
use crate::menu::{Kind, Menu, TABS};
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

pub const MENU_W: f32 = 1.44;
pub const MENU_H: f32 = 0.70;
pub const MENU_TOP: f32 = 0.15;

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
    let (w, h) = (0.15, 0.008);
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

/// The menu's drone picture: a texture of it, or None when this ViceHook cannot show one.
pub struct DroneView {
    pub texture: Option<i32>,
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
    let names = ["ARM", "ANGLE", "AUX3", "AUX4", "AUX5", "AUX6"];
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

pub fn draw_menu(ui: &Ui, menu: &Menu, flying: bool, radio: Option<&RadioLive>, drone: &DroneView) {
    let ar = ui.card(MENU_W, MENU_H, MENU_TOP);
    let pad = 0.032;
    let inner = ar.w - 2.0 * pad;
    let lx = ar.x + pad;

    // Header: the name, and whether the drone flies.
    ui.title("FPVI", lx, ar.y + 0.020, 0.044, ui::TEXT, 0, inner * 0.3);
    let (state, sc) = if flying { ("FLYING", ui::ON) } else { ("ON FOOT", ui::DIM) };
    let sw = ui::text_w(state, 0.015) + 0.044;
    let sx = ar.right() - pad - sw;
    ui.round(sx, ar.y + 0.029, sw, 0.030, 0.015, ui::alpha(sc, 0x24));
    ui.round(sx + 0.013, ar.y + 0.040, 0.008, 0.008, 0.004, sc);
    ui.text(state, sx + 0.029, ar.y + 0.0365, 0.015, sc, 0);

    // Tabs: pills in a track.
    let tw = inner / TABS.len() as f32;
    let ty = ar.y + 0.086;
    ui.round(lx, ty, inner, 0.044, 0.022, 0x0a0e13cc);
    for (i, name) in TABS.iter().enumerate() {
        let x = lx + tw * i as f32;
        let sel = i == menu.tab;
        if sel {
            ui.fade(x + 0.004, ty + 0.004, tw - 0.008, 0.036, 0.018, 0x46f5d9ff, 0x22c9aeff);
        }
        ui.fit(name, x + tw / 2.0, ty + 0.0125, 0.019, if sel { DARK } else { ui::DIM }, 1, tw - 0.02);
    }

    // Left column: the rows of this tab.
    let top = ar.y + 0.152;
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
                let main = it.id == crate::menu::Id::Fly || (it.kind() == Kind::Pick && it.value != 0);
                let (bg, fg) = if main { (ui::ACCENT, DARK) } else { (0x323d4bff, ui::TEXT) };
                ui.round(right - w, y + (rh - 0.031) / 2.0, w, 0.031, 0.0155, bg);
                ui.fit(&t, right - w / 2.0, y + (rh - 0.017) / 2.0 - 0.001, 0.017, fg, 1, w - 0.016);
            }
        }
    }
    // What the selected row does.
    let panel_h = ROWS as f32 * ROW_H - 0.007;
    let hint_y = top + panel_h + 0.016;
    for (n, line) in wrap(menu.current().hint(), 0.0175, inner).iter().take(3).enumerate() {
        ui.fit(line, lx, hint_y + n as f32 * 0.027, 0.0175, ui::DIM, 0, inner);
    }

    // Right column: the drone where it is chosen and flown, the radio elsewhere.
    let right = Area { x: lx + lw + 0.024, y: top, w: inner - lw - 0.024, h: panel_h };
    ui.fade(right.x, right.y, right.w, right.h, 0.016, 0x1b2430ff, 0x0d1218ff);
    ui.ring(right.x, right.y, right.w, right.h, 0.016, ui::LINE);
    if menu.shows_drone() {
        draw_drone_panel(ui, right, menu, drone, radio);
    } else {
        draw_radio_panel(ui, right, radio);
    }

    // Keys.
    let fy = ar.bottom() - 0.054;
    let cell = inner / 5.0;
    let fly = if flying { "Land" } else { "Take off" };
    for (i, (key, what)) in [("ENTER", "Select"), ("< >", "Change"), ("Q E", "Tabs"), ("ESC", "Close"), ("CTRL+ALT+F", fly)].iter().enumerate() {
        let x = lx + cell * i as f32;
        let size = if cell < 0.24 { 0.010 } else { 0.0135 };
        let kw = ui::text_w(key, size) + 0.018;
        ui.round(x, fy, kw, 0.028, 0.007, ui::OFF);
        ui.ring(x, fy, kw, 0.028, 0.007, ui::LINE);
        ui.text(key, x + kw / 2.0, fy + 0.013 - size / 2.0, size, ui::DIM, 1);
        ui.fit(what, x + kw + 0.010, fy + 0.0055, 0.016, ui::TEXT, 0, cell - kw - 0.014);
    }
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
    let tw = 0.30f32.min(ui.a * 0.36);
    ui.round(ui.a - 0.03 - tw, 0.03, tw, 0.036, 0.018, ui::BG_SOFT);
    ui.fit(&format!("CAM {cam} [C]    HUD [H]"), ui.a - 0.03 - tw / 2.0, 0.039, 0.016 * s, ui::TEXT, 1, tw - 0.024);
    if let Some(p) = perf {
        let col = if p.fps >= 50.0 { ui::TEXT } else if p.fps >= 30.0 { ui::WARN } else { ui::DANGER };
        ui.fit(&format!("{:.0} FPS", p.fps), ui.a - 0.03, 0.076, 0.02 * s, col, 2, ui.a * 0.3);
        ui.fit(&format!("collision: {} probes, {:.1} ms", p.probes, p.probe_ms), ui.a - 0.03, 0.101, 0.016 * s, ui::DIM, 2, ui.a * 0.3);
    }
    if crashed {
        ui.fit("CRASHED", ui.a / 2.0, 0.40, 0.05 * s, ui::DANGER, 1, ui.a * 0.8);
        ui.fit("R: back to the start", ui.a / 2.0, 0.46, 0.022 * s, ui::TEXT, 1, ui.a * 0.8);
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
                                draw_menu(&ui, &m, flying, with_radio.then_some(&live), &DroneView { texture: with_radio.then_some(1) });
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
        for it in &m.items {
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

    #[test]
    fn mode_names_follow_the_flags() {
        assert_eq!(mode_name(0), "ACRO");
        assert_eq!(mode_name(fpv::DRONE_MODE_ANGLE), "ANGLE");
        assert_eq!(mode_name(fpv::DRONE_MODE_HORIZON | fpv::DRONE_ARMED), "HORIZON");
        assert_eq!(mode_name(fpv::DRONE_TURTLE | fpv::DRONE_MODE_ANGLE), "TURTLE");
    }
}
