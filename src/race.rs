//! Racing: the arenas, laying their gates out over the real ground, and timing a run.
//! No game calls here; `game.rs` feeds it probes and the drone's position.
//!
//! The courses are FPVI's own. They only say where on the map the gates are: the height of every gate
//! is measured when the race starts, and gates are raised until each can be seen from the one before.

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
    /// Belongs in the open: it is moved and turned until nothing is in the way.
    /// The others want buildings, or are known to be free where they are.
    pub open: bool,
    /// Half the width of the square gates.
    pub radius: f32,
    /// Metres east and north of the centre, and above whatever is there.
    pub gates: &'static [(f32, f32, f32)],
}

pub const ARENAS: [Arena; 9] = [
    Arena {
        id: "sand", name: "Ocean Beach Slalom", kind: "Beach",
        about: "Left, right, left down the sand, then home along the water with the throttle open.",
        center: Some([2148.0, 650.0]), circuit: true, open: false, radius: 3.0,
        gates: &[
            (0.0, 70.0, 3.0), (-14.0, 35.0, 3.0), (8.0, 0.0, 3.0), (-14.0, -35.0, 3.0), (8.0, -70.0, 3.0), (-6.0, -108.0, 4.0),
            (24.0, -132.0, 5.0), (40.0, -95.0, 3.0), (42.0, -35.0, 3.0), (40.0, 25.0, 3.0), (32.0, 75.0, 4.0), (10.0, 98.0, 5.0),
        ],
    },
    Arena {
        id: "climb", name: "Little Cuba Climb", kind: "City",
        about: "Every gate is higher than the last, up past the roofs. Then one long dive back to the street.",
        center: Some([-1100.0, 250.0]), circuit: true, open: false, radius: 4.0,
        gates: &[
            (-70.0, -70.0, 8.0), (10.0, -80.0, 16.0), (75.0, -50.0, 25.0), (85.0, 30.0, 35.0), (35.0, 85.0, 45.0), (-40.0, 80.0, 54.0),
            (-80.0, 20.0, 60.0), (-45.0, -25.0, 64.0), (15.0, 5.0, 58.0),
        ],
    },
    Arena {
        id: "roofs", name: "Downtown Rooftops", kind: "City",
        about: "Zigzag from roof to roof between the towers. The gates sit on whatever is below them.",
        center: Some([-100.0, 30.0]), circuit: true, open: false, radius: 4.5,
        gates: &[
            (0.0, 90.0, 8.0), (45.0, 40.0, 8.0), (100.0, 50.0, 10.0), (60.0, -5.0, 8.0), (90.0, -65.0, 10.0), (25.0, -50.0, 8.0),
            (-20.0, -100.0, 10.0), (-45.0, -40.0, 8.0), (-105.0, -30.0, 10.0), (-60.0, 20.0, 8.0), (-70.0, 80.0, 10.0),
        ],
    },
    Arena {
        id: "ridge", name: "Kalaga Crossover", kind: "Mountain",
        about: "An hourglass across the slopes. You pass the middle twice, from both sides.",
        center: Some([-4010.0, 7230.0]), circuit: true, open: true, radius: 4.0,
        gates: &[
            (-90.0, 120.0, 6.0), (-20.0, 140.0, 7.0), (60.0, 125.0, 6.0), (95.0, 70.0, 6.0), (40.0, 20.0, 7.0), (-30.0, -25.0, 6.0),
            (-85.0, -75.0, 6.0), (-60.0, -130.0, 7.0), (15.0, -140.0, 6.0), (80.0, -115.0, 6.0), (70.0, -55.0, 7.0), (10.0, 0.0, 8.0),
            (-55.0, 50.0, 6.0),
        ],
    },
    Arena {
        id: "buckskin", name: "Buckskin Arrowhead", kind: "Wetland",
        about: "A huge arrowhead, low over the swamp. Two long straights and two very sharp corners.",
        center: Some([-4000.0, 860.0]), circuit: true, open: true, radius: 3.5,
        gates: &[
            (0.0, 160.0, 3.0), (60.0, 70.0, 3.0), (125.0, -20.0, 3.0), (170.0, -120.0, 4.0), (80.0, -95.0, 3.0), (0.0, -55.0, 4.0),
            (-80.0, -95.0, 3.0), (-170.0, -120.0, 4.0), (-125.0, -20.0, 3.0), (-60.0, 70.0, 3.0),
        ],
    },
    Arena {
        id: "drag", name: "Runway Drag", kind: "Speed",
        about: "A drag strip at the airport with a chicane to spoil it. Full throttle, then brake.",
        center: Some([-1650.0, -550.0]), circuit: true, open: true, radius: 4.0,
        gates: &[
            (-120.0, -35.0, 3.0), (-10.0, -35.0, 3.0), (50.0, -8.0, 4.0), (110.0, -35.0, 3.0), (175.0, -35.0, 3.0), (205.0, 0.0, 6.0),
            (170.0, 35.0, 3.0), (70.0, 35.0, 3.0), (-50.0, 35.0, 3.0), (-165.0, 35.0, 3.0), (-195.0, 0.0, 6.0),
        ],
    },
    Arena {
        id: "trefoil", name: "Ocean Beach Trefoil", kind: "Coast",
        about: "Three loops like a clover leaf, two on the sand and one out over the sea. Always turning.",
        center: Some([2205.0, 632.0]), circuit: true, open: false, radius: 3.5,
        gates: &[
            // The western half lies on the sand that Ocean Beach Slalom uses, known to be free. East of it is water.
            (-50.0, 0.0, 5.0), (-74.0, -43.0, 4.0), (-60.0, -104.0, 4.0), (0.0, -85.0, 4.0), (25.0, -43.0, 5.0), (74.0, -43.0, 4.0),
            (120.0, 0.0, 4.0), (74.0, 43.0, 4.0), (25.0, 43.0, 5.0), (0.0, 85.0, 4.0), (-60.0, 104.0, 4.0), (-74.0, 43.0, 4.0),
        ],
    },
    Arena {
        id: "sawmill", name: "Moreau Sawmill Maze", kind: "Industrial",
        about: "Short legs and tight turns at the sawmill. Made for small drones.",
        center: Some([-3520.0, 7559.0]), circuit: true, open: false, radius: 2.5,
        gates: &[
            (-45.0, -40.0, 4.0), (-45.0, 0.0, 4.0), (-45.0, 40.0, 5.0), (-20.0, 55.0, 5.0), (-10.0, 20.0, 4.0), (-10.0, -20.0, 4.0),
            (10.0, -48.0, 5.0), (25.0, -20.0, 4.0), (25.0, 20.0, 4.0), (42.0, 50.0, 5.0), (60.0, 20.0, 4.0), (60.0, -25.0, 4.0),
            (45.0, -60.0, 5.0), (5.0, -78.0, 5.0), (-30.0, -70.0, 4.0),
        ],
    },
    Arena {
        id: "eight", name: "Around me: figure eight", kind: "Anywhere",
        about: "A figure eight set up where your character stands. Works in any open place.",
        center: None, circuit: true, open: false, radius: 3.0,
        gates: &[
            (20.0, 18.0, 3.0), (48.0, 14.0, 4.0), (48.0, -14.0, 3.0), (20.0, -18.0, 3.0), (-20.0, 18.0, 3.0), (-48.0, 14.0, 4.0),
            (-48.0, -14.0, 3.0), (-20.0, -18.0, 3.0),
        ],
    },
];

