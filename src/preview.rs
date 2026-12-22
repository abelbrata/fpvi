//! The drone in the menu: a small software renderer (triangles, depth buffer, 2x2 supersampling)
//! that draws the chosen drone moving with the sticks into a premultiplied BGRA picture. ViceHook
//! shows that picture as a texture. No game or graphics calls here, so it runs in tests too.
//!
//! Model space is millimetres: X right, Y forward (the nose), Z up.

use crate::drones::{DroneType, Style};
use std::f32::consts::{PI, TAU};

pub const W: usize = 480;
pub const H: usize = 320;
const SS: usize = 2;
const RW: usize = W * SS;
const RH: usize = H * SS;

type V3 = [f32; 3];

fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn norm(a: V3) -> V3 {
    let l = dot(a, a).sqrt().max(1e-9);
    [a[0] / l, a[1] / l, a[2] / l]
}

/// Rows of a rotation matrix.
type M3 = [V3; 3];

fn apply(m: &M3, p: V3) -> V3 {
    [dot(m[0], p), dot(m[1], p), dot(m[2], p)]
}

/// Attitude from stick directions: roll right, nose down and yaw right are positive (radians).
pub fn attitude(roll: f32, pitch: f32, yaw: f32) -> M3 {
    let (sr, cr) = roll.sin_cos(); // about +Y: the right side goes down
    let (sp, cp) = (-pitch).sin_cos(); // about +X: positive would be nose up
    let (sy, cy) = (-yaw).sin_cos(); // about +Z: positive would be left
    let r: M3 = [[cr, 0.0, sr], [0.0, 1.0, 0.0], [-sr, 0.0, cr]];
    let p: M3 = [[1.0, 0.0, 0.0], [0.0, cp, -sp], [0.0, sp, cp]];
    let y: M3 = [[cy, -sy, 0.0], [sy, cy, 0.0], [0.0, 0.0, 1.0]];
    mul(&y, &mul(&p, &r))
}

fn mul(a: &M3, b: &M3) -> M3 {
    let mut m = [[0.0; 3]; 3];
    for (i, row) in m.iter_mut().enumerate() {
        for (j, v) in row.iter_mut().enumerate() {
            *v = a[i][0] * b[0][j] + a[i][1] * b[1][j] + a[i][2] * b[2][j];
        }
    }
    m
}

/// How the drone in the picture moves. Tilt follows the sticks and comes back when they centre, so
/// a pilot sees at once whether a channel is right, reversed or dead.
#[derive(Clone, Copy, Debug, Default)]
pub struct Motion {
    pub roll: f32,
    pub pitch: f32,
    pub yaw: f32,
    /// 0..1, throttle: height above the floor and propeller speed.
    pub throttle: f32,
    pub spin: f32,
    t: f32,
}

pub const MAX_TILT: f32 = 0.70;
pub const MAX_YAW: f32 = 1.0;

impl Motion {
    /// `sticks` are roll, pitch, throttle, yaw in -1..1, or None without a radio (it then turns slowly).
    pub fn update(&mut self, dt: f32, sticks: Option<[f32; 4]>) {
        let dt = if dt.is_finite() { dt.clamp(0.0, 0.1) } else { 0.0 };
        self.t = (self.t + dt) % (200.0 * PI);
        let k = 1.0 - (-dt * 14.0).exp();
        let to = |v: &mut f32, target: f32| *v += (target - *v) * k;
        match sticks {
            Some(s) => {
                let s = s.map(|v| if v.is_finite() { v.clamp(-1.0, 1.0) } else { 0.0 });
                to(&mut self.roll, s[0] * MAX_TILT);
                to(&mut self.pitch, s[1] * MAX_TILT);
                to(&mut self.throttle, (s[2] + 1.0) / 2.0);
                to(&mut self.yaw, s[3] * MAX_YAW);
            }
            None => {
                to(&mut self.roll, 0.16 * (self.t * 0.9).sin());
                to(&mut self.pitch, 0.10 * (self.t * 0.7).sin());
                to(&mut self.throttle, 0.35);
                self.yaw += dt * 0.5;
            }
        }
        // Keep the angle small so plugging a radio in turns the short way back.
        if self.yaw > PI {
            self.yaw -= TAU;
        }
        self.spin = (self.spin + dt * (5.0 + 45.0 * self.throttle)) % TAU;
    }
}

