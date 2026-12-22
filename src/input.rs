//! Radio thread and keyboard handling.
//!
//! * The radio thread polls the USB joystick at about 500 Hz and hands libfpv the ten channels.
//!   It only runs while a drone flies, so it costs nothing on foot.
//! * The ViceHook key handler turns Ctrl+Alt combos into pending actions (the script fiber runs
//!   them next frame) and forwards the flight keys to libfpv's keyboard fallback.

use crate::turtle;
use crate::config::Config;
use crate::fpv::Api;
use crate::keys::Mods;
use crate::rc;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, Ordering};
use std::sync::{Arc, OnceLock, RwLock};
use std::time::Duration;
use windows_sys::Win32::System::Threading::GetCurrentProcessId;
use windows_sys::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};
use windows_sys::Win32::Media::{timeBeginPeriod, timeEndPeriod};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_CONTROL, VK_MENU, VK_SHIFT};
use std::sync::atomic::AtomicU64;
use std::time::Instant;

pub const ACT_MENU: u32 = 1 << 0;
pub const ACT_FLY: u32 = 1 << 1;
pub const ACT_RESET: u32 = 1 << 2;
pub const ACT_CAMERA: u32 = 1 << 3;
pub const ACT_MOVE: u32 = 1 << 4;
pub const ACT_PROPS: u32 = 1 << 5;
pub const ACT_CALIB: u32 = 1 << 6;
pub const ACT_CONFIRM: u32 = 1 << 7;
pub const ACT_CANCEL: u32 = 1 << 8;
pub const ACT_NEXT_DEVICE: u32 = 1 << 9;
pub const ACT_UP: u32 = 1 << 10;
pub const ACT_DOWN: u32 = 1 << 11;
pub const ACT_LEFT: u32 = 1 << 12;
pub const ACT_RIGHT: u32 = 1 << 13;
pub const ACT_SETSTART: u32 = 1 << 14;
pub const ACT_TAB_PREV: u32 = 1 << 15;
pub const ACT_TAB_NEXT: u32 = 1 << 16;
pub const ACT_HUD: u32 = 1 << 17;
/// Back to the last gate in a race, else the same as a reset.
pub const ACT_CHECK: u32 = 1 << 18;
/// Set off the kamikaze charge.
pub const ACT_BOOM: u32 = 1 << 19;
/// Space: the big button of the menu.
pub const ACT_START: u32 = 1 << 22;
pub const ACT_TURTLE: u32 = 1 << 23;
/// Stop the race or the kamikaze run, the flight goes on.
pub const ACT_STOP: u32 = 1 << 24;
/// With `ACT_FLY`: take off for a kamikaze run. Only the menu sets it.
pub const ACT_KAMI: u32 = 1 << 25;
pub const ACT_ANGLE_UP: u32 = 1 << 20;
pub const ACT_ANGLE_DOWN: u32 = 1 << 21;

/// Actions waiting for the script fiber.
static PENDING: AtomicU32 = AtomicU32::new(0);
/// True while a drone flies: the radio thread works and the flight keys go to libfpv.
pub static FLYING: AtomicBool = AtomicBool::new(false);
/// True while the radio wizard runs: Enter and Esc go to it, and the game does not see them.
pub static WIZARD: AtomicBool = AtomicBool::new(false);
/// True while the menu is open: the arrows, Enter and Esc go to it.
pub static MENU: AtomicBool = AtomicBool::new(false);
/// True while the mod waits for the map to load (Esc cancels).
pub static BUSY: AtomicBool = AtomicBool::new(false);

/// What the radio thread maps with. Replaced live when the wizard saves.
static RADIO: RwLock<Option<([rc::Source; rc::CHANNELS], [rc::AxisCfg; rc::AXES])>> = RwLock::new(None);

/// Joystick id the radio thread uses, -1 for automatic (DJI first, else the first with 4 axes).
static DEVICE: AtomicI32 = AtomicI32::new(-1);

/// The radio the pilot flies with, as the menu shows it live: the device and what it is mapped to.
pub fn live_radio(cfg: &Config) -> Option<(rc::Device, [rc::Source; rc::CHANNELS], [rc::AxisCfg; rc::AXES])> {
    let wanted = DEVICE.load(Ordering::Acquire);
    let list = rc::enumerate();
    let dev = rc::pick(&list, (wanted >= 0).then_some(wanted as u32))?.clone();
    let live = RADIO.read().ok().and_then(|g| *g);
    let (sources, cal) = live.unwrap_or((cfg.sources, cfg.cal));
    Some((dev, sources, cal))
}

