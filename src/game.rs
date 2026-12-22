//! A flight: launch, the per-frame tick, camera, streaming focus, HUD and landing.
//! Everything here runs on the script fiber (natives are only legal there).

use crate::turtle;
use crate::config::Config;
use crate::fpv::{self, Api, Camera, Drone, Frame, RaycastHit};
use crate::hook::{Entity, Hook};
use crate::audio;
use crate::calib::Wizard;
use crate::input::{self, ACT_ANGLE_DOWN, ACT_ANGLE_UP, ACT_BOOM, ACT_CHECK, ACT_HUD, ACT_TAB_NEXT, ACT_TAB_PREV, ACT_SETSTART, BUSY, ACT_CALIB, ACT_CANCEL, ACT_CAMERA, ACT_CONFIRM, ACT_DOWN, ACT_FLY, ACT_LEFT, ACT_MENU, ACT_MOVE, ACT_NEXT_DEVICE, ACT_PROPS, ACT_RESET, ACT_RIGHT, ACT_START, ACT_KAMI, ACT_STOP, ACT_TURTLE, ACT_UP, FLYING, MENU, WIZARD};
use crate::rc;
use crate::menu::{self, Menu};
use crate::screens;
use crate::settings;
use crate::spawn::{self, Ground, Point, Spawn, Stream};
use crate::ui::{self, Ui};
use crate::natives as nat;
use crate::preview::{self, Preview};
use crate::{drones, gamehud};
use crate::{hook, log};
use std::ffi::{CStr, CString, c_char, c_void};
use std::sync::atomic::{AtomicI32, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Instant;

mod modes;

const MAX_FOV: f32 = 130.0;
/// A second launch or landing this soon after the last is a bounced key, not a wish.
const SWITCH_GAP: f32 = 0.6;
/// How long a drone may give no picture (libfpv refusing to tick or not starting) before the player
/// gets the game back.
const STALL: f32 = 4.0;

/// Locks even after a panic somewhere left the mutex poisoned: a crash in one frame must never
/// leave the player frozen because the clean-up could not take the lock.
pub trait Grab<T> {
    fn grab(&self) -> std::sync::MutexGuard<'_, T>;
}

impl<T> Grab<T> for Mutex<T> {
    fn grab(&self) -> std::sync::MutexGuard<'_, T> {
        self.lock().unwrap_or_else(|e| e.into_inner())
    }
}

static API: OnceLock<&'static Api> = OnceLock::new();
/// The camera view: 0 FPV, 1 chase, 2 line of sight. Kept between flights and edited by the menu.
static VIEW: AtomicI32 = AtomicI32::new(0);
/// Collision probes answered since the last frame, and the time they took (nanoseconds).
static PROBE_N: AtomicU32 = AtomicU32::new(0);
static PROBE_NS: AtomicU64 = AtomicU64::new(0);
/// The player's ped, ignored by the collision probes (two cells).
static IGNORE_A: AtomicU64 = AtomicU64::new(0);
static IGNORE_B: AtomicU64 = AtomicU64::new(0);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum View {
    Fpv,
    Chase,
    Los,
}

struct Flight {
    drone: *mut Drone,
    cam: i32,
    ped: Entity,
    /// The vehicle the player sat in at launch, held still with them.
    vehicle: Entity,
    /// Where the player stands.
    home: [f32; 3],
    /// Seconds since the drone last gave a usable picture.
    stalled: f32,
    spawn_pos: [f32; 3],
    spawn_rot: [f32; 4],
    view: View,
    frame: Box<Frame>,
    first_sim: Option<f64>,
    cam_shown: bool,
    last: Instant,
    /// Smoothed frames per second, and the last frame's collision probes and their cost.
    fps: f32,
    probes: u32,
    probe_ms: f32,
    /// The drone goes here as soon as the ground there is loaded.
    going: Option<(Point, Stream)>,
    /// It has just blown up.
    boom: Option<modes::Boom>,
    /// The speed one frame ago: an impact has taken most of it already.
    last_speed: f32,
    /// A new drone that has to be disarmed first: held where it stands until it is. Since when, and where.
    fresh: Option<(Instant, Point)>,
    /// Seconds it has been lying on its back.
    on_back: f32,
    /// What the outside cameras see.
    body: crate::body::Body,
}

impl Flight {
    fn spawn_heading(&self) -> f32 {
        2.0 * self.spawn_rot[2].atan2(self.spawn_rot[3])
    }
}

// SAFETY: the drone pointer is only used on the script fiber; libfpv itself is thread safe.
unsafe impl Send for Flight {}

static FLIGHT: Mutex<Option<Flight>> = Mutex::new(None);

pub struct Game {
    pub cfg: Arc<Config>,
    pub mod_dir: std::path::PathBuf,
    /// The radio wizard, while it runs.
    pub wizard: Mutex<Option<WizardState>>,
    /// The menu, while it is open.
    pub menu: Mutex<Option<Menu>>,
    /// The radio the menu shows live, and when it was last looked for.
    pub menu_radio: Mutex<MenuRadio>,
    /// The saved start point and whether it is used.
    pub spawn: Mutex<Spawn>,
    /// Something that waits for the map to load around a far point.
    pub pending: Mutex<Option<Pending>>,
    /// The drone picture in the menu: its renderer, ViceHook's texture and the last frame's time.
    pub preview: Mutex<Option<MenuPreview>>,
    /// The mouse as the menu last saw it.
    pub mouse: Mutex<MenuMouse>,
    /// What stands still while the menu is open: the view on foot, the drone in flight.
    pub still: Mutex<Still>,
    /// The race of this flight.
    pub course: Mutex<Option<modes::Course>>,
    pub strike: Mutex<modes::Strike>,
    /// When the last launch or landing was asked for.
    pub switched: Mutex<Option<Instant>>,
    /// ViceHook's texture of the logo, once asked for.
    pub logo: Mutex<Option<Option<i32>>>,
    /// The textures of the analog goggles, once they are on.
    pub analog: Mutex<Option<crate::analog::Art>>,
    /// The camera angle was just changed: shown until then, and saved after.
    pub angled: Mutex<Option<Instant>>,
}

pub struct MenuPreview {
    draw: Preview,
    /// Used in turn. ViceHook repaints only what changed since the last frame, and new pixels in the
    /// same texture do not count: the picture then came out in strips of old and new frames.
    textures: [Option<i32>; 3],
    next: usize,
    last: Instant,
}

#[derive(Default)]
pub struct MenuMouse {
    last: Option<hook::Mouse>,
    /// The left button went down on a slider and is still held.
    dragging: bool,
}

#[derive(Default)]
pub struct Still {
    cam: Option<i32>,
    paused: bool,
    /// The drone runs until then even with the menu open, so a swapped one can settle.
    run_until: Option<Instant>,
}

/// What the menu needs to draw the radio: the device and how it is mapped.
#[derive(Default)]
pub struct MenuRadio {
    pub found: Option<(rc::Device, [rc::Source; rc::CHANNELS], [rc::AxisCfg; rc::AXES])>,
    pub scanned: Option<Instant>,
}

/// Work that spans frames because the game must stream the ground in first.
pub enum Pending {
    /// Launching from a saved point far from the player.
    Launch { pt: Point, stream: Stream },
    /// Laying out a race course over the ground.
    Race(modes::Survey),
    /// Turning the map waypoint into a start point (its x, y and the height the game gave).
    Waypoint { xy: [f32; 2], hint_z: f32, stream: Stream },
    /// Back on foot, but the ground under the player was unloaded while the drone was far away.
    /// They are held until it is there again, or they would fall through the map.
    Landing { ped: Entity, vehicle: Entity, stream: Stream },
}

pub struct WizardState {
    w: Wizard,
    dev: rc::Device,
    last: Instant,
    /// How many radios were found when the wizard started or switched, for the Tab hint.
    count: usize,
    /// After the wizard saved: the new mapping, shown live as a radio check until Enter or Esc.
    check: Option<([rc::Source; rc::CHANNELS], [rc::AxisCfg; rc::AXES])>,
}

unsafe extern "C" fn libfpv_log(_user: *mut c_void, level: i32, msg: *const c_char) {
    const NAMES: [&str; 4] = ["debug", "info", "warn", "error"];
    let text = unsafe { CStr::from_ptr(msg) }.to_string_lossy();
    log::write(&format!("libfpv {}: {text}", NAMES[(level & 3) as usize]));
}

/// Forward, up and right of an attitude (x, y, z, w; the nose is +Y).
fn axes(q: [f32; 4]) -> ([f32; 3], [f32; 3], [f32; 3]) {
    let [x, y, z, w] = q;
    (
        [2.0 * (x * y - w * z), 1.0 - 2.0 * (x * x + z * z), 2.0 * (y * z + w * x)],
        [2.0 * (x * z + w * y), 2.0 * (y * z - w * x), 1.0 - 2.0 * (x * x + y * y)],
        [1.0 - 2.0 * (y * y + z * z), 2.0 * (x * y + w * z), 2.0 * (x * z - w * y)],
    )
}

