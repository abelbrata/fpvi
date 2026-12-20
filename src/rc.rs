//! Radio / remote input. Radios (EdgeTX/OpenTX "USB Joystick" mode, RadioMaster, Jumper,
//! DJI FPV Remote, ...) show up in Windows as a plain game controller, read here with the
//! legacy joystick API (6 axes + 32 buttons). Radios sending more than 6 channels need the
//! raw-HID reader planned in the README.

use crate::drone::Sticks;
use windows_sys::Win32::Media::Multimedia::{JOYCAPSW, JOYERR_NOERROR, JOYINFOEX, joyGetDevCapsW, joyGetPosEx};

/// X, Y, Z, R, U, V, POV and buttons (JOY_RETURNALL in mmsystem.h).
const JOY_RETURNALL: u32 = 0xff;

pub const AXES: usize = 6;

#[derive(Clone, Debug)]
pub struct Device {
    pub id: u32,
    pub name: String,
    /// USB vendor and product id as Windows reports them (0 when unknown).
    pub vid: u16,
    pub pid: u16,
    pub axes: u32,
    pub buttons: u32,
    pub ranges: [(f32, f32); AXES],
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Snapshot {
    pub axes: [f32; AXES],
    pub buttons: u32,
}

fn read_raw(id: u32) -> Option<JOYINFOEX> {
    let mut info: JOYINFOEX = unsafe { std::mem::zeroed() };
    info.dwSize = std::mem::size_of::<JOYINFOEX>() as u32;
    info.dwFlags = JOY_RETURNALL;
    (unsafe { joyGetPosEx(id, &mut info) } == JOYERR_NOERROR).then_some(info)
}

pub fn read(id: u32) -> Option<Snapshot> {
    let i = read_raw(id)?;
    Some(Snapshot {
        axes: [i.dwXpos, i.dwYpos, i.dwZpos, i.dwRpos, i.dwUpos, i.dwVpos].map(|v| v as f32),
        buttons: i.dwButtons,
    })
}

pub fn enumerate() -> Vec<Device> {
    let mut out = Vec::new();
    for id in 0..16u32 {
        if read_raw(id).is_none() {
            continue;
        }
        let mut caps: JOYCAPSW = unsafe { std::mem::zeroed() };
        let ok = unsafe { joyGetDevCapsW(id as usize, &mut caps, std::mem::size_of::<JOYCAPSW>() as u32) };
        if ok != JOYERR_NOERROR {
            continue;
        }
        let pname = caps.szPname; // copy: JOYCAPSW is packed
        let end = pname.iter().position(|&c| c == 0).unwrap_or(pname.len());
        let r = |lo: u32, hi: u32| (lo as f32, hi as f32);
        out.push(Device {
            id,
            name: String::from_utf16_lossy(&pname[..end]),
            vid: { let v = caps.wMid; v },
            pid: { let p = caps.wPid; p },
            axes: caps.wNumAxes,
            buttons: caps.wNumButtons,
            ranges: [
                r(caps.wXmin, caps.wXmax),
                r(caps.wYmin, caps.wYmax),
                r(caps.wZmin, caps.wZmax),
                r(caps.wRmin, caps.wRmax),
                r(caps.wUmin, caps.wUmax),
                r(caps.wVmin, caps.wVmax),
            ],
        });
    }
    out
}

pub const VID_DJI: u16 = 0x2CA3;

impl Device {
    /// Windows names almost every pad "Microsoft PC-joystick driver", so show the USB id too.
    pub fn label(&self) -> String {
        let name = if self.vid == VID_DJI { "DJI controller" } else { self.name.as_str() };
        format!("{name}  [{:04X}:{:04X}, joystick {}]", self.vid, self.pid, self.id)
    }
}

/// Pick the device the user asked for, else a DJI controller if one is plugged in, else the first
/// one with at least 4 axes.
pub fn pick(devices: &[Device], wanted: Option<u32>) -> Option<&Device> {
    match wanted {
        Some(id) => devices.iter().find(|d| d.id == id),
        None => devices.iter().find(|d| d.axes >= 4 && d.vid == VID_DJI).or_else(|| devices.iter().find(|d| d.axes >= 4)),
    }
}

/// Per-axis calibration. `None` falls back to the range the device reports.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct AxisCfg {
    pub min: Option<f32>,
    pub max: Option<f32>,
    pub center: Option<f32>,
    pub invert: bool,
    pub deadband: f32,
}

impl AxisCfg {
    fn bounds(&self, range: (f32, f32)) -> (f32, f32) {
        let (lo, hi) = (self.min.unwrap_or(range.0), self.max.unwrap_or(range.1));
        if hi > lo { (lo, hi) } else { (lo, lo + 1.0) }
    }

    /// 0..1 across the full travel (throttle, switches).
    pub fn unit(&self, raw: f32, range: (f32, f32)) -> f32 {
        let (lo, hi) = self.bounds(range);
        let u = ((raw - lo) / (hi - lo)).clamp(0.0, 1.0);
        if self.invert { 1.0 - u } else { u }
    }

