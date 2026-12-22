//! fpvi.ini: a flat `key = value` file (sections are ignored, `#` and `;` start comments).
//! A default file is written on first start so it documents itself.

use crate::keys::Combo;
use crate::spawn::{Point, Spawn};
use crate::rc::{AXES, AxisCfg, CHANNEL_NAMES, CHANNELS, Source, default_sources};
use std::collections::HashMap;

pub const DEFAULT_INI: &str = "\
# fpvi settings. Edit with the game closed.

# ---- keys -------------------------------------------------------------------------------------
# Always on:
key.menu    = ctrl+alt+d      # open / close the menu
key.fly     = ctrl+alt+f      # launch the drone, or land and go back to the player
key.reset   = ctrl+alt+r      # put the drone back at its start, repaired
key.setstart = ctrl+alt+s     # make the player's (or the flying drone's) position the start point
key.calibrate = ctrl+alt+c    # radio setup wizard (find axes, directions and centers)
# Only while the drone flies:
key.camera  = c               # FPV / chase / line of sight
key.respawn = r               # same as key.reset
key.move    = y               # move the player to the drone and stop
key.props   = p               # new propellers
key.turtle  = t               # turtle mode: flip a drone that lies on its back over (also the AUX4 switch)
key.hud     = h               # hide / show the HUD for a clean picture
key.flymenu = m               # the menu, without Ctrl+Alt
key.land    = l               # land and go back to the player, without Ctrl+Alt
key.angle_up   = pageup or ctrl+plus     # tilt the FPV camera up, 1 degree a press, hold for more
key.angle_down = pagedown or ctrl+minus  # and down
key.stop    = k               # stop the race or the kamikaze run and fly on freely
key.detonate = x              # kamikaze mode: set off the charge (also the AUX3 switch)

# ---- radio (USB joystick mode) ---------------------------------------------------------------
# device: joystick number (0-15) or auto (first one with 4+ axes)
radio.device = auto
# Where each channel comes from: axis0..axis5 (X Y Z R U V), -axisN (inverted), buttonN (1-32), none.
# Run `cargo run --example rcmon` to see what your radio sends.
radio.roll     = axis0
radio.pitch    = axis1
radio.throttle = axis2
radio.yaw      = axis3
radio.aux1     = axis4        # arm
radio.aux2     = axis5        # angle mode
radio.aux3     = none         # beeper / gate mark
radio.aux4     = none         # turtle mode
radio.aux5     = none         # air mode
radio.aux6     = none         # OSD off
# Arm with the sticks: throttle down + yaw right + pitch down + roll left, all fully, for 1 s arms.
# Throttle down + yaw left + pitch down + roll right disarms. Works together with the aux1 switch (the switch turned off always disarms).
radio.stick_arm = 1
# Optional calibration per axis: radio.axisN.min / .max / .center (raw values), .deadband (0-0.5)
# radio.axis0.deadband = 0.02

# ---- view ---------------------------------------------------------------------------------------
view.hud       = 1            # 0 hides the HUD (H in flight)
view.hide_game_hud = 1        # hide the game's minimap and HUD while flying
view.near_clip = 0.05         # camera near plane in metres
view.angle     = auto         # FPV camera angle in degrees, 0-70 (auto = the drone's own)
view.fov       = 0            # vertical FOV in degrees for the FPV camera, 0 = libfpv's own
view.hud_scale = 1.0
view.sticks    = 1            # stick and switch display in flight
view.analog    = off          # the look of analog goggles in the FPV camera: off, light or strong
view.perf      = 0            # frame rate and collision cost, to see what makes it heavy

# ---- drone -----
# betafpv-air65-ii (Tinywhoop), vtx-slayer-one-3 (3 inch), skydart350 (3.5), vtx-slayer-one-4 (4 inch),
# freestyler-5 (5 inch), propeater-5 (5 inch racer 6S) or 270Supra (5 inch racer 4S). Also in the menu.
drone.type     = freestyler-5

# ---- flight ---------------------------------------------------------------------------------
# Also in the menu (Ctrl+Alt+D). auto = follow your radio's switch if one is mapped, else acro.
flight.mode    = acro         # acro, angle, horizon, radio (your AUX2 switch) or auto
flight.airmode = on           # on, off, radio (your AUX5 switch) or auto

