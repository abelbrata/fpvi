//! The two games on top of flying: racing (arenas, gates, times) and kamikaze (charge, target, blast).

use super::*;
use crate::marker::{self, Look};
use crate::open::{Field, Spot};
use crate::race::{self, Event, Race};
use crate::strike::{self, Fuse, Hit};
use std::sync::RwLock;
use std::sync::atomic::AtomicBool;

/// The drone waits: its start is still loading, or it has just blown up.
pub(super) static HOLD: AtomicBool = AtomicBool::new(false);
/// An unseen platform the drone can stand on: x, y, z and radius. For starts over water and at a gate in the air.
static PAD: RwLock<Option<[f32; 4]>> = RwLock::new(None);

/// How far along a ray the platform is.
pub(super) fn pad_hit(o: [f32; 3], d: [f32; 3], max: f32) -> Option<f32> {
    let p = (*PAD.read().ok()?)?;
    if d[2] >= -1e-4 || o[2] < p[2] {
        return None;
    }
    let t = (p[2] - o[2]) / d[2];
    let (x, y) = (o[0] + d[0] * t - p[0], o[1] + d[1] * t - p[1]);
    (t <= max && x.hypot(y) <= p[3]).then_some(t)
}

fn set_pad(p: Option<[f32; 4]>) {
    if let Ok(mut g) = PAD.write() {
        *g = p;
    }
}

struct Mark {
    gate: usize,
    shape: i32,
    /// The game's rings it is made of; none when it had none left for the gate after the next.
    ids: Vec<i32>,
    look: Look,
    /// Passed: taken away at this time.
    until: Option<Instant>,
}

impl Mark {
    fn remove(&self, h: &Hook) {
        self.ids.iter().for_each(|&id| marker::remove(h, id));
    }
    fn set_look(&self, h: &Hook, look: Look) {
        self.ids.iter().for_each(|&id| marker::set_look(h, id, look));
    }
}

/// The race of this flight and the gates the game shows for it.
pub struct Course {
    race: Race,
    marks: Vec<Mark>,
    /// The game would not show a gate: FPVI draws them.
    refused: bool,
}

/// About where the sea is. Ground this low is its bed, whether or not the game tells of water there.
const SEA: f32 = 0.0;

/// Can a drone stand there? `water` is only given when it is above the ground.
fn is_dry(solid: Option<f32>, water: Option<f32>) -> bool {
    water.is_none() && solid.is_some_and(|z| z > SEA + 0.4)
}

/// Can a drone take off from `p`? Nothing overhead, and no trunk, pole or wall within 14 m.
fn roomy(h: &Hook, p: [f32; 3], ped: Entity) -> bool {
    const FAR: f32 = 14.0;
    let up = |z: f32| [p[0], p[1], p[2] + z];
    nat::leaf_probe(h, up(40.0), up(1.0), ped).is_none()
        && (0..40).all(|i| {
            let (s, c) = (i as f32 * std::f32::consts::TAU / 40.0).sin_cos();
            // The higher ones pass over a gentle slope.
            [(1.2, 2.2), (3.0, 5.0)].iter().all(|&(a, b)| nat::leaf_probe(h, up(a), [p[0] + c * FAR, p[1] + s * FAR, p[2] + b], ped).is_none())
        })
}

/// Measuring the surroundings of a course, point by point.
struct Scan {
    field: Field,
    /// From the middle outwards.
    order: Vec<usize>,
    /// The next point of the order, over and over until all have ground.
    i: usize,
    /// Every point was tried at least once.
    round: bool,
    /// Ground first, then what stands between the points.
    walls: bool,
    started: Instant,
    /// The middle of the course has ground.
    loaded: Option<Instant>,
    leaves: usize,
}

/// Measuring takes this much of a frame, in seconds. The loading screen is up.
const SCAN_BUDGET: f32 = 0.012;
/// The rest of the surroundings may take this long to load after the middle.
const SCAN_PATIENCE: f32 = 4.0;

