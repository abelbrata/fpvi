//! Headless check of libfpv.dll and the bindings: loads the DLL, creates a drone over a flat
//! ground, arms it with injected channels, lifts off in angle mode and prints what libfpv reports.
//!
//!   cargo run --release --example fpvsmoke -- <path to libfpv.dll> [--play]
//!
//! `--play` also sends the motor sound to your speakers (quietly) to check the audio path.

use fpvi::fpv::{self, Api, DroneDesc, Frame, RaycastHit};
use std::ffi::c_void;
use std::time::{Duration, Instant};

/// A flat ground at z = 0: only rays that point down hit it.
unsafe extern "C" fn ground(_u: *mut c_void, origin: *const [f32; 3], dir: *const [f32; 3], max: f32, hit: *mut RaycastHit) -> i32 {
    let (o, d) = unsafe { (*origin, *dir) };
    if d[2] >= -1e-4 || o[2] < 0.0 {
        return 0;
    }
    let t = o[2] / -d[2];
    if t > max {
        return 0;
    }
    unsafe {
        (*hit).distance = t;
        (*hit).normal = [0.0, 0.0, 1.0];
        (*hit).material = 0;
        (*hit).object_id = 0;
    }
    1
}

fn main() {
    let dll = std::env::args().nth(1).expect("usage: fpvsmoke <libfpv.dll>");
    let api = Api::load(std::path::Path::new(&dll)).unwrap_or_else(|e| panic!("{e}"));
    println!("libfpv {} (ABI ok)", api.version());
    let dir = std::env::temp_dir().join("fpvi-smoke");
    let _ = std::fs::create_dir_all(&dir);
    api.init_zup(dir.to_str().unwrap(), fpv::INIT_NO_DEVICE_INPUT | fpv::INIT_NO_CONFIGURATOR | fpv::INIT_NO_LENS_DISTORTION, None)
        .unwrap_or_else(|e| panic!("{e}"));
    unsafe { (api.fpv_world_set_raycast_callback)(Some(ground), std::ptr::null_mut()) };

    let mut desc: DroneDesc = unsafe { std::mem::zeroed() };
    unsafe { (api.fpv_drone_desc_defaults)(&mut desc) };
    desc.rotation = [0.0, 0.0, 0.0, 1.0];
    let mut drone = std::ptr::null_mut();
    let r = unsafe { (api.fpv_drone_create)(&desc, &mut drone) };
    assert_eq!(r, fpv::OK, "{} {}", api.result_string(r), api.last_error());

    unsafe {
        (api.fpv_audio_configure)(44100, 2);
        (api.fpv_audio_set_volume)(1.0);
    }
    if std::env::args().any(|a| a == "--play") {
        fpvi::audio::start(Box::leak(Box::new(Api::load(std::path::Path::new(&dll)).unwrap())), 0.25);
    }
    let mut pcm = vec![0.0f32; 2 * 2048];
    println!("cli: {:?}", api.cli("aux 6 2 1 1300 1700 0 0\nsave"));
    let mut frame = Frame::zeroed();
    let start = Instant::now();
    let mut last = start;
    let mut next_print = 0.0f32;
    while start.elapsed() < Duration::from_secs(6) {
        let t = start.elapsed().as_secs_f32();
        // A E T R AUX1(arm) AUX2(angle) ...; throttle -1 = idle
        let throttle = if t < 1.0 { -1.0 } else { -0.35 };
        let aux2 = if t < 2.0 { -1.0 } else if t < 4.0 { 0.0 } else { 1.0 };
        let ch = [0.0, 0.0, throttle, 0.0, 1.0, aux2, -1.0, -1.0, 1.0, -1.0];
        unsafe { (api.fpv_input_set_channels)(ch.as_ptr(), 10) };
        let now = Instant::now();
        let dt = (now - last).as_secs_f32().min(0.1);
        last = now;
        let r = unsafe { (api.fpv_drone_tick)(drone, dt, &mut frame) };
        if r != fpv::OK {
            println!("tick: {}", api.result_string(r));
        }
        if t >= next_print {
            next_print += 0.5;
            unsafe { (api.fpv_audio_read)(pcm.as_mut_ptr(), 2048) };
            let rms = (pcm.iter().map(|v| v * v).sum::<f32>() / pcm.len() as f32).sqrt();
            let rpm = frame.motors[0].rpm;
            print!("mode={:7} aux2={:5.2} ", fpvi::screens::mode_name(frame.flags), frame.channels[5]);
            print!("rpm={rpm:6.0} sound_rms={rms:.4} ");
            println!(
                "t={t:4.1}s armed={} z={:6.2} m  vz={:5.2}  speed={:5.1} km/h  batt={:4.1} V  '{}'  ch_thr={:.2}",
                frame.armed() as u8,
                frame.position[2],
                frame.velocity[2],
                frame.speed_kmh,
                frame.battery.voltage,
                frame.arming_text(),
                frame.channels[2]
            );
        }
        std::thread::sleep(Duration::from_millis(8));
    }
    unsafe {
        (api.fpv_drone_delete)(drone);
        (api.fpv_global_terminate)();
    }
    println!("done");
}
