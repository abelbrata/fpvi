//! Draws the mod's screens to SVG with the code the game uses, to look at them without the game.
//!   cargo run --release --example uishot -- <folder>
use fpvi::race;
use fpvi::fpv::{DRONE_ARMED, Frame};
use fpvi::menu::{Id, Menu};
use fpvi::preview::{H, Preview, W};
use fpvi::screens::{self, DroneView, RadioLive};
use fpvi::ui::{Sink, Ui};
use fpvi::{drones, game::View, rc};
use std::cell::RefCell;
use std::fmt::Write;

struct Svg {
    w: f32,
    h: f32,
    s: RefCell<String>,
    n: RefCell<u32>,
    pic: String,
}

fn col(c: u32) -> String {
    format!("rgb({},{},{})", c >> 24, c >> 16 & 255, c >> 8 & 255)
}
fn op(c: u32) -> f32 {
    (c & 255) as f32 / 255.0
}

impl Sink for Svg {
    fn rect(&self, x: f32, y: f32, w: f32, h: f32, c: u32) {
        self.gradient(x, y, w, h, c, c, 0.0, 0.0);
    }
    fn gradient(&self, x: f32, y: f32, w: f32, h: f32, t: u32, b: u32, r: f32, l: f32) -> bool {
        let (x, y, w, h, r, l) = (x * self.w, y * self.h, w * self.w, h * self.h, r * self.h, l * self.h);
        let mut s = self.s.borrow_mut();
        if l > 0.0 {
            let _ = writeln!(s, "<rect x='{}' y='{}' width='{}' height='{}' rx='{r}' fill='none' stroke='{}' stroke-opacity='{}' stroke-width='{l}'/>", x + l / 2.0, y + l / 2.0, (w - l).max(0.0), (h - l).max(0.0), col(t), op(t));
        } else {
            *self.n.borrow_mut() += 1;
            let id = *self.n.borrow();
            let _ = writeln!(s, "<linearGradient id='g{id}' x1='0' x2='0' y1='0' y2='1'><stop offset='0' stop-color='{}' stop-opacity='{}'/><stop offset='1' stop-color='{}' stop-opacity='{}'/></linearGradient><rect x='{x}' y='{y}' width='{w}' height='{h}' rx='{r}' fill='url(#g{id})'/>", col(t), op(t), col(b), op(b));
        }
        true
    }
    fn poly(&self, p: &[[f32; 2]], c: u32) -> bool {
        let pts: Vec<String> = p.iter().map(|[x, y]| format!("{:.1},{:.1}", x * self.w, y * self.h)).collect();
        let _ = writeln!(self.s.borrow_mut(), "<polygon points='{}' fill='{}' fill-opacity='{}'/>", pts.join(" "), col(c), op(c));
        true
    }
    fn text(&self, s: &str, x: f32, y: f32, size: f32, c: u32, align: i32) {
        self.text_font(s, x, y, size, c, align, 0);
    }
    fn text_font(&self, t: &str, x: f32, y: f32, size: f32, c: u32, align: i32, font: i32) {
        let fam = if font == 3 { "Bahnschrift SemiBold SemiCondensed,Bahnschrift" } else { "Segoe UI Semibold" };
        let px = size * self.h;
        let anchor = ["start", "middle", "end"][align as usize];
        let t = t.replace('&', "&amp;").replace('<', "&lt;");
        let _ = writeln!(self.s.borrow_mut(), "<text xml:space='preserve' x='{}' y='{}' font-family='{fam}' font-size='{px}' fill='{}' text-anchor='{anchor}'>{t}</text>", x * self.w, y * self.h + px * 0.95, col(c));
    }
    fn image(&self, id: i32, x: f32, y: f32, w: f32, h: f32, alpha: f32) {
        let logo = (id == 2).then(|| base64(include_bytes!("../docs/media/logo.png")));
        let _ = writeln!(self.s.borrow_mut(), "<image x='{}' y='{}' width='{}' height='{}' preserveAspectRatio='none' opacity='{alpha}' href='data:image/png;base64,{}'/>", x * self.w, y * self.h, w * self.w, h * self.h, logo.as_ref().unwrap_or(&self.pic));
    }
}

fn base64(b: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    b.chunks(3).flat_map(|c| {
        let v = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        (0..4).map(move |i| if i > c.len() { '=' } else { T[(v >> (18 - 6 * i) & 63) as usize] as char })
    }).collect()
}