# ---- racing and kamikaze ----------------------------------------------------------------------
# All of these are in the menu (Ctrl+Alt+D).
race.arena     = sand         # sand, climb, roofs, ridge, buckskin, drag, trefoil, sawmill or eight (around you)
race.laps      = 3            # 1, 2, 3, 5 or 10
strike.blast   = medium       # small, medium or large
strike.targets = 1            # mark a vehicle to hit
race.gates     = game         # game (the game's ring with an arrow), square, ring, hexagon, diamond or arch
update.mode    = ask          # new versions on GitHub: off, ask (tells you) or auto (installs them)

# ---- start point ----------------------------------------------------------------------------
# Where the drone starts and returns to on reset. Easiest from the menu (Ctrl+Alt+D) or Ctrl+Alt+S.
spawn.mode     = player       # player (2 m in front of you) or saved
spawn.x        = none
spawn.y        = none
spawn.z        = none
spawn.heading  = none         # degrees

# ---- sound ----------------------------------------------------------------------------------
audio.enabled  = 1            # motor sound
audio.volume   = 0.8          # 0 to 1
";

#[derive(Clone, Debug)]
pub struct Config {
    pub key_menu: Combo,
    pub key_fly: Combo,
    pub key_reset: Combo,
    pub key_setstart: Combo,
    pub key_calibrate: Combo,
    pub key_camera: Combo,
    pub key_respawn: Combo,
    pub key_move: Combo,
    pub key_props: Combo,
    pub key_stop: Combo,
    pub key_turtle: Combo,
    pub key_hud: Combo,
    pub key_flymenu: Combo,
    pub key_land: Combo,
    pub key_detonate: Combo,
    pub key_angle_up: [Combo; 2],
    pub key_angle_down: [Combo; 2],
    pub device: Option<u32>,
    pub sources: [Source; CHANNELS],
    pub cal: [AxisCfg; AXES],
    pub hud: bool,
    pub hide_game_hud: bool,
    /// Index into `drones::DRONES`.
    pub drone: usize,
    pub near_clip: f32,
    pub fov: f32,
    /// FPV camera angle in degrees. None: the drone's own.
    pub angle: Option<i32>,
    /// Index into `race::GATES`.
    pub gates: usize,
    /// Index into `analog::LEVELS`.
    pub analog: usize,
    pub hud_scale: f32,
    pub sticks: bool,
    pub stick_arm: bool,
    pub audio: bool,
    pub volume: f32,
    /// 0 radio, 1 acro, 2 angle, 3 horizon; None = auto.
    pub flight_mode: Option<i32>,
    /// 0 radio, 1 off, 2 on; None = auto.
    pub flight_air: Option<i32>,
    pub perf: bool,
    pub spawn: Spawn,
    /// Index into `race::ARENAS`, and into `race::LAPS`.
    /// Index into `update::MODES`.
    pub update: usize,
    pub arena: usize,
    pub laps: usize,
    /// Index into `strike::BLASTS`.
    pub blast: usize,
    pub targets: bool,
}

impl Default for Config {
    fn default() -> Self {
        let k = |s: &str| Combo::parse(s).expect("built-in key");
        Config {
            key_menu: k("ctrl+alt+d"),
            key_fly: k("ctrl+alt+f"),
            key_reset: k("ctrl+alt+r"),
            key_setstart: k("ctrl+alt+s"),
            key_calibrate: k("ctrl+alt+c"),
            key_camera: k("c"),
            key_respawn: k("r"),
            key_move: k("y"),
            key_props: k("p"),
            key_stop: k("k"),
            key_turtle: k("t"),
            key_hud: k("h"),
            key_flymenu: k("m"),
            key_land: k("l"),
            key_detonate: k("x"),
            key_angle_up: [k("pageup"), k("ctrl+plus")],
            key_angle_down: [k("pagedown"), k("ctrl+minus")],
            device: None,
            sources: default_sources(),
            cal: [AxisCfg::default(); AXES],
            hud: true,
            hide_game_hud: true,
            drone: crate::drones::DEFAULT,
            near_clip: 0.05,
            fov: 0.0,
            angle: None,
            gates: 0,
            analog: 0,
            hud_scale: 1.0,
            sticks: true,
            stick_arm: true,
            audio: true,
            volume: 0.8,
            flight_mode: Some(1),
            flight_air: Some(2),
            perf: false,
            spawn: Spawn::default(),
            update: 1,
            arena: 0,
            laps: 2,
            blast: 1,
            targets: true,
        }
    }
}