/// The game's collision for libfpv: one synchronous line probe per ray.
unsafe extern "C" fn raycast(user: *mut c_void, origin: *const [f32; 3], dir: *const [f32; 3], max: f32, hit: *mut RaycastHit) -> i32 {
    let t = Instant::now();
    let mut r = unsafe { raycast_inner(user, origin, dir, max, hit) };
    if let Some(d) = modes::pad_hit(unsafe { *origin }, unsafe { *dir }, if r != 0 { unsafe { (*hit).distance } } else { max }) {
        unsafe {
            (*hit).distance = d;
            (*hit).normal = [0.0, 0.0, 1.0];
            (*hit).material = 0;
            (*hit).object_id = 0;
        }
        r = 1;
    }
    PROBE_N.fetch_add(1, Ordering::Relaxed);
    PROBE_NS.fetch_add(t.elapsed().as_nanos() as u64, Ordering::Relaxed);
    r
}

unsafe fn raycast_inner(_user: *mut c_void, origin: *const [f32; 3], dir: *const [f32; 3], max: f32, hit: *mut RaycastHit) -> i32 {
    let Some(h) = hook::get() else { return 0 };
    let (o, d) = unsafe { (*origin, *dir) };
    let to = [o[0] + d[0] * max, o[1] + d[1] * max, o[2] + d[2] * max];
    let ignore = Entity(IGNORE_A.load(Ordering::Relaxed), IGNORE_B.load(Ordering::Relaxed));
    let Some(p) = nat::line_probe(h, o, to, ignore) else { return 0 };
    let distance = (p.end[0] - o[0]) * d[0] + (p.end[1] - o[1]) * d[1] + (p.end[2] - o[2]) * d[2];
    if !(0.0..=max).contains(&distance) {
        return 0;
    }
    let n = p.normal;
    let len2 = n[0] * n[0] + n[1] * n[1] + n[2] * n[2];
    let facing = n[0] * d[0] + n[1] * d[1] + n[2] * d[2] < 0.0;
    let normal = if len2 > 0.81 && len2 < 1.21 && facing { n } else { [-d[0], -d[1], -d[2]] };
    unsafe {
        (*hit).distance = distance;
        (*hit).normal = normal;
        (*hit).material = 0;
        (*hit).object_id = 0; // everything counts as solid world
    }
    1
}

/// Euler angles (radians, rotation order 2: pitch, roll, heading) of a camera with these axes.
/// World X east, Y north, Z up. Derived from the way the game builds a scripted camera.
pub fn basis_to_euler(f: [f32; 3], u: [f32; 3], r: [f32; 3]) -> [f32; 3] {
    let fz = f[2].clamp(-1.0, 1.0);
    let pitch = fz.asin();
    if fz.abs() < 0.9999 {
        [pitch, (-r[2]).atan2(u[2]), (-f[0]).atan2(f[1])]
    } else {
        // straight up or down: roll and heading share an axis, put it all in heading
        [pitch, 0.0, r[1].atan2(r[0])]
    }
}

/// Holds the player (and the vehicle they sit in) still and unhurt while they fly, or lets go.
fn hold(h: &Hook, ped: Entity, vehicle: Entity, on: bool) {
    nat::freeze(h, ped, on);
    nat::invincible(h, ped, on);
    if vehicle.valid() {
        nat::freeze(h, vehicle, on);
    }
    if !on {
        // The game may have given the player another body meanwhile (death, a mission).
        let now = nat::player_ped(h);
        if now.valid() && now != ped {
            nat::freeze(h, now, false);
            nat::invincible(h, now, false);
        }
    }
}

fn view_of(n: i32) -> View {
    match n {
        1 => View::Chase,
        2 => View::Los,
        _ => View::Fpv,
    }
}

fn view_num(v: View) -> i32 {
    match v {
        View::Fpv => 0,
        View::Chase => 1,
        View::Los => 2,
    }
}

/// Betaflight only has ANGLE on AUX2 high. Horizon gets the middle of the same channel, so
/// the menu's three modes (acro: low, horizon: middle, angle: high) share one switch.
fn setup_modes(api: &Api) {
    match api.cli("aux 6 2 1 1300 1700 0 0\nsave") {
        Ok(out) => log!("horizon mode range set: {}", out.trim().replace('\n', " | ")),
        Err(e) => log!("horizon mode range failed, horizon will not work: {e}"),
    }
}