impl Scan {
    /// One frame. True when done.
    fn tick(&mut self, h: &Hook, c: [f32; 2], ped: Entity) -> bool {
        nat::set_focus(h, [c[0], c[1], 40.0], [0.0; 3]);
        nat::request_collision(h, [c[0], c[1], 40.0]);
        let t = Instant::now();
        let busy = || t.elapsed().as_secs_f32() < SCAN_BUDGET;
        if self.loaded.is_none() {
            if nat::line_probe(h, [c[0], c[1], 900.0], [c[0], c[1], -60.0], ped).is_some() {
                self.loaded = Some(t);
            }
            return self.started.elapsed().as_secs_f32() > spawn::STREAM_TIMEOUT;
        }
        let n = self.field.spots.len();
        let late = self.round && self.loaded.is_some_and(|l| l.elapsed().as_secs_f32() > SCAN_PATIENCE);
        if !self.walls {
            for _ in 0..if late { 0 } else { n } {
                let i = self.order[self.i];
                self.i = (self.i + 1) % n;
                self.round |= self.i == 0;
                if self.field.spots[i].ground.is_none() {
                    let [x, y] = self.field.at(i);
                    let down = |leaves: bool| if leaves { nat::leaf_probe(h, [x, y, 900.0], [x, y, -60.0], ped) } else { nat::line_probe(h, [x, y, 900.0], [x, y, -60.0], ped) }.map(|g| g.end[2]);
                    if let Some(z) = down(false) {
                        let leaves = down(true).is_some_and(|top| top > z + 1.0);
                        self.leaves += leaves as usize;
                        let water = nat::water_height(h, [x, y, 60.0]).filter(|w| *w > z);
                        self.field.spots[i] = Spot { ground: Some(z), water: !is_dry(Some(z), water), blocked: leaves };
                    }
                }
                if !busy() {
                    return false;
                }
            }
            // Every point was tried in this frame, or it takes too long.
            if !late && self.field.spots.iter().any(|s| s.ground.is_none()) {
                return false;
            }
            (self.walls, self.i) = (true, 0);
        }
        // Trunks, poles and walls. The game hardly tells of leaves, so trees are known by their trunks.
        while self.i < n {
            let i = self.i;
            self.i += 1;
            for j in Field::around(i) {
                let (a, b) = (self.field.at(i), self.field.at(j));
                if let (Some(za), Some(zb)) = (self.field.spots[i].ground, self.field.spots[j].ground) {
                    if nat::leaf_probe(h, [a[0], a[1], za + 1.8], [b[0], b[1], zb + 1.8], ped).is_some() {
                        self.field.spots[i].blocked = true;
                        self.field.spots[j].blocked = true;
                    }
                }
            }
            if !busy() {
                return false;
            }
        }
        true
    }
}

/// Measuring the ground for a course, gate by gate.
pub struct Survey {
    arena: usize,
    pos: Vec<[f32; 3]>,
    /// Looking for an open place first.
    scan: Option<Scan>,
    /// The gate being measured, then the leg being checked.
    i: usize,
    legs: bool,
    /// The place to start through each gate.
    launch: Vec<race::Launch>,
    ground: Option<f32>,
    waited: f32,
    last: Instant,
}

impl Survey {
    pub(super) fn arena(&self) -> usize {
        self.arena
    }
}

/// Kamikaze mode between flights: the score, and which target is next.
#[derive(Default)]
pub struct Strike {
    fuse: Fuse,
    target: Option<(Entity, [f32; 3], strike::Kind)>,
    looked: Option<Instant>,
    /// How far the last one was when it was picked.
    last: Option<f32>,
    hits: u32,
    runs: u32,
    switch: bool,
}

pub(super) struct Boom {
    since: Instant,
    cam: [f32; 3],
    at: [f32; 3],
    hit: Hit,
}

fn unit(v: [f32; 3]) -> [f32; 3] {
    let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt().max(1e-4);
    v.map(|x| x / l)
}

/// A level camera at `from` looking at `to`.
fn look_at(from: [f32; 3], to: [f32; 3]) -> Camera {
    let f = unit([to[0] - from[0], to[1] - from[1], to[2] - from[2]]);
    let r = unit([f[1], -f[0], 0.0]);
    let up = [r[1] * f[2], -r[0] * f[2], r[0] * f[1] - r[1] * f[0]];
    let mut c: Camera = unsafe { std::mem::zeroed() };
    (c.position, c.forward, c.right, c.up, c.fov_y_degrees) = (from, f, r, up, 60.0);
    c
}