fn pairs(text: &str) -> HashMap<String, String> {
    let mut m = HashMap::new();
    for line in text.lines() {
        let line = line.split(['#', ';']).next().unwrap_or("").trim();
        if let Some((k, v)) = line.split_once('=') {
            m.insert(k.trim().to_ascii_lowercase(), v.trim().to_string());
        }
    }
    m
}

impl Config {
    /// Parses over the defaults; a line that does not parse is skipped and named in the result.
    pub fn parse(text: &str) -> (Config, Vec<String>) {
        let mut c = Config::default();
        let mut bad = Vec::new();
        let kv = pairs(text);
        let combo = |key: &str, slot: &mut Combo, bad: &mut Vec<String>| {
            if let Some(v) = kv.get(key) {
                match Combo::parse(v) {
                    Some(x) => *slot = x,
                    None => bad.push(format!("{key} = {v}")),
                }
            }
        };
        combo("key.menu", &mut c.key_menu, &mut bad);
        combo("key.fly", &mut c.key_fly, &mut bad);
        combo("key.reset", &mut c.key_reset, &mut bad);
        combo("key.setstart", &mut c.key_setstart, &mut bad);
        combo("key.calibrate", &mut c.key_calibrate, &mut bad);
        combo("key.camera", &mut c.key_camera, &mut bad);
        combo("key.respawn", &mut c.key_respawn, &mut bad);
        combo("key.move", &mut c.key_move, &mut bad);
        combo("key.stop", &mut c.key_stop, &mut bad);
        combo("key.props", &mut c.key_props, &mut bad);
        combo("key.turtle", &mut c.key_turtle, &mut bad);
        combo("key.hud", &mut c.key_hud, &mut bad);
        combo("key.flymenu", &mut c.key_flymenu, &mut bad);
        combo("key.land", &mut c.key_land, &mut bad);
        combo("key.detonate", &mut c.key_detonate, &mut bad);
        for (key, slot) in [("key.angle_up", &mut c.key_angle_up), ("key.angle_down", &mut c.key_angle_down)] {
            match kv.get(key).map(|v| (v, Combo::parse_two(v))) {
                Some((_, Some(two))) => *slot = two,
                Some((v, None)) => bad.push(format!("{key} = {v}")),
                None => {}
            }
        }

        if let Some(v) = kv.get("radio.device") {
            c.device = v.parse().ok();
            if c.device.is_none() && !v.eq_ignore_ascii_case("auto") {
                bad.push(format!("radio.device = {v}"));
            }
        }
        for (n, name) in CHANNEL_NAMES.iter().enumerate() {
            let key = format!("radio.{name}");
            if let Some(v) = kv.get(&key) {
                match Source::parse(v) {
                    Some(s) => c.sources[n] = s,
                    None => bad.push(format!("{key} = {v}")),
                }
            }
        }
        for a in 0..AXES {
            let num = |suffix: &str| kv.get(&format!("radio.axis{a}.{suffix}")).and_then(|v| v.parse::<f32>().ok());
            c.cal[a].min = num("min");
            c.cal[a].max = num("max");
            c.cal[a].center = num("center");
            if let Some(d) = num("deadband") {
                c.cal[a].deadband = d.clamp(0.0, 0.5);
            }
        }
        if let Some(v) = kv.get("view.hud") {
            c.hud = v != "0";
        }
        if let Some(v) = kv.get("view.hide_game_hud") {
            c.hide_game_hud = v != "0";
        }
        if let Some(v) = kv.get("drone.type") {
            match crate::drones::index_of(v) {
                Some(i) => c.drone = i,
                None => bad.push(format!("drone.type = {v}")),
            }
        }
        let mut pick = |key: &str, slot: &mut usize, find: &dyn Fn(&str) -> Option<usize>| {
            if let Some(v) = kv.get(key) {
                match find(v) {
                    Some(i) => *slot = i,
                    None => bad.push(format!("{key} = {v}")),
                }
            }
        };
        pick("race.arena", &mut c.arena, &crate::race::index_of);
        pick("view.analog", &mut c.analog, &|v| crate::analog::LEVELS.iter().position(|g| g.eq_ignore_ascii_case(v)));
        pick("race.gates", &mut c.gates, &|v| crate::race::GATES.iter().position(|g| g.eq_ignore_ascii_case(v)));
        pick("update.mode", &mut c.update, &|v| crate::update::MODES.iter().position(|m| m.eq_ignore_ascii_case(v)));
        pick("race.laps", &mut c.laps, &|v| crate::race::LAP_NAMES.iter().position(|l| *l == v));
        pick("strike.blast", &mut c.blast, &|v| crate::strike::BLASTS.iter().position(|b| b.eq_ignore_ascii_case(v)));
        if let Some(v) = kv.get("strike.targets") {
            c.targets = v != "0";
        }
        if let Some(v) = kv.get("view.near_clip").and_then(|v| v.parse::<f32>().ok()) {
            c.near_clip = v.clamp(0.01, 1.0);
        }
        c.angle = kv.get("view.angle").and_then(|v| v.parse::<f32>().ok()).filter(|v| v.is_finite()).map(|v| v.clamp(0.0, 70.0) as i32);
        if let Some(v) = kv.get("view.fov").and_then(|v| v.parse::<f32>().ok()) {
            c.fov = v.clamp(0.0, 130.0);
        }
        if let Some(v) = kv.get("view.hud_scale").and_then(|v| v.parse::<f32>().ok()) {
            c.hud_scale = v.clamp(0.5, 3.0);
        }
        if let Some(v) = kv.get("flight.mode") {
            match v.to_ascii_lowercase().as_str() {
                "auto" => c.flight_mode = None,
                "radio" => c.flight_mode = Some(0),
                "acro" => c.flight_mode = Some(1),
                "angle" => c.flight_mode = Some(2),
                "horizon" => c.flight_mode = Some(3),
                _ => bad.push(format!("flight.mode = {v}")),
            }
        }
        if let Some(v) = kv.get("flight.airmode") {
            match v.to_ascii_lowercase().as_str() {
                "auto" => c.flight_air = None,
                "radio" => c.flight_air = Some(0),
                "off" => c.flight_air = Some(1),
                "on" => c.flight_air = Some(2),
                _ => bad.push(format!("flight.airmode = {v}")),
            }
        }
        if let Some(v) = kv.get("view.perf") {
            c.perf = v != "0";
        }
        match kv.get("spawn.mode").map(|v| v.to_ascii_lowercase()).as_deref() {
            None | Some("player") => {}
            Some("saved") => c.spawn.use_saved = true,
            Some(v) => bad.push(format!("spawn.mode = {v}")),
        }
        let num = |k: &str| kv.get(k).and_then(|v| v.parse::<f32>().ok());
        if let (Some(x), Some(y), Some(z)) = (num("spawn.x"), num("spawn.y"), num("spawn.z")) {
            c.spawn.saved = Some(Point { pos: [x, y, z], heading: num("spawn.heading").unwrap_or(0.0).to_radians() });
        }
        if c.spawn.saved.is_none() {
            c.spawn.use_saved = false;
        }
        if let Some(v) = kv.get("radio.stick_arm") {
            c.stick_arm = v != "0";
        }
        if let Some(v) = kv.get("view.sticks") {
            c.sticks = v != "0";
        }
        if let Some(v) = kv.get("audio.enabled") {
            c.audio = v != "0";
        }
        if let Some(v) = kv.get("audio.volume").and_then(|v| v.parse::<f32>().ok()) {
            c.volume = v.clamp(0.0, 1.0);
        }
        (c, bad)
    }

