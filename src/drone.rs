//! Acro-mode quadcopter flight model. Z is up. Body frame: x right, y forward, z up.
//! Pure math, no game access, so it is unit-tested.

use crate::rates::Rates;

pub const G: f32 = 9.81;

#[derive(Clone, Copy, Debug)]
pub struct Sticks {
    pub roll: f32,     // -1 left .. 1 right
    pub pitch: f32,    // -1 back .. 1 forward
    pub yaw: f32,      // -1 left .. 1 right
    pub throttle: f32, // 0..1
    pub arm: bool,
}

impl Sticks {
    pub const IDLE: Sticks = Sticks { roll: 0.0, pitch: 0.0, yaw: 0.0, throttle: 0.0, arm: false };
}

#[derive(Clone, Copy, Debug)]
pub struct Physics {
    /// Thrust-to-weight ratio at full throttle (5-inch freestyle quad: about 5-8).
    pub twr: f32,
    /// Throttle curve: 0 = linear, 1 = cubic (softer around hover).
    pub throttle_expo: f32,
    /// Linear drag, 1/s.
    pub drag_linear: f32,
    /// Quadratic drag, 1/m.
    pub drag_quad: f32,
    /// Impact speed (m/s) that counts as a crash.
    pub crash_speed: f32,
    pub roll: Rates,
    pub pitch: Rates,
    pub yaw: Rates,
}

impl Default for Physics {
    fn default() -> Self {
        Self {
            twr: 6.0,
            throttle_expo: 0.3,
            drag_linear: 0.05,
            drag_quad: 0.015,
            crash_speed: 8.0,
            roll: Rates::new(1.0, 0.2, 0.7),
            pitch: Rates::new(1.0, 0.2, 0.7),
            yaw: Rates::new(1.0, 0.1, 0.5),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    None,
    Armed,
    Disarmed,
    Crashed,
}

#[derive(Clone, Copy, Debug)]
pub struct Drone {
    pub pos: [f32; 3],
    pub vel: [f32; 3],
    /// Orientation quaternion (w, x, y, z), body -> world.
    pub q: [f32; 4],
    pub armed: bool,
    pub crashed: bool,
}

pub fn qmul(a: [f32; 4], b: [f32; 4]) -> [f32; 4] {
    [
        a[0] * b[0] - a[1] * b[1] - a[2] * b[2] - a[3] * b[3],
        a[0] * b[1] + a[1] * b[0] + a[2] * b[3] - a[3] * b[2],
        a[0] * b[2] - a[1] * b[3] + a[2] * b[0] + a[3] * b[1],
        a[0] * b[3] + a[1] * b[2] - a[2] * b[1] + a[3] * b[0],
    ]
}

fn qnorm(q: [f32; 4]) -> [f32; 4] {
    let n = (q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3]).sqrt();
    if n < 1e-9 { [1.0, 0.0, 0.0, 0.0] } else { [q[0] / n, q[1] / n, q[2] / n, q[3] / n] }
}

/// Rotate a vector by a unit quaternion.
pub fn rotate(q: [f32; 4], v: [f32; 3]) -> [f32; 3] {
    let p = qmul(qmul(q, [0.0, v[0], v[1], v[2]]), [q[0], -q[1], -q[2], -q[3]]);
    [p[1], p[2], p[3]]
}

/// Quaternion for a rotation of `angle` radians about a unit `axis`.
pub fn axis_angle(axis: [f32; 3], angle: f32) -> [f32; 4] {
    let (s, c) = (angle * 0.5).sin_cos();
    [c, axis[0] * s, axis[1] * s, axis[2] * s]
}

/// Heading (yaw) in degrees, 0 = +Y, clockwise from above.
pub fn heading_deg(q: [f32; 4]) -> f32 {
    let f = rotate(q, [0.0, 1.0, 0.0]);
    f[0].atan2(f[1]).to_degrees()
}

impl Drone {
    pub fn new(pos: [f32; 3], heading_deg: f32) -> Self {
        // Heading is clockwise from +Y; a positive rotation about +Z is counter-clockwise.
        let q = axis_angle([0.0, 0.0, 1.0], -heading_deg.to_radians());
        Self { pos, vel: [0.0; 3], q, armed: false, crashed: false }
    }

    fn thrust_fraction(throttle: f32, expo: f32) -> f32 {
        let t = throttle.clamp(0.0, 1.0);
        t * (1.0 - expo) + t * t * t * expo
    }