impl Game {
    // ---- racing -------------------------------------------------------------------------------

    pub(super) fn racing(&self) -> bool {
        self.course.grab().is_some()
    }

    fn best_file(&self) -> std::path::PathBuf {
        self.mod_dir.join("best-laps.txt")
    }

    pub(super) fn best_of(&self, arena: i32) -> Option<f64> {
        race::read_best(&std::fs::read_to_string(self.best_file()).unwrap_or_default(), race::arena(arena).id)
    }

    fn save_best(&self, arena: usize, t: f64) {
        let old = std::fs::read_to_string(self.best_file()).unwrap_or_else(|_| "# FPVI: best lap per arena, in seconds\n".into());
        let new = crate::config::update_ini(&old, &[(race::ARENAS[arena].id.to_string(), format!("{t:.3}"))]);
        if let Err(e) = std::fs::write(self.best_file(), new) {
            log!("cannot save the best lap: {e}");
        }
    }

    /// Goes to the chosen arena: the map loads around each gate in turn, then the drone starts there.
    pub(super) fn start_race(&self, h: &Hook) {
        let ped = nat::player_ped(h);
        if !ped.valid() || nat::is_dead(h, ped) {
            h.notify("FPVI: wait until your character is back, then race");
            return;
        }
        if self.ensure_api(h).is_none() {
            return;
        }
        settings::STRIKE.store(false, Ordering::Relaxed);
        // Already in the air: that flight ends, and the player stays held for the next one.
        self.end_flight(h);
        let n = settings::ARENA.load(Ordering::Relaxed).clamp(0, race::ARENAS.len() as i32 - 1) as usize;
        let a = &race::ARENAS[n];
        let p = nat::entity_coords(h, ped);
        IGNORE_A.store(ped.0, Ordering::Relaxed);
        IGNORE_B.store(ped.1, Ordering::Relaxed);
        hold(h, ped, nat::vehicle_of(h, ped), true);
        let survey = Survey {
            arena: n,
            // Heights still to be measured start as the wanted distance above the ground.
            pos: race::places(a, [p[0], p[1]]),
            scan: a.center.filter(|_| a.open).map(|c| Scan { field: Field::new(c), order: Field::order(), i: 0, round: false, walls: false, started: Instant::now(), loaded: None, leaves: 0 }),
            i: 0,
            legs: false,
            launch: Vec::new(),
            ground: a.center.is_none().then_some(p[2] - 1.0),
            waited: 0.0,
            last: Instant::now(),
        };
        *self.pending.grab() = Some(Pending::Race(survey));
        BUSY.store(true, Ordering::Release);
        log!("race: loading {}", a.name);
    }

