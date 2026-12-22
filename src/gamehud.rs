//! Hides the game's own HUD (minimap and the rest) while a drone flies.
//!
//! There is no native for it. The game's own drone scripts switch the HUD with two UI contexts;
//! this calls the functions they end in, as Vice City FPV (GPL-3.0) does. The places are only valid
//! for one build of the game, so nothing is called unless the image size and the functions' first
//! bytes match. On any other build the game's HUD simply stays.

use crate::hook::Hook;
use crate::log;
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering::Relaxed};

const IMAGE_SIZE: usize = 0xB06_D000;
const ACTIVATE: usize = 0x45_0A00;
const RELEASE: usize = 0x38_88B0;
const MANAGER: usize = 0xA02_D008;
const ACTIVATE_BYTES: [u8; 24] =
    [0x56, 0x57, 0x53, 0x48, 0x83, 0xec, 0x20, 0x8b, 0x39, 0x44, 0x89, 0xc3, 0x89, 0xd6, 0x83, 0xff, 0xff, 0x75, 0x0a, 0x48, 0x89, 0xcf, 0xe8, 0x05];
const RELEASE_BYTES: [u8; 14] = [0x89, 0xca, 0x48, 0x8b, 0x0d, 0x4f, 0x47, 0xca, 0x09, 0xe9, 0xc2, 0x0d, 0xea, 0x04];
/// joaat("ui_ctx_player_using_drone"), and the context the game sets from GO to the finish of a drone race.
const CONTEXTS: [u32; 2] = [0x93C5_4ABE, 0x4708_56A7];

type ActivateFn = unsafe extern "C" fn(*mut i32, u32, u32) -> bool;
type ReleaseFn = unsafe extern "C" fn(i32);

static ON: AtomicBool = AtomicBool::new(false);
static HANDLE: AtomicI32 = AtomicI32::new(-1);
static UNSUPPORTED: AtomicBool = AtomicBool::new(false);

fn functions(h: &Hook) -> Option<(ActivateFn, ReleaseFn)> {
    let (base, size) = h.game_image()?;
    if size != IMAGE_SIZE {
        return None;
    }
    let mut a = [0u8; 24];
    let mut r = [0u8; 14];
    let mut manager = [0u8; 8];
    let ok = h.read(base + ACTIVATE, &mut a) && h.read(base + RELEASE, &mut r) && h.read(base + MANAGER, &mut manager);
    if !ok || a != ACTIVATE_BYTES || r != RELEASE_BYTES || manager == [0; 8] {
        return None;
    }
    // SAFETY: both functions start with the exact code of the build these signatures were read from.
    Some(unsafe { (std::mem::transmute::<usize, ActivateFn>(base + ACTIVATE), std::mem::transmute::<usize, ReleaseFn>(base + RELEASE)) })
}

/// Hides or shows the game's HUD. Script fiber only; call it as often as you like.
pub fn hide(h: &Hook, on: bool) {
    if ON.load(Relaxed) == on || (on && UNSUPPORTED.load(Relaxed)) {
        return;
    }
    let Some((activate, release)) = functions(h) else {
        UNSUPPORTED.store(true, Relaxed);
        log!("game HUD: not this game build, it stays visible");
        return;
    };
    if on {
        let mut handle = -1;
        let ok = CONTEXTS.map(|c| unsafe { activate(&mut handle, c, 1) });
        HANDLE.store(handle, Relaxed);
        log!("game HUD: hidden for the flight ({ok:?})");
    } else {
        let handle = HANDLE.swap(-1, Relaxed);
        if handle != -1 {
            unsafe { release(handle) };
        }
        log!("game HUD: back to normal");
    }
    ON.store(on, Relaxed);
}