pub fn set_device(id: Option<u32>) {
    DEVICE.store(id.map_or(-1, |v| v as i32), Ordering::Release);
}

pub fn set_radio(sources: [rc::Source; rc::CHANNELS], cal: [rc::AxisCfg; rc::AXES]) {
    if let Ok(mut g) = RADIO.write() {
        *g = Some((sources, cal));
    }
}

static CONFIG: OnceLock<Arc<Config>> = OnceLock::new();
static API: OnceLock<&'static Api> = OnceLock::new();

pub fn take_actions() -> u32 {
    PENDING.swap(0, Ordering::AcqRel)
}

pub fn install(cfg: Arc<Config>) {
    set_radio(cfg.sources, cfg.cal);
    set_device(cfg.device);
    let _ = CONFIG.set(cfg);
}

pub fn attach_api(api: &'static Api) {
    let _ = API.set(api);
}

/// When Ctrl, Alt and Shift last went down according to the key events themselves (0 = up).
/// In flight `GetAsyncKeyState` often does not see them, and every Ctrl+Alt shortcut was dead.
static HELD: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];
/// A release can get lost (focus change), so a held modifier is only believed this long.
const HELD_MS: u64 = 5000;

fn track_modifier(key: u32, up: bool, now: u64) {
    let n = match key {
        0x11 | 0xA2 | 0xA3 => 0,
        0x12 | 0xA4 | 0xA5 => 1,
        0x10 | 0xA0 | 0xA1 => 2,
        _ => return,
    };
    HELD[n].store(if up { 0 } else { now }, Ordering::Relaxed);
}

/// What the key events say is held, added to `m`.
fn with_tracked(m: Mods, now: u64) -> Mods {
    let on = |n: usize| {
        let t = HELD[n].load(Ordering::Relaxed);
        t != 0 && now.saturating_sub(t) < HELD_MS
    };
    Mods { ctrl: m.ctrl || on(0), alt: m.alt || on(1), shift: m.shift || on(2) }
}

/// The keyboard as Windows sees it, while the game's window is in front. Anything held in another window is
/// not meant for the game.
fn modifiers() -> Mods {
    let ours = unsafe {
        let mut pid = 0;
        GetWindowThreadProcessId(GetForegroundWindow(), &mut pid);
        pid == GetCurrentProcessId()
    };
    if !ours {
        return Mods::default();
    }
    let down = |vk: u16| unsafe { GetAsyncKeyState(vk as i32) } as u16 & 0x8000 != 0;
    Mods { ctrl: down(VK_CONTROL), alt: down(VK_MENU), shift: down(VK_SHIFT) }
}

/// When each key last went down, in milliseconds since the first key (0 = not down).
static LAST_DOWN: [AtomicU64; 256] = [const { AtomicU64::new(0) }; 256];

/// A held key repeats well inside this; a key that "was down" for longer lost its release.
const STALE_MS: u64 = 1500;

fn now_ms() -> u64 {
    static T0: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
    T0.get_or_init(Instant::now).elapsed().as_millis() as u64 + 1
}

/// True for a new press. The game reports "was down" itself, but when a release is missed (focus
/// lost, another overlay in front) it says so forever and the shortcut would never fire again.
pub fn is_new_press(key: u32, up: bool, was_down: bool) -> bool {
    let slot = &LAST_DOWN[(key & 0xFF) as usize];
    if up {
        slot.store(0, Ordering::Relaxed);
        return false;
    }
    let now = now_ms();
    let last = slot.swap(now, Ordering::Relaxed);
    !was_down || last == 0 || now.saturating_sub(last) > STALE_MS
}

/// libfpv wants physical key positions for letters (scan codes), ASCII for them, 256+ for arrows.
fn fpv_key(vk: u32, scan: u8) -> Option<i32> {
    match (vk, scan) {
        (_, 0x11) => Some('W' as i32),
        (_, 0x1E) => Some('A' as i32),
        (_, 0x1F) => Some('S' as i32),
        (_, 0x20) => Some('D' as i32),
        (_, 0x30) => Some('B' as i32),
        (0x0D, _) => Some(crate::fpv::key::ENTER),
        (0x25, _) => Some(crate::fpv::key::LEFT),
        (0x27, _) => Some(crate::fpv::key::RIGHT),
        (0x26, _) => Some(crate::fpv::key::UP),
        (0x28, _) => Some(crate::fpv::key::DOWN),
        _ => None,
    }
}

