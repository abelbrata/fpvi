//! ViceHook bridge. ViceHook.dll exports plain C functions (SDK `main.h`); they are looked up
//! once with GetProcAddress. Natives are called by 64-bit id with 8-byte cells: an entity is two
//! cells, a Vector3 is two cells (x and y packed in the first, z in the second).

use std::ffi::{CString, c_char};
use std::sync::OnceLock;
use windows_sys::Win32::Foundation::HMODULE;
use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress, LoadLibraryW};

pub const BLOCK_KEYBOARD: u32 = 1;
pub const BLOCK_PAD_NAV: u32 = 2;
/// Clicks and the wheel, and mouse moves too while the runner pins the cursor for its camera.
pub const BLOCK_MOUSE: u32 = 4 | 8;

/// ViceHook's VhMouse: the cursor in 0..1 of the window, buttons (bit 0 left, 1 right), wheel total.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct Mouse {
    size: u32,
    pub x: f32,
    pub y: f32,
    pub inside: i32,
    pub buttons: u32,
    pub wheel: i32,
}
const _: () = assert!(std::mem::size_of::<Mouse>() == 24);

pub type KeyHandler = unsafe extern "C" fn(key: u32, repeats: u16, scan: u8, ext: i32, alt: i32, was_down: i32, up_now: i32);
pub type ScriptMain = unsafe extern "C" fn();

pub struct Hook {
    pub script_register: unsafe extern "C" fn(HMODULE, ScriptMain),
    pub script_unregister: unsafe extern "C" fn(HMODULE),
    pub script_wait: unsafe extern "C" fn(u32),
    native_init: unsafe extern "C" fn(u64),
    native_push: unsafe extern "C" fn(u64),
    native_call: unsafe extern "C" fn() -> *mut u64,
    pub key_register: unsafe extern "C" fn(KeyHandler),
    pub key_unregister: unsafe extern "C" fn(KeyHandler),
    pub block_input: unsafe extern "C" fn(u32),
    draw_text: unsafe extern "C" fn(*const c_char, f32, f32, f32, u32, i32),
    draw_rect: unsafe extern "C" fn(f32, f32, f32, f32, u32),
    notify: unsafe extern "C" fn(*const c_char),
    log_line: unsafe extern "C" fn(*const c_char),
    pub game_version: unsafe extern "C" fn() -> u32,
    pub hook_version: unsafe extern "C" fn() -> u32,
    // Newer than the oldest ViceHook this mod runs on: None there, and the caller does without.
    texture_new: Option<unsafe extern "C" fn(*const u32, i32, i32) -> i32>,
    texture_set: Option<unsafe extern "C" fn(i32, *const u32, i32, i32) -> i32>,
    texture_release: Option<unsafe extern "C" fn(i32)>,
    draw_image: Option<unsafe extern "C" fn(i32, f32, f32, f32, f32, f32)>,
    draw_gradient: Option<unsafe extern "C" fn(f32, f32, f32, f32, u32, u32, i32, f32, f32)>,
    draw_text_font: Option<unsafe extern "C" fn(*const c_char, f32, f32, f32, u32, i32, i32)>,
    draw_poly: Option<unsafe extern "C" fn(*const f32, i32, u32)>,
    mouse_state: Option<unsafe extern "C" fn(*mut Mouse) -> i32>,
    unload_register: Option<unsafe extern "C" fn(HMODULE, ScriptMain)>,
    native_exists: Option<unsafe extern "C" fn(u64) -> i32>,
    world_all: Option<unsafe extern "C" fn(i32, *mut Entity, i32) -> i32>,
    game_image: Option<unsafe extern "C" fn(*mut usize) -> *const u8>,
    mem_read: Option<unsafe extern "C" fn(*const u8, *mut u8, usize) -> i32>,
    spawn_vehicle: Option<unsafe extern "C" fn(u64, Vec4, f32, *mut Entity) -> i32>,
}

/// ViceHook's Vector3, by value.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Vec4(pub [f32; 4]);

static HOOK: OnceLock<Hook> = OnceLock::new();

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

macro_rules! sym {
    ($lib:expr, $name:literal) => {{
        let p = unsafe { GetProcAddress($lib, concat!($name, "\0").as_ptr()) };
        match p {
            Some(p) => unsafe { std::mem::transmute(p) },
            None => return Err(format!("ViceHook.dll has no {}", $name)),
        }
    }};
}

/// Like `sym!`, but None when this ViceHook lacks the function.
macro_rules! opt {
    ($lib:expr, $name:literal) => {
        unsafe { GetProcAddress($lib, concat!($name, "\0").as_ptr()).map(|p| std::mem::transmute(p)) }
    };
}

