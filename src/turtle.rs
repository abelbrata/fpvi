//! Turtle mode with one key: gets a drone that lies on its back on its feet again, the way a pilot
//! does it with Betaflight's "flip over after crash". Disarm, turtle switch (AUX4) on, arm: the
//! motors turn backwards and a pushed stick rolls the drone over. Pushes by itself, unless the pilot
//! holds a stick. Runs on the radio thread, between the radio and libfpv.

use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32};

/// Asked for (or asked to stop) by the key.
pub static WANTED: AtomicBool = AtomicBool::new(false);
/// At work right now.
pub static ACTIVE: AtomicBool = AtomicBool::new(false);
/// How upright the drone is, as f32 bits: 1 on its feet, -1 on its back. The script writes it.
pub static UP: AtomicU32 = AtomicU32::new(0x3f80_0000);
/// How it ended, for the script to tell: 1 upright, 2 given up.
pub static RESULT: AtomicI32 = AtomicI32::new(0);

const DISARM: f32 = 0.40;
const ARM: f32 = 0.90;
/// Seconds for one push before the next side is tried.
const TRY: f32 = 3.2;
const SIDES: [[f32; 2]; 4] = [[1.0, 0.0], [-1.0, 0.0], [0.0, 1.0], [0.0, -1.0]];
const TRIES: usize = 6;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    Upright,
    GaveUp,
}

#[derive(Default)]
pub struct Turtle {
    on: bool,
    t: f32,
    tries: usize,
    upright: f32,
    /// Afterwards: no throttle until the stick has been down once.
    low: bool,
    /// After giving up: disarmed until the arm switch has been off.
    off: bool,
}

impl Turtle {
    pub fn start(&mut self) {
        *self = Turtle { on: true, ..Default::default() };
    }

    pub fn active(&self) -> bool {
        self.on
    }

    /// Stops where it is: disarmed, for whatever the pilot does next.
    pub fn stop(&mut self) {
        *self = Turtle { off: true, low: true, ..Default::default() };
    }

    /// Rewrites the channels (roll, pitch, throttle, yaw, aux1..). `up` is the drone's `UP`.
    pub fn apply(&mut self, ch: &mut [f32], up: f32, dt: f32) -> Option<End> {
        if !self.on {
            self.low &= ch[2] > -0.9;
            self.off &= ch[4] > 0.5;
            if self.low {
                ch[2] = -1.0;
            }
            if self.off {
                ch[4] = -1.0;
            }
            return None;
        }
        self.t += dt;
        let pilot = ch[0].hypot(ch[1]) > 0.35;
        (ch[2], ch[3], ch[7]) = (-1.0, 0.0, 1.0);
        ch[4] = if self.t < DISARM { -1.0 } else { 1.0 };
        let over = up > 0.6;
        self.upright = if over { self.upright + dt } else { 0.0 };
        if self.t < ARM || over {
            (ch[0], ch[1]) = (0.0, 0.0);
        } else if !pilot {
            [ch[0], ch[1]] = SIDES[self.tries % SIDES.len()];
        }
        if self.upright > 0.4 {
            // Switched off while armed Betaflight just flies on, if the pilot's own switch is on.
            *self = Turtle { low: true, ..Default::default() };
            return Some(End::Upright);
        }
        if self.t > ARM + TRY {
            // Armed again it measures the angle afresh, so it can push on from its side too.
            self.t = 0.0;
            self.tries += 1;
            if self.tries >= TRIES {
                self.stop();
                return Some(End::GaveUp);
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RAW: [f32; 10] = [0.0, 0.0, 0.3, 0.2, 1.0, -1.0, -1.0, -1.0, 1.0, -1.0];

    fn run(t: &mut Turtle, raw: [f32; 10], up: f32, secs: f32) -> ([f32; 10], Option<End>) {
        let (mut out, mut end) = (raw, None);
        for _ in 0..(secs / 0.01) as usize {
            out = raw;
            end = end.or(t.apply(&mut out, up, 0.01));
        }
        (out, end)
    }

    #[test]
    fn it_leaves_the_channels_alone_until_asked() {
        assert_eq!(run(&mut Turtle::default(), RAW, -1.0, 1.0), (RAW, None));
    }

    #[test]
    fn disarm_arm_push_then_the_pilot_flies_on_with_the_throttle_low() {
        let mut t = Turtle::default();
        t.start();
        let (c, _) = run(&mut t, RAW, -1.0, 0.2);
        assert_eq!((c[4], c[7], c[2], c[0]), (-1.0, 1.0, -1.0, 0.0));
        let (c, _) = run(&mut t, RAW, -1.0, 0.4);
        assert_eq!((c[4], c[7], c[0]), (1.0, 1.0, 0.0));
        let (c, _) = run(&mut t, RAW, -1.0, 0.6);
        assert_eq!((c[4], c[0], c[1]), (1.0, 1.0, 0.0));
        // A held stick decides.
        let mut mine = RAW;
        mine[1] = -0.8;
        assert_eq!(run(&mut t, mine, -1.0, 0.1).0[..2], [0.0, -0.8]);
        let (_, end) = run(&mut t, RAW, 0.95, 0.6);
        assert_eq!((end, t.active()), (Some(End::Upright), false));
        let (c, _) = run(&mut t, RAW, 0.95, 0.1);
        assert_eq!((c[4], c[7], c[2]), (1.0, -1.0, -1.0));
        let mut down = RAW;
        down[2] = -1.0;
        run(&mut t, down, 0.95, 0.1);
        assert_eq!(run(&mut t, RAW, 0.95, 0.1).0, RAW);
    }

    #[test]
    fn stopped_it_stays_disarmed_until_the_arm_switch_has_been_off() {
        let mut t = Turtle::default();
        t.stop();
        assert_eq!(run(&mut t, RAW, 1.0, 5.0).0[4], -1.0);
        let mut off = RAW;
        (off[2], off[4]) = (-1.0, -1.0);
        run(&mut t, off, 1.0, 0.1);
        assert_eq!(run(&mut t, RAW, 1.0, 0.1).0, RAW);
    }

    #[test]
    fn stuck_it_tries_every_side_then_stops_disarmed() {
        let mut t = Turtle::default();
        t.start();
        let (_, end) = run(&mut t, RAW, -1.0, 30.0);
        assert_eq!((end, t.active()), (Some(End::GaveUp), false));
        assert_eq!(run(&mut t, RAW, -1.0, 1.0).0[4], -1.0);
        let mut off = RAW;
        off[4] = -1.0;
        run(&mut t, off, -1.0, 0.1);
        assert_eq!(run(&mut t, RAW, -1.0, 0.1).0[4], 1.0);
    }
}
