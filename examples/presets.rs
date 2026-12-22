//! Headless check of every drone type: switches libfpv to it in flight, then checks that it arms,
//! climbs and still has all three flight modes. Also restarts libfpv once, as a plugin reload does.
//!
//!   cargo run --release --example presets -- <path to libfpv.dll>

use fpvi::fpv::{self, Api, DroneDesc, Frame, RaycastHit};
use fpvi::{drones, screens};
use std::ffi::{CString, c_void};
use std::time::{Duration, Instant};

unsafe extern "C" fn ground(_u: *mut c_void, o: *const [f32; 3], d: *const [f32; 3], max: f32, hit: *mut RaycastHit) -> i32 {
    let (o, d) = unsafe { (*o, *d) };
    if d[2] >= -1e-4 || o[2] < 0.0 || o[2] / -d[2] > max {
        return 0;
    }
    unsafe { *hit = RaycastHit { distance: o[2] / -d[2], normal: [0.0, 0.0, 1.0], material: 0, object_id: 0 } };
    1
}

fn fly(api: &Api, drone: *mut fpv::Drone, frame: &mut Frame, secs: f32, ch: [f32; 10]) {
    let start = Instant::now();
    let mut last = start;
    while start.elapsed().as_secs_f32() < secs {
        unsafe { (api.fpv_input_set_channels)(ch.as_ptr(), 10) };
        std::thread::sleep(Duration::from_millis(16));
        let dt = last.elapsed().as_secs_f32();
        last = Instant::now();
        let r = unsafe { (api.fpv_drone_tick)(drone, dt, frame) };
        assert_eq!(r, fpv::OK, "{}", api.result_string(r));
    }
}