pub const NAMES: [&str; 9] = [
    "Ocean Beach Slalom", "Little Cuba Climb", "Downtown Rooftops", "Kalaga Crossover", "Buckskin Arrowhead", "Runway Drag", "Ocean Beach Trefoil", "Moreau Sawmill Maze", "Around me: figure eight",
];
/// What the gates look like: the game's own ring, or a shape FPVI draws.
pub const GATES: [&str; 6] = ["Game", "Square", "Ring", "Hexagon", "Diamond", "Arch"];

/// The corners of gate shape `shape` for a radius of 1, counterclockwise. The game's own counts as a square.
pub fn outline(shape: i32) -> Vec<[f32; 2]> {
    let round = |n: usize, r: f32| (0..n).map(|i| (i as f32 * std::f32::consts::TAU / n as f32).sin_cos()).map(|(s, c)| [c * r, s * r]).collect();
    match shape {
        2 => round(24, 1.1),
        3 => round(6, 1.15),
        4 => round(4, 1.35),
        5 => (0..=12).map(|i| (i as f32 * std::f32::consts::PI / 12.0).sin_cos()).map(|(s, c)| [c, s]).chain([[-1.0, -1.0], [1.0, -1.0]]).collect(),
        _ => vec![[1.0, 1.0], [-1.0, 1.0], [-1.0, -1.0], [1.0, -1.0]],
    }
}