/// ViceHook calls this on the script thread for every key transition while the game has focus.
pub unsafe extern "C" fn on_key(key: u32, _repeats: u16, scan: u8, _ext: i32, alt: i32, was_down: i32, up_now: i32) {
    let flying = FLYING.load(Ordering::Relaxed);
    let up = up_now != 0;
    let first_press = is_new_press(key, up, was_down != 0);
    track_modifier(key, up, now_ms());
    let seen = modifiers();
    let mut mods = with_tracked(seen, now_ms());
    mods.alt |= alt != 0;
    let modifier = matches!(key, 0x10..=0x12 | 0xA0..=0xA5);
    if first_press && !modifier && (mods.ctrl || mods.alt) {
        crate::log!("key: {key:#x} ctrl {} alt {} shift {} (Windows says {} {} {}), flying {flying}", mods.ctrl, mods.alt, mods.shift, seen.ctrl, seen.alt, seen.shift);
    }

    let menu = MENU.load(Ordering::Relaxed);
    if menu && !up {
        // Arrows repeat while held; Enter and Esc fire once.
        let bit = match key {
            0x26 => ACT_UP,
            0x28 => ACT_DOWN,
            0x25 => ACT_LEFT,
            0x27 => ACT_RIGHT,
            0x0D if first_press => ACT_CONFIRM,
            0x20 if first_press => ACT_START,
            0x1B if first_press => ACT_CANCEL,
            0x51 | 0x21 if first_press => ACT_TAB_PREV, // Q, Page Up
            0x45 | 0x22 if first_press => ACT_TAB_NEXT, // E, Page Down
            _ => 0,
        };
        if bit != 0 {
            PENDING.fetch_or(bit, Ordering::AcqRel);
        }
    }
    // The camera angle keeps moving while its key is held.
    if flying && !menu && !up {
        if let Some(cfg) = CONFIG.get() {
            for (c, bit) in [(&cfg.key_angle_up, ACT_ANGLE_UP), (&cfg.key_angle_down, ACT_ANGLE_DOWN)] {
                if c.iter().any(|c| c.matches_sign(key, mods) || c.matches_sign(key, seen)) {
                    PENDING.fetch_or(bit, Ordering::AcqRel);
                }
            }
        }
    }
    if first_press && key == 0x1B && BUSY.load(Ordering::Relaxed) {
        PENDING.fetch_or(ACT_CANCEL, Ordering::AcqRel);
    }
    if first_press && WIZARD.load(Ordering::Relaxed) {
        // The wizard owns Enter and Esc while it runs.
        match key {
            0x0D => {
                PENDING.fetch_or(ACT_CONFIRM, Ordering::AcqRel);
            }
            0x1B => {
                PENDING.fetch_or(ACT_CANCEL, Ordering::AcqRel);
            }
            0x09 => {
                PENDING.fetch_or(ACT_NEXT_DEVICE, Ordering::AcqRel);
            }
            _ => {}
        }
    }
    if first_press {
        if let Some(cfg) = CONFIG.get() {
            let set = |bit: u32| {
                PENDING.fetch_or(bit, Ordering::AcqRel);
            };
            let hit = |c: &crate::keys::Combo| if flying { c.matches_loosely(key, mods) } else { c.matches(key, mods) };
            // The plain flight keys go by what Windows says too: a Ctrl whose release got lost must not kill them.
            let plain = |c: &crate::keys::Combo| c.matches(key, mods) || c.matches(key, seen);
            if hit(&cfg.key_menu) || (flying && plain(&cfg.key_flymenu)) {
                set(ACT_MENU)
            } else if hit(&cfg.key_fly) || (flying && !menu && plain(&cfg.key_land)) {
                set(ACT_FLY)
            } else if hit(&cfg.key_reset) {
                set(ACT_RESET)
            } else if hit(&cfg.key_calibrate) {
                set(ACT_CALIB)
            } else if hit(&cfg.key_setstart) {
                set(ACT_SETSTART)
            } else if flying && !menu {
                if plain(&cfg.key_camera) {
                    set(ACT_CAMERA)
                } else if plain(&cfg.key_respawn) {
                    set(ACT_CHECK)
                } else if plain(&cfg.key_move) {
                    set(ACT_MOVE)
                } else if plain(&cfg.key_props) {
                    set(ACT_PROPS)
                } else if plain(&cfg.key_stop) {
                    set(ACT_STOP)
                } else if plain(&cfg.key_turtle) {
                    set(ACT_TURTLE)
                } else if plain(&cfg.key_hud) {
                    set(ACT_HUD)
                } else if plain(&cfg.key_detonate) {
                    set(ACT_BOOM)
                }
            }
        }
    }

    // Keyboard fallback for pilots without a radio. Releases always go through so no key sticks.
    if flying && !menu {
        if let (Some(api), Some(k)) = (API.get(), fpv_key(key, scan)) {
            if up {
                unsafe { (api.fpv_input_key)(k, 0) };
            } else if first_press && !mods.ctrl && !mods.alt {
                unsafe { (api.fpv_input_key)(k, 1) };
            }
        }
    }
}

