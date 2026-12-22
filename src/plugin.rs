//! The .asi entry: ViceHook loads this DLL from its `mods` folder, we register a script fiber and
//! a key handler. Files live in `mods\FPVI\` (libfpv.dll, fpvi.ini, fpvi.log, fpv-data).

use crate::config::Config;
use crate::game::Game;
use crate::{hook, input, log};
use std::ffi::c_void;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::sync::{Arc, OnceLock};
use windows_sys::Win32::Foundation::HMODULE;
use windows_sys::Win32::System::LibraryLoader::{DisableThreadLibraryCalls, GetModuleFileNameW};

static GAME: OnceLock<Game> = OnceLock::new();
static MODULE: OnceLock<usize> = OnceLock::new();

fn module_path(module: HMODULE) -> PathBuf {
    let mut buf = vec![0u16; 1024];
    let n = unsafe { GetModuleFileNameW(module, buf.as_mut_ptr(), buf.len() as u32) } as usize;
    PathBuf::from(String::from_utf16_lossy(&buf[..n]))
}

/// `<folder of the .asi>\<name of the .asi>`, e.g. `mods\FPVI`.
fn mod_dir_of(asi: &std::path::Path) -> PathBuf {
    let stem = asi.file_stem().map(|s| s.to_os_string()).unwrap_or_else(|| "FPVI".into());
    asi.parent().map(|p| p.join(stem)).unwrap_or_else(|| PathBuf::from("FPVI"))
}

unsafe extern "C" fn script_main() {
    let Some(h) = hook::get() else { return };
    let mod_dir = MODULE.get().map(|&m| mod_dir_of(&module_path(m as HMODULE))).unwrap_or_else(|| PathBuf::from("FPVI"));
    let _ = std::fs::create_dir_all(&mod_dir);
    log::set_dir(mod_dir.clone());
    let (cfg, bad) = Config::load(&mod_dir.join("fpvi.ini"));
    for line in bad {
        log!("fpvi.ini: cannot read '{line}', using the default");
    }
    let cfg = Arc::new(cfg);
    crate::settings::init(&cfg);
    input::install(cfg.clone());
    log!("fpvi script running (ViceHook {:06X}, game {})", unsafe { (h.hook_version)() }, unsafe { (h.game_version)() });
    if let Some(&m) = MODULE.get() {
        crate::update::start(module_path(m as HMODULE), cfg.update as i32);
    }
    let spawn = cfg.spawn;
    let game = GAME.get_or_init(|| Game { cfg, mod_dir, wizard: std::sync::Mutex::new(None), menu: std::sync::Mutex::new(None), menu_radio: std::sync::Mutex::new(Default::default()), spawn: std::sync::Mutex::new(spawn), pending: Default::default(), preview: Default::default(), switched: Default::default(), logo: Default::default(), analog: Default::default(), angled: Default::default(), mouse: Default::default(), still: Default::default(), course: Default::default(), strike: Default::default() });
    loop {
        let ok = catch_unwind(AssertUnwindSafe(|| game.tick(h)));
        if ok.is_err() {
            log!("panic in tick: closing everything and giving the player back");
            let _ = catch_unwind(AssertUnwindSafe(|| game.recover(h)));
        }
        h.wait(0);
    }
}

/// ViceHook runs this on the script thread before a reload (Insert) unloads the DLL.
unsafe extern "C" fn unloading() {
    if let (Some(h), Some(game)) = (hook::get(), GAME.get()) {
        let _ = catch_unwind(AssertUnwindSafe(|| game.shut_down(h)));
    }
}

#[unsafe(no_mangle)]
pub extern "system" fn DllMain(module: HMODULE, reason: u32, reserved: *mut c_void) -> i32 {
    const PROCESS_ATTACH: u32 = 1;
    const PROCESS_DETACH: u32 = 0;
    match reason {
        PROCESS_ATTACH => {
            unsafe { DisableThreadLibraryCalls(module) };
            let _ = MODULE.set(module as usize);
            log::set_dir(mod_dir_of(&module_path(module)));
            match hook::load() {
                Ok(h) => unsafe {
                    (h.script_register)(module, script_main);
                    (h.key_register)(input::on_key);
                    h.on_unload(module, unloading);
                },
                Err(e) => log!("not started: {e}"),
            }
        }
        PROCESS_DETACH if reserved.is_null() => {
            // A real unload only; at process exit the hook may already be gone.
            if let Some(h) = hook::get() {
                unsafe {
                    (h.key_unregister)(input::on_key);
                    (h.script_unregister)(module);
                }
            }
        }
        _ => {}
    }
    1
}
