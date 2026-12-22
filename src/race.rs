//! Racing: the arenas, laying their gates out over the real ground, and timing a run.
//! No game calls here; `game.rs` feeds it probes and the drone's position.
//!
//! Two arenas use coordinates flown by WozFPV for Vice City FPV (GPL-3.0, tracks/tracks.txt), the
//! area names come from its map table. The other courses only say where on the map they are: the
//! height of every gate is measured when the race starts, and gates are raised until each can be
//! seen from the one before.

/// One gate of a course as written down.
#[derive(Clone, Copy, Debug)]
pub enum At {
    /// Exact place in the world.
    Abs(f32, f32, f32),
    /// Metres east and north of the arena's centre, and above whatever is there.
    Above(f32, f32, f32),
}
use At::{Abs, Above};

#[derive(Clone, Copy, Debug)]
pub struct Arena {
    /// Key for the best times.
    pub id: &'static str,
    pub name: &'static str,
    pub kind: &'static str,
    pub about: &'static str,
    /// None: around the player.
    pub center: Option<[f32; 2]>,
    /// Laps back to the first gate, or one run to the last.
    pub circuit: bool,
    pub radius: f32,
    /// The launch place (ground height), when it is known. Else ten metres before the first gate.
    pub pad: Option<[f32; 3]>,
    pub gates: &'static [At],
}