    /// -1..1 around the center (roll, pitch, yaw).
    pub fn bipolar(&self, raw: f32, range: (f32, f32)) -> f32 {
        let (lo, hi) = self.bounds(range);
        let c = self.center.unwrap_or(0.5 * (lo + hi)).clamp(lo + 1e-3, hi - 1e-3);
        let mut v = if raw >= c { (raw - c) / (hi - c) } else { (raw - c) / (c - lo) };
        v = v.clamp(-1.0, 1.0);
        if self.invert {
            v = -v;
        }
        let db = self.deadband.clamp(0.0, 0.9);
        if v.abs() < db { 0.0 } else { v.signum() * (v.abs() - db) / (1.0 - db) }
    }
}

/// Which axis carries which function (axis index 0..5 = X, Y, Z, R, U, V).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChannelMap {
    pub roll: usize,
    pub pitch: usize,
    pub yaw: usize,
    pub throttle: usize,
    /// Arm from a switch on an axis (high = armed)...
    pub arm_axis: Option<usize>,
    /// ...or from a joystick button (1-based). The axis wins if both are set.
    pub arm_button: Option<u32>,
}

impl Default for ChannelMap {
    /// AETR order as sent by an EdgeTX radio in USB joystick mode, arm on AUX1.
    fn default() -> Self {
        Self { roll: 0, pitch: 1, throttle: 2, yaw: 3, arm_axis: Some(4), arm_button: None }
    }
}

pub fn sticks(snap: &Snapshot, dev: &Device, map: &ChannelMap, cal: &[AxisCfg; AXES]) -> Sticks {
    let a = |i: usize| (snap.axes[i.min(AXES - 1)], dev.ranges[i.min(AXES - 1)], cal[i.min(AXES - 1)]);
    let bi = |i: usize| {
        let (raw, range, c) = a(i);
        c.bipolar(raw, range)
    };
    let un = |i: usize| {
        let (raw, range, c) = a(i);
        c.unit(raw, range)
    };
    let arm = match (map.arm_axis, map.arm_button) {
        (Some(i), _) => un(i) > 0.5,
        (None, Some(b)) if (1..=32).contains(&b) => snap.buttons & (1 << (b - 1)) != 0,
        _ => false,
    };
    Sticks { roll: bi(map.roll), pitch: bi(map.pitch), yaw: bi(map.yaw), throttle: un(map.throttle), arm }
}

/// Where one libfpv channel comes from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Source {
    None,
    /// Axis index 0..5 (X, Y, Z, R, U, V), optionally inverted.
    Axis(usize, bool),
    /// Joystick button, 1-based.
    Button(u32),
}

impl Source {
    /// "axis0", "-axis3", "button5", "none".
    pub fn parse(s: &str) -> Option<Source> {
        let s = s.trim().to_ascii_lowercase();
        if s == "none" || s.is_empty() {
            return Some(Source::None);
        }
        let (inv, rest) = match s.strip_prefix('-') {
            Some(r) => (true, r),
            None => (false, s.as_str()),
        };
        if let Some(n) = rest.strip_prefix("axis") {
            let n: usize = n.parse().ok()?;
            return (n < AXES).then_some(Source::Axis(n, inv));
        }
        if let Some(n) = rest.strip_prefix("button") {
            let n: u32 = n.parse().ok()?;
            return (1..=32).contains(&n).then_some(Source::Button(n));
        }
        None
    }
}

pub const CHANNELS: usize = 10;
/// libfpv's channel order: A, E, T, R, then AUX1..AUX6.
pub const CHANNEL_NAMES: [&str; CHANNELS] = ["roll", "pitch", "throttle", "yaw", "aux1", "aux2", "aux3", "aux4", "aux5", "aux6"];

/// Default: AETR as an EdgeTX radio sends it in USB joystick mode, AUX1 (arm) and AUX2 (angle) on U and V.
pub fn default_sources() -> [Source; CHANNELS] {
    let mut s = [Source::None; CHANNELS];
    s[0] = Source::Axis(0, false);
    s[1] = Source::Axis(1, false);
    s[2] = Source::Axis(2, false);
    s[3] = Source::Axis(3, false);
    s[4] = Source::Axis(4, false);
    s[5] = Source::Axis(5, false);
    s
}