    /// One frame of measuring. None while it goes on, else whether the course could be laid out.
    pub(super) fn survey_tick(&self, h: &Hook, s: &mut Survey, ped: Entity) -> Option<Option<(Point, Vec<race::Gate>)>> {
        let a = &race::ARENAS[s.arena];
        let n = s.pos.len();
        s.waited += s.last.elapsed().as_secs_f32().min(0.25);
        s.last = Instant::now();
        let ui = Ui::new(h);
        let done = if s.legs { n + s.i } else { s.i };
        screens::draw_loading(&ui, a.name, done as f32 / (2 * n) as f32);
        if let (Some(scan), Some(c)) = (s.scan.as_mut(), a.center) {
            if !scan.tick(h, c, ped) {
                return None;
            }
            let gates: Vec<[f32; 2]> = a.gates.iter().map(|g| [g.0, g.1]).collect();
            let place = scan.field.fit(c, &gates, race::RUN_UP);
            let count = |f: fn(&Spot) -> bool| scan.field.spots.iter().filter(|s| f(s)).count();
            log!(
                "race: looked around in {:.1} s: {} points, {} unknown, {} water, {} blocked ({} by leaves); {place:?}",
                scan.started.elapsed().as_secs_f32(), scan.field.spots.len(), count(|s| s.ground.is_none()), count(|s| s.water), count(|s| s.blocked), scan.leaves
            );
            for (p, g) in s.pos.iter_mut().zip(&gates) {
                let q = place.put(*g);
                (p[0], p[1]) = (c[0] + q[0], c[1] + q[1]);
            }
            s.pos.rotate_left(place.first);
            s.scan = None;
            s.waited = 0.0;
        }
        // The first place loads from far away, its neighbours come with it.
        let patience = if s.i == 0 && !s.legs { spawn::STREAM_TIMEOUT } else { 2.5 };
        let ground = |x: f32, y: f32, top: f32| {
            let solid = nat::line_probe(h, [x, y, top], [x, y, -60.0], ped).map(|g| g.end[2]);
            let water = nat::water_height(h, [x, y, 60.0]).filter(|w| solid.is_none_or(|z| *w > z));
            (solid, water)
        };

        // Many gates in one frame once the map is there, but never a long one.
        for _ in 0..4 {
            if !s.legs {
                if s.i == n {
                    race::ease(&mut s.pos, a.circuit);
                    (s.legs, s.i, s.waited) = (true, 0, 0.0);
                    continue;
                }
                let [x, y, above] = s.pos[s.i];
                let near = s.ground.unwrap_or(40.0);
                nat::set_focus(h, [x, y, near + 5.0], [0.0; 3]);
                nat::request_collision(h, [x, y, near]);
                let (solid, water) = ground(x, y, 900.0);
                let late = s.waited >= patience;
                if solid.is_none() && !late {
                    return None;
                }
                let Some(z) = water.or(solid).or(s.ground) else {
                    log!("race: the map did not load at {x:.0} {y:.0}");
                    return Some(None);
                };
                if late {
                    log!("race: gate {} had no ground, using {z:.1}", s.i);
                }
                s.ground = Some(z);
                s.pos[s.i][2] = z + above;
                s.i += 1;
                s.waited = 0.0;
                continue;
            }
            let legs: Vec<(usize, usize)> = race::legs(n, a.circuit).collect();
            if let Some(&(p, q)) = legs.get(s.i) {
                let at = s.pos[p];
                nat::set_focus(h, at, [0.0; 3]);
                nat::request_collision(h, at);
                if ground(at[0], at[1], 900.0).0.is_none() && s.waited < patience {
                    return None;
                }
                let before = (s.pos[p][2], s.pos[q][2]);
                // Could the race start here?
                let g = race::aim(&s.pos, a.circuit, a.radius)[p];
                let [x, y] = race::launch_place(&g);
                let (solid, water) = ground(x, y, g.pos[2] + 8.0);
                let stand = solid.unwrap_or(-60.0);
                s.launch.push(race::Launch {
                    dry: is_dry(solid, water) && (!a.open || roomy(h, [x, y, stand], ped)),
                    clear: nat::leaf_probe(h, [x, y, stand + 1.0], g.pos, ped).is_none(),
                    climb: g.pos[2] - stand,
                });
                race::lift_leg(&mut s.pos, p, q, &mut |p, q| {
                    if !a.open {
                        return nat::line_probe(h, p, q, ped).is_none();
                    }
                    // Room for the whole gate, and no leaves in it.
                    let l = (q[0] - p[0]).hypot(q[1] - p[1]).max(0.1);
                    let side = [(q[1] - p[1]) / l * a.radius, (p[0] - q[0]) / l * a.radius];
                    [(0.0, 0.0), (1.0, 0.0), (-1.0, 0.0), (0.0, -0.6)].iter().all(|&(r, u)| {
                        let off = |v: [f32; 3]| [v[0] + side[0] * r, v[1] + side[1] * r, v[2] + a.radius * u];
                        nat::leaf_probe(h, off(p), off(q), ped).is_none()
                    })
                });
                if before != (s.pos[p][2], s.pos[q][2]) {
                    log!("race: gates {p} and {q} raised to {:.0} and {:.0}", s.pos[p][2], s.pos[q][2]);
                }
                s.i += 1;
                s.waited = 0.0;
                continue;
            }
            // Last, the launch place.
            if a.circuit && !s.launch.is_empty() {
                let first = race::first_gate(&s.launch);
                if first > 0 {
                    log!("race: water or trees at the start, so it starts at gate {first}");
                    s.pos.rotate_left(first);
                }
                s.launch.clear(); // once
            }
            let gates = race::aim(&s.pos, a.circuit, a.radius);
            let g = gates[0];
            let ([x, y], z) = (race::launch_place(&g), g.pos[2]);
            nat::set_focus(h, [x, y, z + 2.0], [0.0; 3]);
            nat::request_collision(h, [x, y, z]);
            let (solid, water) = ground(x, y, z + 8.0);
            if solid.is_none() && s.waited < spawn::STREAM_TIMEOUT {
                return None;
            }
            // Water does not carry a drone, and neither does ground that never loaded. Above the waves, then.
            let dry = is_dry(solid, water);
            let cramped = a.open && dry && !roomy(h, [x, y, solid.unwrap_or(z)], ped);
            if cramped {
                log!("race: no open ground to start from, so it starts in the air");
            }
            let stand = if cramped { z.max(solid.unwrap_or(z) + 12.0) } else if dry { solid.unwrap_or(z) } else { water.or(solid).map_or(z, |w| w.max(SEA) + 1.5) };
            log!("race: start on ground {solid:?}, water {water:?}");
            set_pad((!dry || cramped).then_some([x, y, stand + 0.05, 1.5]));
            let heading = spawn::heading_of([g.pos[0] - x, g.pos[1] - y, 0.0]).unwrap_or(0.0);
            log!("race: {} ready, start {x:.0} {y:.0} {stand:.1}, gates at {:?}", a.name, gates.iter().map(|g| g.pos.map(|v| v.round() as i32)).collect::<Vec<_>>());
            return Some(Some((Point { pos: [x, y, stand + 0.05], heading }, gates)));
        }
        None
    }