impl Game {
    fn api(&self) -> Option<&'static Api> {
        API.get().copied()
    }

    /// Loads and starts libfpv on first use, so a missing DLL never stops the game from starting.
    fn ensure_api(&self, h: &Hook) -> Option<&'static Api> {
        if let Some(a) = self.api() {
            return Some(a);
        }
        let path = self.mod_dir.join("libfpv.dll");
        let api = match Api::load(&path) {
            Ok(a) => a,
            Err(e) => {
                log!("libfpv: {e}");
                h.notify("FPVI: libfpv.dll is missing or broken, see fpvi.log");
                return None;
            }
        };
        let api: &'static Api = Box::leak(Box::new(api));
        let radios = crate::rc::enumerate();
        let have_radio = crate::rc::pick(&radios, self.cfg.device).is_some();
        let mut flags = fpv::INIT_NO_LENS_DISTORTION; // no fisheye post-process here: keep the chosen FOV
        if have_radio {
            flags |= fpv::INIT_NO_DEVICE_INPUT; // our radio thread feeds the channels
        }
        let data = self.mod_dir.join("fpv-data");
        let _ = std::fs::create_dir_all(&data);
        if let Err(e) = api.init_zup(&data.to_string_lossy(), flags, Some(libfpv_log)) {
            log!("{e}");
            h.notify("FPVI: libfpv failed to start, see fpvi.log");
            return None;
        }
        log!("libfpv {} started (radio found: {have_radio})", api.version());
        let _ = API.set(api);
        input::attach_api(api);
        input::spawn_radio(self.cfg.clone(), api);
        if self.cfg.fov > 0.0 {
            unsafe { (api.fpv_camera_set_fov)(self.cfg.fov) };
        }
        Some(api)
    }

    pub fn flying(&self) -> bool {
        FLIGHT.grab().is_some()
    }

    fn launch(&self, h: &Hook) {
        let ped = nat::player_ped(h);
        if !ped.valid() || nat::is_dead(h, ped) {
            h.notify("FPVI: wait until your character is back, then launch");
            return;
        }
        if self.ensure_api(h).is_none() {
            return;
        }
        let p = nat::entity_coords(h, ped);
        let heading = nat::entity_heading(h, ped);
        IGNORE_A.store(ped.0, Ordering::Relaxed);
        IGNORE_B.store(ped.1, Ordering::Relaxed);

        if let Some(pt) = self.spawn.grab().chosen() {
            if spawn::distance(pt.pos, p) > spawn::FAR {
                // The map around a far start is not loaded: stream it in first, then launch.
                hold(h, ped, nat::vehicle_of(h, ped), true);
                *self.pending.grab() = Some(Pending::Launch { pt, stream: Stream::new() });
                BUSY.store(true, Ordering::Release);
                log!("loading the start point at {:.0} {:.0} {:.0}", pt.pos[0], pt.pos[1], pt.pos[2]);
                h.notify("FPVI: loading the start point... (Esc cancels)");
                return;
            }
            // Close by: rest it on the ground below the saved height.
            let z = nat::line_probe(h, [pt.pos[0], pt.pos[1], pt.pos[2] + 1.0], [pt.pos[0], pt.pos[1], pt.pos[2] - 4.0], ped).map_or(pt.pos[2], |g| g.end[2]);
            return self.start_flight(h, ped, p, [pt.pos[0], pt.pos[1], z], pt.heading);
        }

        // Two metres in front of the player, resting on whatever is there.
        let [x, y] = spawn::ahead(p, heading, 2.0);
        let from = [x, y, p[2] + 1.0];
        let z = match nat::line_probe(h, from, [x, y, from[2] - 5.0], ped) {
            Some(hit) => hit.end[2],
            None => p[2] - 1.0,
        };
        self.start_flight(h, ped, p, [x, y, z], heading);
    }

    /// Creates the drone at `spawn_pos` and switches to its camera.
    fn start_flight(&self, h: &Hook, ped: Entity, p: [f32; 3], spawn_pos: [f32; 3], heading: f32) {
        let Some(api) = self.api() else { return };
        let [x, y, z] = spawn_pos;
        let spawn_rot = spawn::rotation(heading);
        let vehicle = nat::vehicle_of(h, ped);
        let kind = drones::get(settings::drone());
        let preset = CString::new(kind.file).unwrap_or_default();

        let mut desc: fpv::DroneDesc = unsafe { std::mem::zeroed() };
        unsafe { (api.fpv_drone_desc_defaults)(&mut desc) };
        desc.preset = preset.as_ptr();
        desc.position = spawn_pos;
        desc.rotation = spawn_rot;
        desc.pilot_position = p;
        let mut drone: *mut Drone = std::ptr::null_mut();
        let mut r = unsafe { (api.fpv_drone_create)(&desc, &mut drone) };
        if r != fpv::OK {
            log!("drone type {}: {} ({}), trying libfpv's own default", kind.file, api.result_string(r), api.last_error());
            desc.preset = std::ptr::null();
            r = unsafe { (api.fpv_drone_create)(&desc, &mut drone) };
        }
        let cam = if r == fpv::OK { nat::create_camera(h) } else { 0 };
        if r == fpv::OK && cam <= 0 {
            log!("the game made no camera ({cam})");
            unsafe { (api.fpv_drone_delete)(drone) };
        }
        if r != fpv::OK || cam <= 0 {
            log!("fpv_drone_create: {} ({})", api.result_string(r), api.last_error());
            // A launch from a far point holds the player and the streaming already.
            nat::clear_focus(h);
            self.give_back(h, ped, vehicle, spawn::distance(spawn_pos, p) > spawn::FAR);
            h.notify("FPVI: the drone could not start, see fpvi.log");
            return;
        }
        unsafe {
            (api.fpv_world_set_raycast_callback)(Some(raycast), std::ptr::null_mut());
            (api.fpv_gps_set_home)(std::ptr::null());
        }
        hold(h, ped, vehicle, true);
        *FLIGHT.grab() = Some(Flight {
            drone,
            cam,
            ped,
            vehicle,
            home: p,
            stalled: 0.0,
            spawn_pos,
            spawn_rot,
            view: view_of(VIEW.load(Ordering::Relaxed)),
            frame: Box::new(Frame::zeroed()),
            first_sim: None,
            cam_shown: false,
            last: Instant::now(),
            fps: 0.0,
            probes: 0,
            probe_ms: 0.0,
            fresh: None,
            on_back: 0.0,
            body: Default::default(),
            going: None,
            boom: None,
            last_speed: 0.0,
        });
        self.reset_fuse();
        FLYING.store(true, Ordering::Release);
        if settings::AUDIO.load(Ordering::Relaxed) {
            audio::start(api, settings::volume());
        }
        setup_modes(api);
        let mut status = fpv::InputStatus::zeroed();
        unsafe { (api.fpv_input_get_status)(&mut status) };
        log!("flying the {}", kind.name);
        log!("launched at {:.2} {:.2} {:.2} heading {:.1} deg, cam {cam}, input {} '{}'", x, y, z, heading.to_degrees(), status.source, status.device());
        h.notify("FPVI: flying. M: menu, L: land, H: hide the HUD");
    }

    /// Ends the flight and gives the player back. Safe to call when nothing flies.
    pub fn stop(&self, h: &Hook) {
        let Some(f) = self.end_flight(h) else { return };
        // The map followed the drone. Far away, the ground under the player has to load again first.
        let far = f.frame.sim_time > 0.0 && spawn::distance(f.frame.position, f.home) > spawn::FAR;
        self.give_back(h, f.ped, f.vehicle, far && !nat::is_dead(h, f.ped));
    }

    /// Takes the drone, its camera and its sound away. The player is still held afterwards.
    /// The game's view comes back first, so nothing that fails later can leave a dead camera on screen.
    fn end_flight(&self, h: &Hook) -> Option<Flight> {
        let mut f = FLIGHT.grab().take()?;
        f.body.remove(h);
        FLYING.store(false, Ordering::Release);
        modes::HOLD.store(false, Ordering::Release);
        self.end_race(h);
        self.pause_drone(false);
        nat::render_script_cams(h, false);
        nat::camera_active(h, f.cam, false);
        nat::destroy_camera(h, f.cam);
        nat::clear_focus(h);
        gamehud::hide(h, false);
        IGNORE_A.store(0, Ordering::Relaxed);
        IGNORE_B.store(0, Ordering::Relaxed);
        audio::stop();
        if let Some(api) = self.api() {
            unsafe {
                (api.fpv_world_set_raycast_callback)(None, std::ptr::null_mut());
                (api.fpv_drone_delete)(f.drone);
            }
        }
        self.save_angle(h, true);
        log!("landed");
        Some(f)
    }

    /// Writes a changed camera angle to fpvi.ini, once the pilot is done with it.
    fn save_angle(&self, h: &Hook, now: bool) {
        let done = { self.angled.grab().take_if(|t| now || Instant::now() >= *t).is_some() };
        if done {
            self.save_settings(h);
        }
    }

    /// Lets the player go: now, or once the ground under them is loaded.
    fn give_back(&self, h: &Hook, ped: Entity, vehicle: Entity, wait_for_ground: bool) {
        if wait_for_ground {
            *self.pending.grab() = Some(Pending::Landing { ped, vehicle, stream: Stream::new() });
            log!("waiting for the ground under the player");
        } else {
            hold(h, ped, vehicle, false);
        }
    }

    /// After a panic: everything closed and the player free, whatever state the mod was in.
    pub fn recover(&self, h: &Hook) {
        self.close_overlays();
        self.hold_still(h);
        let pending = self.pending.grab().take();
        BUSY.store(false, Ordering::Release);
        nat::clear_focus(h);
        if let Some(f) = self.end_flight(h) {
            hold(h, f.ped, f.vehicle, false);
        } else if !matches!(pending, None | Some(Pending::Waypoint { .. })) {
            let ped = nat::player_ped(h);
            hold(h, ped, nat::vehicle_of(h, ped), false);
        }
    }

    /// Before a plugin reload unloads this DLL: land, and end every thread that runs its code.
    pub fn shut_down(&self, h: &Hook) {
        self.recover(h);
        input::stop_radio();
        crate::update::stop();
        if let Some(p) = self.preview.grab().take() {
            p.textures.into_iter().flatten().for_each(|t| h.release_texture(t));
        }
        if let Some(art) = self.analog.grab().take() {
            art.into_iter().flatten().for_each(|t| h.release_texture(t));
        }
        if let Some(Some(t)) = self.logo.grab().take() {
            h.release_texture(t);
        }
        if let Some(api) = self.api() {
            unsafe { (api.fpv_global_terminate)() };
        }
        log!("unloaded");
    }

    /// The drone back at its start, repaired. A race starts over.
    fn respawn(&self, h: &Hook, f: &mut Flight) {
        self.restart_race(f);
        let start = Point { pos: f.spawn_pos, heading: f.spawn_heading() };
        self.put_drone(h, f, start);
    }

    /// Another drone of the same kind at `to`, with its motors standing. A reset alone keeps them turning,
    /// and disarmed nothing holds the drone level while they run down: it throws itself on its back.
    fn renew(&self, api: &Api, f: &mut Flight, to: Point) {
        let preset = CString::new(drones::get(settings::drone()).file).unwrap_or_default();
        let mut desc: fpv::DroneDesc = unsafe { std::mem::zeroed() };
        unsafe { (api.fpv_drone_desc_defaults)(&mut desc) };
        desc.preset = preset.as_ptr();
        desc.position = to.pos;
        desc.rotation = spawn::rotation(to.heading);
        desc.pilot_position = f.home;
        unsafe {
            (api.fpv_drone_delete)(f.drone);
            let r = (api.fpv_drone_create)(&desc, &mut f.drone);
            if r != fpv::OK {
                log!("new drone: {} ({})", api.result_string(r), api.last_error());
            }
        }
        f.first_sim = None;
    }

    fn place_drone(&self, h: &Hook, f: &mut Flight, to: Point) {
        let Some(api) = self.api() else { return };
        nat::set_focus(h, to.pos, [0.0; 3]);
        nat::request_collision(h, to.pos);
        if f.fresh.is_some() {
            f.fresh = Some((Instant::now(), to));
            self.renew(api, f, to);
        } else {
            unsafe {
                (api.fpv_drone_repair)(f.drone);
                (api.fpv_drone_reset)(f.drone, &to.pos, &spawn::rotation(to.heading));
            }
        }
        f.first_sim = None;
        f.last_speed = 0.0;
        self.reset_fuse();
    }

    /// Repairs the drone and puts it at `to`. Far away the ground there loads first: without it the drone would
    /// fall through the map.
    fn put_drone(&self, h: &Hook, f: &mut Flight, to: Point) {
        if spawn::distance(f.frame.position, to.pos) > spawn::FAR {
            f.body.hide(h);
            f.going = Some((to, Stream::new()));
            modes::HOLD.store(true, Ordering::Release);
        } else {
            f.going = None;
            modes::HOLD.store(false, Ordering::Release);
            self.place_drone(h, f, to);
        }
    }

    /// Waits for the ground at the start. True while it owns the frame.
    fn going_tick(&self, h: &Hook, f: &mut Flight) -> bool {
        let Some((to, stream)) = f.going.as_mut() else { return false };
        let p = to.pos;
        nat::set_focus(h, p, [0.0; 3]);
        nat::request_collision(h, p);
        let hit = nat::line_probe(h, [p[0], p[1], p[2] + 1.5], [p[0], p[1], p[2] - 60.0], f.ped).map(|g| g.end[2]);
        f.stalled = 0.0;
        f.last = Instant::now();
        if stream.tick(hit) == Ground::Waiting {
            screens::draw_loading(&Ui::new(h), "Back to the start", stream.waited / spawn::STREAM_TIMEOUT);
            return true;
        }
        let to = *to;
        f.going = None;
        modes::HOLD.store(false, Ordering::Release);
        self.place_drone(h, f, to);
        true
    }

    /// Stop and stand the player where the drone is.
    fn move_player(&self, h: &Hook, pos: [f32; 3], forward: [f32; 3], ped: Entity) {
        let down = nat::line_probe(h, [pos[0], pos[1], pos[2] + 0.5], [pos[0], pos[1], pos[2] - 300.0], ped);
        let z = down.as_ref().map_or(pos[2], |p| p.end[2]);
        let vehicle = self.end_flight(h).map_or(Entity(0, 0), |f| f.vehicle);
        // Held until the ground there is solid, then let go.
        nat::freeze(h, vehicle, false);
        nat::set_coords(h, ped, [pos[0], pos[1], z + 1.0]);
        if forward[0] * forward[0] + forward[1] * forward[1] > 1e-6 {
            nat::set_heading(h, ped, (-forward[0]).atan2(forward[1]));
        }
        self.give_back(h, ped, Entity(0, 0), down.is_some());
        log!("player moved to {:.2} {:.2} {:.2}", pos[0], pos[1], z);
    }

    fn apply_camera(&self, h: &Hook, cam: i32, c: &Camera) {
        let rot = basis_to_euler(c.forward, c.up, c.right);
        let fov = c.fov_y_degrees.min(MAX_FOV);
        nat::camera_place(h, cam, c.position, rot, fov, self.cfg.near_clip);
    }

    /// Runs the radio wizard for this frame. True while it owns the frame.
    fn wizard_tick(&self, h: &Hook, actions: u32) -> bool {
        let mut g = self.wizard.grab();
        if actions & ACT_CALIB != 0 {
            if g.take().is_some() {
                WIZARD.store(false, Ordering::Release);
                h.notify("FPVI: radio setup closed");
            } else if self.flying() {
                h.notify("FPVI: land first (Ctrl+Alt+F), then start the radio setup");
            } else {
                let devs = rc::enumerate();
                match rc::pick(&devs, self.cfg.device) {
                    Some(d) => {
                        log!("radio setup started on {}", d.label());
                        *g = Some(WizardState { w: Wizard::new(d), dev: d.clone(), last: Instant::now(), count: devs.len(), check: None });
                        WIZARD.store(true, Ordering::Release);
                    }
                    None => h.notify("FPVI: no radio found. Set it to USB joystick mode and plug it in"),
                }
            }
            return g.is_some();
        }
        let Some(st) = g.as_mut() else { return false };
        h.block(hook::BLOCK_KEYBOARD | hook::BLOCK_PAD_NAV | hook::BLOCK_MOUSE);
        let close = |g: &mut Option<WizardState>, msg: &str| {
            *g = None;
            WIZARD.store(false, Ordering::Release);
            h.notify(msg);
        };
        if actions & ACT_CANCEL != 0 {
            let msg = if st.check.is_some() { "FPVI: radio check closed" } else { "FPVI: radio setup cancelled, nothing changed" };
            close(&mut g, msg);
            return false;
        }
        let ui = Ui::new(h);
        if actions & ACT_NEXT_DEVICE != 0 && st.check.is_none() {
            let devs = rc::enumerate();
            st.count = devs.len();
            if devs.len() > 1 {
                let at = devs.iter().position(|d| d.id == st.dev.id).unwrap_or(0);
                let next = devs[(at + 1) % devs.len()].clone();
                log!("radio setup: now using {}", next.label());
                st.w = Wizard::new(&next);
                st.dev = next;
            }
        }
        let Some(snap) = rc::read(st.dev.id) else {
            ui.text("FPVI radio setup: radio not found. Esc to cancel", 0.04, 0.04, 0.026, ui::DANGER, 0);
            return true;
        };
        let now = Instant::now();
        let dt = (now - st.last).as_secs_f32().min(0.1);
        st.last = now;

        if let Some((src, cal)) = st.check {
            if actions & ACT_CONFIRM != 0 {
                close(&mut g, "FPVI: radio check closed");
                return false;
            }
            screens::draw_radio_check(&ui, &st.dev, &snap, &rc::channels(&snap, &st.dev, &src, &cal));
            return true;
        }

        if actions & ACT_CONFIRM != 0 {
            st.w.confirm(&snap);
        }
        st.w.update(&snap, dt);
        screens::draw_wizard(&ui, &st.w, &st.dev, &snap, st.count);
        if st.w.finished() {
            let edits = st.w.results();
            let mut edits = edits;
            let devs = rc::enumerate();
            // Remember the choice only when it is not what automatic picks; otherwise clear an old one.
            let auto = rc::pick(&devs, None).map(|d| d.id) == Some(st.dev.id);
            edits.push(("radio.device".to_string(), if auto { "auto".to_string() } else { st.dev.id.to_string() }));
            match self.save_radio(h, &edits) {
                Some(map) => st.check = Some(map),
                None => close(&mut g, "FPVI: radio setup finished without changes"),
            }
        }
        true
    }

    /// Writes the wizard's findings into fpvi.ini and uses them straight away.
    fn save_radio(&self, h: &Hook, edits: &[(String, String)]) -> Option<([rc::Source; rc::CHANNELS], [rc::AxisCfg; rc::AXES])> {
        if edits.is_empty() {
            h.notify("FPVI: nothing was found, settings unchanged");
            return None;
        }
        let path = self.mod_dir.join("fpvi.ini");
        let old = std::fs::read_to_string(&path).unwrap_or_else(|_| crate::config::DEFAULT_INI.to_string());
        let text = crate::config::update_ini(&old, edits);
        if let Err(e) = std::fs::write(&path, &text) {
            log!("radio setup: cannot write {}: {e}", path.display());
            h.notify("FPVI: could not save fpvi.ini, see fpvi.log");
            return None;
        }
        let (cfg, _) = Config::parse(&text);
        input::set_radio(cfg.sources, cfg.cal);
        input::set_device(cfg.device);
        for (k, v) in edits {
            log!("radio setup: {k} = {v}");
        }
        h.notify("FPVI: radio setup saved and active. Check the sticks, then Enter");
        Some((cfg.sources, cfg.cal))
    }

    // ---- start point --------------------------------------------------------------------------

    /// Makes the player's position (the drone's, while flying) the start point.
    fn set_start_here(&self, h: &Hook) {
        if self.racing() {
            h.notify("FPVI: the start point is fixed in a race");
            return;
        }
        let ped = nat::player_ped(h);
        let mut fl = FLIGHT.grab();
        let pt = if let Some(f) = fl.as_mut() {
            let from = f.frame.position;
            let z = nat::line_probe(h, from, [from[0], from[1], from[2] - 300.0], ped).map_or(from[2], |g| g.end[2]);
            let heading = spawn::heading_of(f.frame.camera.forward).unwrap_or(nat::entity_heading(h, ped));
            Point { pos: [from[0], from[1], z], heading }
        } else {
            let p = nat::entity_coords(h, ped);
            let z = nat::line_probe(h, [p[0], p[1], p[2] + 0.5], [p[0], p[1], p[2] - 3.0], ped).map_or(p[2] - 1.0, |g| g.end[2]);
            Point { pos: [p[0], p[1], z], heading: nat::entity_heading(h, ped) }
        };
        if let Some(f) = fl.as_mut() {
            f.spawn_pos = pt.pos;
            f.spawn_rot = spawn::rotation(pt.heading);
        }
        drop(fl);
        self.spawn.grab().save(pt);
        log!("start point saved at {:.1} {:.1} {:.1}, heading {:.0} deg", pt.pos[0], pt.pos[1], pt.pos[2], pt.heading.to_degrees());
        h.notify("FPVI: start point saved. Ctrl+Alt+R resets there");
        self.save_settings(h);
    }

    /// Reads the map waypoint and starts turning it into a start point.
    fn start_at_waypoint(&self, h: &Hook) {
        match nat::waypoint(h) {
            Some(w) => {
                let ped = nat::player_ped(h);
                IGNORE_A.store(ped.0, Ordering::Relaxed);
                IGNORE_B.store(ped.1, Ordering::Relaxed);
                *self.pending.grab() = Some(Pending::Waypoint { xy: [w[0], w[1]], hint_z: w[2], stream: Stream::new() });
                BUSY.store(true, Ordering::Release);
                log!("waypoint at {:.0} {:.0} (height {:.0})", w[0], w[1], w[2]);
                h.notify("FPVI: loading the map at the waypoint... (Esc cancels)");
            }
            None => h.notify("FPVI: no waypoint. Open the map, place a waypoint, then try again"),
        }
    }

    fn cancel_pending(&self, h: &Hook, why: &str) {
        let Some(p) = self.pending.grab().take() else { return };
        if let Pending::Landing { .. } = p {
            *self.pending.grab() = Some(p); // the way back to the game is never cancelled
            return;
        }
        BUSY.store(false, Ordering::Release);
        nat::clear_focus(h);
        if let Pending::Launch { .. } | Pending::Race(_) = p {
            // The map had moved to the start point: the player waits for their own ground too.
            let ped = nat::player_ped(h);
            self.give_back(h, ped, nat::vehicle_of(h, ped), true);
        }
        h.notify(why);
    }

    /// One frame of waiting for the ground to stream in. True while it owns the frame.
    fn pending_tick(&self, h: &Hook, actions: u32) -> bool {
        if self.pending.grab().is_none() {
            return false;
        }
        h.block(hook::BLOCK_KEYBOARD | hook::BLOCK_PAD_NAV);
        let landing = matches!(*self.pending.grab(), Some(Pending::Landing { .. }));
        if !landing && actions & (ACT_CANCEL | ACT_FLY) != 0 {
            self.cancel_pending(h, "FPVI: cancelled");
            return true;
        }
        let ped = nat::player_ped(h);
        let mut g = self.pending.grab();
        let Some(pending) = g.as_mut() else { return false };
        match pending {
            Pending::Landing { ped, vehicle, stream } => {
                let p = nat::entity_coords(h, *ped);
                nat::request_collision(h, p);
                let hit = nat::line_probe(h, [p[0], p[1], p[2] + 0.5], [p[0], p[1], p[2] - 4.0], *ped).map(|g| g.end[2]);
                if stream.tick(hit) != Ground::Waiting || nat::is_dead(h, *ped) {
                    let (ped, vehicle) = (*ped, *vehicle);
                    *g = None;
                    drop(g);
                    hold(h, ped, vehicle, false);
                    log!("player free again");
                }
            }
            Pending::Race(survey) => {
                let Some(result) = self.survey_tick(h, survey, ped) else { return true };
                let Some(Pending::Race(survey)) = g.take() else { return true };
                drop(g);
                BUSY.store(false, Ordering::Release);
                let p = nat::entity_coords(h, ped);
                match result {
                    Some((pt, gates)) => {
                        self.start_flight(h, ped, p, pt.pos, pt.heading);
                        if self.flying() {
                            self.begin_race(h, survey.arena(), gates);
                        }
                    }
                    None => {
                        nat::clear_focus(h);
                        self.give_back(h, ped, nat::vehicle_of(h, ped), true);
                        h.notify("FPVI: the map did not load at that arena, try again or pick another");
                    }
                }
            }
            Pending::Launch { pt, stream } => {
                let pos = pt.pos;
                nat::set_focus(h, [pos[0], pos[1], pos[2] + 2.0], [0.0; 3]);
                nat::request_collision(h, pos);
                let hit = nat::line_probe(h, [pos[0], pos[1], pos[2] + 30.0], [pos[0], pos[1], pos[2] - 30.0], ped).map(|g| g.end[2]);
                let (z, done) = match stream.tick(hit) {
                    Ground::Found(z) => (z, true),
                    Ground::TimedOut => {
                        log!("the ground did not load at the start point, using the saved height");
                        (pos[2], true)
                    }
                    Ground::Waiting => (pos[2], false),
                };
                if done {
                    let pt = *pt;
                    *g = None;
                    drop(g);
                    BUSY.store(false, Ordering::Release);
                    let p = nat::entity_coords(h, ped);
                    self.start_flight(h, ped, p, [pt.pos[0], pt.pos[1], z], pt.heading);
                }
            }
            Pending::Waypoint { xy, hint_z, stream } => {
                let [x, y] = *xy;
                nat::set_focus(h, [x, y, 150.0], [0.0; 3]);
                nat::request_collision(h, [x, y, 150.0]);
                let hit = nat::line_probe(h, [x, y, 600.0], [x, y, -50.0], ped).map(|g| g.end[2]);
                let z = match stream.tick(hit) {
                    Ground::Found(z) => Some(z),
                    Ground::TimedOut if *hint_z > 1.0 => {
                        log!("the ground did not load at the waypoint, using its height");
                        Some(*hint_z)
                    }
                    Ground::TimedOut => None,
                    Ground::Waiting => return true,
                };
                *g = None;
                drop(g);
                BUSY.store(false, Ordering::Release);
                nat::clear_focus(h);
                match z {
                    Some(z) => {
                        let heading = nat::entity_heading(h, ped);
                        self.spawn.grab().save(Point { pos: [x, y, z], heading });
                        log!("start point set to the waypoint: {x:.0} {y:.0} {z:.0}");
                        h.notify("FPVI: start point set to the waypoint");
                        if let Some(f) = FLIGHT.grab().as_mut().filter(|_| !self.racing()) {
                            f.spawn_pos = [x, y, z];
                            f.spawn_rot = spawn::rotation(heading);
                        }
                        self.save_settings(h);
                    }
                    None => h.notify("FPVI: the map did not load at the waypoint, nothing changed"),
                }
            }
        }
        true
    }

    // ---- menu ---------------------------------------------------------------------------------

    fn menu_values(&self) -> impl Fn(menu::Id) -> i32 {
        let view = VIEW.load(Ordering::Relaxed);
        let start_saved = self.spawn.grab().chosen().is_some() as i32;
        let (flying, drone, racing) = (self.flying() as i32, settings::drone(), self.racing() as i32);
        move |id| match id {
            menu::Id::Fly => flying,
            menu::Id::Drone(n) => (n as i32 == drone) as i32,
            menu::Id::GameHud => settings::HIDE_GAME_HUD.load(Ordering::Relaxed) as i32,
            menu::Id::Mode => settings::mode(),
            menu::Id::Air => settings::air(),
            menu::Id::Camera => view,
            menu::Id::Angle => settings::angle(),
            menu::Id::Gates => settings::GATES.load(Ordering::Relaxed),
            menu::Id::Analog => settings::ANALOG.load(Ordering::Relaxed),
            menu::Id::Start => start_saved,
            menu::Id::SaveHere | menu::Id::Waypoint | menu::Id::ClearStart => 0,
            menu::Id::Perf => settings::PERF.load(Ordering::Relaxed) as i32,
            menu::Id::Volume => (settings::volume() * 10.0).round() as i32,
            menu::Id::Sound => settings::AUDIO.load(Ordering::Relaxed) as i32,
            menu::Id::Hud => settings::HUD.load(Ordering::Relaxed) as i32,
            menu::Id::Sticks => settings::STICKS.load(Ordering::Relaxed) as i32,
            menu::Id::StickArm => settings::STICK_ARM.load(Ordering::Relaxed) as i32,
            menu::Id::Radio | menu::Id::NextTarget => 0,
            menu::Id::Updates => settings::UPDATE.load(Ordering::Relaxed),
            menu::Id::Update => crate::update::state(),
            menu::Id::Race => racing,
            menu::Id::Arena => settings::ARENA.load(Ordering::Relaxed),
            menu::Id::Laps => settings::LAPS.load(Ordering::Relaxed),
            menu::Id::Strike => (flying != 0 && settings::STRIKE.load(Ordering::Relaxed)) as i32,
            menu::Id::Blast => settings::BLAST.load(Ordering::Relaxed),
            menu::Id::Targets => settings::TARGETS.load(Ordering::Relaxed) as i32,
        }
    }

    /// Closes the radio wizard and the menu without saving anything new.
    fn close_overlays(&self) {
        if self.wizard.grab().take().is_some() {
            log!("radio setup closed by the launch");
        }
        WIZARD.store(false, Ordering::Release);
        if self.menu.grab().take().is_some() {
            log!("menu closed by the launch");
        }
        MENU.store(false, Ordering::Release);
    }

    fn toggle_menu(&self, h: &Hook) {
        let mut g = self.menu.grab();
        if g.take().is_some() {
            MENU.store(false, Ordering::Release);
            drop(g);
            self.save_settings(h);
        } else {
            *g = Some(Menu::new(&self.menu_values()));
            *self.menu_radio.grab() = MenuRadio::default();
            *self.mouse.grab() = MenuMouse::default();
            MENU.store(true, Ordering::Release);
        }
    }

    /// The radio, read now. Looked for again once a second while none is found.
    fn menu_radio_live(&self) -> Option<screens::RadioLive> {
        let mut g = self.menu_radio.grab();
        if g.found.is_none() && g.scanned.map_or(true, |t| t.elapsed().as_secs_f32() >= 1.0) {
            g.scanned = Some(Instant::now());
            g.found = input::live_radio(&self.cfg);
        }
        let (dev, src, cal) = g.found.as_ref()?;
        match rc::read(dev.id) {
            Some(snap) => {
                let ch = rc::channels(&snap, dev, src, cal);
                Some(screens::RadioLive { dev: dev.clone(), snap, ch })
            }
            None => {
                g.found = None; // unplugged: look again
                None
            }
        }
    }

    fn pause_drone(&self, on: bool) {
        let mut s = self.still.grab();
        if s.paused != on {
            if let Some(api) = self.api() {
                unsafe { (api.fpv_set_paused)(on as i32) };
                audio::mute(on);
                s.paused = on;
            }
        }
    }

    /// While the menu is open the view on foot stands still, and a drone in the air waits. Called every
    /// frame, and before a launch, so nothing of it is left over once the menu is gone.
    fn hold_still(&self, h: &Hook) {
        let open = MENU.load(Ordering::Relaxed);
        let flying = self.flying();
        let settled = self.still.grab().run_until.is_none_or(|t| Instant::now() >= t);
        self.pause_drone(flying && ((open && settled) || modes::HOLD.load(Ordering::Relaxed)));
        let cam = self.still.grab().cam;
        let want = open && !flying && self.pending.grab().is_none();
        match cam {
            // In a vehicle the world would drive out of the picture.
            None if want && !nat::vehicle_of(h, nat::player_ped(h)).valid() => {
                self.still.grab().cam = nat::still_camera(h);
            }
            Some(cam) if !want => {
                self.still.grab().cam = None;
                if !flying {
                    nat::render_script_cams(h, false);
                }
                nat::camera_active(h, cam, false);
                nat::destroy_camera(h, cam);
            }
            _ => {}
        }
    }

    /// The mouse in the menu: pointing selects, a click changes (right click: back), the wheel moves.
    fn menu_mouse(&self, h: &Hook, m: &mut Menu, events: &mut Vec<menu::Event>, actions: &mut u32) -> Option<[f32; 2]> {
        let mut g = self.mouse.grab();
        let Some(now) = h.mouse() else {
            *g = MenuMouse::default();
            return None;
        };
        // The first look only says where things are: a button held then was not pressed on the menu.
        let was = g.last.replace(now).unwrap_or(now);
        let a = ui::aspect();
        let at = [now.x * a, now.y];
        let hit = if now.inside != 0 { screens::menu_hit(a, m, at[0], at[1]) } else { screens::Hit::Nothing };
        let pressed = now.buttons & !was.buttons;
        if now.buttons & 1 == 0 {
            g.dragging = false;
        }
        let notches = now.wheel / 120 - was.wheel / 120;
        for _ in 0..notches.abs().min(5) {
            if notches > 0 { m.up() } else { m.down() }
        }
        let moved = (now.x - was.x).abs() + (now.y - was.y).abs() > 0.0;
        match hit {
            screens::Hit::Row { n, back, slide } => {
                if (moved || pressed != 0) && !g.dragging {
                    m.hover(n);
                }
                if pressed & 1 != 0 && slide.is_some() {
                    g.dragging = true;
                }
                match slide {
                    Some(v) if g.dragging && m.sel == n => events.push(m.slide(v)),
                    None if pressed & 1 != 0 => events.push(if back { m.left() } else { m.enter() }),
                    _ if pressed & 2 != 0 => events.push(m.left()),
                    _ => {}
                }
            }
            screens::Hit::Tab(t) if pressed & 1 != 0 => m.go_tab(t),
            screens::Hit::Close if pressed & 1 != 0 => *actions |= ACT_CANCEL,
            screens::Hit::Fly if pressed & 1 != 0 => events.push(menu::Event::Open(menu::Id::Fly)),
            screens::Hit::Start if pressed & 1 != 0 => events.push(menu::Event::Open(m.start().0)),
            _ => {}
        }
        (now.inside != 0).then_some(at)
    }

    /// One frame of the menu: keys in, changes applied, drawing out. Returns the actions that are
    /// left for the rest of the frame (the menu eats the keys it uses).
    fn menu_tick(&self, h: &Hook, mut actions: u32) -> u32 {
        let mut open_radio = false;
        let mut opened: Vec<menu::Id> = Vec::new();
        let mut changes: Vec<(menu::Id, i32)> = Vec::new();
        {
            let mut g = self.menu.grab();
            let Some(m) = g.as_mut() else { return actions };
            h.block(hook::BLOCK_KEYBOARD | hook::BLOCK_PAD_NAV | hook::BLOCK_MOUSE);
            if actions & ACT_UP != 0 {
                m.up();
            }
            if actions & ACT_DOWN != 0 {
                m.down();
            }
            let mut events = Vec::new();
            if actions & ACT_LEFT != 0 {
                events.push(m.left());
            }
            if actions & ACT_RIGHT != 0 {
                events.push(m.right());
            }
            if actions & ACT_CONFIRM != 0 {
                events.push(m.enter());
            }
            if actions & ACT_START != 0 {
                events.push(menu::Event::Open(m.start().0));
            }
            let pointer = self.menu_mouse(h, m, &mut events, &mut actions);
            for e in events {
                match e {
                    menu::Event::Changed(id) => changes.push((id, m.value(id))),
                    menu::Event::Open(menu::Id::Radio) => open_radio = true,
                    menu::Event::Open(id) => opened.push(id),
                    _ => {}
                }
            }
            if actions & ACT_TAB_PREV != 0 {
                m.tab_by(-1);
            }
            if actions & ACT_TAB_NEXT != 0 {
                m.tab_by(1);
            }
            let live = self.menu_radio_live();
            let flying = self.flying();
            m.set(menu::Id::Fly, flying as i32);
            m.set(menu::Id::Race, self.racing() as i32);
            m.set(menu::Id::Update, crate::update::state());
            let texture = if m.shows_drone() { self.draw_preview(h, m.shown_drone(), live.as_ref()) } else { None };
            screens::draw_menu(&Ui::new(h), m, flying, live.as_ref(), &screens::DroneView { texture, logo: self.logo(h), analog: (m.current().id == menu::Id::Analog).then(|| self.analog(h)), best: (m.tab == menu::TAB_RACE).then(|| self.best_of(m.value(menu::Id::Arena))).flatten() });
            if let Some([x, y]) = pointer.filter(|_| !ui::system_cursor()) {
                Ui::new(h).pointer(x, y);
            }
        }
        for (id, v) in changes {
            if let Some(v) = self.apply_menu(h, id, v) {
                if let Some(m) = self.menu.grab().as_mut() {
                    m.set(id, v);
                }
            }
        }
        for id in opened {
            match id {
                menu::Id::Fly => {
                    self.close_menu(h);
                    actions |= ACT_FLY;
                }
                menu::Id::Drone(n) => {
                    if self.choose_drone(h, n as i32) {
                        if let Some(m) = self.menu.grab().as_mut() {
                            m.pick_drone(n as i32);
                        }
                    }
                }
                menu::Id::Race => {
                    self.close_menu(h);
                    if self.racing() {
                        actions |= ACT_STOP;
                    } else {
                        self.close_overlays();
                        self.hold_still(h);
                        self.start_race(h);
                    }
                }
                menu::Id::Strike => {
                    self.close_menu(h);
                    if !self.flying() {
                        actions |= ACT_FLY | ACT_KAMI;
                    } else if settings::STRIKE.load(Ordering::Relaxed) && !self.racing() {
                        actions |= ACT_STOP;
                    } else {
                        self.stop_mode(h);
                        self.reset_fuse();
                        self.next_target();
                        settings::STRIKE.store(true, Ordering::Relaxed);
                        log!("kamikaze: started in the air");
                        h.notify("FPVI: kamikaze. The charge goes live 10 m from the start. K: stop");
                    }
                }
                menu::Id::NextTarget => self.next_target(),
                menu::Id::Update => crate::update::pressed(),
                menu::Id::SaveHere => self.set_start_here(h),
                menu::Id::Waypoint => {
                    self.start_at_waypoint(h);
                    // the menu closes so the pilot sees the map load
                    actions |= ACT_CANCEL;
                }
                menu::Id::ClearStart => {
                    self.spawn.grab().clear();
                    if let Some(m) = self.menu.grab().as_mut() {
                        m.set(menu::Id::Start, 0);
                    }
                    h.notify("FPVI: saved start forgotten, the drone starts in front of you");
                }
                _ => {}
            }
        }
        let close = actions & ACT_CANCEL != 0;
        actions &= !(ACT_START | ACT_TAB_PREV | ACT_TAB_NEXT | ACT_CONFIRM | ACT_CANCEL | ACT_UP | ACT_DOWN | ACT_LEFT | ACT_RIGHT | ACT_CAMERA | ACT_RESET | ACT_CHECK | ACT_BOOM | ACT_MOVE | ACT_PROPS | ACT_TURTLE);
        if open_radio && !self.flying() {
            actions |= ACT_CALIB;
        }
        if close || (open_radio && !self.flying()) {
            self.close_menu(h);
        }
        actions
    }

    fn close_menu(&self, h: &Hook) {
        if self.menu.grab().take().is_some() {
            MENU.store(false, Ordering::Release);
            self.save_settings(h);
        }
    }

    fn analog(&self, h: &Hook) -> crate::analog::Art {
        use crate::analog::{self, GRAINS};
        *self.analog.grab().get_or_insert_with(|| {
            std::array::from_fn(|i| match i {
                GRAINS => h.texture(None, &analog::lines(), 4, analog::LINES_H),
                _ => h.texture(None, &analog::grain(i as u32), analog::W, analog::H),
            })
        })
    }

    fn logo(&self, h: &Hook) -> Option<i32> {
        *self.logo.grab().get_or_insert_with(|| {
            let px: Vec<u32> = screens::LOGO.chunks_exact(4).map(|p| u32::from_le_bytes([p[0], p[1], p[2], p[3]])).collect();
            h.texture(None, &px, screens::LOGO_W, screens::LOGO_H)
        })
    }

    /// The menu's drone, moved by the live sticks. None when this ViceHook cannot show pictures.
    fn draw_preview(&self, h: &Hook, drone: i32, radio: Option<&screens::RadioLive>) -> Option<i32> {
        let mut g = self.preview.grab();
        let p = g.get_or_insert_with(|| MenuPreview { draw: Preview::default(), textures: [None; 3], next: 0, last: Instant::now() });
        let dt = p.last.elapsed().as_secs_f32();
        p.last = Instant::now();
        p.draw.motion.update(dt, radio.map(|r| [r.ch[0], r.ch[1], r.ch[2], r.ch[3]]));
        p.draw.render(drones::get(drone));
        let n = p.next;
        p.next = (n + 1) % p.textures.len();
        p.textures[n] = h.texture(p.textures[n], &p.draw.pixels, preview::W, preview::H);
        p.textures[n]
    }

    /// Picks a drone type, and swaps the one in the air if there is one. False when libfpv refuses.
    fn choose_drone(&self, h: &Hook, n: i32) -> bool {
        let kind = drones::get(n);
        if let (Some(f), Some(api)) = (FLIGHT.grab().as_mut(), self.api()) {
            let name = CString::new(kind.file).unwrap_or_default();
            let r = unsafe { (api.fpv_drone_set_preset)(f.drone, name.as_ptr()) };
            if r != fpv::OK {
                log!("drone type {}: {} ({})", kind.file, api.result_string(r), api.last_error());
                h.notify("FPVI: that drone could not be loaded, see fpvi.log");
                return false;
            }
            setup_modes(api); // a preset can bring its own Betaflight settings
            // libfpv disarms on a swap. In the air that is a crash, so the new drone waits at the start.
            input::disarm(f.frame.armed());
            f.fresh = Some((Instant::now(), Point { pos: f.spawn_pos, heading: 0.0 }));
            settings::set_drone(n);
            self.respawn(h, f);
            self.still.grab().run_until = Some(Instant::now() + std::time::Duration::from_millis(600));
            h.notify("FPVI: new drone at the start point. Arm it again to fly");
        }
        settings::set_drone(n);
        log!("drone type: {}", kind.name);
        true
    }

    /// Applies one changed value. Returns a value to put back when the change was refused.
    fn apply_menu(&self, h: &Hook, id: menu::Id, v: i32) -> Option<i32> {
        use std::sync::atomic::Ordering::Relaxed;
        match id {
            menu::Id::Mode => settings::set_mode(v),
            menu::Id::Air => settings::set_air(v),
            menu::Id::Camera => {
                VIEW.store(v, Relaxed);
                if let Some(f) = FLIGHT.grab().as_mut() {
                    f.view = view_of(v);
                }
            }
            menu::Id::Angle => settings::set_angle(v),
            menu::Id::Gates => settings::GATES.store(v, Relaxed),
            menu::Id::Analog => settings::ANALOG.store(v, Relaxed),
            menu::Id::Volume => {
                settings::set_volume(v as f32 / 10.0);
                if let Some(api) = self.api() {
                    audio::set_volume(api, settings::volume());
                }
            }
            menu::Id::Sound => {
                settings::AUDIO.store(v != 0, Relaxed);
                if self.flying() {
                    match (v != 0, self.api()) {
                        (true, Some(api)) => audio::start(api, settings::volume()),
                        _ => audio::stop(),
                    }
                }
            }
            menu::Id::Hud => settings::HUD.store(v != 0, Relaxed),
            menu::Id::Sticks => settings::STICKS.store(v != 0, Relaxed),
            menu::Id::StickArm => settings::STICK_ARM.store(v != 0, Relaxed),
            menu::Id::Start => {
                let mut sp = self.spawn.grab();
                if v == 1 && sp.saved.is_none() {
                    h.notify("FPVI: no saved start yet. Use \"Save start here\" or the map waypoint");
                    return Some(0);
                }
                sp.use_saved = v == 1;
            }
            menu::Id::Arena => settings::ARENA.store(v, Relaxed),
            menu::Id::Laps => settings::LAPS.store(v, Relaxed),
            menu::Id::Blast => settings::BLAST.store(v, Relaxed),
            menu::Id::Targets => settings::TARGETS.store(v != 0, Relaxed),
            menu::Id::Perf => settings::PERF.store(v != 0, Relaxed),
            menu::Id::GameHud => settings::HIDE_GAME_HUD.store(v != 0, Relaxed),
            menu::Id::Updates => settings::UPDATE.store(v, Relaxed),
            menu::Id::Update | menu::Id::Race | menu::Id::Strike | menu::Id::NextTarget | menu::Id::Fly | menu::Id::Drone(_) | menu::Id::SaveHere | menu::Id::Waypoint | menu::Id::ClearStart | menu::Id::Radio => {}
        }
        None
    }

    /// Writes the menu's settings into fpvi.ini when it closes, so they survive a restart.
    fn save_settings(&self, h: &Hook) {
        use std::sync::atomic::Ordering::Relaxed;
        let onoff = |b: bool| if b { "1" } else { "0" }.to_string();
        let mode = ["radio", "acro", "angle", "horizon"][settings::mode().clamp(0, 3) as usize];
        let air = ["radio", "off", "on"][settings::air().clamp(0, 2) as usize];
        let edits = vec![
            ("flight.mode".to_string(), mode.to_string()),
            ("flight.airmode".to_string(), air.to_string()),
            ("view.hud".to_string(), onoff(settings::HUD.load(Relaxed))),
            ("view.hide_game_hud".to_string(), onoff(settings::HIDE_GAME_HUD.load(Relaxed))),
            ("drone.type".to_string(), drones::get(settings::drone()).file.to_string()),
            ("race.arena".to_string(), crate::race::arena(settings::ARENA.load(Relaxed)).id.to_string()),
            ("race.laps".to_string(), crate::race::LAP_NAMES[settings::LAPS.load(Relaxed).clamp(0, 4) as usize].to_string()),
            ("strike.blast".to_string(), crate::strike::BLASTS[settings::BLAST.load(Relaxed).clamp(0, 2) as usize].to_lowercase()),
            ("strike.targets".to_string(), onoff(settings::TARGETS.load(Relaxed))),
            ("view.analog".to_string(), crate::analog::LEVELS[settings::ANALOG.load(Relaxed).clamp(0, 2) as usize].to_lowercase()),
            ("view.angle".to_string(), settings::angle_text()),
            ("race.gates".to_string(), crate::race::GATES[settings::GATES.load(Relaxed).clamp(0, crate::race::GATES.len() as i32 - 1) as usize].to_lowercase()),
            ("update.mode".to_string(), crate::update::MODES[settings::UPDATE.load(Relaxed).clamp(0, 2) as usize].to_string()),
            ("view.sticks".to_string(), onoff(settings::STICKS.load(Relaxed))),
            ("audio.enabled".to_string(), onoff(settings::AUDIO.load(Relaxed))),
            ("audio.volume".to_string(), format!("{:.1}", settings::volume())),
            ("radio.stick_arm".to_string(), onoff(settings::STICK_ARM.load(Relaxed))),
            ("view.perf".to_string(), onoff(settings::PERF.load(Relaxed))),
        ];
        let mut edits = edits;
        edits.extend(self.spawn.grab().edits());
        let path = self.mod_dir.join("fpvi.ini");
        let old = std::fs::read_to_string(&path).unwrap_or_else(|_| crate::config::DEFAULT_INI.to_string());
        let new = crate::config::update_ini(&old, &edits);
        if new != old {
            if let Err(e) = std::fs::write(&path, new) {
                log!("cannot save settings to {}: {e}", path.display());
                h.notify("FPVI: could not save fpvi.ini, see fpvi.log");
            }
        }
    }

    pub fn tick(&self, h: &Hook) {
        let mut actions = input::take_actions();
        if actions != 0 {
            log!("keys: actions {actions:#06x}, flying {}, menu {}, wizard {}", self.flying(), MENU.load(Ordering::Relaxed), WIZARD.load(Ordering::Relaxed));
        }
        // Not over the loading screen, where nobody would see it.
        if crate::update::has_news() && nat::player_ped(h).valid() {
            if let Some(s) = crate::update::news() {
                h.notify(&s);
            }
        }
        if actions & ACT_MENU != 0 && !WIZARD.load(Ordering::Relaxed) {
            self.toggle_menu(h);
        }
        actions = self.menu_tick(h, actions);
        self.hold_still(h);
        if actions & ACT_SETSTART != 0 {
            self.set_start_here(h);
        }
        if self.pending_tick(h, actions) {
            return;
        }
        if actions & ACT_FLY != 0 {
            // Two presses in quick succession would launch and land in one go.
            let again = self.switched.grab().replace(Instant::now()).is_some_and(|t| t.elapsed().as_secs_f32() < SWITCH_GAP);
            if again {
                return;
            }
            if self.flying() {
                self.stop(h);
            } else {
                // Nothing may stay open over the flight: a wizard or menu left behind would keep
                // the frame (and the flight keys) to itself.
                self.close_overlays();
                self.hold_still(h);
                settings::STRIKE.store(actions & ACT_KAMI != 0, Ordering::Relaxed);
                self.next_target();
                self.launch(h);
            }
            return;
        }
        if self.wizard_tick(h, actions) {
            return;
        }
        if actions & ACT_STOP != 0 && self.flying() {
            h.notify(if self.stop_mode(h) { "FPVI: stopped. You fly freely now. L: back to the game" } else { "FPVI: no race or kamikaze run to stop. L: back to the game" });
        }
        let Some(api) = self.api() else { return };
        let mut guard = FLIGHT.grab();
        let Some(f) = guard.as_mut() else { return };

        // The game must not read the flight keys (or the pad's d-pad, A and B) as walking or the phone.
        h.block(hook::BLOCK_KEYBOARD | hook::BLOCK_PAD_NAV);

        if nat::is_dead(h, f.ped) {
            log!("player died, landing");
            drop(guard);
            self.stop(h);
            return;
        }
        if actions & ACT_CAMERA != 0 {
            f.view = match f.view {
                View::Fpv => View::Chase,
                View::Chase => View::Los,
                View::Los => View::Fpv,
            };
            VIEW.store(view_num(f.view), Ordering::Relaxed);
        }
        if actions & ACT_HUD != 0 {
            let on = !settings::HUD.fetch_xor(true, Ordering::Relaxed);
            if let Some(m) = self.menu.grab().as_mut() {
                m.set(menu::Id::Hud, on as i32);
            }
            if !on {
                h.notify("FPVI: HUD hidden. H shows it again");
            }
            self.save_settings(h);
        }
        if actions & (ACT_ANGLE_UP | ACT_ANGLE_DOWN) != 0 {
            let d = (actions & ACT_ANGLE_UP != 0) as i32 - (actions & ACT_ANGLE_DOWN != 0) as i32;
            settings::set_angle(settings::angle() + d);
            *self.angled.grab() = Some(Instant::now() + std::time::Duration::from_millis(1500));
        }
        gamehud::hide(h, settings::HIDE_GAME_HUD.load(Ordering::Relaxed));
        if actions & ACT_PROPS != 0 {
            unsafe { (api.fpv_drone_replace_props)(f.drone) };
        }
        if actions & ACT_TURTLE != 0 && f.boom.is_none() && f.going.is_none() {
            if !turtle::ACTIVE.load(Ordering::Relaxed) && axes(f.frame.rotation).1[2] > 0.5 {
                h.notify("FPVI: the drone is not on its back");
            } else {
                // Broken propellers cannot flip anything.
                if f.frame.flags & fpv::DRONE_CRASHED != 0 {
                    unsafe { (api.fpv_drone_replace_props)(f.drone) };
                }
                turtle::WANTED.store(true, Ordering::Relaxed);
            }
        }
        match turtle::RESULT.swap(0, Ordering::Relaxed) {
            1 => {
                log!("turtle: upright again");
                h.notify("FPVI: upright again. Throttle down once, then fly on");
            }
            2 => {
                log!("turtle: gave up");
                h.notify("FPVI: it does not come over here. R puts the drone back");
            }
            _ => {}
        }
        if self.boom_tick(h, f, actions & (ACT_RESET | ACT_CHECK) != 0) {
            return;
        }
        if actions & ACT_RESET != 0 {
            self.respawn(h, f);
        } else if actions & ACT_CHECK != 0 {
            match self.checkpoint() {
                Some(p) => self.put_drone(h, f, p),
                None => self.respawn(h, f),
            }
        }
        if self.going_tick(h, f) {
            return;
        }
        if actions & ACT_MOVE != 0 {
            let (pos, fwd, ped) = (f.frame.position, f.frame.camera.forward, f.ped);
            drop(guard);
            self.move_player(h, pos, fwd, ped);
            return;
        }

        let now = Instant::now();
        let raw_dt = (now - f.last).as_secs_f32();
        let dt = raw_dt.min(0.1);
        f.last = now;
        if raw_dt > 0.0 {
            f.fps = if f.fps == 0.0 { 1.0 / raw_dt } else { f.fps * 0.95 + 0.05 / raw_dt };
        }
        f.probes = PROBE_N.swap(0, Ordering::Relaxed);
        f.probe_ms = PROBE_NS.swap(0, Ordering::Relaxed) as f32 / 1.0e6;

        f.stalled += dt;
        if f.stalled > STALL {
            log!("the drone gave no picture for {STALL} s, landing");
            drop(guard);
            self.stop(h);
            h.notify("FPVI: the drone stopped responding, back to the game. See fpvi.log");
            return;
        }
        let r = unsafe { (api.fpv_drone_tick)(f.drone, dt, &mut *f.frame) };
        if r != fpv::OK {
            static REPORTED: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
            if REPORTED.fetch_add(1, Ordering::Relaxed) < 5 {
                log!("fpv_drone_tick: {}", api.result_string(r));
            }
            return;
        }
        // Until libfpv's simulation thread has stepped a new drone the frame is a stale snapshot:
        // wait 50 ms past its first reading before showing anything.
        let first = *f.first_sim.get_or_insert(f.frame.sim_time);
        if f.frame.sim_time < first + 0.05 {
            return;
        }

        f.stalled = 0.0;
        if let Some((since, to)) = f.fresh {
            if f.frame.armed() && since.elapsed().as_secs_f32() < 1.0 {
                unsafe { (api.fpv_drone_reset)(f.drone, &to.pos, &spawn::rotation(to.heading)) };
            } else {
                f.fresh = None;
                self.renew(api, f, to);
                return;
            }
        }

        // Stream the map, collision and traffic around the drone, not the pilot.
        nat::set_focus(h, f.frame.position, f.frame.velocity);

        let mut cam = match f.view {
            View::Fpv => tilt(f.frame.camera, (settings::angle() - drones::get(settings::drone()).uptilt()) as f32),
            View::Chase => f.frame.chase_camera,
            View::Los => f.frame.los_camera,
        };
        cam.fov_y_degrees = cam.fov_y_degrees.min(MAX_FOV);
        self.apply_camera(h, f.cam, &cam);
        let (nose, up, right) = axes(f.frame.rotation);
        f.body.update(h, f.view != View::Fpv, f.frame.position, basis_to_euler(nose, up, right));
        if !f.cam_shown {
            nat::camera_active(h, f.cam, true);
            nat::render_script_cams(h, true);
            f.cam_shown = true;
        }
        let paused = self.still.grab().paused;
        turtle::UP.store(up[2].to_bits(), Ordering::Relaxed);
        f.on_back = if up[2] < 0.35 && f.frame.speed_kmh < 4.0 { f.on_back + dt } else { 0.0 };
        let flipping = turtle::ACTIVE.load(Ordering::Relaxed);
        if !paused && (flipping || f.on_back > 0.8) {
            screens::draw_turtle(&Ui::new(h), flipping);
        }
        if !paused {
            // Under the HUD, so the numbers stay readable.
            let level = settings::ANALOG.load(Ordering::Relaxed);
            if level > 0 && f.view == View::Fpv {
                let ui = Ui::new(h);
                let all = crate::ui::Area { x: 0.0, y: 0.0, w: ui.a, h: 1.0 };
                crate::analog::draw(&ui, all, &self.analog(h), crate::analog::now(), level);
            }
            self.race_tick(h, &f.frame, &cam);
            if self.strike_tick(h, f, &cam, actions & ACT_BOOM != 0) {
                return;
            }
        }
        if !paused && f.view != View::Fpv && (f.body.failed || settings::HUD.load(Ordering::Relaxed)) {
            // Small from afar: say where it is. Always when there is no model to look at.
            let d = spawn::distance(f.frame.position, cam.position);
            if d > 12.0 || f.body.failed {
                screens::draw_spotter(&Ui::new(h), &cam, f.frame.position, d);
            }
        }
        if self.angled.grab().is_some() {
            screens::draw_angle(&Ui::new(h), settings::angle());
        }
        self.save_angle(h, false);
        if settings::HUD.load(Ordering::Relaxed) {
            screens::draw_hud(
                &Ui::new(h),
                &f.frame,
                f.view,
                first,
                self.cfg.hud_scale,
                settings::STICKS.load(Ordering::Relaxed),
                settings::STICK_ARM.load(Ordering::Relaxed),
                settings::PERF.load(Ordering::Relaxed).then_some(screens::Perf { fps: f.fps, probes: f.probes, probe_ms: f.probe_ms }),
            );
        }
    }
}