    /// Advance the simulation. `ground_z` is the terrain height under the drone.
    pub fn step(&mut self, dt: f32, input: &Sticks, p: &Physics, ground_z: f32) -> Event {
        let mut event = Event::None;

        if !input.arm {
            if self.armed {
                event = Event::Disarmed;
            }
            self.armed = false;
        } else if !self.armed && !self.crashed && input.throttle < 0.05 {
            // Arming is only allowed with the throttle at the bottom, like a real flight controller.
            self.armed = true;
            event = Event::Armed;
        }

        let on_ground = self.pos[2] <= ground_z + 0.01;
        if self.armed && !(on_ground && input.throttle < 0.05) {
            // Body rates in rad/s. Stick forward = nose down, stick right = roll right / yaw clockwise.
            let wx = -p.pitch.deg_per_sec(input.pitch).to_radians();
            let wy = p.roll.deg_per_sec(input.roll).to_radians();
            let wz = -p.yaw.deg_per_sec(input.yaw).to_radians();
            let w = (wx * wx + wy * wy + wz * wz).sqrt();
            if w > 1e-6 {
                let dq = axis_angle([wx / w, wy / w, wz / w], w * dt);
                self.q = qnorm(qmul(self.q, dq));
            }
        }

        let thrust = if self.armed { Self::thrust_fraction(input.throttle, p.throttle_expo) * p.twr * G } else { 0.0 };
        let up = rotate(self.q, [0.0, 0.0, 1.0]);
        let speed = (self.vel[0] * self.vel[0] + self.vel[1] * self.vel[1] + self.vel[2] * self.vel[2]).sqrt();
        let mut acc = [0.0f32; 3];
        for i in 0..3 {
            acc[i] = up[i] * thrust - (p.drag_linear + p.drag_quad * speed) * self.vel[i];
        }
        acc[2] -= G;

        for i in 0..3 {
            self.vel[i] += acc[i] * dt;
            self.pos[i] += self.vel[i] * dt;
        }

        if self.pos[2] < ground_z {
            let impact = -self.vel[2];
            self.pos[2] = ground_z;
            if self.vel[2] < 0.0 {
                self.vel[2] = 0.0;
            }
            // Ground friction.
            let k = (1.0 - 6.0 * dt).max(0.0);
            self.vel[0] *= k;
            self.vel[1] *= k;
            if impact > p.crash_speed && !self.crashed {
                self.crashed = true;
                self.armed = false;
                event = Event::Crashed;
            }
        }
        event
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn armed_at(pos: [f32; 3]) -> (Drone, Physics) {
        let mut d = Drone::new(pos, 0.0);
        let p = Physics::default();
        d.step(0.01, &Sticks { arm: true, ..Sticks::IDLE }, &p, 0.0);
        assert!(d.armed);
        d.vel = [0.0; 3]; // the arming step already fell for a moment
        d.pos = pos;
        (d, p)
    }

    /// Throttle (0..1) that cancels gravity for a given physics set.
    fn hover_throttle(p: &Physics) -> f32 {
        let target = 1.0 / p.twr;
        let (mut lo, mut hi) = (0.0f32, 1.0f32);
        for _ in 0..40 {
            let mid = 0.5 * (lo + hi);
            if Drone::thrust_fraction(mid, p.throttle_expo) < target { lo = mid } else { hi = mid }
        }
        0.5 * (lo + hi)
    }

    #[test]
    fn hover_holds_altitude() {
        let (mut d, mut p) = armed_at([0.0, 0.0, 50.0]);
        p.drag_linear = 0.0;
        p.drag_quad = 0.0;
        let s = Sticks { throttle: hover_throttle(&p), arm: true, ..Sticks::IDLE };
        for _ in 0..500 {
            d.step(0.002, &s, &p, 0.0);
        }
        assert!((d.pos[2] - 50.0).abs() < 0.05, "z = {}", d.pos[2]);
    }

    #[test]
    fn disarmed_falls_like_a_stone() {
        let mut d = Drone::new([0.0, 0.0, 100.0], 0.0);
        let p = Physics { drag_linear: 0.0, drag_quad: 0.0, ..Physics::default() };
        for _ in 0..1000 {
            d.step(0.001, &Sticks::IDLE, &p, 0.0);
        }
        let expect = 100.0 - 0.5 * G * 1.0;
        assert!((d.pos[2] - expect).abs() < 0.1, "z = {}", d.pos[2]);
    }

    #[test]
    fn cannot_arm_with_throttle_up() {
        let mut d = Drone::new([0.0, 0.0, 0.0], 0.0);
        let p = Physics::default();
        d.step(0.01, &Sticks { throttle: 0.5, arm: true, ..Sticks::IDLE }, &p, 0.0);
        assert!(!d.armed);
        d.step(0.01, &Sticks { throttle: 0.0, arm: true, ..Sticks::IDLE }, &p, 0.0);
        assert!(d.armed);
    }

    #[test]
    fn yaw_right_turns_clockwise_at_the_commanded_rate() {
        let (mut d, mut p) = armed_at([0.0, 0.0, 50.0]);
        p.yaw = Rates::new(1.0, 0.0, 0.0); // 200 deg/s at full stick
        let s = Sticks { yaw: 0.45, throttle: hover_throttle(&p), arm: true, ..Sticks::IDLE };
        let before = heading_deg(d.q);
        for _ in 0..1000 {
            d.step(0.001, &s, &p, 0.0);
        }
        let turned = (heading_deg(d.q) - before + 540.0) % 360.0 - 180.0;
        assert!((turned - 90.0).abs() < 1.5, "turned {turned}");
    }

    #[test]
    fn pitch_forward_makes_it_fly_forward() {
        let (mut d, p) = armed_at([0.0, 0.0, 30.0]);
        let tilt = Sticks { pitch: 0.4, throttle: hover_throttle(&p), arm: true, ..Sticks::IDLE };
        for _ in 0..150 {
            d.step(0.002, &tilt, &p, 0.0);
        }
        let level = Sticks { throttle: hover_throttle(&p) + 0.1, arm: true, ..Sticks::IDLE };
        for _ in 0..500 {
            d.step(0.002, &level, &p, 0.0);
        }
        assert!(d.vel[1] > 1.0, "vy = {}", d.vel[1]);
    }

    #[test]
    fn hard_landing_crashes() {
        let mut d = Drone::new([0.0, 0.0, 200.0], 0.0);
        let p = Physics::default();
        let mut crashed = false;
        for _ in 0..20000 {
            if d.step(0.002, &Sticks::IDLE, &p, 0.0) == Event::Crashed {
                crashed = true;
                break;
            }
        }
        assert!(crashed);
    }
}
