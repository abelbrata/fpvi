//! Runs the real FPVI.asi in a made-up world (see `mockhook`) and plays through it with key presses:
//! shortcuts in flight, a race, a kamikaze run, and the way back to the player.
//!
//!   cargo build --release && cargo build --release --examples
//!   target/release/examples/mockgame.exe <fpvi.dll> <libfpv.dll> [race|kamikaze|turtle|blasts]

use std::time::{Duration, Instant};
use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};

struct Mock {
    key: extern "C" fn(i32, i32, i32, i32),
    state: unsafe extern "C" fn(*mut f32),
    text: unsafe extern "C" fn(i32, *mut u8, usize) -> usize,
    dir: std::path::PathBuf,
    channels: Option<unsafe extern "C" fn(*const f32, u32) -> i32>,
    bad: std::cell::Cell<u32>,
}

fn load(p: &std::path::Path) -> *mut std::ffi::c_void {
    let w: Vec<u16> = p.to_str().unwrap().encode_utf16().chain(Some(0)).collect();
    let h = unsafe { LoadLibraryW(w.as_ptr()) };
    assert!(!h.is_null(), "cannot load {}", p.display());
    h
}
macro_rules! get {
    ($h:expr, $n:literal) => { unsafe { std::mem::transmute(GetProcAddress($h, concat!($n, "\0").as_ptr()).expect($n)) } };
}