    /// Reads `path`, writing the default file first when it is missing.
    pub fn load(path: &std::path::Path) -> (Config, Vec<String>) {
        match std::fs::read_to_string(path) {
            Ok(t) => Config::parse(&t),
            Err(_) => {
                let _ = std::fs::write(path, DEFAULT_INI);
                (Config::default(), Vec::new())
            }
        }
    }
}

/// Sets `key = value` lines in ini text: an existing line keeps its position and trailing comment,
/// a missing key is appended. Commented-out lines are left alone.
pub fn update_ini(text: &str, edits: &[(String, String)]) -> String {
    let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
    for (key, value) in edits {
        let hit = lines.iter().position(|l| {
            let body = l.split(['#', ';']).next().unwrap_or("");
            body.split_once('=').is_some_and(|(k, _)| k.trim().eq_ignore_ascii_case(key))
        });
        match hit {
            Some(n) => {
                let l = &lines[n];
                let comment = l.find(['#', ';']).map(|i| format!("  {}", &l[i..])).unwrap_or_default();
                lines[n] = format!("{key} = {value}{comment}");
            }
            None => lines.push(format!("{key} = {value}")),
        }
    }
    let mut out = lines.join("\n");
    out.push('\n');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_file_parses_cleanly_into_the_defaults() {
        let (c, bad) = Config::parse(DEFAULT_INI);
        assert!(bad.is_empty(), "{bad:?}");
        let d = Config::default();
        assert_eq!(c.key_fly, d.key_fly);
        assert_eq!(c.key_menu, d.key_menu);
        assert_eq!(c.sources, d.sources);
        assert_eq!(c.device, None);
        assert!(c.hud);
        assert!(c.sticks && c.audio && c.stick_arm && c.hide_game_hud);
        assert_eq!((c.key_hud, c.drone), (d.key_hud, d.drone));
        assert_eq!((c.flight_mode, c.flight_air), (Some(1), Some(2))); // acro, air mode on
        assert!(c.spawn.saved.is_none() && !c.spawn.use_saved && !c.perf);
        assert_eq!(c.volume, 0.8);
        assert_eq!((c.update, c.gates, c.analog, c.angle), (1, 0, 0, None));
        assert_eq!((c.arena, c.laps, c.blast, c.targets), (d.arena, d.laps, d.blast, true));
        assert_eq!((c.key_flymenu, c.key_land, c.key_detonate), (d.key_flymenu, d.key_land, d.key_detonate));
    }

    #[test]
    fn overrides_and_bad_lines() {
        let text = "key.fly = ctrl+alt+g\nradio.pitch = -axis1\nradio.aux3 = button4\nradio.device = 2\n\
                    radio.axis2.min = 100\nradio.axis2.deadband = 0.9\nkey.reset = nonsense\nview.fov = 500\nview.angle = 90\n";
        let (c, bad) = Config::parse(text);
        assert_eq!(c.key_fly, Combo::parse("ctrl+alt+g").unwrap());
        assert_eq!(c.sources[1], Source::Axis(1, true));
        assert_eq!(c.sources[6], Source::Button(4));
        assert_eq!(c.device, Some(2));
        assert_eq!(c.cal[2].min, Some(100.0));
        assert_eq!(c.cal[2].deadband, 0.5);
        assert_eq!((c.fov, c.angle), (130.0, Some(70)));
        assert_eq!(bad, vec!["key.reset = nonsense".to_string()]);
        assert_eq!(c.key_reset, Config::default().key_reset);
    }

    #[test]
    fn comments_are_ignored() {
        let (c, bad) = Config::parse("# key.fly = x\nkey.fly = ctrl+alt+h ; trailing\n");
        assert!(bad.is_empty());
        assert_eq!(c.key_fly, Combo::parse("ctrl+alt+h").unwrap());
    }

    #[test]
    fn update_ini_replaces_keeps_comments_and_appends() {
        let text = "radio.roll = axis0   # roll\n# radio.pitch = axis9\nradio.pitch = axis1\n";
        let out = update_ini(text, &[
            ("radio.roll".into(), "-axis3".into()),
            ("radio.pitch".into(), "axis2".into()),
            ("radio.axis0.center".into(), "1020".into()),
        ]);
        assert_eq!(out, "radio.roll = -axis3  # roll\n# radio.pitch = axis9\nradio.pitch = axis2\nradio.axis0.center = 1020\n");
        let (c, bad) = Config::parse(&out);
        assert!(bad.is_empty());
        assert_eq!(c.cal[0].center, Some(1020.0));
    }
}