#[derive(Clone, Copy)]
struct Tri {
    p: [V3; 3],
    n: V3,
    /// Colour 0..1; more than 1 glows.
    c: V3,
}

fn rgb(c: u32) -> V3 {
    [(c >> 16 & 255) as f32 / 255.0, (c >> 8 & 255) as f32 / 255.0, (c & 255) as f32 / 255.0]
}

/// Solid parts of one drone, in model space.
#[derive(Default)]
struct Mesh {
    tris: Vec<Tri>,
}

impl Mesh {
    fn quad(&mut self, a: V3, b: V3, c: V3, d: V3, col: V3) {
        let n = norm(cross(sub(b, a), sub(c, a)));
        self.tris.push(Tri { p: [a, b, c], n, c: col });
        self.tris.push(Tri { p: [a, c, d], n, c: col });
    }

    /// A box with half sizes `h`, turned by `yaw` about Z. The top can be smaller (`taper` 1 = straight).
    fn block(&mut self, c: V3, h: V3, yaw: f32, taper: f32, col: V3) {
        let (s, k) = yaw.sin_cos();
        let at = |x: f32, y: f32, z: f32| {
            let t = if z > 0.0 { taper } else { 1.0 };
            let (x, y) = (x * h[0] * t, y * h[1] * t);
            add(c, [x * k - y * s, x * s + y * k, z * h[2]])
        };
        let v = |x, y, z| at(x, y, z);
        self.quad(v(-1., -1., 1.), v(1., -1., 1.), v(1., 1., 1.), v(-1., 1., 1.), col);
        self.quad(v(-1., 1., -1.), v(1., 1., -1.), v(1., -1., -1.), v(-1., -1., -1.), col);
        self.quad(v(-1., -1., -1.), v(1., -1., -1.), v(1., -1., 1.), v(-1., -1., 1.), col);
        self.quad(v(1., 1., -1.), v(-1., 1., -1.), v(-1., 1., 1.), v(1., 1., 1.), col);
        self.quad(v(1., -1., -1.), v(1., 1., -1.), v(1., 1., 1.), v(1., -1., 1.), col);
        self.quad(v(-1., 1., -1.), v(-1., -1., -1.), v(-1., -1., 1.), v(-1., 1., 1.), col);
    }

    /// An upright cylinder from `c` (bottom centre), with a cap on top.
    fn cylinder(&mut self, c: V3, r: f32, h: f32, seg: usize, side: V3, cap: V3) {
        for i in 0..seg {
            let (s0, c0) = (i as f32 / seg as f32 * TAU).sin_cos();
            let (s1, c1) = ((i + 1) as f32 / seg as f32 * TAU).sin_cos();
            let (a, b) = (add(c, [c0 * r, s0 * r, 0.0]), add(c, [c1 * r, s1 * r, 0.0]));
            let (at, bt) = (add(a, [0.0, 0.0, h]), add(b, [0.0, 0.0, h]));
            self.quad(a, b, bt, at, side);
            self.tris.push(Tri { p: [add(c, [0.0, 0.0, h]), at, bt], n: [0.0, 0.0, 1.0], c: cap });
        }
    }

    /// A propeller duct: outer wall, inner wall and a bright rim.
    fn duct(&mut self, c: V3, ri: f32, ro: f32, h: f32, col: V3, rim: V3) {
        const N: usize = 30;
        for i in 0..N {
            let (s0, c0) = (i as f32 / N as f32 * TAU).sin_cos();
            let (s1, c1) = ((i + 1) as f32 / N as f32 * TAU).sin_cos();
            let p = |cs: f32, sn: f32, r: f32, z: f32| add(c, [cs * r, sn * r, z]);
            self.quad(p(c0, s0, ro, 0.0), p(c1, s1, ro, 0.0), p(c1, s1, ro, h), p(c0, s0, ro, h), col);
            self.quad(p(c1, s1, ri, 0.0), p(c0, s0, ri, 0.0), p(c0, s0, ri, h), p(c1, s1, ri, h), col);
            self.quad(p(c0, s0, ro, h), p(c1, s1, ro, h), p(c1, s1, ri, h), p(c0, s0, ri, h), rim);
        }
    }
}