pub const ARENAS: [Arena; 9] = [
    Arena {
        id: "beach", name: "Ocean Beach", kind: "Beach",
        about: "Low and fast along the sand, a turn over the water's edge, and back up the beach.",
        center: Some([2150.0, 600.0]), circuit: true, radius: 3.0, pad: Some([2169.0, 707.1, 2.4]),
        gates: &[
            Abs(2134.1, 712.1, 5.7), Abs(2131.6, 685.1, 7.0), Abs(2128.5, 660.9, 4.3), Abs(2126.0, 636.5, 3.5), Abs(2122.5, 598.7, 4.0),
            Above(-26.0, -65.0, 5.0), Above(-10.0, -100.0, 6.0), Above(18.0, -92.0, 5.0), Above(30.0, -50.0, 3.0), Above(32.0, 5.0, 3.0),
            Above(28.0, 60.0, 3.5), Above(12.0, 108.0, 5.0),
        ],
    },
    Arena {
        id: "capri", name: "Capri Gazebo", kind: "Town",
        about: "A tight figure around the gazebo in Capri. Made for small drones. Course by WozFPV.",
        center: Some([-6910.0, 225.0]), circuit: true, radius: 2.0, pad: Some([-6912.7, 225.6, 15.0]),
        gates: &[
            Abs(-6920.7, 221.2, 16.5), Abs(-6936.3, 205.7, 19.5), Abs(-6930.7, 192.3, 20.3), Abs(-6906.8, 189.5, 18.5), Abs(-6885.5, 198.4, 17.6),
            Abs(-6875.3, 218.7, 18.4), Abs(-6878.8, 242.6, 19.3), Abs(-6893.6, 259.4, 18.9), Abs(-6916.8, 262.9, 17.9), Abs(-6938.9, 253.1, 17.2),
            Abs(-6948.9, 235.9, 17.9), Abs(-6930.0, 230.3, 17.5), Abs(-6905.3, 221.8, 16.7), Abs(-6881.0, 212.5, 16.5), Abs(-6873.6, 223.0, 16.9),
            Abs(-6884.2, 243.6, 16.5), Abs(-6901.0, 235.7, 16.6),
        ],
    },
    Arena {
        id: "tower", name: "Tequesta Tower Dive", kind: "City",
        about: "Off the roof of a skyscraper and down around it in a spiral. One run, no laps.",
        center: Some([-513.7, -494.4]), circuit: false, radius: 5.0, pad: Some([-513.7, -494.4, 243.7]),
        gates: &[
            Abs(-513.7, -434.4, 250.0), Abs(-443.7, -424.4, 240.0), Abs(-418.7, -494.4, 228.0), Abs(-443.7, -564.4, 216.0), Abs(-513.7, -589.4, 204.0),
            Abs(-583.7, -564.4, 192.0), Abs(-608.7, -494.4, 180.0), Abs(-583.7, -424.4, 168.0), Abs(-513.7, -399.4, 156.0), Abs(-443.7, -424.4, 144.0),
            Abs(-418.7, -494.4, 132.0), Abs(-443.7, -564.4, 120.0),
        ],
    },
    Arena {
        id: "kalaga", name: "West Kalaga", kind: "Mountain",
        about: "Up and over the slopes in the north west. The gates follow the ground.",
        center: Some([-4049.0, 7183.0]), circuit: true, radius: 4.0, pad: None,
        gates: &[
            Above(0.0, 150.0, 6.0), Above(70.0, 135.0, 6.0), Above(125.0, 85.0, 7.0), Above(110.0, 20.0, 5.0), Above(140.0, -45.0, 6.0), Above(95.0, -110.0, 7.0),
            Above(25.0, -90.0, 5.0), Above(-40.0, -130.0, 6.0), Above(-110.0, -95.0, 7.0), Above(-90.0, -25.0, 5.0), Above(-140.0, 35.0, 6.0), Above(-80.0, 110.0, 7.0),
        ],
    },
    Arena {
        id: "swamp", name: "Grassrivers", kind: "Wetland",
        about: "Flat out over the water and the reeds. Long legs, low gates.",
        center: Some([-4100.0, -1900.0]), circuit: true, radius: 3.5, pad: None,
        gates: &[
            Above(0.0, 170.0, 3.0), Above(85.0, 150.0, 2.5), Above(145.0, 80.0, 3.0), Above(110.0, 0.0, 4.0), Above(150.0, -85.0, 3.0), Above(70.0, -150.0, 2.5),
            Above(-20.0, -110.0, 4.0), Above(-110.0, -150.0, 3.0), Above(-160.0, -60.0, 2.5), Above(-95.0, 10.0, 4.0), Above(-120.0, 110.0, 3.0),
        ],
    },
    Arena {
        id: "airport", name: "Vice City Airport", kind: "Speed",
        about: "Wide open ground by the runways. The place to find out how fast your drone goes.",
        center: Some([-1650.0, -550.0]), circuit: true, radius: 4.0, pad: None,
        gates: &[
            Above(-160.0, 30.0, 3.0), Above(-80.0, 50.0, 4.0), Above(10.0, 40.0, 3.0), Above(100.0, 55.0, 5.0), Above(165.0, 10.0, 6.0), Above(120.0, -45.0, 4.0),
            Above(30.0, -30.0, 3.0), Above(-60.0, -55.0, 4.0), Above(-140.0, -40.0, 5.0),
        ],
    },
    Arena {
        id: "keys", name: "Key Lento", kind: "Island",
        about: "Around a key in the far south, half over land and half over the sea.",
        center: Some([-2098.0, -5551.0]), circuit: true, radius: 3.5, pad: None,
        gates: &[
            Above(0.0, 120.0, 4.0), Above(65.0, 105.0, 4.0), Above(115.0, 50.0, 3.5), Above(120.0, -30.0, 4.0), Above(70.0, -90.0, 5.0), Above(0.0, -60.0, 4.0),
            Above(-60.0, -105.0, 4.0), Above(-120.0, -50.0, 3.5), Above(-85.0, 10.0, 5.0), Above(-90.0, 80.0, 4.0),
        ],
    },
    Arena {
        id: "gellhorn", name: "Port Gellhorn", kind: "Town",
        about: "Over the streets and roofs of the old port town.",
        center: Some([-5900.0, 4500.0]), circuit: true, radius: 4.0, pad: None,
        gates: &[
            Above(0.0, 120.0, 6.0), Above(60.0, 100.0, 6.0), Above(100.0, 45.0, 5.0), Above(70.0, -15.0, 6.0), Above(105.0, -75.0, 5.0), Above(35.0, -110.0, 6.0),
            Above(-30.0, -65.0, 5.0), Above(-95.0, -90.0, 6.0), Above(-115.0, -20.0, 5.0), Above(-60.0, 30.0, 6.0), Above(-75.0, 95.0, 6.0),
        ],
    },
    Arena {
        id: "here", name: "Around me", kind: "Anywhere",
        about: "A round course set up where your character stands. Works in any open place.",
        center: None, circuit: true, radius: 3.0, pad: None,
        gates: &[
            Above(0.0, 45.0, 3.0), Above(35.0, 40.0, 3.0), Above(55.0, 5.0, 4.0), Above(35.0, -35.0, 3.0), Above(0.0, -25.0, 4.0), Above(-35.0, -40.0, 3.0),
            Above(-55.0, 0.0, 4.0), Above(-30.0, 30.0, 3.0),
        ],
    },
];

