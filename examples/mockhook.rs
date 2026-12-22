//! A stand-in for ViceHook.dll with a small made-up world, so `mockgame` can run the real FPVI.asi
//! without the game: rolling ground, a block of houses, one road with cars, the sea to the east.
#![allow(non_snake_case, clippy::missing_safety_doc)]

use std::ffi::{CStr, c_char, c_void};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, AtomicUsize, Ordering::SeqCst};

type Key = unsafe extern "C" fn(u32, u16, u8, i32, i32, i32, i32);
type Main = unsafe extern "C" fn();

static KEY: AtomicUsize = AtomicUsize::new(0);
static KEYS: Mutex<Vec<[i32; 4]>> = Mutex::new(Vec::new());
static LOG: Mutex<Vec<String>> = Mutex::new(Vec::new());
static CAM: Mutex<[f32; 6]> = Mutex::new([0.0; 6]);
static HIT: Mutex<([f32; 3], [f32; 3])> = Mutex::new(([0.0; 3], [0.0; 3]));
static ME: Mutex<[f32; 3]> = Mutex::new([100.0, 50.0, 0.0]);
static FOCUS: Mutex<Option<[f32; 2]>> = Mutex::new(None);
static TEXT: Mutex<Vec<String>> = Mutex::new(Vec::new());
static LAST_TEXT: Mutex<Vec<String>> = Mutex::new(Vec::new());
static FROZEN: AtomicBool = AtomicBool::new(false);
static SCRIPT_CAM: AtomicBool = AtomicBool::new(false);
static CAMS: AtomicI32 = AtomicI32::new(0);
static BOOMS: AtomicU32 = AtomicU32::new(0);
static BLOCKED: AtomicU32 = AtomicU32::new(0);
/// The drone body: how many there are, is it drawn, where.
static BODIES: AtomicI32 = AtomicI32::new(0);
static BODY_SHOWN: AtomicBool = AtomicBool::new(false);
static BODY_AT: Mutex<[f32; 3]> = Mutex::new([0.0; 3]);
static FRAMES: AtomicU32 = AtomicU32::new(0);

#[repr(C)]
pub struct Vec4([f32; 4]);

fn say(s: String) {
    LOG.lock().unwrap().push(s);
}

/// Solid height: None over deep sea, and where nothing is loaded.
/// `MOCK_WOODS`: trees round Runway Drag, a trunk every 9 m, with a clearing north of it; `all`: without one.
/// Their leaves are unknown to probes, as in the game.
fn trunk(x: f32, y: f32) -> bool {
    static WOODS: std::sync::LazyLock<Option<String>> = std::sync::LazyLock::new(|| std::env::var("MOCK_WOODS").ok());
    let Some(woods) = WOODS.as_ref() else { return false };
    let clear = woods != "all" && (x + 1650.0).abs() < 232.0 && (y + 450.0).abs() < 62.0;
    !clear && x.rem_euclid(9.0) < 1.0 && y.rem_euclid(9.0) < 1.0
}

fn ground(x: f32, y: f32) -> Option<f32> {
    let at = FOCUS.lock().unwrap().unwrap_or_else(|| { let m = ME.lock().unwrap(); [m[0], m[1]] });
    if (at[0] - x).hypot(at[1] - y) > 250.0 {
        return None;
    }
    if x > 100_000.0 {
        return None;
    }
    let mut z = 5.0 + 3.0 * (x * 0.02).sin() + 2.0 * (y * 0.03).cos();
    // Houses, 40 m apart, 15 m high; none within 60 m of where the player stands.
    let (hx, hy) = (x.rem_euclid(80.0), y.rem_euclid(80.0));
    if std::env::var("MOCK_WOODS").is_err() && (10.0..26.0).contains(&hx) && (10.0..26.0).contains(&hy) && (x - 100.0).hypot(y - 50.0) > 70.0 {
        z += 15.0;
    }
    Some(z)
}