/// The ten channels libfpv wants, -1..1 (throttle -1 = idle, switches -1 = off).
/// Roll, pitch and yaw are centered sticks; throttle and the switches use the full travel.
pub fn channels(snap: &Snapshot, dev: &Device, src: &[Source; CHANNELS], cal: &[AxisCfg; AXES]) -> [f32; CHANNELS] {
    let mut out = [-1.0f32; CHANNELS];
    for (n, source) in src.iter().enumerate() {
        out[n] = match *source {
            Source::None => -1.0,
            Source::Button(b) => {
                if snap.buttons & (1 << (b - 1)) != 0 { 1.0 } else { -1.0 }
            }
            Source::Axis(a, inv) => {
                let (raw, range, mut c) = (snap.axes[a], dev.ranges[a], cal[a]);
                c.invert ^= inv;
                if matches!(n, 0 | 1 | 3) { c.bipolar(raw, range) } else { c.unit(raw, range) * 2.0 - 1.0 }
            }
        };
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const R: (f32, f32) = (0.0, 65535.0);

    #[test]
    fn bipolar_center_and_ends() {
        let c = AxisCfg::default();
        assert!(c.bipolar(32767.5, R).abs() < 1e-3);
        assert!((c.bipolar(65535.0, R) - 1.0).abs() < 1e-3);
        assert!((c.bipolar(0.0, R) + 1.0).abs() < 1e-3);
    }

    #[test]
    fn invert_and_deadband() {
        let c = AxisCfg { invert: true, deadband: 0.1, ..AxisCfg::default() };
        assert!((c.bipolar(65535.0, R) + 1.0).abs() < 1e-3);
        assert_eq!(c.bipolar(32767.5 + 0.05 * 32767.5, R), 0.0);
    }

    #[test]
    fn off_center_stick_still_reaches_both_ends() {
        let c = AxisCfg { center: Some(30000.0), ..AxisCfg::default() };
        assert!(c.bipolar(30000.0, R).abs() < 1e-3);
        assert!((c.bipolar(65535.0, R) - 1.0).abs() < 1e-3);
        assert!((c.bipolar(0.0, R) + 1.0).abs() < 1e-3);
    }

    #[test]
    fn throttle_unit_range() {
        let c = AxisCfg::default();
        assert_eq!(c.unit(0.0, R), 0.0);
        assert_eq!(c.unit(65535.0, R), 1.0);
    }

    #[test]
    fn sticks_from_snapshot() {
        let dev = Device { id: 0, name: "test".into(), vid: 0, pid: 0, axes: 6, buttons: 8, ranges: [R; AXES] };
        let snap = Snapshot { axes: [65535.0, 32767.5, 0.0, 32767.5, 65535.0, 0.0], buttons: 0 };
        let s = sticks(&snap, &dev, &ChannelMap::default(), &[AxisCfg::default(); AXES]);
        assert!((s.roll - 1.0).abs() < 1e-3);
        assert_eq!(s.throttle, 0.0);
        assert!(s.arm);
    }

    #[test]
    fn arm_from_button() {
        let dev = Device { id: 0, name: "test".into(), vid: 0, pid: 0, axes: 6, buttons: 8, ranges: [R; AXES] };
        let map = ChannelMap { arm_axis: None, arm_button: Some(3), ..ChannelMap::default() };
        let snap = Snapshot { axes: [0.0; AXES], buttons: 0b100 };
        assert!(sticks(&snap, &dev, &map, &[AxisCfg::default(); AXES]).arm);
    }

    #[test]
    fn source_parsing() {
        assert_eq!(Source::parse("axis2"), Some(Source::Axis(2, false)));
        assert_eq!(Source::parse("-axis5"), Some(Source::Axis(5, true)));
        assert_eq!(Source::parse("Button12"), Some(Source::Button(12)));
        assert_eq!(Source::parse("none"), Some(Source::None));
        assert_eq!(Source::parse("axis6"), None);
        assert_eq!(Source::parse("button0"), None);
        assert_eq!(Source::parse("nonsense"), None);
    }

    #[test]
    fn channels_follow_the_map() {
        let dev = Device { id: 0, name: "t".into(), vid: 0, pid: 0, axes: 6, buttons: 8, ranges: [R; AXES] };
        let mut src = default_sources();
        src[6] = Source::Button(2);
        let snap = Snapshot { axes: [65535.0, 0.0, 0.0, 32767.5, 65535.0, 0.0], buttons: 0b10 };
        let ch = channels(&snap, &dev, &src, &[AxisCfg::default(); AXES]);
        assert!((ch[0] - 1.0).abs() < 1e-3); // roll full right
        assert!((ch[1] + 1.0).abs() < 1e-3); // pitch full back
        assert_eq!(ch[2], -1.0); // throttle idle
        assert!(ch[3].abs() < 1e-3); // yaw centered
        assert_eq!(ch[4], 1.0); // arm switch on
        assert_eq!(ch[5], -1.0);
        assert_eq!(ch[6], 1.0); // button
        assert_eq!(ch[9], -1.0); // unmapped
    }

    #[test]
    fn dj_controller_is_preferred_over_another_pad() {
        let mk = |id, vid| Device { id, name: "pad".into(), vid, pid: 1, axes: 4, buttons: 12, ranges: [R; AXES] };
        let list = vec![mk(0, 0x2563), mk(1, VID_DJI)];
        assert_eq!(pick(&list, None).unwrap().id, 1);
        assert_eq!(pick(&list, Some(0)).unwrap().id, 0);
        assert_eq!(pick(&[mk(0, 0x2563)], None).unwrap().id, 0);
        assert!(list[1].label().starts_with("DJI controller"));
    }
}