/// An uncompressed PNG with straight alpha.
fn png(px: &[u32]) -> String {
    png_w(px, W, H)
}

fn png_w(px: &[u32], w: usize, h: usize) -> String {
    let mut raw = Vec::new();
    for row in px.chunks_exact(w) {
        raw.push(0);
        for v in row {
            let a = v >> 24;
            let ch = |s: u32| ((v >> s & 255) * 255).checked_div(a).unwrap_or(0).min(255) as u8;
            raw.extend([ch(16), ch(8), ch(0), a as u8]);
        }
    }
    let mut z = vec![0x78, 0x01];
    let n = raw.chunks(65535).count();
    for (i, c) in raw.chunks(65535).enumerate() {
        z.push((i + 1 == n) as u8);
        z.extend((c.len() as u16).to_le_bytes());
        z.extend((!(c.len() as u16)).to_le_bytes());
        z.extend(c);
    }
    let (mut s1, mut s2) = (1u32, 0u32);
    for b in &raw {
        s1 = (s1 + *b as u32) % 65521;
        s2 = (s2 + s1) % 65521;
    }
    z.extend((s2 << 16 | s1).to_be_bytes());
    let mut out = Vec::from(*b"\x89PNG\r\n\x1a\n");
    let mut head = Vec::new();
    head.extend((w as u32).to_be_bytes());
    head.extend((h as u32).to_be_bytes());
    head.extend([8, 6, 0, 0, 0]);
    for (kind, data) in [(b"IHDR", &head), (b"IDAT", &z), (b"IEND", &Vec::new())] {
        out.extend((data.len() as u32).to_be_bytes());
        let mut crc = !0u32;
        for b in kind.iter().chain(data.iter()) {
            crc ^= *b as u32;
            for _ in 0..8 {
                crc = crc >> 1 ^ (0xEDB8_8320 & (crc & 1).wrapping_neg());
            }
        }
        out.extend(kind);
        out.extend(data);
        out.extend((!crc).to_be_bytes());
    }
    base64(&out)
}