    pub(super) fn begin_race(&self, h: &Hook, arena: usize, gates: Vec<race::Gate>) {
        let a = &race::ARENAS[arena];
        let laps = race::LAPS[settings::LAPS.load(Ordering::Relaxed).clamp(0, race::LAPS.len() as i32 - 1) as usize];
        let race = Race::new(arena, gates, a.circuit, if a.circuit { laps } else { 1 }, self.best_of(arena as i32));
        *self.course.grab() = Some(Course { race, marks: Vec::new(), refused: false });
        h.notify("FPVI: arm, then fly through the next gate. R: last gate, K: stop");
    }

    /// Takes the gates away. The flight goes on (or is over already).
    pub(super) fn end_race(&self, h: &Hook) {
        set_pad(None);
        if let Some(c) = self.course.grab().take() {
            c.marks.iter().for_each(|m| m.remove(h));
            log!("race: over");
        }
    }

    /// Ends the race or the kamikaze run while the drone flies on. False when neither was on.
    pub(super) fn stop_mode(&self, h: &Hook) -> bool {
        let raced = self.racing();
        if raced {
            self.end_race(h);
            // R still goes back to the start line, which may be over water.
            if let Some(f) = FLIGHT.grab().as_ref() {
                set_pad(Some([f.spawn_pos[0], f.spawn_pos[1], f.spawn_pos[2], 1.5]));
            }
        }
        let struck = settings::STRIKE.swap(false, Ordering::Relaxed);
        if struck {
            log!("kamikaze: stopped");
        }
        raced || struck
    }

    /// Back on the start line with a fresh clock.
    pub(super) fn restart_race(&self, f: &Flight) {
        if let Some(c) = self.course.grab().as_mut() {
            c.race.restart();
            set_pad(Some([f.spawn_pos[0], f.spawn_pos[1], f.spawn_pos[2], 1.5]));
        }
    }