/// Radius of the small rings a shape is strung from, against the gate's own.
pub const BEAD: f32 = 0.25;

/// Where the small rings of a shape stand, around its opening. None: one big ring is the shape.
pub fn beads(shape: i32) -> Option<Vec<[f32; 2]>> {
    if !(1..GATES.len() as i32).contains(&shape) || shape == 2 {
        return None;
    }
    let p: Vec<[f32; 2]> = outline(shape).iter().map(|q| q.map(|v| v * (1.0 + BEAD * 0.8))).collect();
    let n = p.len();
    let sub = |a: [f32; 2], b: [f32; 2]| [a[0] - b[0], a[1] - b[1]];
    let len = |a: [f32; 2]| a[0].hypot(a[1]);
    // From one sharp corner to the next, so every corner gets a ring and curves are followed.
    let sharp: Vec<usize> = (0..n)
        .filter(|&i| {
            let (u, v) = (sub(p[i], p[(i + n - 1) % n]), sub(p[(i + 1) % n], p[i]));
            (u[0] * v[0] + u[1] * v[1]) / (len(u) * len(v)) < 0.8
        })
        .collect();
    let mut out = Vec::new();
    for (k, &from) in sharp.iter().enumerate() {
        let to = sharp[(k + 1) % sharp.len()] + if k + 1 == sharp.len() { n } else { 0 };
        let total: f32 = (from..to).map(|i| len(sub(p[(i + 1) % n], p[i % n]))).sum();
        let steps = (total / (BEAD * 2.2)).round().max(1.0) as usize;
        let mut i = from;
        let mut before = 0.0;
        for s in 0..steps {
            let at = total * s as f32 / steps as f32;
            loop {
                let l = len(sub(p[(i + 1) % n], p[i % n]));
                if at <= before + l || i + 1 >= to {
                    let (a, b, t) = (p[i % n], p[(i + 1) % n], ((at - before) / l).clamp(0.0, 1.0));
                    out.push([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]);
                    break;
                }
                before += l;
                i += 1;
            }
        }
    }
    Some(out)
}

/// Is (`x`, `y`) in the opening, with a tenth to spare?
pub fn through(shape: i32, x: f32, y: f32) -> bool {
    let p = outline(shape);
    (0..p.len()).all(|i| {
        let (a, b) = (p[i].map(|v| v * 1.1), p[(i + 1) % p.len()].map(|v| v * 1.1));
        (b[0] - a[0]) * (y - a[1]) - (b[1] - a[1]) * (x - a[0]) >= 0.0
    })
}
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
    /// To the right and up, in the plane of the gate.
    fn axes(&self) -> (V3, V3) {
        let side = unit([self.dir[1], -self.dir[0], 0.0]);
        (side, [side[1] * self.dir[2], -side[0] * self.dir[2], side[0] * self.dir[1] - side[1] * self.dir[0]])
    }

    /// The point `x` metres right and `y` up from the middle, seen on the way in.
    pub fn at(&self, x: f32, y: f32) -> V3 {
        let (side, up) = self.axes();
        [0, 1, 2].map(|i| self.pos[i] + side[i] * x + up[i] * y)
    }
}