/// The camera pointed `degrees` further up, about its own right side.
fn tilt(mut c: Camera, degrees: f32) -> Camera {
    let (s, k) = degrees.to_radians().sin_cos();
    let (f, u) = (c.forward, c.up);
    c.forward = [0, 1, 2].map(|i| f[i] * k + u[i] * s);
    c.up = [0, 1, 2].map(|i| u[i] * k - f[i] * s);
    c
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: [f32; 3], b: [f32; 3]) -> bool {
        a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-4)
    }

    #[test]
    fn tilting_the_camera_turns_it_about_its_right_side() {
        let c = Camera { forward: [0.0, 1.0, 0.0], up: [0.0, 0.0, 1.0], right: [1.0, 0.0, 0.0], ..Default::default() };
        let t = tilt(c, 90.0);
        assert!(close(t.forward, [0.0, 0.0, 1.0]) && close(t.up, [0.0, -1.0, 0.0]) && close(t.right, c.right));
        assert!(close(tilt(tilt(c, 33.0), -33.0).forward, c.forward));
    }

    #[test]
    fn level_camera_looking_north() {
        // An attitude as libfpv gives it: 90 degrees to the left, then no turn at all.
        let h = std::f32::consts::FRAC_1_SQRT_2;
        let (f, u, r) = axes([0.0, 0.0, h, h]);
        let near = |a: [f32; 3], b: [f32; 3]| (0..3).all(|i| (a[i] - b[i]).abs() < 1e-5);
        assert!(near(f, [-1.0, 0.0, 0.0]) && near(u, [0.0, 0.0, 1.0]) && near(r, [0.0, 1.0, 0.0]));
        assert_eq!(axes([0.0, 0.0, 0.0, 1.0]), ([0.0, 1.0, 0.0], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]));
        let e = basis_to_euler([0.0, 1.0, 0.0], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]);
        assert!(close(e, [0.0, 0.0, 0.0]));
    }

    #[test]
    fn heading_turns_left_towards_west() {
        // looking west (-X): heading is +90 degrees (counter-clockwise from north)
        let e = basis_to_euler([-1.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, 1.0, 0.0]);
        assert!(close(e, [0.0, 0.0, std::f32::consts::FRAC_PI_2]));
    }

    #[test]
    fn pitch_up_is_positive() {
        let s = std::f32::consts::FRAC_1_SQRT_2;
        let e = basis_to_euler([0.0, s, s], [0.0, -s, s], [1.0, 0.0, 0.0]);
        assert!((e[0] - std::f32::consts::FRAC_PI_4).abs() < 1e-4);
    }

    #[test]
    fn straight_up_does_not_blow_up() {
        let e = basis_to_euler([0.0, 0.0, 1.0], [0.0, -1.0, 0.0], [1.0, 0.0, 0.0]);
        assert!(e.iter().all(|v| v.is_finite()));
    }
}