    /// Where R goes: just past the last gate while the clock runs. None: the start.
    pub(super) fn checkpoint(&self) -> Option<Point> {
        let mut g = self.course.grab();
        let r = &mut g.as_mut()?.race;
        let gate = r.gates[r.checkpoint()?];
        r.moved();
        let to = r.target()?.pos;
        let p = [gate.pos[0] + gate.dir[0] * 1.5, gate.pos[1] + gate.dir[1] * 1.5, gate.pos[2] - gate.radius * 0.6];
        set_pad(Some([p[0], p[1], p[2], 0.8]));
        Some(Point { pos: p, heading: spawn::heading_of([to[0] - p[0], to[1] - p[1], 0.0]).unwrap_or(0.0) })
    }

    pub(super) fn race_tick(&self, h: &Hook, frame: &Frame, cam: &Camera) {
        let mut g = self.course.grab();
        let Some(c) = g.as_mut() else { return };
        let t = frame.sim_time;
        // The platform is for starting: once the drone is off, nobody shall bump into it.
        if let Some(p) = PAD.read().ok().and_then(|p| *p) {
            if spawn::distance([p[0], p[1], p[2]], frame.position) > 6.0 {
                set_pad(None);
            }
        }
        let passed = c.race.next;
        let event = c.race.update(frame.position, t);
        match event {
            Event::None => {}
            Event::Start | Event::Gate => audio::beep(if event == Event::Start { 1320 } else { 880 }, 110),
            Event::Lap(time) | Event::Finish(time) => {
                audio::beep(if c.race.record { 1760 } else { 1100 }, 400);
                log!("race: {event:?} (lap or run {time:.2} s, record {})", c.race.record);
                if c.race.record {
                    if let Some(best) = c.race.best {
                        self.save_best(c.race.arena, best);
                    }
                }
            }
        }
        if event != Event::None {
            for m in c.marks.iter_mut().filter(|m| m.gate == passed && m.until.is_none()) {
                m.set_look(h, Look::Passed);
                m.until = Some(Instant::now() + std::time::Duration::from_secs(1));
            }
        }
        let game = self.show_gates(h, c);
        screens::draw_race(&Ui::new(h), &c.race, cam, t, !game, settings::HUD.load(Ordering::Relaxed));
    }

    /// Keeps the game's gates in step with the race. False when FPVI has to draw them.
    fn show_gates(&self, h: &Hook, c: &mut Course) -> bool {
        let shape = settings::GATES.load(Ordering::Relaxed);
        if c.refused {
            c.marks.drain(..).for_each(|m| m.remove(h));
            return false;
        }
        let n = c.race.gates.len();
        let next = c.race.target().map(|_| c.race.next);
        let after = c.race.after().map(|_| (c.race.next + 1) % n);
        c.marks.retain(|m| {
            let gone = match m.until {
                Some(t) => Instant::now() >= t,
                None => m.shape != shape || (Some(m.gate) != next && Some(m.gate) != after) || (m.ids.is_empty() && Some(m.gate) == next),
            };
            if gone {
                m.remove(h);
            }
            !gone
        });
        for (gate, look) in [(next, Look::Next), (after, Look::Later)] {
            let Some(gate) = gate else { continue };
            if let Some(m) = c.marks.iter_mut().find(|m| m.gate == gate && m.until.is_none()) {
                if m.look != look {
                    m.set_look(h, look);
                    m.look = look;
                }
                continue;
            }
            let g = &c.race.gates;
            let finish = !c.race.circuit && gate == n - 1;
            let ids = marker::create_shape(h, shape, &g[gate], g[(gate + n - 1) % n].pos, g[(gate + 1) % n].pos, finish);
            if ids.is_empty() && look == Look::Next {
                log!("race: FPVI draws the gates");
                c.refused = true;
                c.marks.drain(..).for_each(|m| m.remove(h));
                return false;
            }
            let m = Mark { gate, shape, ids, look, until: None };
            m.set_look(h, look);
            c.marks.push(m);
        }
        true
    }

    // ---- kamikaze -----------------------------------------------------------------------------

    pub(super) fn next_target(&self) {
        let mut s = self.strike.grab();
        s.target = None;
        s.looked = None;
    }

    /// A new flight or a new drone: the charge is safe again.
    pub(super) fn reset_fuse(&self) {
        self.strike.grab().fuse.reset();
    }