/// Starts the radio thread. It lives until the plugin is unloaded.
pub fn spawn_radio(cfg: Arc<Config>, api: &'static Api) {
    STOP.store(false, Ordering::Release);
    let t = std::thread::Builder::new().name("fpvi-radio".into()).spawn(move || radio_loop(&cfg, api)).ok();
    *RADIO_THREAD.lock().unwrap_or_else(|e| e.into_inner()) = t;
}

/// Ends the radio thread before a plugin reload unloads this DLL. Never waits longer than half a second.
pub fn stop_radio() {
    STOP.store(true, Ordering::Release);
    if let Some(t) = RADIO_THREAD.lock().unwrap_or_else(|e| e.into_inner()).take() {
        use std::os::windows::io::AsRawHandle;
        unsafe { windows_sys::Win32::System::Threading::WaitForSingleObject(t.as_raw_handle(), 500) };
    }
}

/// Motors off, for a new drone after a blast: it stays disarmed until the arm switch has been off
/// (or the sticks or Enter arm it again).
/// `armed`: it is armed now, so on the keyboard Enter has to be pressed once.
pub fn disarm(armed: bool) {
    ENTER.store(armed, Ordering::Relaxed);
    DISARM.store(true, Ordering::Release);
}

static DISARM: AtomicBool = AtomicBool::new(false);
static ENTER: AtomicBool = AtomicBool::new(false);
static STOP: AtomicBool = AtomicBool::new(false);
static RADIO_THREAD: std::sync::Mutex<Option<std::thread::JoinHandle<()>>> = std::sync::Mutex::new(None);