struct Model {
    mesh: Mesh,
    /// Propeller hubs (centre of rotation) and radius.
    props: [V3; 4],
    radius: f32,
}

fn build(d: &DroneType) -> Model {
    let frame = rgb(d.colors[0]).map(|v| v * 1.9);
    let accent = rgb(d.colors[1]);
    let metal = [0.62, 0.65, 0.70];
    let dark = [0.07, 0.08, 0.10];
    let r = d.prop_inch * 12.7;
    let [mx, my] = d.motor_mm;
    let mut m = Mesh::default();
    let mut props = [[0.0; 3]; 4];
    let corners = [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)];
    let motor_z = 0.05 * r;
    let motor_h = 0.26 * r;
    let prop_z = motor_z + motor_h + 0.04 * r;
    for (i, (sx, sy)) in corners.into_iter().enumerate() {
        let (x, y) = (sx * mx, sy * my);
        props[i] = [x, y, prop_z];
        let len = (mx * mx + my * my).sqrt();
        let yaw = y.atan2(x);
        let half_w = if d.style == Style::Frame { 0.105 } else { 0.07 } * r;
        m.block([x / 2.0, y / 2.0, 0.0], [len / 2.0, half_w, 0.045 * r], yaw, 1.0, frame);
        let mr = if d.style == Style::Whoop { 0.24 } else { 0.21 } * r;
        m.cylinder([x, y, -0.05 * r], mr * 1.12, 0.10 * r, 18, frame, frame);
        m.cylinder([x, y, motor_z], mr, motor_h, 18, metal, accent);
        m.cylinder([x, y, prop_z - 0.03 * r], 0.075 * r, 0.10 * r, 10, dark, metal);
        if d.style == Style::Whoop {
            m.duct([x, y, -0.05 * r], r * 1.05, r * 1.15, 0.52 * r, frame, accent);
        }
    }
    let lens = [0.10, 0.22, 0.42];
    match d.style {
        Style::Whoop => {
            // Canopy over the board, the 1S pack slung underneath.
            m.block([0.0, 0.0, 0.10 * r], [0.52 * r, 0.62 * r, 0.10 * r], 0.0, 1.0, dark);
            m.block([0.0, 0.0, 0.52 * r], [0.50 * r, 0.62 * r, 0.34 * r], 0.0, 0.62, accent);
            m.block([0.0, 0.60 * r, 0.52 * r], [0.20 * r, 0.10 * r, 0.18 * r], 0.0, 1.0, dark);
            m.block([0.0, 0.71 * r, 0.54 * r], [0.11 * r, 0.03 * r, 0.11 * r], 0.0, 1.0, lens);
            m.block([0.0, 0.0, -0.22 * r], [0.30 * r, 1.15 * r, 0.17 * r], 0.0, 1.0, [0.20, 0.42, 0.85]);
            m.block([0.10 * r, -0.62 * r, 0.95 * r], [0.018 * r, 0.018 * r, 0.42 * r], 0.0, 1.0, dark);
        }
        Style::Light | Style::Frame => {
            let heavy = d.style == Style::Frame;
            let bw = if heavy { 0.27 } else { 0.22 } * r;
            let bl = if heavy { 0.98 * my.max(0.8 * r) } else { 0.72 * my.max(0.8 * r) };
            let deck = if heavy { 0.44 } else { 0.30 } * r;
            m.block([0.0, 0.0, 0.075 * r], [bw, bl, 0.03 * r], 0.0, 1.0, frame);
            m.block([0.0, 0.0, 0.07 * r + deck], [bw, bl, 0.026 * r], 0.0, 1.0, frame);
            for y in [-0.88, -0.30, 0.42, 0.88] {
                for x in [-1.0, 1.0] {
                    m.cylinder([x * bw * 0.80, y * bl, 0.09 * r], 0.045 * r, deck - 0.03 * r, 8, accent, accent);
                }
            }
            // Electronics between the plates, lights at the tail.
            m.block([0.0, 0.05 * bl, 0.07 * r + deck * 0.45], [bw * 0.62, bw * 0.72, deck * 0.24], 0.0, 1.0, [0.08, 0.30, 0.24]);
            m.block([0.0, -bl - 0.02 * r, 0.07 * r + deck * 0.5], [bw * 0.75, 0.025 * r, deck * 0.20], 0.0, 1.0, [2.0, 0.30, 0.30]);
            // Camera between two side plates at the nose.
            for x in [-1.0, 1.0] {
                m.block([x * bw * 0.86, bl * 0.96, 0.08 * r + deck * 0.5], [0.03 * r, 0.16 * r, deck * 0.46], 0.0, 1.0, accent);
            }
            m.block([0.0, bl, 0.08 * r + deck * 0.5], [bw * 0.60, 0.12 * r, deck * 0.34], 0.0, 1.0, dark);
            m.block([0.0, bl + 0.15 * r, 0.09 * r + deck * 0.5], [bw * 0.34, 0.04 * r, deck * 0.22], 0.0, 1.0, lens);
            // Battery with its strap.
            let (tall, wide) = if heavy { (0.19 * r, 0.27 * r) } else { (0.13 * r, 0.20 * r) };
            let bz = 0.11 * r + deck + tall;
            m.block([0.0, -0.05 * bl, bz], [wide, bl * 0.62, tall], 0.0, 1.0, [0.13, 0.15, 0.20]);
            m.block([0.0, -0.05 * bl, bz], [wide * 1.05, 0.14 * r, tall * 1.07], 0.0, 1.0, accent);
            // Two antennas at the back.
            for x in [-1.0, 1.0] {
                m.block([x * bw * 0.7, -bl * 0.98, 0.10 * r + deck + 0.28 * r], [0.022 * r, 0.022 * r, 0.30 * r], 0.0, 1.0, dark);
                m.cylinder([x * bw * 0.7, -bl * 0.98, 0.10 * r + deck + 0.56 * r], 0.05 * r, 0.14 * r, 8, accent, accent);
            }
        }
    }
    Model { mesh: m, props, radius: r }
}

