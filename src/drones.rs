//! The drones a pilot can pick: libfpv's own physical presets, with a readable name and what the
//! menu's preview needs to draw them. Numbers come from the preset files (motor positions, props).

/// How the preview dresses the frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    /// Ducted 1S whoop with a canopy.
    Whoop,
    /// Light toothpick-like frame, battery on top.
    Light,
    /// Freestyle or racing frame with two plates.
    Frame,
}

#[derive(Clone, Copy, Debug)]
pub struct DroneType {
    /// Preset file name in fpv-data/presets/quad, also what fpvi.ini stores.
    pub file: &'static str,
    /// What the menu row says.
    pub name: &'static str,
    /// One line about it.
    pub about: &'static str,
    pub motor: &'static str,
    pub battery: &'static str,
    /// Motor distance from the centre to the right and forward, millimetres.
    pub motor_mm: [f32; 2],
    pub prop_inch: f32,
    pub style: Style,
    /// Frame, accent and propeller colours, 0xRRGGBB.
    pub colors: [u32; 3],
}

impl DroneType {
    /// Degrees the camera points up in the preset file (`uptiltDeg`, 25 where it says nothing).
    pub fn uptilt(&self) -> i32 {
        if self.style == Style::Whoop { 20 } else { 25 }
    }
}

pub const DRONES: [DroneType; 7] = [
    DroneType {
        file: "betafpv-air65-ii",
        name: "Tinywhoop 65 mm",
        about: "Tiny and ducted. Gentle, forgiving, made for tight gaps.",
        motor: "0702 25000KV",
        battery: "1S 320 mAh",
        motor_mm: [23.0, 23.0],
        prop_inch: 1.22,
        style: Style::Whoop,
        colors: [0x2a2d36, 0xff4f8b, 0x2ee6c8],
    },
    DroneType {
        file: "vtx-slayer-one-3",
        name: "3 inch",
        about: "Small and heavy for its size. Good between buildings.",
        motor: "1407 3600KV",
        battery: "4S 850 mAh",
        motor_mm: [48.6, 56.7],
        prop_inch: 3.0,
        style: Style::Frame,
        colors: [0x23262e, 0x7c5cff, 0xffb84c],
    },
    DroneType {
        file: "skydart350",
        name: "3.5 inch Ultralight",
        about: "Very light and agile. Quick to turn, quick to stop.",
        motor: "1404 3800KV",
        battery: "4S 550 mAh",
        motor_mm: [67.0, 55.5],
        prop_inch: 3.5,
        style: Style::Light,
        colors: [0x262a33, 0x4cc3ff, 0xffffff],
    },
    DroneType {
        file: "vtx-slayer-one-4",
        name: "4 inch",
        about: "A tough all-rounder, a good first drone.",
        motor: "1606 3300KV",
        battery: "4S 850 mAh",
        motor_mm: [67.0, 55.5],
        prop_inch: 4.0,
        style: Style::Frame,
        colors: [0x25272d, 0x4cff9a, 0xff9a3c],
    },
    DroneType {
        file: "freestyler-5",
        name: "5 inch Freestyle",
        about: "The classic 5 inch: strong, smooth, up to about 140 km/h.",
        motor: "2207 1950KV",
        battery: "6S 1100 mAh",
        motor_mm: [79.5, 79.5],
        prop_inch: 5.1,
        style: Style::Frame,
        colors: [0x22242b, 0xff5f7a, 0x2ee6c8],
    },
    DroneType {
        file: "propeater-5",
        name: "5 inch Racer 6S",
        about: "A light 6S racer. Fast and sharp, for experienced hands.",
        motor: "2208 1900KV",
        battery: "6S 1100 mAh",
        motor_mm: [80.0, 80.0],
        prop_inch: 5.1,
        style: Style::Frame,
        colors: [0x1f2127, 0xffd23c, 0xff4f4f],
    },
    DroneType {
        file: "270Supra",
        name: "5 inch Racer 4S",
        about: "The lightest 5 inch here: compact arms, instant response.",
        motor: "2203.5 2800KV",
        battery: "4S 1300 mAh",
        motor_mm: [67.2, 67.2],
        prop_inch: 5.1,
        style: Style::Light,
        colors: [0x24262d, 0xff9a3c, 0xc38bff],
    },
];

pub const NAMES: [&str; DRONES.len()] = {
    let mut n = [""; DRONES.len()];
    let mut i = 0;
    while i < n.len() {
        n[i] = DRONES[i].name;
        i += 1;
    }
    n
};

/// The 5 inch freestyle quad, libfpv's own default.
pub const DEFAULT: usize = 4;

pub fn index_of(file: &str) -> Option<usize> {
    DRONES.iter().position(|d| d.file.eq_ignore_ascii_case(file.trim()))
}

pub fn get(i: i32) -> &'static DroneType {
    &DRONES[(i.max(0) as usize).min(DRONES.len() - 1)]
}

impl DroneType {
    pub fn wheelbase_mm(&self) -> f32 {
        2.0 * (self.motor_mm[0].powi(2) + self.motor_mm[1].powi(2)).sqrt()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn files_are_found_and_the_default_is_the_freestyle_quad() {
        for (i, d) in DRONES.iter().enumerate() {
            assert_eq!(index_of(d.file), Some(i));
        }
        assert_eq!(DRONES[DEFAULT].file, "freestyler-5");
        assert_eq!(index_of("nope"), None);
        assert!((DRONES[0].wheelbase_mm() - 65.0).abs() < 1.0);
    }
}