fn radio_loop(cfg: &Config, api: &'static Api) {
    unsafe { timeBeginPeriod(1) };
    let mut device: Option<rc::Device> = None;
    let mut last_scan = std::time::Instant::now() - Duration::from_secs(10);
    let mut wanted = DEVICE.load(Ordering::Acquire);
    let mut injecting = false;
    let mut arming = crate::arming::StickArm::default();
    let mut flip = turtle::Turtle::default();
    let mut last = std::time::Instant::now();
    while !STOP.load(Ordering::Acquire) {
        if !FLYING.load(Ordering::Relaxed) {
            if injecting {
                unsafe { (api.fpv_input_clear_channels)() };
                injecting = false;
            }
            arming.reset();
            flip = Default::default();
            DISARM.store(false, Ordering::Relaxed);
            turtle::WANTED.store(false, Ordering::Relaxed);
            turtle::ACTIVE.store(false, Ordering::Relaxed);
            last = std::time::Instant::now();
            std::thread::sleep(Duration::from_millis(50));
            continue;
        }
        let disarm = DISARM.swap(false, Ordering::AcqRel);
        if disarm {
            arming.reset();
            flip.stop();
        }
        if turtle::WANTED.swap(false, Ordering::Relaxed) {
            if flip.active() {
                flip.stop();
                arming.reset();
            } else {
                flip.start();
            }
        }
        let now = std::time::Instant::now();
        // The menu holds the drone still: time stops for the flip too.
        let dt = if MENU.load(Ordering::Relaxed) { 0.0 } else { (now - last).as_secs_f32().min(0.1) };
        last = now;
        let up = f32::from_bits(turtle::UP.load(Ordering::Relaxed));
        let now_wanted = DEVICE.load(Ordering::Acquire);
        if now_wanted != wanted {
            wanted = now_wanted;
            device = None;
            last_scan = std::time::Instant::now() - Duration::from_secs(10);
        }
        if device.is_none() && last_scan.elapsed() >= Duration::from_secs(1) {
            last_scan = std::time::Instant::now();
            let list = rc::enumerate();
            device = rc::pick(&list, (wanted >= 0).then_some(wanted as u32)).cloned();
            if let Some(d) = &device {
                crate::log!("radio: using {} ({} axes, {} buttons)", d.label(), d.axes, d.buttons);
            }
        }
        match device.as_ref().map(|d| (d, rc::read(d.id))) {
            Some((d, Some(snap))) => {
                let live = RADIO.read().ok().and_then(|g| *g);
                let (sources, cal) = live.unwrap_or((cfg.sources, cfg.cal));
                let mut ch = rc::channels(&snap, d, &sources, &cal);
                if crate::settings::STICK_ARM.load(Ordering::Relaxed) {
                    arming.apply(&mut ch, dt);
                }
                crate::settings::apply_modes(&mut ch);
                if let Some(end) = flip.apply(&mut ch, up, dt) {
                    if end == turtle::End::GaveUp {
                        arming.reset();
                    }
                    turtle::RESULT.store(end as i32 + 1, Ordering::Relaxed);
                }
                unsafe { (api.fpv_input_set_channels)(ch.as_ptr(), rc::CHANNELS as u32) };
                injecting = true;
            }
            Some((d, None)) => {
                crate::log!("radio: {} is gone", d.name);
                arming.reset();
                device = None;
                last_scan = std::time::Instant::now();
            }
            // The keyboard flies, and it flew armed: Enter turns that off.
            None if disarm && ENTER.load(Ordering::Relaxed) => unsafe {
                (api.fpv_input_key)(crate::fpv::key::ENTER, 1);
                std::thread::sleep(Duration::from_millis(60));
                (api.fpv_input_key)(crate::fpv::key::ENTER, 0);
            },
            // The keyboard flies: the flip takes the channels over and gives them back.
            None if flip.active() => {
                let mut ch = [0.0, 0.0, -1.0, 0.0, -1.0, 1.0, -1.0, -1.0, -1.0, -1.0];
                if let Some(end) = flip.apply(&mut ch, up, dt) {
                    turtle::RESULT.store(end as i32 + 1, Ordering::Relaxed);
                }
                unsafe { (api.fpv_input_set_channels)(ch.as_ptr(), rc::CHANNELS as u32) };
                injecting = true;
            }
            None if injecting => {
                unsafe { (api.fpv_input_clear_channels)() };
                injecting = false;
            }
            None => {}
        }
        turtle::ACTIVE.store(flip.active(), Ordering::Relaxed);
        std::thread::sleep(Duration::from_millis(2));
    }
    unsafe {
        timeEndPeriod(1)
    };
}

#[cfg(test)]
mod press_tests {
    use super::*;

    #[test]
    fn modifiers_are_known_from_the_key_events_when_windows_does_not_see_them() {
        use crate::keys::Combo;
        let none = Mods::default();
        let menu = Combo::parse("ctrl+alt+d").unwrap();
        track_modifier(0xA2, false, 1000);
        track_modifier(0x12, false, 1100);
        let m = with_tracked(none, 1200);
        assert!(m.ctrl && m.alt && !m.shift && menu.matches(0x44, m));
        track_modifier(0xA2, true, 1300);
        let m = with_tracked(none, 1400);
        assert!(!m.ctrl && !menu.matches(0x44, m) && menu.matches_loosely(0x44, m)); // Alt+D is enough in flight
        assert!(!menu.matches_loosely(0x44, none)); // but D alone is roll
        assert_eq!(with_tracked(none, 1100 + HELD_MS), none); // a lost release does not stick
        track_modifier(0x12, true, 1500);
        assert_eq!(with_tracked(none, 1500), none);
    }

    #[test]
    fn a_held_key_is_one_press_but_a_lost_release_does_not_block_it_forever() {
        let k = 0xE1; // a key nothing else in the tests uses
        assert!(is_new_press(k, false, false)); // first press
        assert!(!is_new_press(k, false, true)); // auto-repeat
        assert!(!is_new_press(k, false, true));
        assert!(!is_new_press(k, true, true)); // release
        assert!(is_new_press(k, false, false));
        // The release was lost: the game says "was down" but this is a new press long after the last one.
        LAST_DOWN[k as usize].store(now_ms().saturating_sub(STALE_MS + 100), Ordering::Relaxed);
        assert!(is_new_press(k, false, true));
    }
}