/// Holds the buffers and the last built model, so a frame allocates nothing.
pub struct Preview {
    color: Vec<u32>,
    depth: Vec<f32>,
    /// What to hand to the texture: premultiplied BGRA, W x H.
    pub pixels: Vec<u32>,
    pub motion: Motion,
    model: Option<(&'static str, Model)>,
}

impl Default for Preview {
    fn default() -> Self {
        Preview { color: vec![0; RW * RH], depth: vec![0.0; RW * RH], pixels: vec![0; W * H], motion: Motion::default(), model: None }
    }
}

/// Camera: behind the drone, above and a little to the right, so the sticks read naturally.
struct Cam {
    pos: V3,
    f: V3,
    r: V3,
    u: V3,
    zoom: f32,
}

impl Cam {
    fn new() -> Cam {
        let pos = [1.0, -2.8, 2.35];
        let look = [0.0, 0.0, -0.09];
        let f = norm(sub(look, pos));
        let r = norm(cross(f, [0.0, 0.0, 1.0]));
        Cam { pos, f, r, u: cross(r, f), zoom: RH as f32 * 1.30 }
    }

    /// Screen x, y and 1/depth.
    fn project(&self, p: V3) -> V3 {
        let d = sub(p, self.pos);
        let iz = 1.0 / dot(d, self.f).max(0.1);
        [RW as f32 * 0.5 + dot(d, self.r) * iz * self.zoom, RH as f32 * 0.5 - dot(d, self.u) * iz * self.zoom, iz]
    }
}

fn pack(c: V3, a: f32) -> u32 {
    let b = |v: f32| (v.clamp(0.0, 1.0) * a * 255.0 + 0.5) as u32;
    ((a * 255.0 + 0.5) as u32) << 24 | b(c[0]) << 16 | b(c[1]) << 8 | b(c[2])
}

/// Premultiplied `src` over `dst`.
fn over(src: u32, dst: u32) -> u32 {
    let inv = 255 - (src >> 24);
    let rb = (dst & 0x00ff_00ff) * inv + 0x0080_0080;
    let ag = (dst >> 8 & 0x00ff_00ff) * inv + 0x0080_0080;
    let rb = (rb + (rb >> 8 & 0x00ff_00ff)) >> 8 & 0x00ff_00ff;
    let ag = (ag + (ag >> 8 & 0x00ff_00ff)) & 0xff00_ff00;
    src.wrapping_add(rb | ag)
}

impl Preview {
    /// Fills one projected triangle. Opaque ones write depth, translucent ones only test it.
    fn fill(&mut self, a: V3, b: V3, c: V3, px: u32) {
        let area = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
        if area.abs() < 1e-3 {
            return;
        }
        let lo = |i: usize, max: usize| (a[i].min(b[i]).min(c[i]).floor().max(0.0) as usize).min(max);
        let hi = |i: usize, max: usize| ((a[i].max(b[i]).max(c[i]).ceil() + 1.0).max(0.0) as usize).min(max);
        let (x0, x1, y0, y1) = (lo(0, RW), hi(0, RW), lo(1, RH), hi(1, RH));
        let inv = 1.0 / area;
        // Barycentric weights of b and c and the depth, stepped along each row.
        let (wbx, wby) = ((c[1] - a[1]) * inv, -(c[0] - a[0]) * inv);
        let (wcx, wcy) = (-(b[1] - a[1]) * inv, (b[0] - a[0]) * inv);
        let zx = wbx * (b[2] - a[2]) + wcx * (c[2] - a[2]);
        let solid = px >> 24 == 255;
        for y in y0..y1 {
            let (dx, dy) = (x0 as f32 + 0.5 - a[0], y as f32 + 0.5 - a[1]);
            let mut wb = wbx * dx + wby * dy;
            let mut wc = wcx * dx + wcy * dy;
            let mut z = a[2] + wb * (b[2] - a[2]) + wc * (c[2] - a[2]);
            let row = y * RW;
            for i in row + x0..row + x1 {
                if wb >= 0.0 && wc >= 0.0 && wb + wc <= 1.0 && z > self.depth[i] {
                    if solid {
                        self.depth[i] = z;
                        self.color[i] = px;
                    } else {
                        self.color[i] = over(px, self.color[i]);
                    }
                }
                wb += wbx;
                wc += wcx;
                z += zx;
            }
        }
    }

