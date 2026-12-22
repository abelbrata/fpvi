//! Bindings to libfpv.dll (Betaflight in the loop), loaded at run time so a missing or broken
//! DLL never stops the host game from starting.
//!
//! The structs mirror `include/libfpv.h` (bwcon/libfpv, ABI 1, non-kamikaze build:
//! 10 radio channels). `tools/abi_check.c` prints the C sizes; the `layout` test pins them.

use std::ffi::{CStr, CString, c_char, c_int, c_void};
use windows_sys::Win32::Foundation::HMODULE;
use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};

pub const OK: i32 = 0;
pub const ABI_VERSION: u32 = 1;
pub const MAX_IMPACTS: usize = 16;
pub const OSD_ROWS: usize = 16;
pub const OSD_COLS: usize = 30;
pub const OSD_MAX_ROWS: usize = 20;
pub const OSD_MAX_COLS: usize = 53;
pub const CHANNEL_COUNT: usize = 10;

// fpv_axis
pub const AXIS_POS_X: i32 = 0;
pub const AXIS_POS_Y: i32 = 2;
pub const AXIS_POS_Z: i32 = 4;

// fpv_drone_flags
pub const DRONE_ARMED: u32 = 1 << 0;
pub const DRONE_FAILSAFE: u32 = 1 << 1;
pub const DRONE_CRASHED: u32 = 1 << 2;
pub const DRONE_MODE_ANGLE: u32 = 1 << 6;
pub const DRONE_MODE_HORIZON: u32 = 1 << 7;
pub const DRONE_TURTLE: u32 = 1 << 8;
pub const DRONE_OSD_DISABLED: u32 = 1 << 9;

// fpv_init_flags
pub const INIT_NO_DEVICE_INPUT: u32 = 1 << 0;
pub const INIT_NO_CONFIGURATOR: u32 = 1 << 1;
pub const INIT_NO_LENS_DISTORTION: u32 = 1 << 3;

// fpv_osd_style
pub const OSD_STYLE_ANALOG: i32 = 0;

