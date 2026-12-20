//! Shows what your radio sends, so you can fill in the `radio.*` lines of fpvi.ini.
//! Move one stick or switch at a time and watch which axis changes.
//!
//!   cargo run --release --example rcmon

use fpvi::rc;
use std::io::Write;
use std::time::Duration;

fn main() {
    let devices = rc::enumerate();
    if devices.is_empty() {
        println!("No joystick found. Turn the radio on, set it to USB joystick mode, plug it in.");
        return;
    }
    for d in &devices {
        println!("{} ({} axes, {} buttons)", d.label(), d.axes, d.buttons);
    }
    let dev = rc::pick(&devices, None).unwrap_or(&devices[0]).clone();
    println!("\nReading {}. Ctrl+C to quit.\n", dev.label());
    println!("axis0..axis5 = X Y Z R U V, shown -100..100 % of their travel; buttons 1-32 are listed when pressed.\n");
    loop {
        if let Some(s) = rc::read(dev.id) {
            let mut line = String::new();
            for a in 0..rc::AXES {
                let (lo, hi) = dev.ranges[a];
                let pct = ((s.axes[a] - lo) / (hi - lo).max(1.0) * 200.0 - 100.0).round();
                line += &format!("axis{a} {pct:4.0}  ");
            }
            let pressed: Vec<String> = (0..32).filter(|b| s.buttons & (1 << b) != 0).map(|b| (b + 1).to_string()).collect();
            line += &format!("| buttons: {}", if pressed.is_empty() { "-".into() } else { pressed.join(",") });
            print!("\r{line:<110}");
            let _ = std::io::stdout().flush();
        } else {
            print!("\rradio disconnected{:<90}", "");
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}