/// Binds ViceHook.dll (already in the process when it loaded us as a plugin).
pub fn load() -> Result<&'static Hook, String> {
    if let Some(h) = HOOK.get() {
        return Ok(h);
    }
    let name = wide("ViceHook.dll");
    let mut lib = unsafe { GetModuleHandleW(name.as_ptr()) };
    if lib.is_null() {
        lib = unsafe { LoadLibraryW(name.as_ptr()) };
    }
    if lib.is_null() {
        return Err("ViceHook.dll is not loaded".into());
    }
    let hook = Hook {
        script_register: sym!(lib, "scriptRegister"),
        script_unregister: sym!(lib, "scriptUnregister"),
        script_wait: sym!(lib, "scriptWait"),
        native_init: sym!(lib, "nativeInit"),
        native_push: sym!(lib, "nativePush64"),
        native_call: sym!(lib, "nativeCall"),
        key_register: sym!(lib, "keyboardHandlerRegister"),
        key_unregister: sym!(lib, "keyboardHandlerUnregister"),
        block_input: sym!(lib, "blockGameInput"),
        draw_text: sym!(lib, "drawText"),
        draw_rect: sym!(lib, "drawRect"),
        notify: sym!(lib, "showNotification"),
        log_line: sym!(lib, "logLine"),
        game_version: sym!(lib, "getGameVersion"),
        hook_version: sym!(lib, "getHookVersion"),
        texture_new: opt!(lib, "createTextureFromPixels"),
        texture_set: opt!(lib, "setTexturePixels"),
        texture_release: opt!(lib, "releaseTexture"),
        draw_image: opt!(lib, "drawImage"),
        draw_gradient: opt!(lib, "drawGradient"),
        draw_text_font: opt!(lib, "drawTextFont"),
        draw_poly: opt!(lib, "drawPoly"),
        mouse_state: opt!(lib, "getMouseState"),
        unload_register: opt!(lib, "unloadHandlerRegister"),
        native_exists: opt!(lib, "nativeExists"),
        world_all: opt!(lib, "worldGetAll"),
        game_image: opt!(lib, "getGameImage"),
        mem_read: opt!(lib, "memRead"),
        spawn_vehicle: opt!(lib, "spawnVehicle"),
    };
    Ok(HOOK.get_or_init(|| hook))
}

pub fn get() -> Option<&'static Hook> {
    HOOK.get()
}

impl Hook {
    /// Calls a native by id. Script fiber only. Returns the first four result cells.
    #[inline]
    pub fn call(&self, id: u64, args: &[u64]) -> [u64; 4] {
        unsafe {
            (self.native_init)(id);
            for &a in args {
                (self.native_push)(a);
            }
            let r = (self.native_call)();
            [*r, *r.add(1), *r.add(2), *r.add(3)]
        }
    }

    pub fn wait(&self, ms: u32) {
        unsafe { (self.script_wait)(ms) }
    }

    pub fn block(&self, what: u32) {
        unsafe { (self.block_input)(what) }
    }

    pub fn text(&self, s: &str, x: f32, y: f32, size: f32, rgba: u32, align: i32) {
        if let Ok(c) = CString::new(s) {
            unsafe { (self.draw_text)(c.as_ptr(), x, y, size, rgba, align) }
        }
    }

    pub fn rect(&self, x: f32, y: f32, w: f32, h: f32, rgba: u32) {
        unsafe { (self.draw_rect)(x, y, w, h, rgba) }
    }

    /// A new picture from premultiplied BGRA pixels, or new pixels for `id`. None when it can't.
    pub fn texture(&self, id: Option<i32>, bgra: &[u32], w: usize, h: usize) -> Option<i32> {
        let (new, set) = (self.texture_new?, self.texture_set?);
        self.draw_image?;
        if bgra.len() < w * h {
            return None;
        }
        unsafe {
            match id {
                Some(t) => (set(t, bgra.as_ptr(), w as i32, h as i32) != 0).then_some(t),
                None => Some(new(bgra.as_ptr(), w as i32, h as i32)).filter(|&t| t >= 0),
            }
        }
    }

    /// The mouse over the game's window. None while the window is not in front.
    pub fn mouse(&self) -> Option<Mouse> {
        let mut m = Mouse { size: 24, ..Default::default() };
        (unsafe { self.mouse_state?(&mut m) } != 0).then_some(m)
    }

    /// A filled polygon, points in 0..1 of the window. False when this ViceHook cannot draw it.
    pub fn poly(&self, xy: &[[f32; 2]], rgba: u32) -> bool {
        let Some(f) = self.draw_poly else { return false };
        unsafe { f(xy.as_ptr().cast(), xy.len() as i32, rgba) }
        true
    }

    pub fn release_texture(&self, id: i32) {
        if let Some(f) = self.texture_release {
            unsafe { f(id) }
        }
    }

