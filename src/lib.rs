//! FPV drone mod for the game loaded by ViceHook: real Betaflight flight through libfpv,
//! a radio read from a USB joystick, a scripted FPV camera and a small HUD.
//!
//! Layout: `hook`/`natives` talk to ViceHook and the game, `fpv` is the libfpv binding, `rc` reads
//! the radio, `input` runs the radio thread and key handler, `game` is the flight itself.
pub mod analog;
mod body;
pub mod turtle;
pub mod arming;
pub mod audio;
pub mod calib;
pub mod config;
pub mod drone;
pub mod drones;
pub mod fpv;
pub mod game;
pub mod gamehud;
pub mod hook;
pub mod input;
pub mod keys;
pub mod log;
pub mod marker;
pub mod menu;
pub mod natives;
pub mod open;
pub mod plugin;
pub mod preview;
pub mod race;
pub mod rates;
pub mod rc;
pub mod screens;
pub mod settings;
pub mod spawn;
pub mod strike;
pub mod ui;
pub mod update;