// fpv_key (the ones we forward)
pub mod key {
    pub const ENTER: i32 = 13;
    pub const LEFT: i32 = 256;
    pub const RIGHT: i32 = 257;
    pub const UP: i32 = 258;
    pub const DOWN: i32 = 259;
    pub const NONE: i32 = 0;
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct CoordSystem {
    pub right: i32,
    pub up: i32,
    pub forward: i32,
    pub units_per_meter: f32,
}

pub type LogFn = Option<unsafe extern "C" fn(user: *mut c_void, level: i32, msg: *const c_char)>;

#[repr(C)]
pub struct GlobalConfig {
    pub struct_size: u32,
    pub data_dir: *const c_char,
    pub coords: CoordSystem,
    pub log: LogFn,
    pub log_user: *mut c_void,
    pub log_level: i32,
    pub configurator_port: c_int,
    pub timing: i32,
    pub sim_rate_hz: f32,
    pub auto_pause_seconds: f32,
    pub flags: u32,
}

#[repr(C)]
pub struct DroneDesc {
    pub struct_size: u32,
    pub preset: *const c_char,
    pub position: [f32; 3],
    pub rotation: [f32; 4],
    pub pilot_position: [f32; 3],
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Camera {
    pub position: [f32; 3],
    pub rotation: [f32; 4],
    pub forward: [f32; 3],
    pub up: [f32; 3],
    pub right: [f32; 3],
    pub fov_y_degrees: f32,
    pub aspect_hint: f32,
    pub near_plane: f32,
    pub distortion_k1: f32,
    pub distortion_k2: f32,
    pub distortion_zoom: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct MotorState {
    pub rpm: f32,
    pub thrust_newton: f32,
    pub current_amp: f32,
    pub temperature_c: f32,
    pub command: f32,
    pub prop_damage: f32,
    pub position: [f32; 3],
    pub spin_direction: f32,
    pub flags: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct BatteryState {
    pub voltage: f32,
    pub cell_voltage: f32,
    pub current_amp: f32,
    pub mah_drawn: f32,
    pub capacity_mah: f32,
    pub cell_count: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct VideoState {
    pub noise: f32,
    pub breakup: f32,
    pub signal_strength: f32,
    pub is_digital: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Impact {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub speed: f32,
    pub impulse: f32,
    pub material: u8,
    pub object_id: u32,
    pub motor_index: i32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Frame {
    pub struct_size: u32,
    pub sim_time: f64,
    pub flags: u32,
    pub arming_disable_flags: u32,
    pub arming_disable_text: [u8; 96],
    pub position: [f32; 3],
    pub rotation: [f32; 4],
    pub velocity: [f32; 3],
    pub angular_velocity: [f32; 3],
    pub speed_kmh: f32,
    pub altitude: f32,
    pub camera: Camera,
    pub chase_camera: Camera,
    pub los_camera: Camera,
    pub motors: [MotorState; 4],
    pub battery: BatteryState,
    pub video: VideoState,
    pub impact_count: u32,
    pub impacts: [Impact; MAX_IMPACTS],
    pub osd: [u8; OSD_ROWS * OSD_COLS],
    pub osd_revision: u32,
    pub channels: [f32; CHANNEL_COUNT],
    pub osd_rows: u32,
    pub osd_cols: u32,
    pub osd_hd: [u8; OSD_MAX_ROWS * OSD_MAX_COLS],
}

impl Frame {
    pub fn zeroed() -> Self {
        let mut f: Frame = unsafe { std::mem::zeroed() };
        f.struct_size = std::mem::size_of::<Frame>() as u32;
        f
    }
    pub fn armed(&self) -> bool {
        self.flags & DRONE_ARMED != 0
    }
    pub fn arming_text(&self) -> String {
        let end = self.arming_disable_text.iter().position(|&c| c == 0).unwrap_or(self.arming_disable_text.len());
        String::from_utf8_lossy(&self.arming_disable_text[..end]).into_owned()
    }
}

#[repr(C)]
pub struct InputStatus {
    pub struct_size: u32,
    pub source: i32,
    pub device_name: [u8; 128],
    pub needs_setup: c_int,
    pub device_count: c_int,
}

impl InputStatus {
    pub fn zeroed() -> Self {
        let mut s: InputStatus = unsafe { std::mem::zeroed() };
        s.struct_size = std::mem::size_of::<InputStatus>() as u32;
        s
    }
    pub fn device(&self) -> String {
        let end = self.device_name.iter().position(|&c| c == 0).unwrap_or(self.device_name.len());
        String::from_utf8_lossy(&self.device_name[..end]).into_owned()
    }
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct RaycastHit {
    pub distance: f32,
    pub normal: [f32; 3],
    pub material: u8,
    pub object_id: u32,
}

pub type RaycastFn =
    Option<unsafe extern "C" fn(user: *mut c_void, origin: *const [f32; 3], dir: *const [f32; 3], max: f32, hit: *mut RaycastHit) -> c_int>;

#[repr(C)]
pub struct Drone {
    _private: [u8; 0],
}

macro_rules! api {
    ($($name:ident : fn($($arg:ty),*) $(-> $ret:ty)?;)*) => {
        #[allow(non_snake_case)]
        pub struct Api {
            _lib: HMODULE,
            $(pub $name: unsafe extern "C" fn($($arg),*) $(-> $ret)?,)*
        }
        impl Api {
            fn bind(lib: HMODULE) -> Result<Api, String> {
                unsafe {
                    Ok(Api {
                        _lib: lib,
                        $($name: {
                            let c = concat!(stringify!($name), "\0");
                            let p = GetProcAddress(lib, c.as_ptr());
                            match p {
                                Some(p) => std::mem::transmute::<_, unsafe extern "C" fn($($arg),*) $(-> $ret)?>(p),
                                None => return Err(format!("libfpv.dll has no {}", stringify!($name))),
                            }
                        },)*
                    })
                }
            }
        }
    };
}

api! {
    fpv_abi_version: fn() -> u32;
    fpv_version_string: fn() -> *const c_char;
    fpv_result_string: fn(i32) -> *const c_char;
    fpv_last_error: fn() -> *const c_char;
    fpv_free: fn(*mut c_void);
    fpv_coords_preset: fn(i32, f32) -> CoordSystem;
    fpv_global_config_defaults: fn(*mut GlobalConfig);
    fpv_shared_data_dir: fn(*mut c_char, u32) -> i32;
    fpv_global_init: fn(*const GlobalConfig) -> i32;
    fpv_global_terminate: fn();
    fpv_world_set_raycast_callback: fn(RaycastFn, *mut c_void);
    fpv_drone_desc_defaults: fn(*mut DroneDesc);
    fpv_drone_create: fn(*const DroneDesc, *mut *mut Drone) -> i32;
    fpv_drone_delete: fn(*mut Drone) -> i32;
    fpv_drone_reset: fn(*mut Drone, *const [f32; 3], *const [f32; 4]) -> i32;
    fpv_drone_set_preset: fn(*mut Drone, *const c_char) -> i32;
    fpv_drone_repair: fn(*mut Drone) -> i32;
    fpv_drone_replace_props: fn(*mut Drone) -> i32;
    fpv_drone_tick: fn(*mut Drone, f32, *mut Frame) -> i32;
    fpv_input_get_status: fn(*mut InputStatus) -> i32;
    fpv_input_key: fn(c_int, c_int);
    fpv_audio_configure: fn(u32, u32) -> i32;
    fpv_audio_read: fn(*mut f32, u32) -> u32;
    fpv_audio_set_volume: fn(f32);
    fpv_cli_exec: fn(*const c_char, *mut *mut c_char) -> i32;
    fpv_input_set_channels: fn(*const f32, u32);
    fpv_input_clear_channels: fn();
    fpv_camera_set_fov: fn(f32) -> i32;
    fpv_set_time_scale: fn(f32);
    fpv_set_paused: fn(c_int);
    fpv_overlay_set_toggle_key: fn(c_int);
    fpv_overlay_set_open: fn(c_int);
    fpv_overlay_is_open: fn() -> c_int;
    fpv_overlay_wants_input: fn() -> c_int;
    fpv_gps_set_home: fn(*const [f32; 3]) -> i32;
}

impl Api {
    /// Load `libfpv.dll` from `path` (a full path, so nothing else on the search path is picked up).
    pub fn load(path: &std::path::Path) -> Result<Api, String> {
        let wide: Vec<u16> = path.as_os_str().to_string_lossy().encode_utf16().chain(Some(0)).collect();
        let lib = unsafe { LoadLibraryW(wide.as_ptr()) };
        if lib.is_null() {
            return Err(format!("cannot load {}", path.display()));
        }
        let api = Api::bind(lib)?;
        let abi = unsafe { (api.fpv_abi_version)() };
        if abi != ABI_VERSION {
            return Err(format!("libfpv ABI {abi}, expected {ABI_VERSION}"));
        }
        Ok(api)
    }

    /// Runs Betaflight CLI lines; returns what Betaflight printed.
    pub fn cli(&self, commands: &str) -> Result<String, String> {
        let c = std::ffi::CString::new(commands).map_err(|e| e.to_string())?;
        let mut out: *mut c_char = std::ptr::null_mut();
        let r = unsafe { (self.fpv_cli_exec)(c.as_ptr(), &mut out) };
        let text = if out.is_null() {
            String::new()
        } else {
            let t = unsafe { CStr::from_ptr(out) }.to_string_lossy().into_owned();
            unsafe { (self.fpv_free)(out.cast()) };
            t
        };
        if r == OK { Ok(text) } else { Err(format!("{} ({})", self.result_string(r), text.trim())) }
    }

    pub fn version(&self) -> String {
        unsafe { CStr::from_ptr((self.fpv_version_string)()).to_string_lossy().into_owned() }
    }

    pub fn last_error(&self) -> String {
        unsafe { CStr::from_ptr((self.fpv_last_error)()).to_string_lossy().into_owned() }
    }

    pub fn result_string(&self, r: i32) -> String {
        unsafe { CStr::from_ptr((self.fpv_result_string)(r)).to_string_lossy().into_owned() }
    }

    /// Init with a Z-up world in metres (X right, Y forward), data kept in `data_dir`.
    pub fn init_zup(&self, data_dir: &str, flags: u32, log: LogFn) -> Result<(), String> {
        let dir = CString::new(data_dir).map_err(|e| e.to_string())?;
        let mut cfg: GlobalConfig = unsafe { std::mem::zeroed() };
        unsafe { (self.fpv_global_config_defaults)(&mut cfg) };
        cfg.data_dir = dir.as_ptr();
        cfg.coords = CoordSystem { right: AXIS_POS_X, up: AXIS_POS_Z, forward: AXIS_POS_Y, units_per_meter: 1.0 };
        cfg.flags |= flags;
        cfg.log = log;
        cfg.log_level = 1;
        let r = unsafe { (self.fpv_global_init)(&cfg) };
        if r == OK { Ok(()) } else { Err(format!("fpv_global_init: {} ({})", self.result_string(r), self.last_error())) }
    }
}

// SAFETY: libfpv documents every function as thread-safe.
unsafe impl Send for Api {}
unsafe impl Sync for Api {}

#[cfg(test)]
mod layout {
    use super::*;
    use std::mem::{offset_of, size_of};

    /// Numbers printed by tools/abi_check.c (x86_64, GCC).
    #[test]
    fn struct_layout_matches_c() {
        assert_eq!(size_of::<CoordSystem>(), 16);
        assert_eq!(size_of::<GlobalConfig>(), 72);
        assert_eq!(size_of::<DroneDesc>(), 56);
        assert_eq!(size_of::<Camera>(), 88);
        assert_eq!(size_of::<MotorState>(), 44);
        assert_eq!(size_of::<BatteryState>(), 24);
        assert_eq!(size_of::<VideoState>(), 16);
        assert_eq!(size_of::<Impact>(), 44);
        assert_eq!(size_of::<InputStatus>(), 144);
        assert_eq!(size_of::<RaycastHit>(), 24);
        assert_eq!(size_of::<Frame>(), 2960);
        assert_eq!(offset_of!(Frame, camera), 180);
        assert_eq!(offset_of!(Frame, motors), 444);
        assert_eq!(offset_of!(Frame, impacts), 664);
        assert_eq!(offset_of!(Frame, osd), 1368);
        assert_eq!(offset_of!(Frame, channels), 1852);
        assert_eq!(offset_of!(Frame, osd_hd), 1900);
    }
}
