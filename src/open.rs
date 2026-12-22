//! Finds an open place for a race course: a grid of measured heights, trees, water and walls, and the
//! shift and turn that lead the course round them. No game calls here; `game/modes.rs` measures.

/// Metres between two measured points.
pub const CELL: f32 = 10.0;
/// Points along one side.
pub const SIDE: usize = 56;
/// The course may move this far.
const REACH: f32 = 150.0;
const TURNS: usize = 12;
/// Steeper than this from one point to the next is a wall or the edge of a roof.
const STEP: f32 = 5.0;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Spot {
    pub ground: Option<f32>,
    pub water: bool,
    /// Something stands here or hangs over it.
    pub blocked: bool,
}

#[derive(Clone, Debug)]
pub struct Field {
    /// The first point.
    corner: [f32; 2],
    pub spots: Vec<Spot>,
}

/// Where a course goes: moved, then turned about its centre, starting at gate `first`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub shift: [f32; 2],
    pub turn: f32,
    pub first: usize,
    /// The part of the way that is not free, 0 to 1.
    pub bad: f32,
    /// Whether the start is in the open.
    pub start: bool,
}

impl Place {
    /// `p`, metres from the centre, where it goes.
    pub fn put(&self, p: [f32; 2]) -> [f32; 2] {
        let (s, c) = self.turn.sin_cos();
        [p[0] * c - p[1] * s + self.shift[0], p[0] * s + p[1] * c + self.shift[1]]
    }
}

impl Field {
    pub fn new(center: [f32; 2]) -> Self {
        let half = (SIDE - 1) as f32 * CELL / 2.0;
        Field { corner: [center[0] - half, center[1] - half], spots: vec![Spot::default(); SIDE * SIDE] }
    }

    pub fn at(&self, i: usize) -> [f32; 2] {
        [self.corner[0] + (i % SIDE) as f32 * CELL, self.corner[1] + (i / SIDE) as f32 * CELL]
    }

    /// All points, the ones in the middle first.
    pub fn order() -> Vec<usize> {
        let mid = (SIDE as i32 - 1) / 2;
        let far = |i: &usize| ((i % SIDE) as i32 - mid).pow(2) + ((i / SIDE) as i32 - mid).pow(2);
        let mut all: Vec<usize> = (0..SIDE * SIDE).collect();
        all.sort_by_key(far);
        all
    }

    fn index(&self, p: [f32; 2]) -> Option<usize> {
        let (x, y) = (((p[0] - self.corner[0]) / CELL).round(), ((p[1] - self.corner[1]) / CELL).round());
        let ok = |v: f32| v >= 0.0 && v < SIDE as f32;
        (ok(x) && ok(y)).then(|| y as usize * SIDE + x as usize)
    }

    /// The points round point `i`, for lines from it. Every pair comes once.
    pub fn around(i: usize) -> impl Iterator<Item = usize> {
        let (x, y) = ((i % SIDE) as i32, (i / SIDE) as i32);
        [(1, 0), (0, 1), (1, 1), (-1, 1), (2, 1), (1, 2), (-1, 2), (-2, 1)].into_iter().filter_map(move |(dx, dy)| {
            let (x, y) = (x + dx, y + dy);
            ((0..SIDE as i32).contains(&x) && (0..SIDE as i32).contains(&y)).then_some(y as usize * SIDE + x as usize)
        })
    }

    /// How bad each point is for flying past: 0 free, 1 in the way. Water is free, but nothing to crash into gladly.
    fn costs(&self) -> Vec<f32> {
        let mut bad: Vec<bool> = self.spots.iter().map(|s| s.blocked || s.ground.is_none()).collect();
        for i in 0..self.spots.len() {
            for j in [(i % SIDE + 1 < SIDE).then_some(i + 1), (i / SIDE + 1 < SIDE).then_some(i + SIDE)].into_iter().flatten() {
                if let (Some(a), Some(b)) = (self.spots[i].ground, self.spots[j].ground) {
                    if (a - b).abs() > STEP {
                        bad[i] = true;
                        bad[j] = true;
                    }
                }
            }
        }
        // Trees are wider than a point: their neighbours are half bad.
        (0..bad.len())
            .map(|i| {
                let near = [(i % SIDE > 0).then(|| i - 1), (i % SIDE + 1 < SIDE).then_some(i + 1), i.checked_sub(SIDE), (i + SIDE < bad.len()).then_some(i + SIDE)];
                if bad[i] {
                    1.0
                } else if near.into_iter().flatten().any(|j| bad[j]) {
                    0.4
                } else if self.spots[i].water {
                    0.3
                } else {
                    0.0
                }
            })
            .collect()
    }