fn main() {
    let dll = std::env::args().nth(1).expect("usage: presets <libfpv.dll>");
    let api = Api::load(std::path::Path::new(&dll)).unwrap_or_else(|e| panic!("{e}"));
    let dir = std::env::temp_dir().join(format!("fpvi-presets-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    let mut bad = 0;
    for round in 0..2 {
        api.init_zup(dir.to_str().unwrap(), fpv::INIT_NO_DEVICE_INPUT | fpv::INIT_NO_CONFIGURATOR | fpv::INIT_NO_LENS_DISTORTION, None).unwrap();
        unsafe { (api.fpv_world_set_raycast_callback)(Some(ground), std::ptr::null_mut()) };
        let first = CString::new(drones::DRONES[round].file).unwrap();
        let mut desc: DroneDesc = unsafe { std::mem::zeroed() };
        unsafe { (api.fpv_drone_desc_defaults)(&mut desc) };
        desc.preset = first.as_ptr();
        desc.rotation = [0.0, 0.0, 0.0, 1.0];
        let mut drone = std::ptr::null_mut();
        assert_eq!(unsafe { (api.fpv_drone_create)(&desc, &mut drone) }, fpv::OK, "{}", api.last_error());
        let mut frame = Frame::zeroed();
        for d in &drones::DRONES {
            let name = CString::new(d.file).unwrap();
            let t = Instant::now();
            let r = unsafe { (api.fpv_drone_set_preset)(drone, name.as_ptr()) };
            let took = t.elapsed().as_millis();
            let cli = api.cli("aux 6 2 1 1300 1700 0 0\nsave").is_ok();
            unsafe {
                (api.fpv_drone_repair)(drone);
                (api.fpv_drone_reset)(drone, &[0.0; 3], &[0.0, 0.0, 0.0, 1.0]);
            }
            fly(&api, drone, &mut frame, 1.5, [0.0, 0.0, -1.0, 0.0, -1.0, -1.0, -1.0, -1.0, 1.0, -1.0]);
            let tilt = frame.camera.forward[2].asin().to_degrees();
            let mut modes = String::new();
            let mut armed = true;
            let mut top = 0.0f32;
            for aux2 in [-1.0f32, 0.0, 1.0] {
                fly(&api, drone, &mut frame, 0.6, [0.0, 0.0, if aux2 < 0.0 { -1.0 } else { 0.0 }, 0.0, 1.0, aux2, -1.0, -1.0, 1.0, -1.0]);
                armed &= frame.armed();
                top = top.max(frame.position[2]);
                modes += &format!("{} ", screens::mode_name(frame.flags));
            }
            let ok = (tilt - d.uptilt() as f32).abs() < 2.0 && r == fpv::OK && cli && armed && top > 0.3 && modes == "ACRO HORIZON ANGLE ";
            bad += !ok as u32;
            println!("{} {:18} camera={tilt:.1} set={} ({took} ms) armed={armed} climbed={top:5.1} m cells={} fov={:.0} modes={modes}{}", if ok { "ok  " } else { "FAIL" }, d.file, api.result_string(r), frame.battery.cell_count, frame.camera.fov_y_degrees, frame.arming_text());
            if round == 1 { break; }
        }
        if round == 0 {
            // Swapped while flying, as from the menu: back at the start, disarmed, and it arms again
            // once the switch has been off.
            for d in &drones::DRONES {
                let name = CString::new(d.file).unwrap();
                assert_eq!(unsafe { (api.fpv_drone_set_preset)(drone, name.as_ptr()) }, fpv::OK);
                let _ = api.cli("aux 6 2 1 1300 1700 0 0\nsave");
                unsafe {
                    (api.fpv_drone_repair)(drone);
                    (api.fpv_drone_reset)(drone, &[0.0; 3], &[0.0, 0.0, 0.0, 1.0]);
                }
                fly(&api, drone, &mut frame, 0.3, [0.0, 0.0, 0.1, 0.0, 1.0, 1.0, -1.0, -1.0, 1.0, -1.0]);
                let waited = !frame.armed() && frame.position[2] < 0.3;
                fly(&api, drone, &mut frame, 1.2, [0.0, 0.0, -1.0, 0.0, -1.0, 1.0, -1.0, -1.0, 1.0, -1.0]);
                fly(&api, drone, &mut frame, 0.3, [0.0, 0.0, -1.0, 0.0, 1.0, 1.0, -1.0, -1.0, 1.0, -1.0]);
                fly(&api, drone, &mut frame, 0.6, [0.0, 0.0, 0.1, 0.0, 1.0, 1.0, -1.0, -1.0, 1.0, -1.0]);
                let ok = waited && frame.armed() && frame.position[2] > 0.3;
                bad += !ok as u32;
                println!("{} swapped in flight: {:18} waited={waited} armed={} z={:.1} {}", if ok { "ok  " } else { "FAIL" }, d.file, frame.armed(), frame.position[2], frame.arming_text());
            }
        }
        if round == 0 {
            for d in &drones::DRONES {
                let name = CString::new(d.file).unwrap();
                assert_eq!(unsafe { (api.fpv_drone_set_preset)(drone, name.as_ptr()) }, fpv::OK);
                unsafe {
                    (api.fpv_drone_repair)(drone);
                    (api.fpv_drone_reset)(drone, &[0.0, 0.0, 0.2], &[0.0, 1.0, 0.0, 0.0]);
                }
                let raw = [0.0, 0.0, -1.0, 0.0, 1.0, -1.0, -1.0, -1.0, 1.0, -1.0];
                fly(&api, drone, &mut frame, 1.0, raw);
                let up = |f: &Frame| { let [x, y, ..] = f.rotation; 1.0 - 2.0 * (x * x + y * y) };
                let before = up(&frame);
                let mut t = fpvi::turtle::Turtle::default();
                t.start();
                let (start, mut last, mut end, mut seen) = (Instant::now(), Instant::now(), None, false);
                while end.is_none() && start.elapsed().as_secs_f32() < 27.0 {
                    let mut ch = raw;
                    end = t.apply(&mut ch, up(&frame), last.elapsed().as_secs_f32());
                    last = Instant::now();
                    fly(&api, drone, &mut frame, 0.01, ch);
                    seen |= frame.flags & fpv::DRONE_TURTLE != 0;
                }
                let took = start.elapsed().as_secs_f32();
                // Then it flies on, without a trip to the arm switch.
                fly(&api, drone, &mut frame, 0.4, raw);
                let armed = frame.armed() && frame.flags & fpv::DRONE_TURTLE == 0;
                fly(&api, drone, &mut frame, 0.7, [0.0, 0.0, 0.2, 0.0, 1.0, 1.0, -1.0, -1.0, 1.0, -1.0]);
                let ok = before < -0.8 && seen && end == Some(fpvi::turtle::End::Upright) && armed && frame.position[2] > 0.3;
                bad += !ok as u32;
                println!("{} turtle: {:18} from {before:.2} in {took:.1} s, {end:?}, flies on={armed} z={:.1} {}", if ok { "ok  " } else { "FAIL" }, d.file, frame.position[2], frame.arming_text());
            }
        }
        // A new drone after a blast: motors off although the arm switch is still on, until it was off.
        let on = [0.0, 0.0, -1.0, 0.0, 1.0, 1.0, -1.0, -1.0, 1.0, -1.0];
        let mut off = on;
        off[4] = -1.0;
        // The last check left it in the air. Put back once the motors have run down, else it falls over.
        for secs in [1.5, 1.0] {
            unsafe {
                (api.fpv_drone_repair)(drone);
                (api.fpv_drone_reset)(drone, &[0.0; 3], &[0.0, 0.0, 0.0, 1.0]);
            }
            fly(&api, drone, &mut frame, secs, off);
        }
        fly(&api, drone, &mut frame, 0.4, on);
        let before = frame.armed();
        let mut t = fpvi::turtle::Turtle::default();
        t.stop();
        let mut guarded = |raw: [f32; 10], secs: f32, frame: &mut Frame| {
            for _ in 0..(secs / 0.016) as usize {
                let mut ch = raw;
                t.apply(&mut ch, 1.0, 0.016);
                fly(&api, drone, frame, 0.01, ch);
            }
        };
        guarded(on, 1.0, &mut frame);
        let waited = !frame.armed();
        guarded(off, 0.3, &mut frame);
        guarded(on, 0.5, &mut frame);
        let ok = before && waited && frame.armed();
        bad += !ok as u32;
        println!("{} new drone: armed before={before}, waits={waited}, armed again={}", if ok { "ok  " } else { "FAIL" }, frame.armed());
        // The same on the keyboard, where Enter switches.
        fly(&api, drone, &mut frame, 0.3, off);
        unsafe { (api.fpv_input_clear_channels)() };
        let enter = |frame: &mut Frame| {
            let tick = |frame: &mut Frame, secs: f32| {
                let t = Instant::now();
                while t.elapsed().as_secs_f32() < secs {
                    std::thread::sleep(Duration::from_millis(10));
                    unsafe { (api.fpv_drone_tick)(drone, 0.01, frame) };
                }
            };
            unsafe { (api.fpv_input_key)(fpv::key::ENTER, 1) };
            tick(frame, 0.06);
            unsafe { (api.fpv_input_key)(fpv::key::ENTER, 0) };
            tick(frame, 0.5);
            println!("     Enter: armed={} aux1={:.1} {}", frame.armed(), frame.channels[4], frame.arming_text());
            frame.armed()
        };
        let keys = [enter(&mut frame), enter(&mut frame), enter(&mut frame), enter(&mut frame)];
        let ok = keys == [true, false, true, false];
        bad += !ok as u32;
        println!("{} keyboard: Enter gives {keys:?}", if ok { "ok  " } else { "FAIL" });
        // The menu pauses the drone in the air: it must hang still, stay armed and fly on.
        let up = [0.0, 0.0, 0.1, 0.0, 1.0, 1.0, -1.0, -1.0, 1.0, -1.0];
        unsafe {
            (api.fpv_drone_repair)(drone);
            (api.fpv_drone_reset)(drone, &[0.0; 3], &[0.0, 0.0, 0.0, 1.0]);
        }
        fly(&api, drone, &mut frame, 1.2, [0.0, 0.0, -1.0, 0.0, -1.0, 1.0, -1.0, -1.0, 1.0, -1.0]);
        fly(&api, drone, &mut frame, 0.3, [0.0, 0.0, -1.0, 0.0, 1.0, 1.0, -1.0, -1.0, 1.0, -1.0]);
        fly(&api, drone, &mut frame, 0.6, up);
        unsafe { (api.fpv_set_paused)(1) };
        fly(&api, drone, &mut frame, 0.1, up);
        let z = frame.position[2];
        fly(&api, drone, &mut frame, 1.5, up);
        let still = (frame.position[2] - z).abs() < 0.01;
        unsafe { (api.fpv_set_paused)(0) };
        fly(&api, drone, &mut frame, 0.5, up);
        let ok = still && frame.armed() && frame.position[2] > z + 0.3;
        bad += !ok as u32;
        println!("{} paused in the air: still={still} armed={} z {z:.1} -> {:.1}", if ok { "ok  " } else { "FAIL" }, frame.armed(), frame.position[2]);
        unsafe {
            (api.fpv_drone_delete)(drone);
            (api.fpv_world_set_raycast_callback)(None, std::ptr::null_mut());
            (api.fpv_global_terminate)();
        }
        println!("round {round}: libfpv stopped");
    }
    assert_eq!(bad, 0, "{bad} drone types failed");
}