fn cell_f(c: u64) -> f32 {
    f32::from_bits(c as u32)
}
fn v3(a: &[u64]) -> [f32; 3] {
    [cell_f(a[0]), cell_f(a[0] >> 32), cell_f(a[1])]
}
fn out(p: [f32; 3]) -> [u64; 4] {
    [p[0].to_bits() as u64 | (p[1].to_bits() as u64) << 32, p[2].to_bits() as u64, 0, 0]
}

fn car(n: u64) -> [f32; 3] {
    let (x, y) = (60.0 + n as f32 * 45.0, 130.0);
    [x, y, ground(x, y).unwrap_or(5.0) + 0.6]
}

fn native(id: u64, a: &[u64]) -> [u64; 4] {
    match id {
        0x6471F11FF69D8A77 => [1, 1, 0, 0],
        0x6C660BB25792A0F9 => if a[0] == 1 { let mut p = *ME.lock().unwrap(); p[2] = 1.0 + ground(p[0], p[1]).unwrap_or(5.0); out(p) } else { out(car(a[0] - 100)) },
        0x6DEF2C9A2589560C => [a[0], 0, 0, 0],
        0xA48BC4EA86630383 => [(a[0] == 104) as u64, 0, 0, 0],
        0x5ACC207E04945AEF => [((a[0] % 2) as f32 * 9.0).to_bits() as u64, 0, 0, 0],
        0x18AFB44582A4E077 => [0; 4],
        0xD1F0E9882BD42914 => [1, 0, 0, 0],
        0xF848F103C6D37271 | 0x622A2E49ED7C4747 => [1, 0, 0, 0],
        0x53E25C7ADC65CCAE if a[0] == 500 => { *BODY_AT.lock().unwrap() = v3(&a[2..]); [0; 4] }
        0x37B27ED0E86B4B03 if a[0] == 500 => { BODY_SHOWN.store(a[2] != 0, SeqCst); [0; 4] }
        0x42E65B68B32C7387 => { if unsafe { *(a[0] as *const u64) } == 500 { BODIES.fetch_sub(1, SeqCst); } [0; 4] }
        0x294E68AB82610485 if a[0] == 500 => [0; 4],
        0x294E68AB82610485 => { FROZEN.store(a[2] != 0, SeqCst); [0; 4] }
        0x15B993B9A8320786 => { CAMS.fetch_add(1, SeqCst); [7, 0, 0, 0] }
        0x2802AEBAB1981F49 => { CAMS.fetch_sub(1, SeqCst); [0; 4] }
        0x1B6BD1B0CCD7EE98 => { SCRIPT_CAM.store(a[0] != 0, SeqCst); [0; 4] }
        0x611B6219061182BE => { CAM.lock().unwrap()[..3].copy_from_slice(&v3(&a[1..])); [0; 4] }
        0xF52878E69C20597E => { CAM.lock().unwrap()[3..].copy_from_slice(&v3(&a[1..])); [0; 4] }
        0xB7CB1BED799F158E => [1, 0, 0, 0],
        0x99BABF1DDA091077 => { let p = v3(a); *FOCUS.lock().unwrap() = Some([p[0], p[1]]); [0; 4] }
        0x1B6C104179335083 => { *FOCUS.lock().unwrap() = None; [0; 4] }
        0x6256DACF8290A709 => { BOOMS.fetch_add(1, SeqCst); let p = v3(a); say(format!("explosion type {} at {p:?} scale {} audible {} invisible {} shake {}", a[2], cell_f(a[3]), a[4], a[5], cell_f(a[6]))); [0; 4] }
        0x5CE1AA79C886F927 => {
            let (p, q) = (v3(a), v3(&a[2..]));
            let d = [q[0] - p[0], q[1] - p[1], q[2] - p[2]];
            let l = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
            let n = ((l / 0.5).ceil() as usize).clamp(1, 4000);
            for i in 0..=n {
                let k = i as f32 / n as f32;
                let s = [p[0] + d[0] * k, p[1] + d[1] * k, p[2] + d[2] * k];
                let Some(mut z) = ground(s[0], s[1]) else { continue };
                if trunk(s[0], s[1]) { z += 12.0; }
                if s[2] <= z {
                    let end = if d[2] < -0.5 * l { [s[0], s[1], z] } else { s };
                    *HIT.lock().unwrap() = (end, if d[2] < -0.5 * l { [0.0, 0.0, 1.0] } else { [-d[0] / l, -d[1] / l, -d[2] / l] });
                    return [2, 0, 0, 0];
                }
            }
            [1, 0, 0, 0]
        }
        0xAEF704E212175383 => {
            let (e, n) = *HIT.lock().unwrap();
            unsafe {
                *(a[1] as *mut u32) = (a[0] == 2) as u32;
                *(a[2] as *mut [f32; 3]) = e;
                *(a[3] as *mut [f32; 3]) = n;
            }
            [2, 0, 0, 0]
        }
        0xD77EC09603574DC0 => {
            // A flood 12 m high: north of the player, or everywhere.
            static SEA: std::sync::LazyLock<String> = std::sync::LazyLock::new(|| std::env::var("MOCK_SEA").unwrap_or_default());
            let wet = SEA.as_str() == "all" || (SEA.as_str() == "north" && v3(a)[1] > 50.0);
            if wet { unsafe { *(a[2] as *mut f32) = 12.0 } }
            [wet as u64, 0, 0, 0]
        }
        _ => [0; 4],
    }
}