pub const NAMES: [&str; 9] = [
    "Ocean Beach", "Capri Gazebo", "Tequesta Tower Dive", "West Kalaga", "Grassrivers", "Vice City Airport", "Key Lento", "Port Gellhorn", "Around me",
];
pub const LAPS: [u32; 5] = [1, 2, 3, 5, 10];
pub const LAP_NAMES: [&str; 5] = ["1", "2", "3", "5", "10"];

pub fn arena(i: i32) -> &'static Arena {
    &ARENAS[i.clamp(0, ARENAS.len() as i32 - 1) as usize]
}

pub fn index_of(id: &str) -> Option<usize> {
    ARENAS.iter().position(|a| a.id.eq_ignore_ascii_case(id))
}

type V3 = [f32; 3];
fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn unit(a: V3) -> V3 {
    let l = dot(a, a).sqrt();
    if l > 1e-4 { [a[0] / l, a[1] / l, a[2] / l] } else { [0.0, 1.0, 0.0] }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gate {
    pub pos: V3,
    /// The way through, a unit vector.
    pub dir: V3,
    pub radius: f32,
}

impl Gate {
    /// A point on the ring, `a` radians around it.
    pub fn rim(&self, a: f32, r: f32) -> V3 {
        let side = unit([self.dir[1], -self.dir[0], 0.0]);
        let up = [side[1] * self.dir[2], -side[0] * self.dir[2], side[0] * self.dir[1] - side[1] * self.dir[0]];
        let (s, c) = a.sin_cos();
        [0, 1, 2].map(|i| self.pos[i] + (side[i] * c + up[i] * s) * r)
    }
}

/// Where the gates of `a` go: x, y and either the height or how far above the ground.
pub fn places(a: &Arena, here: [f32; 2]) -> Vec<([f32; 2], Result<f32, f32>)> {
    let c = a.center.unwrap_or(here);
    a.gates.iter().map(|g| match *g {
        Abs(x, y, z) => ([x, y], Ok(z)),
        Above(x, y, h) => ([c[0] + x, c[1] + y], Err(h)),
    }).collect()
}

/// Steeper than this between two gates and the lower one is raised.
const STEEP: f32 = 0.6;

/// Pairs of neighbours, the last with the first on a circuit.
pub fn legs(n: usize, circuit: bool) -> impl Iterator<Item = (usize, usize)> {
    (0..if circuit { n } else { n.saturating_sub(1) }).map(move |i| (i, (i + 1) % n))
}

/// Raises gates that lie in a hole between their neighbours. Written heights (`fixed`) stay.
pub fn ease(pos: &mut [V3], fixed: &[bool], circuit: bool) {
    for _ in 0..pos.len() {
        for (a, b) in legs(pos.len(), circuit) {
            let far = (pos[a][0] - pos[b][0]).hypot(pos[a][1] - pos[b][1]);
            let (low, high) = if pos[a][2] < pos[b][2] { (a, b) } else { (b, a) };
            if !fixed[low] {
                pos[low][2] = pos[low][2].max(pos[high][2] - far * STEEP);
            }
        }
    }
}

/// Raises the lower gate of a leg that something stands in, `step` by step, until `clear` says it is free.
pub fn lift_leg(pos: &mut [V3], a: usize, b: usize, clear: &mut dyn FnMut(V3, V3) -> bool) {
    for _ in 0..20 {
        if clear(pos[a], pos[b]) {
            return;
        }
        let low = if pos[a][2] <= pos[b][2] { a } else { b };
        pos[low][2] += 3.0;
    }
}

/// Points every gate along the course.
pub fn aim(pos: &[V3], circuit: bool, radius: f32) -> Vec<Gate> {
    let n = pos.len();
    (0..n).map(|i| {
        let before = if i > 0 { i - 1 } else if circuit { n - 1 } else { 0 };
        let after = if i + 1 < n { i + 1 } else if circuit { 0 } else { n - 1 };
        // Both legs count the same, however long they are.
        let (u, v) = (unit(sub(pos[i], pos[before])), unit(sub(pos[after], pos[i])));
        let mut d = match (before == i, after == i) {
            (true, _) => v,
            (_, true) => u,
            _ => [u[0] + v[0], u[1] + v[1], u[2] + v[2]],
        };
        d[2] = d[2].clamp(-0.6, 0.6);
        if d[0].hypot(d[1]) < 0.1 {
            d = [u[0], u[1], 0.0];
        }
        Gate { pos: pos[i], dir: unit(d), radius }
    }).collect()
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    None,
    /// The clock started.
    Start,
    Gate,
    Lap(f64),
    Finish(f64),
}

/// A race under way.
#[derive(Clone, Debug)]
pub struct Race {
    pub arena: usize,
    pub gates: Vec<Gate>,
    pub circuit: bool,
    pub laps: u32,
    /// The gate to fly through next.
    pub next: usize,
    pub lap: u32,
    pub started: Option<f64>,
    pub lap_start: f64,
    pub finished: Option<f64>,
    pub last_lap: Option<f64>,
    pub best: Option<f64>,
    /// The last lap beat the best one.
    pub record: bool,
    /// When a gate was last passed, to flash it.
    pub passed_at: f64,
    prev: Option<V3>,
}

impl Race {
    pub fn new(arena: usize, gates: Vec<Gate>, circuit: bool, laps: u32, best: Option<f64>) -> Race {
        Race { arena, gates, circuit, laps, next: 0, lap: 0, started: None, lap_start: 0.0, finished: None, last_lap: None, best, record: false, passed_at: -9.0, prev: None }
    }

    /// Back on the start line.
    pub fn restart(&mut self) {
        *self = Race::new(self.arena, std::mem::take(&mut self.gates), self.circuit, self.laps, self.best);
    }

    /// The drone was put somewhere: that is not a flown line.
    pub fn moved(&mut self) {
        self.prev = None;
    }

    pub fn running(&self) -> bool {
        self.started.is_some() && self.finished.is_none()
    }

    /// The gate flown through last in this race, to go back to after a crash.
    pub fn checkpoint(&self) -> Option<usize> {
        self.running().then(|| if self.next == 0 { self.gates.len() - 1 } else { self.next - 1 })
    }

    pub fn target(&self) -> Option<&Gate> {
        if self.finished.is_some() { None } else { self.gates.get(self.next) }
    }

    /// The gate after `target`, if there is one.
    pub fn after(&self) -> Option<&Gate> {
        let n = self.next + 1;
        if self.finished.is_some() {
            return None;
        }
        self.gates.get(if n < self.gates.len() { n } else if self.circuit { 0 } else { return None })
    }

    fn lap_done(&mut self, t: f64) -> f64 {
        let time = t - self.lap_start;
        self.last_lap = Some(time);
        self.record = self.best.is_none_or(|b| time < b);
        if self.record {
            self.best = Some(time);
        }
        self.lap += 1;
        self.lap_start = t;
        time
    }

    /// Once a frame: the drone is at `pos` at time `t`.
    pub fn update(&mut self, pos: V3, t: f64) -> Event {
        let from = self.prev.replace(pos);
        let (Some(from), Some(g)) = (from, self.target().copied()) else { return Event::None };
        let (a, b) = (dot(sub(from, g.pos), g.dir), dot(sub(pos, g.pos), g.dir));
        let step = sub(pos, from);
        if !(a < 0.0 && b >= 0.0) || dot(step, step) > 900.0 {
            return Event::None;
        }
        let k = a / (a - b);
        let hit = [0, 1, 2].map(|i| from[i] + step[i] * k);
        let off = sub(hit, g.pos);
        if dot(off, off).sqrt() > g.radius * 1.1 {
            return Event::None;
        }
        self.passed_at = t;
        let (at, last) = (self.next, self.gates.len() - 1);
        self.next = if at == last { 0 } else { at + 1 };
        if self.started.is_none() {
            self.started = Some(t);
            self.lap_start = t;
            return Event::Start;
        }
        let lap = if self.circuit { at == 0 } else { at == last };
        if !lap {
            return Event::Gate;
        }
        let time = self.lap_done(t);
        if !self.circuit || self.lap >= self.laps {
            let total = t - self.started.unwrap_or(t);
            self.finished = Some(total);
            return Event::Finish(total);
        }
        Event::Lap(time)
    }
}

/// "1:02.34"
pub fn clock(t: f64) -> String {
    let c = (t.max(0.0) * 100.0).round() as u64;
    format!("{}:{:02}.{:02}", c / 6000, c / 100 % 60, c % 100)
}

/// Best laps live next to fpvi.ini as `arena = seconds`.
pub fn read_best(text: &str, id: &str) -> Option<f64> {
    text.lines().filter_map(|l| l.split_once('=')).find(|(k, _)| k.trim() == id).and_then(|(_, v)| v.trim().parse().ok()).filter(|v: &f64| v.is_finite() && *v > 0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn built(a: &Arena) -> Vec<Gate> {
        let mut pos: Vec<V3> = places(a, [0.0, 0.0]).iter().map(|(p, z)| [p[0], p[1], z.unwrap_or_else(|h| h)]).collect();
        let fixed: Vec<bool> = a.gates.iter().map(|g| matches!(g, Abs(..))).collect();
        ease(&mut pos, &fixed, a.circuit);
        aim(&pos, a.circuit, a.radius)
    }

    #[test]
    fn arenas_are_sound() {
        for (a, name) in ARENAS.iter().zip(NAMES) {
            assert_eq!(a.name, name);
            assert_eq!(index_of(a.id).map(|i| ARENAS[i].name), Some(name));
            assert!((6..=20).contains(&a.gates.len()));
            let p = places(a, [0.0, 0.0]);
            for (i, j) in legs(p.len(), a.circuit) {
                let d = (p[i].0[0] - p[j].0[0]).hypot(p[i].0[1] - p[j].0[1]);
                assert!((9.0..140.0).contains(&d), "{} gate {i}: {d} m", a.name);
            }
        }
    }

    /// Flies from gate to gate in 1 m steps on every course.
    #[test]
    fn every_course_can_be_raced_to_the_finish() {
        for (n, a) in ARENAS.iter().enumerate() {
            let gates = built(a);
            let mut r = Race::new(n, gates.clone(), a.circuit, 2, None);
            let mut t = 0.0;
            let g0 = gates[0];
            let mut at = [0, 1, 2].map(|i| g0.pos[i] - g0.dir[i] * 8.0);
            let (mut laps, mut done) = (0, None);
            let order: Vec<usize> = if a.circuit { (0..gates.len() * 2 + 1).map(|i| i % gates.len()).collect() } else { (0..gates.len()).collect() };
            for i in order {
                let g = gates[i];
                for to in [[0, 1, 2].map(|k| g.pos[k] - g.dir[k]), [0, 1, 2].map(|k| g.pos[k] + g.dir[k])] {
                    let d = sub(to, at);
                    let steps = dot(d, d).sqrt().ceil().max(1.0);
                    let from = at;
                    for s in 1..=steps as usize {
                        at = [0, 1, 2].map(|k| from[k] + d[k] * s as f32 / steps);
                        t += 0.05;
                        match r.update(at, t) {
                            Event::Lap(_) => laps += 1,
                            Event::Finish(total) => done = Some(total),
                            _ => {}
                        }
                    }
                }
            }
            assert!(done.is_some_and(|d| d > 5.0), "{}: next gate {}", a.name, r.next);
            assert_eq!(laps, a.circuit as i32, "{}", a.name);
            assert_eq!(r.target(), None);
            assert!(r.best.unwrap() <= done.unwrap());
        }
    }

    fn line() -> Race {
        let g = aim(&[[0.0, 10.0, 5.0], [0.0, 30.0, 5.0], [0.0, 50.0, 5.0]], false, 2.0);
        Race::new(0, g, false, 1, Some(1.0))
    }

    #[test]
    fn a_gate_counts_only_forwards_inside_and_in_order() {
        let mut r = line();
        r.update([0.0, 12.0, 5.0], 0.0);
        assert_eq!(r.update([0.0, 8.0, 5.0], 0.1), Event::None); // backwards
        r.moved();
        r.update([5.0, 8.0, 5.0], 0.2);
        assert_eq!(r.update([5.0, 12.0, 5.0], 0.3), Event::None); // beside it
        r.moved();
        r.update([0.0, 28.0, 5.0], 0.4);
        assert_eq!(r.update([0.0, 32.0, 5.0], 0.5), Event::None); // the second one first
        r.moved();
        assert_eq!(r.update([0.0, 12.0, 5.0], 0.6), Event::None); // put there, not flown
        r.moved();
        r.update([0.0, 8.0, 5.0], 1.0);
        assert_eq!(r.update([0.0, 12.0, 5.0], 1.1), Event::Start); // fast: straight over it in one frame
        assert_eq!(r.checkpoint(), Some(0));
        r.update([0.0, 28.0, 5.0], 2.0);
        assert_eq!(r.update([0.0, 32.0, 5.0], 2.1), Event::Gate);
        r.update([0.0, 48.0, 5.0], 3.0);
        assert!(matches!(r.update([0.0, 52.0, 5.0], 3.1), Event::Finish(t) if (t - 2.0).abs() < 1e-6));
        assert!(!r.record && r.best == Some(1.0));
        r.restart();
        assert_eq!((r.next, r.running(), r.gates.len()), (0, false, 3));
    }

    #[test]
    fn gates_are_lifted_out_of_holes_and_over_walls() {
        let mut p = [[0.0, 0.0, 50.0], [20.0, 0.0, 2.0], [40.0, 0.0, 50.0]];
        ease(&mut p, &[false; 3], false);
        assert!((p[1][2] - 38.0).abs() < 1e-3);
        // a wall 12 m high in the way
        let mut p = [[0.0, 0.0, 3.0], [40.0, 0.0, 3.0]];
        lift_leg(&mut p, 0, 1, &mut |a, b| (a[2] + b[2]) / 2.0 > 12.0);
        assert!((p[0][2] + p[1][2]) / 2.0 > 12.0 && (p[0][2] - p[1][2]).abs() < 4.0);
    }

    #[test]
    fn the_ring_is_round_and_faces_the_course() {
        let g = Gate { pos: [1.0, 2.0, 3.0], dir: unit([1.0, 1.0, 0.3]), radius: 2.0 };
        for i in 0..8 {
            let d = sub(g.rim(i as f32 * 0.785, 2.0), g.pos);
            assert!((dot(d, d).sqrt() - 2.0).abs() < 1e-3 && dot(d, g.dir).abs() < 1e-3);
        }
        assert!(g.rim(std::f32::consts::FRAC_PI_2, 2.0)[2] > g.pos[2]);
    }

    #[test]
    fn clocks_and_best_times() {
        assert_eq!((clock(62.344), clock(0.0), clock(59.999)), ("1:02.34".into(), "0:00.00".into(), "1:00.00".into()));
        assert_eq!(read_best("beach = 31.5\nkeys = x\n", "beach"), Some(31.5));
        assert_eq!((read_best("keys = x", "keys"), read_best("", "keys")), (None, None));
    }
}
