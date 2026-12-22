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
    /// How near counts as hit.
    pub reach: f32,
}

impl Hit {
    pub fn on_target(&self) -> bool {
        self.miss.is_some_and(|m| m <= self.reach)
    }
}

/// What a target is, as far as the game tells.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Moving,
    Parked,
    Boat,
    Train,
    Aircraft,
}

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Kind::Moving => "VEHICLE",
            Kind::Parked => "PARKED",
            Kind::Boat => "BOAT",
            Kind::Train => "TRAIN",
            Kind::Aircraft => "AIRCRAFT",
        }
    }

    /// How often it is picked when there is one: boats readily, the ones that are hard to catch less.
    fn weight(self) -> u32 {
        match self {
            Kind::Moving | Kind::Boat => 3,
            Kind::Parked => 2,
            Kind::Train | Kind::Aircraft => 1,
        }
    }

    /// How near the blast has to be to its middle. Boats and trains are long.
    pub fn reach(self) -> f32 {
        if matches!(self, Kind::Boat | Kind::Train) { 12.0 } else { HIT_RADIUS }
    }
}

/// From just out of the start to far away, in metres from the drone.
const BANDS: [f32; 5] = [40.0, 120.0, 250.0, 450.0, 700.0];
/// A target that got further away than this is given up.
pub const LOST: f32 = 1100.0;

pub fn in_range(dist: f32) -> bool {
    (BANDS[0]..BANDS[4]).contains(&dist)
}

fn band(dist: f32) -> usize {
    BANDS[1..].iter().position(|b| dist < *b).unwrap_or(BANDS.len())
}

/// A target at random, out of (distance, kind): first what it is, then how far, then which one. So a street
/// full of cars does not hide the one boat, nor the many near ones those far away. `last` is the distance of
/// the one before, for another one now.
pub fn choose(all: &[(f32, Kind)], last: Option<f32>, roll: &mut dyn FnMut() -> u32) -> Option<usize> {
    let ok: Vec<usize> = (0..all.len()).filter(|&i| in_range(all[i].0)).collect();
    let mut kinds: Vec<Kind> = Vec::new();
    for &i in &ok {
        if !kinds.contains(&all[i].1) {
            kinds.push(all[i].1);
        }
    }
    let mut n = roll().checked_rem(kinds.iter().map(|k| k.weight()).sum())?;
    let kind = *kinds.iter().find(|k| {
        let hit = n < k.weight();
        n = n.saturating_sub(k.weight());
        hit
    })?;
    let ok: Vec<usize> = ok.into_iter().filter(|&i| all[i].1 == kind).collect();
    let mut bands: Vec<usize> = ok.iter().map(|&i| band(all[i].0)).collect();
    bands.sort();
    bands.dedup();
    if bands.len() > 1 {
        bands.retain(|b| Some(*b) != last.map(band));
    }
    let b = bands[roll() as usize % bands.len()];
    let ok: Vec<usize> = ok.into_iter().filter(|&i| band(all[i].0) == b).collect();
    Some(ok[roll() as usize % ok.len()])
}

/// Random enough for targets (xorshift), started from the clock.
pub fn random() -> u32 {
    use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
    static STATE: AtomicU64 = AtomicU64::new(0);
    let mut x = STATE.load(Relaxed);
    if x == 0 {
        x = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u64) | 1;
    }
    x ^= x << 13;
    x ^= x >> 7;
    x ^= x << 17;
    STATE.store(x, Relaxed);
    (x >> 32) as u32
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
    fn targets_vary_in_kind_and_distance_and_stay_in_reach() {
        let mut all: Vec<(f32, Kind)> = (0..300).map(|i| (5.0 + i as f32 * 3.0, if i % 3 == 0 { Kind::Moving } else { Kind::Parked })).collect();
        all.push((600.0, Kind::Boat));
        all.push((90.0, Kind::Aircraft));
        let (mut kinds, mut bands, mut last) = ([0; 5], [0; 4], None);
        for _ in 0..2000 {
            let i = choose(&all, last, &mut random).unwrap();
            let (d, k) = all[i];
            assert!(in_range(d));
            if matches!(k, Kind::Moving | Kind::Parked) {
                assert_ne!(last.map(band), Some(band(d)));
            }
            kinds[k as usize] += 1;
            bands[band(d)] += 1;
            last = Some(d);
        }
        assert!(kinds[Kind::Boat as usize] > 400 && kinds[Kind::Aircraft as usize] > 100 && kinds[Kind::Train as usize] == 0, "{kinds:?}");
        assert!(bands.iter().all(|b| *b > 200), "{bands:?}");
        assert_eq!(choose(&[(1.0, Kind::Moving), (1000.0, Kind::Boat)], None, &mut random), None);
        assert_eq!(choose(&[(50.0, Kind::Moving)], Some(60.0), &mut random), Some(0)); // the only one, again
    }

    #[test]
    fn near_enough_is_a_hit() {
        assert!(Hit { speed_kmh: 90.0, miss: Some(3.0), reach: HIT_RADIUS }.on_target());
        assert!(!Hit { speed_kmh: 90.0, miss: Some(30.0), reach: HIT_RADIUS }.on_target());
        assert!(!Hit { speed_kmh: 90.0, miss: None, reach: HIT_RADIUS }.on_target());
        assert!((0..3).map(|b| pattern(b).len()).is_sorted());
    }
}