    /// Draws `drone` in its current motion into `pixels`.
    pub fn render(&mut self, drone: &'static DroneType) {
        if self.model.as_ref().is_none_or(|(f, _)| *f != drone.file) {
            self.model = Some((drone.file, build(drone)));
        }
        let Some((file, model)) = self.model.take() else { return };
        self.color.fill(0);
        self.depth.fill(0.0);
        let cam = Cam::new();
        let r = model.radius;
        // Small drones look smaller, but not as small as they are.
        let reach = drone.wheelbase_mm() / 2.0 + r;
        let scale = 1.20 * (reach / 178.0).powf(0.17) / reach;
        let m = &self.motion;
        let rot = attitude(m.roll, m.pitch, m.yaw);
        let throttle = m.throttle;
        let spin = m.spin;
        let up = [0.0, 0.0, -0.10 + 0.19 * throttle];
        let world = |p: V3| add(apply(&rot, [p[0] * scale, p[1] * scale, p[2] * scale]), up);

        // Floor: a ring with a mark where the nose should point, and the drone's shadow.
        const FLOOR: f32 = -0.62;
        let ring = |a: f32, rad: f32| [a.sin() * rad, a.cos() * rad, FLOOR];
        const N: usize = 64;
        for i in 0..N {
            let (a0, a1) = (i as f32 / N as f32 * TAU, (i + 1) as f32 / N as f32 * TAU);
            for (r0, r1, alpha) in [(1.02, 1.04, 0.55), (0.64, 0.65, 0.28)] {
                let q = [ring(a0, r0), ring(a0, r1), ring(a1, r1), ring(a1, r0)].map(|p| cam.project(p));
                let px = pack([0.18, 0.90, 0.78], alpha);
                self.fill(q[0], q[1], q[2], px);
                self.fill(q[0], q[2], q[3], px);
            }
        }
        let tip = [ring(0.0, 0.99), ring(0.08, 0.88), ring(-0.08, 0.88)].map(|p| cam.project(p));
        self.fill(tip[0], tip[1], tip[2], pack([0.18, 0.90, 0.78], 0.8));
        for (grow, alpha) in [(1.25, 0.10), (1.0, 0.13), (0.7, 0.16)] {
            for hub in &model.props {
                let c = world(*hub);
                let rad = r * scale * grow;
                let mid = cam.project([c[0], c[1], FLOOR]);
                for i in 0..20 {
                    let at = |i: usize| {
                        let (s, k) = (i as f32 / 20.0 * TAU).sin_cos();
                        cam.project([c[0] + k * rad, c[1] + s * rad, FLOOR])
                    };
                    self.fill(mid, at(i), at(i + 1), pack([0.0; 3], alpha));
                }
            }
        }

        // Solid parts: one key light, a cool fill and a rim so the dark frame reads on a dark panel.
        let key = norm([-0.55, -0.60, 1.0]);
        let fill = norm([0.9, 0.35, 0.25]);
        for t in &model.mesh.tris {
            let n = apply(&rot, t.n);
            let p = t.p.map(world);
            let view = norm(sub(cam.pos, p[0]));
            let facing = dot(n, view);
            if facing <= 0.0 {
                continue;
            }
            let k = dot(n, key).max(0.0);
            let l = dot(n, fill).max(0.0);
            let h = norm(add(key, view));
            let spec = dot(n, h).max(0.0).powi(24) * 0.35;
            let rim = (1.0 - facing).powi(3) * 0.22;
            let c = [
                t.c[0] * (0.34 + 0.95 * k + 0.28 * l) + spec + rim * 0.7,
                t.c[1] * (0.34 + 0.95 * k + 0.33 * l) + spec + rim * 0.9,
                t.c[2] * (0.36 + 0.95 * k + 0.42 * l) + spec + rim,
            ];
            let q = p.map(|p| cam.project(p));
            self.fill(q[0], q[1], q[2], pack(c, 1.0));
        }

        // Propellers: blades that blur into a disc as they speed up.
        let pc = rgb(drone.colors[2]);
        let blade_alpha = 0.92 - 0.45 * throttle;
        for (i, hub) in model.props.iter().enumerate() {
            // Diagonal motors turn the same way.
            let dir = if i == 0 || i == 3 { 1.0 } else { -1.0 };
            let at = |a: f32, rad: f32, z: f32| {
                let (s, k) = a.sin_cos();
                cam.project(world(add(*hub, [k * rad, s * rad, z])))
            };
            let mid = at(0.0, 0.0, 0.0);
            for s in 0..32 {
                let (a0, a1) = (s as f32 / 32.0 * TAU, (s + 1) as f32 / 32.0 * TAU);
                self.fill(mid, at(a0, r, 0.0), at(a1, r, 0.0), pack(pc, 0.07 + 0.13 * throttle));
                let q = [at(a0, r * 0.965, 0.0), at(a0, r, 0.0), at(a1, r, 0.0), at(a1, r * 0.965, 0.0)];
                self.fill(q[0], q[1], q[2], pack(pc, 0.30));
                self.fill(q[0], q[2], q[3], pack(pc, 0.30));
            }
            for b in 0..3 {
                let a = spin * dir + i as f32 * 0.7 + b as f32 / 3.0 * TAU;
                let z = 0.03 * r;
                let q = [at(a - 0.5, r * 0.10, z), at(a - 0.22, r * 0.55, z), at(a - 0.05, r * 0.96, z), at(a + 0.10, r * 0.96, -z), at(a + 0.20, r * 0.55, -z), at(a + 0.5, r * 0.10, -z)];
                for (n, (i0, i1, i2)) in [(0, 1, 5), (1, 4, 5), (1, 2, 4), (2, 3, 4)].into_iter().enumerate() {
                    let shade = 0.80 + 0.08 * n as f32;
                    self.fill(q[i0], q[i1], q[i2], pack(pc.map(|v| v * shade), blade_alpha));
                }
            }
        }
        self.model = Some((file, model));
        self.resolve();
    }

