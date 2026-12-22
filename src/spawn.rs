//! Where the drone starts and where it goes back to on reset.
//!
//! By default it starts two metres in front of the player. A start point can also be saved: where
//! the player stands, where the drone is, or the map waypoint. It lives in fpvi.ini
//! (`spawn.mode`, `spawn.x`, `spawn.y`, `spawn.z`, `spawn.heading` in degrees).

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point {
    pub pos: [f32; 3],
    /// Radians, as the game gives them (counter-clockwise, 0 = north).
    pub heading: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Spawn {
    /// Use the saved point instead of "in front of the player".
    pub use_saved: bool,
    pub saved: Option<Point>,
}

impl Spawn {
    /// The point to start at, if one is saved and chosen.
    pub fn chosen(&self) -> Option<Point> {
        if self.use_saved { self.saved } else { None }
    }

    /// `(key, value)` lines for fpvi.ini.
    pub fn edits(&self) -> Vec<(String, String)> {
        let mode = if self.use_saved && self.saved.is_some() { "saved" } else { "player" };
        let mut v = vec![("spawn.mode".to_string(), mode.to_string())];
        match self.saved {
            Some(p) => {
                v.push(("spawn.x".into(), format!("{:.2}", p.pos[0])));
                v.push(("spawn.y".into(), format!("{:.2}", p.pos[1])));
                v.push(("spawn.z".into(), format!("{:.2}", p.pos[2])));
                v.push(("spawn.heading".into(), format!("{:.1}", p.heading.to_degrees())));
            }
            None => {
                for k in ["spawn.x", "spawn.y", "spawn.z", "spawn.heading"] {
                    v.push((k.to_string(), "none".to_string()));
                }
            }
        }
        v
    }

    /// Saves a point and chooses it.
    pub fn save(&mut self, p: Point) {
        self.saved = Some(p);
        self.use_saved = true;
    }

    pub fn clear(&mut self) {
        self.saved = None;
        self.use_saved = false;
    }
}

/// Orientation quaternion (x, y, z, w) of a drone facing `heading` radians.
pub fn rotation(heading: f32) -> [f32; 4] {
    let (s, c) = (heading * 0.5).sin_cos();
    [0.0, 0.0, s, c]
}

/// A point `dist` metres ahead of `pos` along `heading` (north is +Y, the heading turns left).
pub fn ahead(pos: [f32; 3], heading: f32, dist: f32) -> [f32; 2] {
    let (s, c) = heading.sin_cos();
    [pos[0] - s * dist, pos[1] + c * dist]
}

/// The heading that looks along `forward` (horizontal part only), if it has one.
pub fn heading_of(forward: [f32; 3]) -> Option<f32> {
    (forward[0] * forward[0] + forward[1] * forward[1] > 1e-6).then(|| (-forward[0]).atan2(forward[1]))
}

pub fn distance(a: [f32; 3], b: [f32; 3]) -> f32 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

/// A start point this far from the player needs the map there loaded first.
pub const FAR: f32 = 40.0;
/// How long to wait for the ground to stream in before giving up.
pub const STREAM_TIMEOUT: f32 = 8.0;

/// Waiting for the game to stream the ground in at a far point: feed it one probe result per frame.
#[derive(Clone, Copy, Debug)]
pub struct Stream {
    pub waited: f32,
    last: Option<std::time::Instant>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ground {
    /// Solid ground at this height.
    Found(f32),
    Waiting,
    /// Gave up after the timeout.
    TimedOut,
}

impl Stream {
    pub fn new() -> Self {
        Stream { waited: 0.0, last: None }
    }

    /// `step` on the real clock, whatever the frame rate.
    pub fn tick(&mut self, hit: Option<f32>) -> Ground {
        let dt = self.last.replace(std::time::Instant::now()).map_or(0.0, |t| t.elapsed().as_secs_f32().min(0.25));
        self.step(dt, hit)
    }

    pub fn step(&mut self, dt: f32, hit: Option<f32>) -> Ground {
        self.waited += dt;
        match hit {
            Some(z) => Ground::Found(z),
            None if self.waited >= STREAM_TIMEOUT => Ground::TimedOut,
            None => Ground::Waiting,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pt() -> Point {
        Point { pos: [100.5, -200.25, 12.0], heading: std::f32::consts::FRAC_PI_2 }
    }

    #[test]
    fn saving_chooses_it_and_clearing_forgets_it() {
        let mut s = Spawn::default();
        assert_eq!(s.chosen(), None);
        s.save(pt());
        assert_eq!(s.chosen(), Some(pt()));
        s.use_saved = false; // saved but "player" is selected
        assert_eq!(s.chosen(), None);
        assert!(s.saved.is_some());
        s.clear();
        assert_eq!((s.saved, s.use_saved), (None, false));
    }

    #[test]
    fn edits_round_trip_through_the_ini() {
        let mut s = Spawn::default();
        s.save(pt());
        let text: String = s.edits().iter().map(|(k, v)| format!("{k} = {v}\n")).collect();
        let (c, bad) = crate::config::Config::parse(&text);
        assert!(bad.is_empty(), "{bad:?}");
        let got = c.spawn.saved.unwrap();
        assert!(c.spawn.use_saved);
        assert!((got.pos[0] - 100.5).abs() < 0.01 && (got.pos[1] + 200.25).abs() < 0.01 && (got.pos[2] - 12.0).abs() < 0.01);
        assert!((got.heading - pt().heading).abs() < 0.001);
        // cleared: written as "none" and read back as no saved point
        s.clear();
        let text: String = s.edits().iter().map(|(k, v)| format!("{k} = {v}\n")).collect();
        let (c, _) = crate::config::Config::parse(&text);
        assert_eq!((c.spawn.saved, c.spawn.use_saved), (None, false));
    }

    #[test]
    fn rotation_and_ahead_agree_with_the_game_heading() {
        // facing north: ahead is +Y, identity rotation
        assert_eq!(rotation(0.0), [0.0, 0.0, 0.0, 1.0]);
        let a = ahead([0.0, 0.0, 0.0], 0.0, 2.0);
        assert!(a[0].abs() < 1e-6 && (a[1] - 2.0).abs() < 1e-6);
        // heading +90 degrees turns left: ahead is -X
        let a = ahead([0.0, 0.0, 0.0], std::f32::consts::FRAC_PI_2, 2.0);
        assert!((a[0] + 2.0).abs() < 1e-5 && a[1].abs() < 1e-5);
        // and heading_of is the inverse
        let h = heading_of([-1.0, 0.0, 0.3]).unwrap();
        assert!((h - std::f32::consts::FRAC_PI_2).abs() < 1e-5);
        assert_eq!(heading_of([0.0, 0.0, 1.0]), None);
    }

    #[test]
    fn streaming_waits_then_gives_up() {
        let mut s = Stream::new();
        assert_eq!(s.step(1.0, None), Ground::Waiting);
        assert_eq!(s.step(1.0, Some(33.0)), Ground::Found(33.0));
        let mut s = Stream::new();
        for _ in 0..7 {
            assert_eq!(s.step(1.0, None), Ground::Waiting);
        }
        assert_eq!(s.step(1.5, None), Ground::TimedOut);
    }

    #[test]
    fn far_points_need_streaming() {
        assert!(distance([0.0, 0.0, 0.0], [50.0, 0.0, 0.0]) > FAR);
        assert!(distance([0.0, 0.0, 0.0], [3.0, 4.0, 0.0]) < FAR);
    }
}