/// Where the gates of `a` go: x, y and how far above the ground.
pub fn places(a: &Arena, here: [f32; 2]) -> Vec<V3> {
    let c = a.center.unwrap_or(here);
    a.gates.iter().map(|(x, y, h)| [c[0] + x, c[1] + y, *h]).collect()
}

/// Steeper than this between two gates and the lower one is raised.
const STEEP: f32 = 0.6;

/// Pairs of neighbours, the last with the first on a circuit.
pub fn legs(n: usize, circuit: bool) -> impl Iterator<Item = (usize, usize)> {
    (0..if circuit { n } else { n.saturating_sub(1) }).map(move |i| (i, (i + 1) % n))
}

/// Raises gates that lie in a hole between their neighbours.
pub fn ease(pos: &mut [V3], circuit: bool) {
    for _ in 0..pos.len() {
        for (a, b) in legs(pos.len(), circuit) {
            let far = (pos[a][0] - pos[b][0]).hypot(pos[a][1] - pos[b][1]);
            let (low, high) = if pos[a][2] < pos[b][2] { (a, b) } else { (b, a) };
            pos[low][2] = pos[low][2].max(pos[high][2] - far * STEEP);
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

/// How far before its gate a race starts, in metres.
pub const RUN_UP: f32 = 10.0;

/// Where the drone would wait to start through `g`.
pub fn launch_place(g: &Gate) -> [f32; 2] {
    let l = g.dir[0].hypot(g.dir[1]).max(0.1);
    [g.pos[0] - g.dir[0] / l * RUN_UP, g.pos[1] - g.dir[1] / l * RUN_UP]
}

/// The place to start through one gate, as measured.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Launch {
    /// Solid ground above the water, and in the open.
    pub dry: bool,
    /// Nothing between it and the gate.
    pub clear: bool,
    /// How far the gate is above it.
    pub climb: f32,
}

/// Which gate a circuit starts with: the first one when the drone can stand there, else the best dry one.
pub fn first_gate(all: &[Launch]) -> usize {
    if all.first().is_none_or(|l| l.dry) {
        return 0;
    }
    let cost = |l: &Launch| l.climb.abs() + if l.clear { 0.0 } else { 1000.0 };
    (0..all.len()).filter(|&i| all[i].dry).min_by(|&a, &b| cost(&all[a]).total_cmp(&cost(&all[b]))).unwrap_or(0)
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
        let (side, up) = g.axes();
        let shape = crate::settings::GATES.load(std::sync::atomic::Ordering::Relaxed);
        if !through(shape, dot(off, side) / g.radius, dot(off, up) / g.radius) {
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
        let mut pos = places(a, [0.0, 0.0]);
        ease(&mut pos, a.circuit);
        aim(&pos, a.circuit, a.radius)
    }

    #[test]
    fn a_race_does_not_start_in_the_water_when_there_is_land() {
        let l = |dry, clear, climb| Launch { dry, clear, climb };
        let sea = l(false, true, 4.0);
        assert_eq!(first_gate(&[l(true, false, 30.0), l(true, true, 3.0)]), 0); // it stands: leave it
        assert_eq!(first_gate(&[sea, l(true, false, 3.0), l(true, true, 9.0), l(true, true, 4.0)]), 3);
        assert_eq!(first_gate(&[sea, l(true, false, 3.0), sea]), 1);
        assert_eq!((first_gate(&[sea, sea]), first_gate(&[])), (0, 0));
        let g = aim(&[[0.0, 0.0, 5.0], [0.0, 50.0, 20.0]], false, 3.0)[0];
        assert_eq!(launch_place(&g), [0.0, -RUN_UP]);
    }

    #[test]
    fn arenas_are_sound() {
        for (a, name) in ARENAS.iter().zip(NAMES) {
            assert_eq!(a.name, name);
            assert_eq!(index_of(a.id).map(|i| ARENAS[i].name), Some(name));
            assert!((6..=20).contains(&a.gates.len()));
            let p = places(a, [0.0, 0.0]);
            for (i, j) in legs(p.len(), a.circuit) {
                let d = (p[i][0] - p[j][0]).hypot(p[i][1] - p[j][1]);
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
        ease(&mut p, false);
        assert!((p[1][2] - 38.0).abs() < 1e-3);
        // a wall 12 m high in the way
        let mut p = [[0.0, 0.0, 3.0], [40.0, 0.0, 3.0]];
        lift_leg(&mut p, 0, 1, &mut |a, b| (a[2] + b[2]) / 2.0 > 12.0);
        assert!((p[0][2] + p[1][2]) / 2.0 > 12.0 && (p[0][2] - p[1][2]).abs() < 4.0);
    }

    #[test]
    fn the_gate_is_square_and_faces_the_course() {
        let g = Gate { pos: [1.0, 2.0, 3.0], dir: unit([1.0, 1.0, 0.3]), radius: 2.0 };
        for (x, y) in [(2.0, 2.0), (-2.0, 2.0), (2.0, -2.0), (0.5, 0.0)] {
            let d = sub(g.at(x, y), g.pos);
            assert!((dot(d, d) - x * x - y * y).abs() < 1e-3 && dot(d, g.dir).abs() < 1e-3);
        }
        assert!(g.at(0.0, 2.0)[2] > g.pos[2]);
        // Through a corner counts, just outside it does not.
        for (x, want) in [(1.9, Event::Start), (2.4, Event::None)] {
            let mut r = Race::new(0, vec![g, g], true, 1, None);
            let p = g.at(x, 1.9);
            r.update([0, 1, 2].map(|i| p[i] - g.dir[i]), 0.0);
            assert_eq!(r.update([0, 1, 2].map(|i| p[i] + g.dir[i]), 0.1), want);
        }
    }

    #[test]
    fn every_gate_shape_counts_what_it_shows() {
        for shape in 0..GATES.len() as i32 {
            assert!(through(shape, 0.0, 0.0) && !through(shape, 1.6, 0.0) && !through(shape, 0.0, -1.6), "{shape}");
            assert!(outline(shape).iter().all(|p| through(shape, p[0], p[1])), "{shape}");
        }
        // Past the slanted side of a diamond is a miss, in the corner of a square it is not.
        assert!(through(1, 0.95, 0.95) && !through(4, 0.95, 0.95) && !through(2, 0.95, 0.95) && !through(5, 0.95, 0.95));
        assert!(through(5, 0.95, -0.95));
    }

    #[test]
    fn small_rings_stand_around_the_opening_without_touching() {
        for shape in 0..GATES.len() as i32 {
            let Some(b) = beads(shape) else { assert!(shape == 0 || shape == 2); continue };
            assert!((8..=18).contains(&b.len()), "{shape}: {}", b.len());
            for (i, p) in b.iter().enumerate() {
                let near = b.iter().enumerate().filter(|(j, _)| *j != i).map(|(_, q)| (p[0] - q[0]).hypot(p[1] - q[1])).fold(9.0, f32::min);
                assert!((BEAD * 1.8..BEAD * 2.8).contains(&near), "{shape} ring {i}: {near}");
                // The middle of each lies on or outside the frame.
                assert!(!through(shape, p[0], p[1]), "{shape} ring {i}");
            }
        }
    }

    #[test]
    fn clocks_and_best_times() {
        assert_eq!((clock(62.344), clock(0.0), clock(59.999)), ("1:02.34".into(), "0:00.00".into(), "1:00.00".into()));
        assert_eq!(read_best("beach = 31.5\nkeys = x\n", "beach"), Some(31.5));
        assert_eq!((read_best("keys = x", "keys"), read_best("", "keys")), (None, None));
    }
}