    /// Follows the marked vehicle, or looks for one every two seconds.
    fn follow_target(&self, h: &Hook, s: &mut Strike, f: &Flight) {
        if !settings::TARGETS.load(Ordering::Relaxed) {
            s.target = None;
            return;
        }
        let drone = f.frame.position;
        if let Some((e, p, _)) = s.target.as_mut() {
            if nat::exists(h, *e) && !nat::is_dead(h, *e) {
                *p = nat::entity_coords(h, *e);
                if spawn::distance(*p, drone) < strike::LOST {
                    return;
                }
            }
            s.target = None;
        }
        if s.looked.is_some_and(|t| t.elapsed().as_secs_f32() < 2.0) {
            return;
        }
        s.looked = Some(Instant::now());
        let all: Vec<(Entity, [f32; 3])> =
            h.vehicles().into_iter().filter(|e| e.valid() && *e != f.vehicle && *e != f.body.entity && !nat::is_dead(h, *e)).map(|e| (e, nat::entity_coords(h, e))).collect();
        // Never next to the player.
        let near: Vec<(Entity, [f32; 3], f32)> = all.iter().filter(|(_, p)| spawn::distance(*p, f.home) >= 25.0).map(|&(e, p)| (e, p, spawn::distance(p, drone))).filter(|c| strike::in_range(c.2)).collect();
        let seen: Vec<(f32, strike::Kind)> = near.iter().map(|&(e, _, d)| (d, nat::vehicle_kind(h, e))).collect();
        if let Some(i) = strike::choose(&seen, s.last, &mut strike::random) {
            let (d, kind) = seen[i];
            s.target = Some((near[i].0, near[i].1, kind));
            s.last = Some(d);
            let count = |k: strike::Kind| seen.iter().filter(|c| c.1 == k).count();
            use strike::Kind::*;
            log!("kamikaze: target marked, {} at {d:.0} m, out of {} moving, {} parked, {} boats, {} trains, {} aircraft", kind.name(), count(Moving), count(Parked), count(Boat), count(Train), count(Aircraft));
        }
    }

    /// One frame of kamikaze flying. True when the charge went off.
    pub(super) fn strike_tick(&self, h: &Hook, f: &mut Flight, cam: &Camera, detonate: bool) -> bool {
        if !settings::STRIKE.load(Ordering::Relaxed) || self.racing() {
            return false;
        }
        let mut s = self.strike.grab();
        self.follow_target(h, &mut s, f);
        let live = s.fuse.update(f.frame.armed() && f.frame.flags & crate::fpv::DRONE_TURTLE == 0 && !crate::turtle::ACTIVE.load(Ordering::Relaxed), f.frame.sim_time, spawn::distance(f.frame.position, f.spawn_pos));
        // The AUX3 switch, when it goes on.
        let switch = f.frame.channels[6] > 0.5;
        let flipped = switch && !std::mem::replace(&mut s.switch, switch);
        let n = (f.frame.impact_count as usize).min(f.frame.impacts.len());
        let touch = f.frame.impacts[..n].iter().filter(|i| i.speed >= strike::FUSE_SPEED).max_by(|a, b| a.speed.total_cmp(&b.speed)).copied();
        if live && (touch.is_some() || detonate || flipped) {
            let at = touch.map(|i| i.position).filter(|p| p.iter().all(|v| v.is_finite()) && spawn::distance(*p, f.frame.position) < 20.0).unwrap_or(f.frame.position);
            let hit = Hit { speed_kmh: f.last_speed.max(f.frame.speed_kmh), miss: s.target.map(|(_, p, _)| spawn::distance(p, at)), reach: s.target.map_or(strike::HIT_RADIUS, |t| t.2.reach()) };
            s.runs += 1;
            s.hits += hit.on_target() as u32;
            drop(s);
            self.blow_up(h, f, at, hit);
            return true;
        }
        f.last_speed = f.frame.speed_kmh;
        let view = screens::StrikeView { live, target: s.target.map(|(_, p, k)| (p, k.name())), hits: s.hits, runs: s.runs };
        drop(s);
        screens::draw_strike(&Ui::new(h), &view, cam, settings::HUD.load(Ordering::Relaxed));
        false
    }