static CALL: Mutex<(u64, Vec<u64>)> = Mutex::new((0, Vec::new()));
static mut RESULT: [u64; 16] = [0; 16];

#[unsafe(no_mangle)] pub unsafe extern "C" fn nativeInit(id: u64) { *CALL.lock().unwrap() = (id, Vec::new()); }
#[unsafe(no_mangle)] pub unsafe extern "C" fn nativePush64(c: u64) { CALL.lock().unwrap().1.push(c); }
#[unsafe(no_mangle)] pub unsafe extern "C" fn nativeCall() -> *mut u64 {
    let (id, args) = std::mem::take(&mut *CALL.lock().unwrap());
    let r = native(id, &args);
    unsafe {
        let p = &raw mut RESULT as *mut u64;
        for (i, v) in r.iter().enumerate() { *p.add(i) = *v; }
        p
    }
}
#[unsafe(no_mangle)] pub unsafe extern "C" fn nativeExists(_: u64) -> i32 { 1 }
#[unsafe(no_mangle)] pub unsafe extern "C" fn scriptRegister(_m: *mut c_void, f: Main) {
    let f = f as usize;
    std::thread::spawn(move || unsafe { std::thread::sleep(std::time::Duration::from_millis(200)); std::mem::transmute::<usize, Main>(f)() });
}
#[unsafe(no_mangle)] pub unsafe extern "C" fn scriptUnregister(_: *mut c_void) {}
/// A frame ends: the texts of it are kept, waiting keys go to the plugin.
#[unsafe(no_mangle)] pub unsafe extern "C" fn scriptWait(_: u32) {
    *LAST_TEXT.lock().unwrap() = std::mem::take(&mut *TEXT.lock().unwrap());
    std::thread::sleep(std::time::Duration::from_millis(8));
    let keys = std::mem::take(&mut *KEYS.lock().unwrap());
    if let f @ 1.. = KEY.load(SeqCst) {
        let f = unsafe { std::mem::transmute::<usize, Key>(f) };
        for [vk, scan, alt, up] in keys { unsafe { f(vk as u32, 1, scan as u8, 0, alt, up, up) } }
    }
    FRAMES.fetch_add(1, SeqCst);
}
#[unsafe(no_mangle)] pub unsafe extern "C" fn keyboardHandlerRegister(f: Key) { KEY.store(f as usize, SeqCst); }
#[unsafe(no_mangle)] pub unsafe extern "C" fn keyboardHandlerUnregister(_: Key) { KEY.store(0, SeqCst); }
#[unsafe(no_mangle)] pub unsafe extern "C" fn blockGameInput(w: u32) { BLOCKED.store(w, SeqCst); }
#[unsafe(no_mangle)] pub unsafe extern "C" fn drawText(s: *const c_char, _: f32, _: f32, _: f32, _: u32, _: i32) { TEXT.lock().unwrap().push(unsafe { CStr::from_ptr(s) }.to_string_lossy().into()); }
#[unsafe(no_mangle)] pub unsafe extern "C" fn drawTextFont(s: *const c_char, x: f32, y: f32, z: f32, c: u32, a: i32, _: i32) { unsafe { drawText(s, x, y, z, c, a) } }
#[unsafe(no_mangle)] pub unsafe extern "C" fn drawRect(_: f32, _: f32, _: f32, _: f32, _: u32) {}
#[unsafe(no_mangle)] pub unsafe extern "C" fn drawPoly(_: *const f32, _: i32, _: u32) {}
#[unsafe(no_mangle)] pub unsafe extern "C" fn showNotification(s: *const c_char) { say(format!("note: {}", unsafe { CStr::from_ptr(s) }.to_string_lossy())); }
#[unsafe(no_mangle)] pub unsafe extern "C" fn logLine(_: *const c_char) {}
#[unsafe(no_mangle)] pub unsafe extern "C" fn getGameVersion() -> u32 { 0 }
#[unsafe(no_mangle)] pub unsafe extern "C" fn getHookVersion() -> u32 { 0x1B01 }
#[unsafe(no_mangle)] pub unsafe extern "C" fn worldGetAll(kind: i32, out: *mut [u64; 2], cap: i32) -> i32 {
    if kind != 1 { return 0; }
    for i in 0..cap.min(5) { unsafe { *out.add(i as usize) = [100 + i as u64, 1] } }
    5
}