fn main() {
    let dir = std::env::args().nth(1).expect("usage: uishot <folder>");
    let dev = rc::Device { id: 1, name: "DJI".into(), vid: 0x2CA3, pid: 0x1021, axes: 5, buttons: 24, ranges: [(0.0, 65535.0); rc::AXES] };
    let snap = rc::Snapshot { axes: [40000.0; 6], buttons: 0b100010 };
    let ch = [0.45, 0.35, 0.1, -0.2, 1.0, -1.0, -1.0, -1.0, 1.0, -1.0];
    let live = RadioLive { dev, snap, ch };
    let shot = |name: &str, w: f32, h: f32, draw: &dyn Fn(&Ui), pic: String| {
        let svg = Svg { w, h, s: Default::default(), n: RefCell::new(0), pic };
        draw(&Ui::with(&svg, w / h));
        let body = svg.s.into_inner();
        std::fs::write(format!("{dir}/{name}.svg"), format!("<svg xmlns='http://www.w3.org/2000/svg' width='{w}' height='{h}'><defs><linearGradient id='sky' x1='0' x2='0' y1='0' y2='1'><stop offset='0' stop-color='#6fb1e0'/><stop offset='.55' stop-color='#f3c9a0'/><stop offset='1' stop-color='#4d6b52'/></linearGradient></defs><rect width='{w}' height='{h}' fill='url(#sky)'/>{body}</svg>")).unwrap();
    };
    let values = |id: Id| match id {
        Id::Drone(n) => (n == 4) as i32,
        Id::Volume => 8,
        Id::Air => 2,
        Id::Camera | Id::Start | Id::Perf => 0,
        Id::Fly | Id::Race | Id::Strike => 0,
        _ => 1,
    };
    let mut p = Preview::default();
    for (name, w, sel, flying, radio) in [
        ("fly", 1920.0, Id::Mode, true, true),
        ("drone_whoop", 1920.0, Id::Drone(0), false, true),
        ("drone_5", 1920.0, Id::Drone(4), false, false),
        ("view", 1920.0, Id::Hud, false, true),
        ("race", 1920.0, Id::Arena, false, true),
        ("setup", 1920.0, Id::Update, false, true),
        ("gates", 1920.0, Id::Gates, false, true),
        ("gates_0", 1920.0, Id::Gates, false, true),
        ("gates_2", 1920.0, Id::Gates, false, true),
        ("gates_3", 1920.0, Id::Gates, false, true),
        ("gates_4", 1920.0, Id::Gates, false, true),
        ("gates_5", 1920.0, Id::Gates, false, true),
        ("options", 1920.0, Id::Angle, false, true),
        ("kamikaze", 1920.0, Id::Blast, false, true),
        ("narrow", 1080.0, Id::Drone(2), false, true),
    ] {
        let mut m = Menu::new(&values);
        m.select(sel);
        m.set(Id::Fly, flying as i32);
        if let Some(shape) = name.strip_prefix("gates_") {
            m.set(Id::Gates, shape.parse().unwrap());
        }
        for _ in 0..40 {
            p.motion.update(0.03, radio.then_some([ch[0], ch[1], ch[2], ch[3]]));
        }
        p.render(drones::get(m.shown_drone()));
        shot(name, w, 1080.0, &|ui| screens::draw_menu(ui, &m, flying, radio.then_some(&live), &DroneView { texture: Some(1), logo: Some(2), analog: None, best: Some(41.27) }), png(&p.pixels));
    }
    let mut fr = Frame::zeroed();
    fr.battery.voltage = 24.1;
    fr.battery.cell_voltage = 4.0;
    fr.battery.mah_drawn = 210.0;
    fr.speed_kmh = 64.0;
    fr.position[2] = 31.0;
    fr.sim_time = 83.0;
    fr.video.signal_strength = 0.96;
    fr.flags = DRONE_ARMED;
    fr.channels[..10].copy_from_slice(&ch);
    shot("hud", 1920.0, 1080.0, &|ui| screens::draw_hud(ui, &fr, View::Fpv, 0.0, 1.0, true, true, None), String::new());

    // The courses, for the maps on the web page.
    let maps: Vec<String> = race::ARENAS.iter().map(|a| {
        let at: Vec<String> = race::places(a, [0.0, 0.0]).iter().map(|p| format!("{:.1},{:.1}", p[0], p[1])).collect();
        format!("{}|{}|{}|{}|{}|{}", a.id, a.name, a.kind, a.circuit, at.join(" "), a.about)
    }).collect();
    std::fs::write(std::path::Path::new(&dir).join("courses.txt"), maps.join("\n")).unwrap();

    // A race and a kamikaze run, seen from a drone that looks north.
    let mut cam: fpvi::fpv::Camera = unsafe { std::mem::zeroed() };
    (cam.forward, cam.right, cam.up, cam.fov_y_degrees) = ([0.0, 0.990, -0.139], [1.0, 0.0, 0.0], [0.0, 0.139, 0.990], 95.0);
    cam.position = [0.0, 0.0, 9.0];
    let gates = race::aim(&[[-20.0, -20.0, 6.0], [2.5, 11.0, 6.5], [13.0, 34.0, 7.0], [30.0, 50.0, 6.0]], true, 3.0);
    let mut r = race::Race::new(0, gates, true, 3, Some(41.27));
    (r.started, r.lap_start, r.lap, r.next, r.last_lap) = (Some(20.0), 62.9, 1, 1, Some(42.9));
    use fpvi::analog;
    shot("analog", 1920.0, 1080.0, &|ui| {
        analog::draw(ui, fpvi::ui::Area { x: 0.0, y: 0.0, w: ui.a, h: 1.0 }, &[Some(1), Some(1), Some(1), Some(1), None], 4.2, 2);
        screens::draw_race(ui, &r, &cam, 83.0, true, true);
        screens::draw_hud(ui, &fr, View::Fpv, 0.0, 1.0, true, true, None);
    }, png_w(&analog::grain(0), analog::W, analog::H));
    shot("race_hud", 1920.0, 1080.0, &|ui| {
        screens::draw_race(ui, &r, &cam, 83.0, true, true);
        screens::draw_hud(ui, &fr, View::Fpv, 0.0, 1.0, true, true, None);
    }, String::new());
    let s = screens::StrikeView { live: true, target: Some(([4.0, 38.0, 0.5], "BOAT")), hits: 3, runs: 5 };
    let away = screens::StrikeView { live: true, target: Some(([90.0, 20.0, 0.5], "VEHICLE")), hits: 3, runs: 5 };
    shot("strike_away", 1920.0, 1080.0, &|ui| screens::draw_strike(ui, &away, &cam, true), String::new());
    shot("strike_hud", 1920.0, 1080.0, &|ui| {
        screens::draw_strike(ui, &s, &cam, true);
        screens::draw_hud(ui, &fr, View::Fpv, 0.0, 1.0, true, true, None);
    }, String::new());
}