    /// The best place for a circuit through `gates` (metres from `center`). Stays put when that is free.
    pub fn fit(&self, center: [f32; 2], gates: &[[f32; 2]], run_up: f32) -> Place {
        let cost = self.costs();
        let of = |p: [f32; 2]| self.index([p[0] + center[0], p[1] + center[1]]).map_or(1.0, |i| cost[i]);
        let free = |p: [f32; 2]| self.index([p[0] + center[0], p[1] + center[1]]).is_some_and(|i| cost[i] == 0.0);
        let n = gates.len();
        // Every 5 m along the way, and once more at the gates.
        let mut way: Vec<[f32; 2]> = gates.to_vec();
        let mut launch = Vec::new();
        for i in 0..n {
            let (a, b, z) = (gates[i], gates[(i + 1) % n], gates[(i + n - 1) % n]);
            let steps = ((b[0] - a[0]).hypot(b[1] - a[1]) / 5.0).ceil().max(1.0);
            way.extend((0..steps as usize).map(|k| k as f32 / steps).map(|t| [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]));
            // As `race::aim` points the gate.
            let unit = |u: [f32; 2]| u.map(|v| v / u[0].hypot(u[1]).max(1e-3));
            let (u, v) = (unit([a[0] - z[0], a[1] - z[1]]), unit([b[0] - a[0], b[1] - a[1]]));
            let d = unit([u[0] + v[0], u[1] + v[1]]);
            launch.push([a[0] - d[0] * run_up, a[1] - d[1] * run_up]);
        }
        let steps = (REACH / CELL) as i32;
        let mut best: Option<(f32, Place)> = None;
        for turn in 0..TURNS {
            let turn = turn as f32 * std::f32::consts::TAU / TURNS as f32;
            for sy in -steps..=steps {
                for sx in -steps..=steps {
                    let shift = [sx as f32 * CELL, sy as f32 * CELL];
                    let mut place = Place { shift, turn, first: 0, bad: 0.0, start: false };
                    // Near and unturned when it makes no difference.
                    let mut total = shift[0].hypot(shift[1]) / REACH * 0.04 + if turn == 0.0 { 0.0 } else { 0.01 };
                    if best.is_some_and(|(b, _)| total >= b) {
                        continue;
                    }
                    place.bad = way.iter().map(|&p| of(place.put(p))).sum::<f32>() / way.len() as f32;
                    total += place.bad;
                    if best.is_some_and(|(b, _)| total >= b) {
                        continue;
                    }
                    // Room all round the start, not just at it.
                    let room = |p: [f32; 2]| [[0.0, 0.0], [CELL, 0.0], [-CELL, 0.0], [0.0, CELL], [0.0, -CELL]].iter().all(|d| free([p[0] + d[0], p[1] + d[1]]));
                    match (0..n).find(|&i| room(place.put(launch[i])) && free(place.put(gates[i]))) {
                        Some(i) => (place.first, place.start) = (i, true),
                        None => total += 1.0,
                    }
                    if best.is_none_or(|(b, _)| total < b) {
                        best = Some((total, place));
                    }
                }
            }
        }
        best.map_or(Place { shift: [0.0; 2], turn: 0.0, first: 0, bad: 1.0, start: false }, |b| b.1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const C: [f32; 2] = [0.0, 0.0];

    fn course() -> Vec<[f32; 2]> {
        crate::race::ARENAS.iter().find(|a| a.id == "trefoil").unwrap().gates.iter().map(|g| [g.0, g.1]).collect()
    }

    fn field(f: impl Fn(f32, f32) -> Spot) -> Field {
        let mut g = Field::new(C);
        for i in 0..g.spots.len() {
            let [x, y] = g.at(i);
            g.spots[i] = f(x - C[0], y - C[1]);
        }
        g
    }

    #[test]
    fn a_free_course_stays_where_it_is() {
        let p = field(|_, _| Spot { ground: Some(2.0), ..Default::default() }).fit(C, &course(), 10.0);
        assert_eq!(p, Place { shift: [0.0; 2], turn: 0.0, first: 0, bad: 0.0, start: true });
    }

    #[test]
    fn the_course_leaves_the_trees_for_the_clearing() {
        // Trees everywhere but for a clearing of 250 m to the north-east.
        let clear = |x: f32, y: f32| (x - 110.0).abs() < 130.0 && (y - 120.0).abs() < 130.0;
        let g = field(|x, y| Spot { ground: Some(2.0), water: false, blocked: !clear(x, y) });
        let p = g.fit(C, &course(), 10.0);
        assert!(p.start && p.bad < 0.02, "{p:?}");
        assert!(course().iter().all(|&q| { let q = p.put(q); clear(q[0], q[1]) }), "{p:?}");
    }

    #[test]
    fn the_start_is_on_land_and_in_the_open_even_when_the_rest_is_not() {
        // Sea in the east, a street 40 m wide, woods around it.
        let g = field(|x, y| Spot { ground: Some(1.0), water: x > 90.0, blocked: x < 90.0 && (y - 20.0).abs() > 25.0 });
        let p = g.fit(C, &course(), 10.0);
        assert!(p.start && p.bad < 0.5, "{p:?}");
        let q = p.put(course()[p.first]);
        assert!(q[0] < 90.0 && (q[1] - 20.0).abs() < 25.0, "{q:?}");
        // Nothing loaded: no start, no panic.
        assert!(!Field::new(C).fit(C, &course(), 10.0).start);
    }

    #[test]
    fn roofs_count_as_walls_at_their_edges() {
        let g = field(|x, y| Spot { ground: Some(if x.abs() < 60.0 && y.abs() < 60.0 { 20.0 } else { 2.0 }), ..Default::default() });
        assert!(g.costs().iter().filter(|c| **c == 1.0).count() > 60);
    }
}
