//! ViceHook bridge. ViceHook.dll exports plain C functions (SDK `main.h`); they are looked up
//! once with GetProcAddress. Natives are called by 64-bit id with 8-byte cells: an entity is two
//! cells, a Vector3 is two cells (x and y packed in the first, z in the second).

use std::ffi::{CString, c_char};
use std::sync::OnceLock;
use windows_sys::Win32::Foundation::HMODULE;
use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress, LoadLibraryW};

pub const BLOCK_KEYBOARD: u32 = 1;
pub const BLOCK_PAD_NAV: u32 = 2;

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
}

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