    pub fn image(&self, id: i32, x: f32, y: f32, w: f32, h: f32, alpha: f32) {
        if let Some(f) = self.draw_image {
            unsafe { f(id, x, y, w, h, alpha) }
        }
    }

    /// A rounded rectangle fading from `top` to `bottom`; only its outline when `line` is over 0.
    /// False when this ViceHook cannot draw it.
    #[allow(clippy::too_many_arguments)]
    pub fn gradient(&self, x: f32, y: f32, w: f32, h: f32, top: u32, bottom: u32, radius: f32, line: f32) -> bool {
        let Some(f) = self.draw_gradient else { return false };
        if w > 0.0 && h > 0.0 {
            unsafe { f(x, y, w, h, top, bottom, 0, radius, line) }
        }
        true
    }

    #[allow(clippy::too_many_arguments)]
    pub fn text_font(&self, s: &str, x: f32, y: f32, size: f32, rgba: u32, align: i32, font: i32) {
        match (self.draw_text_font, CString::new(s)) {
            (Some(f), Ok(c)) => unsafe { f(c.as_ptr(), x, y, size, rgba, align, font) },
            _ => self.text(s, x, y, size, rgba, align),
        }
    }

    /// Runs `f` on the script thread before a plugin reload unloads this DLL.
    pub fn on_unload(&self, module: HMODULE, f: ScriptMain) {
        if let Some(r) = self.unload_register {
            unsafe { r(module, f) }
        }
    }

    /// Whether the running game has this native.
    pub fn has_native(&self, id: u64) -> bool {
        self.native_exists.is_some_and(|f| unsafe { f(id) != 0 })
    }

    /// Every vehicle the game has now (up to 700). Script fiber only.
    pub fn vehicles(&self) -> Vec<Entity> {
        let Some(f) = self.world_all else { return Vec::new() };
        let mut v = vec![Entity::default(); 700];
        let n = unsafe { f(1, v.as_mut_ptr(), v.len() as i32) }.max(0) as usize;
        v.truncate(n);
        v
    }

    /// A new vehicle of the loaded model `key`. Script fiber only; waits for the game, up to a few frames.
    pub fn spawn_vehicle(&self, key: u64, p: [f32; 3]) -> Option<Entity> {
        let mut e = Entity::default();
        let ok = unsafe { self.spawn_vehicle?(key, Vec4([p[0], p[1], p[2], 0.0]), 0.0, &mut e) };
        (ok != 0 && e.valid()).then_some(e)
    }

    /// Start and size of the game's image.
    pub fn game_image(&self) -> Option<(usize, usize)> {
        let mut size = 0;
        let base = unsafe { (self.game_image?)(&mut size) };
        (!base.is_null()).then_some((base as usize, size))
    }

    /// Copies memory; false (never a crash) for an unreadable address.
    pub fn read(&self, address: usize, out: &mut [u8]) -> bool {
        self.mem_read.is_some_and(|f| unsafe { f(address as *const u8, out.as_mut_ptr(), out.len()) != 0 })
    }

    pub fn notify(&self, s: &str) {
        if let Ok(c) = CString::new(s) {
            unsafe { (self.notify)(c.as_ptr()) }
        }
    }

    pub fn log(&self, s: &str) {
        if let Ok(c) = CString::new(s) {
            unsafe { (self.log_line)(c.as_ptr()) }
        }
    }
}

// ---- cell packing ---------------------------------------------------------------------------

#[inline]
pub fn f(x: f32) -> u64 {
    x.to_bits() as u64
}
#[inline]
pub fn i(x: i32) -> u64 {
    x as u32 as u64
}
#[inline]
pub fn b(x: bool) -> u64 {
    x as u64
}
/// A Vector3 argument: two cells.
#[inline]
pub fn v3(x: f32, y: f32, z: f32) -> [u64; 2] {
    [x.to_bits() as u64 | (y.to_bits() as u64) << 32, z.to_bits() as u64]
}
/// A Vector3 result.
#[inline]
pub fn unpack_v3(c: [u64; 4]) -> [f32; 3] {
    [f32::from_bits(c[0] as u32), f32::from_bits((c[0] >> 32) as u32), f32::from_bits(c[1] as u32)]
}

#[repr(C)]
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct Entity(pub u64, pub u64);

impl Entity {
    pub fn valid(&self) -> bool {
        self.0 != 0 || self.1 != 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vector_cells_round_trip() {
        let c = v3(1.5, -2.25, 300.0);
        let back = unpack_v3([c[0], c[1], 0, 0]);
        assert_eq!(back, [1.5, -2.25, 300.0]);
    }

    #[test]
    fn scalar_cells_do_not_sign_extend() {
        assert_eq!(i(-1), 0xffff_ffff);
        assert_eq!(f(1.0), 0x3f80_0000);
        assert_eq!(b(true), 1);
    }
}
