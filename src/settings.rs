//! Settings that can change while the game runs (the menu edits them, the radio thread and the
//! script read them). Plain atomics: no locks on the 500 Hz radio path.

use crate::config::Config;
use crate::rc::Source;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, Ordering::Relaxed};

pub static HUD: AtomicBool = AtomicBool::new(true);
pub static STICKS: AtomicBool = AtomicBool::new(true);
pub static AUDIO: AtomicBool = AtomicBool::new(true);
pub static STICK_ARM: AtomicBool = AtomicBool::new(true);
/// Hide the game's own HUD (minimap) while flying.
pub static HIDE_GAME_HUD: AtomicBool = AtomicBool::new(true);
pub static PERF: AtomicBool = AtomicBool::new(false);
/// This flight is a kamikaze run: the drone carries a charge. Set by the start button, never saved.
pub static STRIKE: AtomicBool = AtomicBool::new(false);
/// Mark a vehicle to hit in kamikaze mode.
pub static TARGETS: AtomicBool = AtomicBool::new(true);
/// Index into `update::MODES`.
pub static UPDATE: AtomicI32 = AtomicI32::new(1);
/// Index into `strike::BLASTS`, `race::ARENAS` and `race::LAPS`.
pub static BLAST: AtomicI32 = AtomicI32::new(1);
pub static ARENA: AtomicI32 = AtomicI32::new(0);
/// Index into `race::GATES`.
pub static GATES: AtomicI32 = AtomicI32::new(0);
/// Index into `analog::LEVELS`.
pub static ANALOG: AtomicI32 = AtomicI32::new(0);
pub static LAPS: AtomicI32 = AtomicI32::new(2);
/// FPV camera angle in degrees, below 0 for the drone's own.
static ANGLE: AtomicI32 = AtomicI32::new(-1);
pub const MAX_ANGLE: i32 = 70;
static VOLUME: AtomicU32 = AtomicU32::new(0x3f4ccccd); // 0.8
static MODE: AtomicI32 = AtomicI32::new(1);
static AIR: AtomicI32 = AtomicI32::new(2);

static DRONE: AtomicI32 = AtomicI32::new(crate::drones::DEFAULT as i32);

/// Flight mode: 0 follow the radio's AUX2 switch, 1 acro, 2 angle, 3 horizon.
pub const MODES: [&str; 4] = ["Radio", "Acro", "Angle", "Horizon"];
/// Air mode: 0 follow the radio's AUX5 switch, 1 off, 2 on.
pub const AIRS: [&str; 3] = ["Radio", "Off", "On"];

/// `auto` in the ini means: follow the radio when a switch is mapped, else the sensible default
/// (acro with air mode on, like a quad set up for freestyle).
pub fn init(cfg: &Config) {
    HUD.store(cfg.hud, Relaxed);
    STICKS.store(cfg.sticks, Relaxed);
    AUDIO.store(cfg.audio, Relaxed);
    STICK_ARM.store(cfg.stick_arm, Relaxed);
    PERF.store(cfg.perf, Relaxed);
    HIDE_GAME_HUD.store(cfg.hide_game_hud, Relaxed);
    TARGETS.store(cfg.targets, Relaxed);
    BLAST.store(cfg.blast as i32, Relaxed);
    ARENA.store(cfg.arena as i32, Relaxed);
    GATES.store(cfg.gates as i32, Relaxed);
    ANALOG.store(cfg.analog as i32, Relaxed);
    ANGLE.store(cfg.angle.unwrap_or(-1), Relaxed);
    UPDATE.store(cfg.update as i32, Relaxed);
    LAPS.store(cfg.laps as i32, Relaxed);
    set_drone(cfg.drone as i32);
    set_volume(cfg.volume);
    MODE.store(cfg.flight_mode.unwrap_or(if cfg.sources[5] == Source::None { 1 } else { 0 }), Relaxed);
    AIR.store(cfg.flight_air.unwrap_or(if cfg.sources[8] == Source::None { 2 } else { 0 }), Relaxed);
}

/// Index into `drones::DRONES`.
pub fn drone() -> i32 {
    DRONE.load(Relaxed)
}

pub fn set_drone(i: i32) {
    DRONE.store(i.clamp(0, crate::drones::DRONES.len() as i32 - 1), Relaxed);
}

/// The camera angle in use.
pub fn angle() -> i32 {
    match ANGLE.load(Relaxed) {
        a if a >= 0 => a,
        _ => crate::drones::get(drone()).uptilt(),
    }
}

pub fn set_angle(a: i32) {
    ANGLE.store(a.clamp(0, MAX_ANGLE), Relaxed);
}

/// What fpvi.ini gets.
pub fn angle_text() -> String {
    match ANGLE.load(Relaxed) {
        a if a >= 0 => a.to_string(),
        _ => "auto".into(),
    }
}

pub fn volume() -> f32 {
    f32::from_bits(VOLUME.load(Relaxed))
}

pub fn set_volume(v: f32) {
    VOLUME.store(v.clamp(0.0, 1.0).to_bits(), Relaxed);
}

pub fn mode() -> i32 {
    MODE.load(Relaxed)
}

pub fn set_mode(m: i32) {
    MODE.store(m.clamp(0, 3), Relaxed);
}

pub fn air() -> i32 {
    AIR.load(Relaxed)
}

pub fn set_air(a: i32) {
    AIR.store(a.clamp(0, 2), Relaxed);
}

/// Applies the mode and air mode choices to the channels sent to libfpv
/// (AETR + AUX1..: AUX2 = angle/horizon, AUX5 = air mode). Acro is AUX2 low, angle AUX2 high and
/// horizon AUX2 in the middle (libfpv gets an extra Betaflight mode range for it, see `game.rs`).
pub fn apply_modes(ch: &mut [f32]) {
    match mode() {
        1 => ch[5] = -1.0,
        2 => ch[5] = 1.0,
        3 => ch[5] = 0.0,
        _ => {}
    }
    match air() {
        1 => ch[8] = -1.0,
        2 => ch[8] = 1.0,
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modes_drive_the_aux_channels() {
        let mut ch = [0.0f32; 10];
        set_mode(1);
        set_air(2);
        apply_modes(&mut ch);
        assert_eq!((ch[5], ch[8]), (-1.0, 1.0));
        set_mode(2);
        apply_modes(&mut ch);
        assert_eq!(ch[5], 1.0);
        set_mode(3);
        apply_modes(&mut ch);
        assert_eq!(ch[5], 0.0);
        // radio mode leaves the radio's own values alone
        set_mode(0);
        set_air(0);
        ch[5] = 0.7;
        ch[8] = -0.3;
        apply_modes(&mut ch);
        assert_eq!((ch[5], ch[8]), (0.7, -0.3));
    }

    #[test]
    fn volume_is_clamped() {
        set_volume(3.0);
        assert_eq!(volume(), 1.0);
        set_volume(-1.0);
        assert_eq!(volume(), 0.0);
    }
}
