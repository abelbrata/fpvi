//! Kamikaze mode: when the drone's charge goes off, how big the blast is, and what it was near.
//! No game calls here.

pub const BLASTS: [&str; 3] = ["Small", "Medium", "Large"];

/// The charge stays safe this long after arming and this close to the start, so a bumpy take-off does not end the flight.
pub const SAFE_TIME: f64 = 1.0;
pub const SAFE_DISTANCE: f32 = 10.0;
/// Touches slower than this (m/s) are landings and scrapes.
pub const FUSE_SPEED: f32 = 2.5;
/// How long the blast is watched from outside.
pub const WATCH: f32 = 2.6;
/// A target this close to the blast counts as hit.
pub const HIT_RADIUS: f32 = 7.0;

/// Where the explosions go, metres from the impact. One of the game's ordinary explosions each.
pub fn pattern(blast: i32) -> &'static [[f32; 2]] {
    match blast {
        0 => &[[0.0, 0.0]],
        1 => &[[0.0, 0.0], [2.2, 1.2], [-2.2, 1.2]],
        _ => &[[0.0, 0.0], [4.5, 0.0], [-4.5, 0.0], [0.0, 4.5], [0.0, -4.5]],
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Fuse {
    armed_since: Option<f64>,
}

impl Fuse {
    /// Once a frame. True while the charge is live.
    pub fn update(&mut self, motors_armed: bool, t: f64, from_start: f32) -> bool {
        if !motors_armed {
            self.armed_since = None;
            return false;
        }
        let since = *self.armed_since.get_or_insert(t);
        t - since >= SAFE_TIME && from_start >= SAFE_DISTANCE
    }

    pub fn reset(&mut self) {
        self.armed_since = None;
    }
}

/// How a run went.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    pub speed_kmh: f32,
    /// How far the blast was from the marked target, if there was one.
    pub miss: Option<f32>,
}

impl Hit {
    pub fn on_target(&self) -> bool {
        self.miss.is_some_and(|m| m <= HIT_RADIUS)
    }
}

/// The best target out of the distances from the drone: not on top of it, not out of reach. The `turn`th nearest,
/// so the next one is another.
pub fn choose(dist: &[f32], turn: usize) -> Option<usize> {
    let mut ok: Vec<usize> = (0..dist.len()).filter(|&i| (40.0..400.0).contains(&dist[i])).collect();
    ok.sort_by(|&a, &b| dist[a].total_cmp(&dist[b]));
    if ok.is_empty() { None } else { Some(ok[turn % ok.len().min(6)]) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_charge_is_live_only_in_flight_and_away_from_the_start() {
        let mut f = Fuse::default();
        assert!(!f.update(false, 0.0, 50.0));
        assert!(!f.update(true, 1.0, 50.0)); // just armed
        assert!(f.update(true, 2.1, 50.0));
        assert!(!f.update(true, 2.2, 3.0)); // back at the start
        assert!(!f.update(false, 3.0, 50.0));
        assert!(!f.update(true, 3.1, 50.0)); // armed again: the wait starts over
    }

    #[test]
    fn targets_are_near_but_not_under_the_drone_and_change() {
        let d = [5.0, 300.0, 900.0, 80.0, 45.0];
        assert_eq!((choose(&d, 0), choose(&d, 1), choose(&d, 2), choose(&d, 3)), (Some(4), Some(3), Some(1), Some(4)));
        assert_eq!(choose(&[1.0, 1000.0], 0), None);
    }

    #[test]
    fn near_enough_is_a_hit() {
        assert!(Hit { speed_kmh: 90.0, miss: Some(3.0) }.on_target());
        assert!(!Hit { speed_kmh: 90.0, miss: Some(30.0) }.on_target());
        assert!(!Hit { speed_kmh: 90.0, miss: None }.on_target());
        assert!((0..3).map(|b| pattern(b).len()).is_sorted());
    }
}