#[unsafe(no_mangle)] pub unsafe extern "C" fn spawnVehicle(_key: u64, p: Vec4, _heading: f32, out: *mut [u64; 2]) -> i32 {
    *BODY_AT.lock().unwrap() = [p.0[0], p.0[1], p.0[2]];
    BODIES.fetch_add(1, SeqCst);
    BODY_SHOWN.store(true, SeqCst);
    unsafe { *out = [500, 1] };
    1
}

// ---- for mockgame ----

#[unsafe(no_mangle)] pub extern "C" fn mock_key(vk: i32, scan: i32, alt: i32, up: i32) { KEYS.lock().unwrap().push([vk, scan, alt, up]); }
/// Camera (6), then: frozen, script camera on, cameras alive, explosions, frames,
/// drone bodies, body drawn, body to camera in metres.
#[unsafe(no_mangle)] pub unsafe extern "C" fn mock_state(out: *mut f32) {
    let c = *CAM.lock().unwrap();
    let b = *BODY_AT.lock().unwrap();
    let away = ((b[0] - c[0]).powi(2) + (b[1] - c[1]).powi(2) + (b[2] - c[2]).powi(2)).sqrt();
    let rest = [FROZEN.load(SeqCst) as i32 as f32, SCRIPT_CAM.load(SeqCst) as i32 as f32, CAMS.load(SeqCst) as f32, BOOMS.load(SeqCst) as f32, FRAMES.load(SeqCst) as f32, BODIES.load(SeqCst) as f32, BODY_SHOWN.load(SeqCst) as i32 as f32, away];
    for (i, v) in c.iter().chain(&rest).enumerate() { unsafe { *out.add(i) = *v } }
}
/// Texts of the last frame (0) or the events so far (1), one per line. Returns the length.
#[unsafe(no_mangle)] pub unsafe extern "C" fn mock_text(which: i32, out: *mut u8, cap: usize) -> usize {
    let s = if which == 0 { LAST_TEXT.lock().unwrap().join("\n") } else { LOG.lock().unwrap().join("\n") };
    let n = s.len().min(cap);
    unsafe { std::ptr::copy_nonoverlapping(s.as_ptr(), out, n) };
    n
}