    /// Averages each 2x2 block into one pixel.
    fn resolve(&mut self) {
        for (y, out) in self.pixels.chunks_exact_mut(W).enumerate() {
            let two = &self.color[y * SS * RW..(y * SS + 2) * RW];
            let (top, bottom) = two.split_at(RW);
            for ((o, t), b) in out.iter_mut().zip(top.chunks_exact(2)).zip(bottom.chunks_exact(2)) {
                let lo = |v: u32| v & 0x00ff_00ff;
                let hi = |v: u32| v >> 8 & 0x00ff_00ff;
                let rb = lo(t[0]) + lo(t[1]) + lo(b[0]) + lo(b[1]) + 0x0002_0002;
                let ag = hi(t[0]) + hi(t[1]) + hi(b[0]) + hi(b[1]) + 0x0002_0002;
                *o = (rb >> 2 & 0x00ff_00ff) | (ag >> 2 & 0x00ff_00ff) << 8;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::drones::DRONES;

    fn settle(m: &mut Motion, s: [f32; 4]) {
        for _ in 0..60 {
            m.update(0.03, Some(s));
        }
    }

    #[test]
    fn sticks_tilt_the_drone_the_right_way_and_it_levels_again() {
        let mut m = Motion::default();
        settle(&mut m, [1.0, 0.0, -1.0, 0.0]);
        let right = apply(&attitude(m.roll, m.pitch, m.yaw), [1.0, 0.0, 0.0]);
        assert!(right[2] < -0.5, "roll right lowers the right side: {right:?}");
        settle(&mut m, [0.0, 1.0, -1.0, 0.0]);
        let nose = apply(&attitude(m.roll, m.pitch, m.yaw), [0.0, 1.0, 0.0]);
        assert!(nose[2] < -0.5, "pitch forward lowers the nose: {nose:?}");
        settle(&mut m, [0.0, 0.0, 1.0, 1.0]);
        let nose = apply(&attitude(m.roll, m.pitch, m.yaw), [0.0, 1.0, 0.0]);
        assert!(nose[0] > 0.5, "yaw right turns the nose right: {nose:?}");
        assert!(m.throttle > 0.99);
        settle(&mut m, [0.0, 0.0, -1.0, 0.0]);
        assert!(m.roll.abs() + m.pitch.abs() + m.yaw.abs() + m.throttle < 0.01);
    }

    #[test]
    fn bad_input_never_breaks_the_motion() {
        let mut m = Motion::default();
        m.update(f32::NAN, Some([f32::NAN, f32::INFINITY, 0.0, 5.0]));
        for _ in 0..5000 {
            m.update(0.1, None);
        }
        m.update(0.1, Some([f32::NAN; 4]));
        assert!([m.roll, m.pitch, m.yaw, m.throttle, m.spin].iter().all(|v| v.is_finite()));
        assert!(m.yaw.abs() <= PI + 0.1);
    }

    #[test]
    fn every_drone_is_drawn_whole_and_differently() {
        let mut p = Preview::default();
        let mut seen = Vec::new();
        for d in &DRONES {
            for s in [[0.0, 0.0, -1.0, 0.0], [1.0, 1.0, 1.0, 1.0], [-1.0, -1.0, 1.0, -1.0], [1.0, -1.0, 1.0, 0.0]] {
                settle(&mut p.motion, s);
                p.render(d);
                let edge = |i: usize| i < W || i >= W * (H - 1) || i % W == 0 || i % W == W - 1;
                assert!(!p.pixels.iter().enumerate().any(|(i, &v)| edge(i) && v >> 24 != 0), "{} is cut off at {s:?}", d.file);
                let covered = p.pixels.iter().filter(|&&v| v >> 24 > 200).count();
                assert!(covered > W * H / 40, "{} covers only {covered} pixels", d.file);
                // premultiplied: no channel above alpha
                assert!(p.pixels.iter().all(|v| (v >> 16 & 255).max(v >> 8 & 255).max(v & 255) <= v >> 24));
            }
            seen.push(p.pixels.clone());
        }
        for i in 0..seen.len() {
            for j in 0..i {
                assert!(seen[i] != seen[j], "{} and {} look the same", DRONES[i].file, DRONES[j].file);
            }
        }
    }

    #[test]
    fn over_blends_like_the_formula() {
        assert_eq!(over(0xff10_2030, 0xff80_8080), 0xff10_2030);
        assert_eq!(over(0, 0x8040_2010), 0x8040_2010);
        let v = over(0x8080_0000, 0xff00_00ff);
        assert_eq!(v >> 24, 0xff);
        assert!((v & 255).abs_diff(127) <= 1 && (v >> 16 & 255) == 0x80);
    }
}