    fn blow_up(&self, h: &Hook, f: &mut Flight, at: [f32; 3], hit: Hit) {
        for (n, [x, y]) in strike::pattern(settings::BLAST.load(Ordering::Relaxed)).iter().enumerate() {
            nat::explode(h, [at[0] + x, at[1] + y, at[2] + 0.3], if n == 0 { 1.25 } else { 1.0 }, if n == 0 { 0.6 } else { 0.2 });
        }
        log!("kamikaze: blew up at {:.1} {:.1} {:.1}, {hit:?}", at[0], at[1], at[2]);
        // Watched from where the drone came from, a little above, and never from inside a wall.
        let v = f.frame.velocity;
        let back = if v[0].hypot(v[1]) > 1.0 { unit([-v[0], -v[1], 0.0]) } else { let c = f.frame.camera.forward; unit([-c[0], -c[1], 0.0]) };
        let eye = [at[0], at[1], at[2] + 1.5];
        let want = [at[0] + back[0] * 24.0, at[1] + back[1] * 24.0, at[2] + 9.0];
        let cam = match nat::line_probe(h, eye, want, f.ped) {
            Some(p) => {
                let k = ((spawn::distance(p.end, eye) - 1.0) / spawn::distance(want, eye)).clamp(0.05, 1.0);
                [0, 1, 2].map(|i| eye[i] + (want[i] - eye[i]) * k)
            }
            None => want,
        };
        f.body.hide(h);
        f.boom = Some(Boom { since: Instant::now(), cam, at, hit });
        HOLD.store(true, Ordering::Release);
    }

    /// The blast from outside, then a new drone at the start. True while it owns the frame.
    pub(super) fn boom_tick(&self, h: &Hook, f: &mut Flight, skip: bool) -> bool {
        let Some(b) = &f.boom else { return false };
        let age = b.since.elapsed().as_secs_f32();
        f.stalled = 0.0;
        f.last = Instant::now();
        if age >= strike::WATCH || (skip && age > 0.4) {
            f.boom = None;
            HOLD.store(false, Ordering::Release);
            self.next_target();
            // It is a new drone, so it stands still with its motors off until the pilot arms it,
            // also when the arm switch is still on from the last one.
            input::disarm(true);
            let start = Point { pos: f.spawn_pos, heading: f.spawn_heading() };
            f.fresh = Some((Instant::now(), start));
            self.put_drone(h, f, start);
            h.notify("FPVI: new drone at the start. Switch arm off and on again to fly");
            return true;
        }
        nat::set_focus(h, b.at, [0.0; 3]);
        self.apply_camera(h, f.cam, &look_at(b.cam, b.at));
        screens::draw_blast(&Ui::new(h), &b.hit, age);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_blast_camera_looks_at_the_blast_and_stands_level() {
        let c = look_at([0.0, 0.0, 10.0], [0.0, 20.0, 0.0]);
        assert!(c.forward[1] > 0.8 && c.forward[2] < -0.4);
        assert!(c.right[0] > 0.999 && c.up[2] > 0.8 && c.up[1] > 0.4);
        let e = basis_to_euler(c.forward, c.up, c.right);
        assert!(e[0] < -0.4 && e[1].abs() < 1e-4 && e[2].abs() < 1e-4);
    }

    #[test]
    fn the_platform_only_stops_what_falls_on_it() {
        set_pad(Some([10.0, 10.0, 5.0, 1.0]));
        assert_eq!(pad_hit([10.0, 10.5, 7.0], [0.0, 0.0, -1.0], 5.0), Some(2.0));
        assert_eq!(pad_hit([10.0, 10.5, 7.0], [0.0, 0.0, -1.0], 1.0), None);
        assert_eq!(pad_hit([12.0, 10.0, 7.0], [0.0, 0.0, -1.0], 5.0), None);
        assert_eq!(pad_hit([10.0, 10.0, 4.0], [0.0, 0.0, 1.0], 5.0), None);
        set_pad(None);
        assert_eq!(pad_hit([10.0, 10.0, 7.0], [0.0, 0.0, -1.0], 5.0), None);
    }
}