impl Mock {
    fn st(&self) -> [f32; 14] {
        let mut s = [0.0; 14];
        unsafe { (self.state)(s.as_mut_ptr()) };
        s
    }
    fn read(&self, which: i32) -> String {
        let mut b = vec![0u8; 1 << 16];
        let n = unsafe { (self.text)(which, b.as_mut_ptr(), b.len()) };
        String::from_utf8_lossy(&b[..n]).into()
    }
    fn log(&self) -> String {
        std::fs::read_to_string(self.dir.join("FPVI/fpvi.log")).unwrap_or_default()
    }
    fn wait(&self, secs: f32) {
        std::thread::sleep(Duration::from_secs_f32(secs));
    }
    fn until(&self, secs: f32, f: impl Fn() -> bool) -> bool {
        let t = Instant::now();
        while t.elapsed().as_secs_f32() < secs {
            if f() { return true; }
            self.wait(0.02);
        }
        f()
    }
    fn tap(&self, vk: u8) {
        (self.key)(vk as i32, 0, 0, 0);
        self.wait(0.04);
        (self.key)(vk as i32, 0, 0, 1);
        self.wait(0.10);
    }
    /// The way it was in the game: Windows does not see Ctrl and Alt, only the key events tell.
    fn combo(&self, vk: u8) {
        (self.key)(0x11, 0, 0, 0);
        (self.key)(0x12, 0, 1, 0);
        self.tap(vk);
        (self.key)(0x12, 0, 0, 1);
        (self.key)(0x11, 0, 0, 1);
        self.wait(0.10);
    }
    /// Only the "with Alt" flag of the key itself.
    fn alt_only(&self, vk: u8) {
        (self.key)(vk as i32, 0, 1, 0);
        (self.key)(vk as i32, 0, 1, 1);
        self.wait(0.15);
    }
    fn sees(&self, s: &str) -> bool {
        self.read(0).contains(s)
    }
    fn check(&self, what: &str, ok: bool) {
        println!("{} {what}", if ok { "ok  " } else { "FAIL" });
        if !ok {
            self.bad.set(self.bad.get() + 1);
            println!("     screen: {}", self.read(0).replace('\n', " | "));
        }
    }
    fn sticks(&mut self, ch: [f32; 10]) {
        let f = *self.channels.get_or_insert_with(|| get!(load(std::path::Path::new("libfpv.dll")), "fpv_input_set_channels"));
        unsafe { f(ch.as_ptr(), 10) };
    }
    /// Angle mode, steering for `to`. Returns the distance left.
    fn steer(&mut self, to: [f32; 3], v: &mut ([f32; 3], Instant)) -> f32 {
        let s = self.st();
        let dt = v.1.elapsed().as_secs_f32().max(0.001);
        let vel = [0, 1, 2].map(|i| ((s[i] - v.0[i]) / dt).clamp(-40.0, 40.0));
        *v = ([s[0], s[1], s[2]], Instant::now());
        let d = [to[0] - s[0], to[1] - s[1], to[2] - s[2]];
        let (sn, cs) = s[5].sin_cos();
        let want = |i: usize| (d[i] * 1.0).clamp(-12.0, 12.0) - vel[i];
        let fwd = -want(0) * sn + want(1) * cs;
        let right = want(0) * cs + want(1) * sn;
        let up = (d[2] * 1.6).clamp(-4.0, 5.0) - vel[2];
        self.sticks([(right * 0.12).clamp(-0.6, 0.6), (fwd * 0.12).clamp(-0.6, 0.6), (-0.45 + up * 0.10).clamp(-0.9, 0.6), 0.0, 1.0, 1.0, -1.0, -1.0, 1.0, -1.0]);
        (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
    }
    fn arm(&mut self) -> bool {
        for (n, aux1) in [(60, -1.0), (30, 1.0)] {
            for _ in 0..n {
                self.sticks([0.0, 0.0, -1.0, 0.0, aux1, 1.0, -1.0, -1.0, 1.0, -1.0]);
                self.wait(0.02);
            }
        }
        self.until(1.0, || self.sees("ARMED") && !self.sees("DISARMED"))
    }
}

/// The gates as the log lists them.
fn gates(log: &str) -> Vec<[f32; 3]> {
    let l = log.lines().rfind(|l| l.contains("ready, start")).unwrap_or("");
    let nums: Vec<f32> = l.split("gates at").nth(1).unwrap_or("").split(['[', ']', ',', ' ']).filter_map(|s| s.parse().ok()).collect();
    nums.chunks(3).map(|c| [c[0], c[1], c[2]]).collect()
}

fn race(m: &mut Mock) {
    // Race: second tab, the big button.
    m.combo(b'D');
    m.tap(b'E');
    m.check("the RACE tab shows the arena", m.sees("Around me") && m.sees("BEST LAP"));
    m.tap(0x20);
    m.check("the race starts", m.until(20.0, || m.sees("FLY THROUGH THE GATE")));
    let g = gates(&m.log());
    m.check(&format!("{} gates placed", g.len()), g.len() == 8);
    let armed = m.arm();
    m.check("the drone arms at the start", armed);
    let mut v = ([0.0; 3], Instant::now());
    let mut lap = g.clone();
    lap.push(g[0]);
    let n = g.len();
    let mut reached = 0;
    for (i, p) in lap.iter().enumerate() {
        let q = g[(i + 1) % n];
        let l = (q[0] - p[0]).hypot(q[1] - p[1]);
        // Aim a little past the gate so it is flown through, not stopped at.
        let past = [p[0] + (q[0] - p[0]) / l * 5.0, p[1] + (q[1] - p[1]) / l * 5.0, p[2]];
        let t = Instant::now();
        let log_gate = i + 1;
        let o = g[(i + n - 1) % n];
        let k = (p[0] - o[0]).hypot(p[1] - o[1]);
        let before = [p[0] - (p[0] - o[0]) / k * 4.0, p[1] - (p[1] - o[1]) / k * 5.0, p[2]];
        let mut lined_up = false;
        while t.elapsed().as_secs_f32() < 16.0 {
            if !lined_up {
                lined_up = m.steer(before, &mut v) < 3.0;
            } else if m.steer(past, &mut v) < 2.0 {
                lined_up = false; // missed: round again
            }
            m.wait(0.016);
            if m.sees(&format!("GATE {log_gate} / {n}")) && i + 1 < lap.len() || m.sees("FINISHED") {
                reached += 1;
                break;
            }
        }
        if i == 2 {
            m.tap(b'R');
            let s = m.st();
            let d = (s[0] - g[2][0]).hypot(s[1] - g[2][1]);
            m.check(&format!("R goes back to the last gate ({d:.1} m from it), clock running"), d < 5.0 && m.sees("LAP 1 / 1"));
            m.arm();
            v = ([0.0; 3], Instant::now());
        }
        if reached <= i {
            break;
        }
    }
    m.check(&format!("{reached} of {} gates flown, the race finishes", lap.len()), m.sees("FINISHED"));
    m.check("the best lap is saved", std::fs::read_to_string(m.dir.join("FPVI/best-laps.txt")).is_ok_and(|t| t.contains("eight = ")));
    m.combo(b'R');
    m.check("Ctrl+Alt+R starts the race over", m.until(3.0, || m.sees("FLY THROUGH THE GATE")));
    m.tap(b'K');
    m.check("K stops the race, the drone stays", m.until(1.0, || !m.sees("GATE") && m.sees("ALTITUDE")) && m.log().contains("race: over"));
    m.tap(b'L');
    m.check("L goes back to the player", m.until(9.0, || m.st()[7] == 0.0 && m.st()[6] == 0.0 && m.st()[8] == 0.0));
    m.wait(0.7);
}

fn kamikaze(m: &mut Mock) {
    // Kamikaze: third tab, the big button.
    m.combo(b'D');
    for _ in 0..2 { m.tap(b'E'); }
    m.check("its tab says START KAMIKAZE", m.sees("START KAMIKAZE"));
    m.tap(0x20);
    m.check("kamikaze: the charge starts safe", m.until(8.0, || m.sees("CHARGE SAFE")));
    let armed = m.arm();
    m.check("it arms", armed);
    let s = m.st();
    m.check("no bang on the ground", s[9] == 0.0);
    let home = [s[0], s[1], s[2]];
    let mut v = (home, Instant::now());
    let t = Instant::now();
    while t.elapsed().as_secs_f32() < 5.0 {
        m.steer([home[0], home[1] + 25.0, home[2] + 14.0], &mut v);
        m.wait(0.016);
    }
    m.check("live in the air, target marked", m.sees("CHARGE LIVE") && m.log().contains("target marked"));
    let t = Instant::now();
    while m.st()[9] == 0.0 && t.elapsed().as_secs_f32() < 6.0 {
        m.sticks([0.0, 0.5, -1.0, 0.0, 1.0, 1.0, -1.0, -1.0, 1.0, -1.0]);
        m.wait(0.016);
    }
    m.check("the impact sets off three explosions", m.st()[9] == 3.0);
    m.check("the blast is seen from outside", m.until(1.5, || m.sees("DETONATED") || m.sees("TARGET HIT")));
    m.check("then a new drone at the start", m.until(12.0, || m.sees("CHARGE SAFE") && { let s = m.st(); (s[0] - home[0]).hypot(s[1] - home[1]) < 4.0 }));
    m.tap(b'K');
    m.check("K stops the run, the drone stays", m.until(1.0, || !m.sees("CHARGE") && m.sees("ALTITUDE")));
    m.tap(b'M');
    m.check("the menu offers it again", m.sees("START KAMIKAZE") || { for _ in 0..2 { m.tap(b'E'); } m.sees("START KAMIKAZE") });
    m.tap(0x20);
    m.check("and starts it in the air", m.until(1.0, || m.sees("CHARGE SAFE")));
    m.wait(0.7);
    m.combo(b'F');
    m.check("landed", m.until(9.0, || m.st()[7] == 0.0));
    m.wait(0.7);
    m.combo(b'F');
    m.check("Ctrl+Alt+F after it is free flight, without a charge", m.until(8.0, || m.sees("ALTITUDE")) && !m.sees("CHARGE"));
    m.wait(0.7);
    m.combo(b'F');
    m.check("and back to the player", m.until(9.0, || m.st()[7] == 0.0 && m.st()[6] == 0.0 && m.st()[8] == 0.0));
}

/// Blast after blast with the motors at full power: every new drone has to stand on its feet.
/// A race whose first gate is over water: `north`, or `all` when there is no land at all.
fn sea(m: &mut Mock, all: bool) {
    m.combo(b'D');
    m.tap(b'E');
    m.tap(0x20);
    m.check("the race starts", m.until(12.0, || m.log().contains("launched at")));
    m.wait(0.5);
    m.wait(0.5);
    let from = m.st();
    m.wait(2.5);
    let s = m.st();
    m.check(&format!("the drone stands still, camera at {:.2} {:.2} {:.2}, from {:.2} {:.2} {:.2}", s[0], s[1], s[2], from[0], from[1], from[2]), (0..3).all(|i| (s[i] - from[i]).abs() < 0.1));
    if all {
        m.check("above the water", s[2] > 13.0 && s[2] < 14.5);
    } else {
        m.check("on land, at another gate", s[1] < 50.0 && m.log().contains("so it starts at gate"));
    }
    m.log().lines().filter(|l| l.contains("race:") && !l.contains("raised")).for_each(|l| println!("     {l}"));
}

/// Runway Drag in the woods: it has to find the clearing, or start in the air when there is none (`all`).
fn woods(m: &mut Mock, all: bool) {
    m.combo(b'D');
    m.tap(b'E');
    m.tap(0x20);
    m.check("the race starts", m.until(25.0, || m.log().contains("launched at")));
    m.wait(0.5);
    let s = m.st();
    let clear = |x: f32, y: f32| (x + 1650.0).abs() < 232.0 && (y + 450.0).abs() < 62.0;
    let log = m.log();
    if all {
        m.wait(2.0);
        let t = m.st();
        m.check(&format!("it starts in the air and waits there: {:.1}", t[2]), log.contains("so it starts in the air") && t[2] > 14.0 && (t[2] - s[2]).abs() < 0.1);
    } else {
        m.check(&format!("the start is in the clearing: {:.0} {:.0}", s[0], s[1]), clear(s[0], s[1]));
        let gates = log.lines().find_map(|l| l.split_once("gates at [[")).map_or("", |g| g.1);
        let gates: Vec<Vec<f32>> = gates.trim_end_matches(']').split("], [").map(|g| g.split(", ").filter_map(|v| v.parse().ok()).collect()).collect();
        m.check("and so are all 11 gates", gates.len() == 11 && gates.iter().all(|g| clear(g[0], g[1])));
    }
    log.lines().filter(|l| l.contains("race:")).for_each(|l| println!("     {l}"));
}

fn blasts(m: &mut Mock) {
    m.combo(b'D');
    for _ in 0..2 { m.tap(b'E'); }
    m.tap(0x20);
    m.check("kamikaze starts", m.until(8.0, || m.sees("CHARGE SAFE")));
    m.wait(0.5);
    let home = m.st();
    for (n, roll) in [(1, 0.8), (2, -0.8), (3, 0.3)] {
        m.arm();
        let t = Instant::now();
        while !m.sees("CHARGE LIVE") && t.elapsed().as_secs_f32() < 6.0 {
            m.sticks([0.0, 0.3, 0.3, 0.0, 1.0, 1.0, -1.0, -1.0, 1.0, -1.0]);
            m.wait(0.01);
        }
        // Set off in a hard roll, when the four motors turn at very different speeds.
        for _ in 0..8 {
            m.sticks([roll, 0.8, 0.9, 0.9, 1.0, -1.0, -1.0, -1.0, 1.0, -1.0]);
            m.wait(0.01);
        }
        m.tap(b'X');
        let bang = m.until(1.5, || m.sees("DETONATED") || m.sees("TARGET HIT"));
        // What the radio thread sends from now on.
        m.sticks([0.0, 0.0, -1.0, 0.0, -1.0, 1.0, -1.0, -1.0, 1.0, -1.0]);
        let new = m.until(12.0, || m.sees("CHARGE SAFE"));
        let (mut worst, mut far) = (0f32, 0f32);
        let t = Instant::now();
        while t.elapsed().as_secs_f32() < 2.5 {
            let s = m.st();
            worst = worst.max(s[4].abs());
            far = far.max((s[0] - home[0]).hypot(s[1] - home[1]).max((s[2] - home[2]).abs()));
            m.wait(0.01);
        }
        m.check(&format!("blast {n}: the new drone stands still (rolled {:.0} deg, moved {far:.2} m)", worst.to_degrees()), bang && new && worst < 0.1 && far < 0.15 && !m.sees("UPSIDE DOWN"));
    }
    // Another drone picked in the air is a new one too.
    m.arm();
    let t = Instant::now();
    while t.elapsed().as_secs_f32() < 0.8 {
        m.sticks([0.6, 0.5, 0.4, 0.5, 1.0, 1.0, -1.0, -1.0, 1.0, -1.0]);
        m.wait(0.01);
    }
    m.tap(b'M');
    m.tap(b'E');
    m.tap(0x28);
    m.tap(0x0D);
    m.sticks([0.0, 0.0, -1.0, 0.0, -1.0, 1.0, -1.0, -1.0, 1.0, -1.0]);
    m.check("another drone is picked", m.log().contains("drone type: 5 inch Racer 6S"));
    m.wait(0.8);
    m.tap(b'M');
    let mut worst = 0f32;
    let t = Instant::now();
    while t.elapsed().as_secs_f32() < 2.5 {
        worst = worst.max(m.st()[4].abs());
        m.wait(0.01);
    }
    let s = m.st();
    m.check(&format!("it stands at the start (rolled {:.0} deg)", worst.to_degrees()), worst < 0.1 && (s[0] - home[0]).hypot(s[1] - home[1]) < 0.3);
    let armed = m.arm();
    m.check("and arms", armed);
}

/// Rolls the drone over in acro, drops it on its back and gets it up again with T.
fn turtle(m: &mut Mock) {
    m.combo(b'F');
    m.check("it takes off", m.until(8.0, || m.sees("ALTITUDE")));
    m.arm();
    m.tap(b'T');
    m.check("T does nothing to an upright drone", !m.sees("TURTLE MODE"));
    let mut down = false;
    for _ in 0..12 {
        m.arm();
        let hold = |m: &mut Mock, secs: f32, roll: f32, thr: f32| {
            let t = Instant::now();
            while t.elapsed().as_secs_f32() < secs {
                m.sticks([roll, 0.0, thr, 0.0, 1.0, -1.0, -1.0, -1.0, 1.0, -1.0]);
                m.wait(0.01);
            }
        };
        // Only just off the ground: from higher up it tumbles and lands any way up.
        let (z, t) = (m.st()[2], Instant::now());
        while m.st()[2] < z + 0.7 && t.elapsed().as_secs_f32() < 2.0 {
            hold(m, 0.01, 0.0, -0.1);
        }
        let t = Instant::now();
        while m.st()[4].abs() < 2.7 && t.elapsed().as_secs_f32() < 1.0 {
            m.sticks([0.7, 0.0, -0.8, 0.0, 1.0, -1.0, -1.0, -1.0, 1.0, -1.0]);
            m.wait(0.004);
        }
        hold(m, 0.12, 0.0, -0.8); // stops the roll
        m.sticks([0.0, 0.0, -1.0, 0.0, -1.0, -1.0, -1.0, -1.0, -1.0, -1.0]);
        down = m.until(4.0, || m.sees("UPSIDE DOWN"));
        if down { break; }
        m.tap(b'R');
        m.wait(0.3);
    }
    m.check("dropped on its back, the HUD says so", down);
    m.tap(b'T');
    m.check("T starts turtle mode", m.until(1.0, || m.sees("TURTLE MODE")));
    m.check("it comes up again", m.until(20.0, || m.log().contains("turtle: upright again")));
    m.check("and the notice goes", m.until(1.0, || !m.sees("TURTLE MODE") && !m.sees("UPSIDE DOWN")));
    let armed = m.arm();
    m.check("it arms and flies on", armed);
    m.tap(b'L');
    m.check("L goes back to the player", m.until(9.0, || m.st()[7] == 0.0 && m.st()[6] == 0.0 && m.st()[8] == 0.0));
}

fn main() {
    let mut a = std::env::args().skip(1);
    let (asi, lib) = (a.next().expect("fpvi.dll"), a.next().expect("libfpv.dll"));
    let part = a.next().unwrap_or("all".into());
    let dir = std::env::temp_dir().join(format!("fpvi-mock-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("FPVI")).unwrap();
    std::fs::copy(asi, dir.join("FPVI.asi")).unwrap();
    std::fs::copy(lib, dir.join("FPVI/libfpv.dll")).unwrap();
    let arena = if part == "woods" { "drag" } else { "eight" };
    let mode = if part == "turtle" { "acro" } else { "angle" };
    std::fs::write(dir.join("FPVI/fpvi.ini"), format!("flight.mode = {mode}\nradio.device = 15\naudio.enabled = 0\nrace.arena = {arena}\nrace.laps = 1\nupdate.mode = off\nview.analog = strong\nrace.gates = diamond\n")).unwrap();
    let hook = std::env::current_exe().unwrap().with_file_name("mockhook.dll");
    std::fs::copy(hook, dir.join("ViceHook.dll")).unwrap();
    let h = load(&dir.join("ViceHook.dll"));
    let mut m = Mock { key: get!(h, "mock_key"), state: get!(h, "mock_state"), text: get!(h, "mock_text"), dir: dir.clone(), channels: None, bad: Default::default() };
    load(&dir.join("FPVI.asi"));
    m.check("the plugin runs", m.until(5.0, || m.log().contains("script running")));
    m.wait(0.5); // it registers for the keys right after that

    if let Ok(water) = std::env::var("MOCK_SEA") {
        sea(&mut m, water == "all");
        println!("{} failed", m.bad.get());
        std::process::exit((m.bad.get() > 0) as i32);
    }
    if part == "woods" {
        woods(&mut m, std::env::var("MOCK_WOODS").is_ok_and(|w| w == "all"));
        println!("{} failed", m.bad.get());
        std::process::exit((m.bad.get() > 0) as i32);
    }
    if part == "turtle" || part == "blasts" {
        if part == "turtle" { turtle(&mut m) } else { blasts(&mut m) }
        println!("{} failed", m.bad.get());
        std::process::exit((m.bad.get() > 0) as i32);
    }
    m.combo(b'D');
    m.check("on foot: Ctrl+Alt+D opens the menu", m.sees("KAMIKAZE"));
    m.combo(b'D');
    m.check("and closes it", !m.sees("KAMIKAZE"));
    m.combo(b'F');
    m.check("Ctrl+Alt+F takes off", m.until(8.0, || m.sees("ALTITUDE")));
    m.combo(b'D');
    m.check("in flight: Ctrl+Alt+D opens the menu", m.sees("KAMIKAZE") && m.sees("PAUSED"));
    m.combo(b'D');
    m.check("and closes it", m.until(1.0, || m.sees("ALTITUDE") && !m.sees("KAMIKAZE")));
    m.alt_only(b'D');
    m.check("only the Alt flag known: still opens", m.sees("KAMIKAZE"));
    m.tap(b'M');
    m.check("M closes it", !m.sees("KAMIKAZE"));
    m.tap(b'M');
    m.check("M opens it", m.sees("KAMIKAZE"));
    m.tap(0x1B);
    m.tap(b'C');
    m.check("C changes the camera", m.sees("CHASE [C]"));
    let seen = |s: [f32; 14]| s[11] == 1.0 && s[12] == 1.0 && s[13] < 60.0;
    m.check("the chase camera has a drone to look at", m.until(3.0, || seen(m.st())));
    m.tap(b'C');
    m.check("and so has line of sight", m.until(1.0, || m.sees("LOS") || m.sees("LINE OF SIGHT")) && seen(m.st()));
    m.tap(b'C');
    m.check("in the FPV view it is hidden", m.until(1.0, || m.st()[11] == 1.0 && m.st()[12] == 0.0));
    m.tap(0x21);
    m.check("Page Up tilts the camera by one degree", m.sees("CAMERA ANGLE") && m.sees("26°"));
    (0..9).for_each(|_| { (m.key)(0x21, 0, 0, 0); m.wait(0.05); });
    (m.key)(0x21, 0, 0, 1);
    m.check("and goes on while held", m.until(1.0, || m.sees("35°")));
    m.tap(0x22);
    m.check("Page Down tilts it back", m.until(1.0, || m.sees("34°")));
    for (vk, want) in [(0xBBu8, "35°"), (0x6B, "36°"), (0xBD, "35°"), (0x6D, "34°")] {
        (m.key)(0x11, 0, 0, 0);
        m.tap(vk);
        (m.key)(0x11, 0, 0, 1);
        m.check(&format!("Ctrl and key {vk:#x}: {want}"), m.until(1.0, || m.sees(want)));
    }
    m.check("the new angle is saved", m.until(3.0, || !m.sees("CAMERA ANGLE") && std::fs::read_to_string(m.dir.join("FPVI/fpvi.ini")).is_ok_and(|t| t.contains("view.angle = 34"))));
    m.tap(b'M');
    m.check("the big button says LAND in the air", m.sees("LAND") && m.sees("SPACE"));
    m.tap(0x20);
    m.check("Space lands", m.until(1.0, || m.st()[7] == 0.0 && m.st()[6] == 0.0));
    m.check("no drone body is left behind", m.st()[11] == 0.0);
    m.wait(0.7);
    m.combo(b'D');
    m.check("on foot it says START FLYING", m.sees("START FLYING"));
    m.tap(0x20);
    m.check("Space takes off", m.until(8.0, || m.sees("ALTITUDE") && !m.sees("KAMIKAZE")));
    m.wait(0.7);
    m.combo(b'F');
    m.check("Ctrl+Alt+F lands", m.until(1.0, || m.st()[7] == 0.0 && m.st()[6] == 0.0 && m.st()[2 + 6] == 0.0));
    m.wait(0.7);

    if part != "kamikaze" {
        race(&mut m);
    }
    if part != "race" {
        kamikaze(&mut m);
    }

    let log = m.log();
    m.check("no panic", !log.contains("panic"));
    println!("{}", m.read(1));
    std::fs::write(std::env::temp_dir().join(format!("fpvi-mock-{part}.log")), &log).unwrap();
    println!("{} failed; log in {}", m.bad.get(), std::env::temp_dir().join(format!("fpvi-mock-{part}.log")).display());
    std::process::exit((m.bad.get() > 0) as i32);
}
