//! Arming with the sticks, for pilots without an arm switch (or who like it). Arm: left stick in the
//! bottom right corner (throttle down, yaw right) and right stick in the bottom left corner (pitch
//! down, roll left), held for a second. Disarm is the mirror image (yaw left, roll right). It works on top of
//! the AUX1 switch: the drone is armed while the switch is on *or* the sticks armed it. Turning the
//! switch off disarms for good, so a mapped switch always keeps the last word.

pub const HOLD: f32 = 1.0;
const LOW: f32 = -0.9;
const FULL: f32 = 0.9;
const SWITCH_ON: f32 = 0.5;

#[derive(Default)]
pub struct StickArm {
    latched: bool,
    held: f32,
    fired: bool,
    prev_switch: bool,
}

impl StickArm {
    /// Forgets everything. Call when no drone flies, so the next flight starts disarmed.
    pub fn reset(&mut self) {
        *self = StickArm::default();
    }

    /// Rewrites `ch[4]` (AUX1) from the switch and the stick gesture. `ch` is roll, pitch, throttle,
    /// yaw, aux1.. in -1..1 (pitch -1 is the stick pulled back, roll -1 is left).
    pub fn apply(&mut self, ch: &mut [f32], dt: f32) {
        let switch_on = ch[4] > SWITCH_ON;
        if self.prev_switch && !switch_on {
            self.latched = false;
        }
        self.prev_switch = switch_on;

        let low = ch[2] < LOW;
        let pitch_down = ch[1] < LOW;
        let arm_g = low && pitch_down && ch[3] > FULL && ch[0] < LOW;
        let off_g = low && pitch_down && ch[3] < -FULL && ch[0] > FULL;
        if arm_g || off_g {
            self.held += dt;
            if self.held >= HOLD && !self.fired {
                self.latched = arm_g;
                self.fired = true;
            }
        } else {
            self.held = 0.0;
            self.fired = false;
        }
        ch[4] = if switch_on || self.latched { 1.0 } else { -1.0 };
    }

    /// How far along the hold is (0..1) while a gesture is made, for a progress hint.
    pub fn progress(&self) -> f32 {
        (self.held / HOLD).min(1.0)
    }

    pub fn latched(&self) -> bool {
        self.latched
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Throttle, yaw and switch as given; pitch and roll are in the arm corner (down, left).
    fn ch(thr: f32, yaw: f32, sw: f32) -> [f32; 10] {
        let (pitch, roll) = if thr < -0.9 && yaw > 0.0 { (-1.0, -1.0) } else if thr < -0.9 && yaw < 0.0 { (-1.0, 1.0) } else { (0.0, 0.0) };
        [roll, pitch, thr, yaw, sw, -1.0, -1.0, -1.0, -1.0, -1.0]
    }

    fn run(s: &mut StickArm, c: [f32; 10], secs: f32) -> [f32; 10] {
        let mut out = c;
        for _ in 0..(secs / 0.02) as usize {
            out = c;
            s.apply(&mut out, 0.02);
        }
        out
    }

    #[test]
    fn needs_a_full_second_of_the_gesture() {
        let mut s = StickArm::default();
        assert_eq!(run(&mut s, ch(-1.0, 1.0, -1.0), 0.8)[4], -1.0);
        assert_eq!(run(&mut s, ch(-1.0, 1.0, -1.0), 0.4)[4], 1.0);
    }

    #[test]
    fn stays_armed_after_the_sticks_return_then_disarms_left() {
        let mut s = StickArm::default();
        run(&mut s, ch(-1.0, 1.0, -1.0), 1.2);
        assert_eq!(run(&mut s, ch(0.0, 0.0, -1.0), 0.5)[4], 1.0); // flying
        assert_eq!(run(&mut s, ch(-1.0, -1.0, -1.0), 0.5)[4], 1.0); // not yet
        assert_eq!(run(&mut s, ch(-1.0, -1.0, -1.0), 0.7)[4], -1.0);
    }

    #[test]
    fn needs_throttle_down_and_a_full_deflection() {
        let mut s = StickArm::default();
        assert_eq!(run(&mut s, ch(-0.5, 1.0, -1.0), 2.0)[4], -1.0); // throttle up
        assert_eq!(run(&mut s, ch(-1.0, 0.7, -1.0), 2.0)[4], -1.0); // yaw not full
    }

    #[test]
    fn all_four_corners_are_needed() {
        let mut s = StickArm::default();
        let base = ch(-1.0, 1.0, -1.0);
        for (i, v) in [(0usize, 0.0f32), (1, 0.0), (2, -0.5), (3, 0.5)] {
            let mut c = base;
            c[i] = v; // one stick not in its corner
            assert_eq!(run(&mut s, c, 2.0)[4], -1.0, "channel {i}");
        }
        let mut wrong_roll = base;
        wrong_roll[0] = 1.0; // roll to the right is the disarm side
        assert_eq!(run(&mut s, wrong_roll, 2.0)[4], -1.0);
    }

    #[test]
    fn interrupting_the_gesture_starts_over() {
        let mut s = StickArm::default();
        run(&mut s, ch(-1.0, 1.0, -1.0), 0.8);
        run(&mut s, ch(-1.0, 0.0, -1.0), 0.1);
        assert_eq!(run(&mut s, ch(-1.0, 1.0, -1.0), 0.8)[4], -1.0);
    }

    #[test]
    fn the_switch_arms_and_turning_it_off_clears_a_stick_arm() {
        let mut s = StickArm::default();
        assert_eq!(run(&mut s, ch(0.0, 0.0, 1.0), 0.1)[4], 1.0);
        assert_eq!(run(&mut s, ch(0.0, 0.0, -1.0), 0.1)[4], -1.0);
        run(&mut s, ch(-1.0, 1.0, -1.0), 1.2); // arm with sticks
        assert!(s.latched());
        run(&mut s, ch(0.0, 0.0, 1.0), 0.1); // switch on
        assert_eq!(run(&mut s, ch(0.0, 0.0, -1.0), 0.1)[4], -1.0); // switch off: disarmed
        assert!(!s.latched());
    }

    #[test]
    fn a_held_gesture_does_not_rearm_right_after_disarm() {
        let mut s = StickArm::default();
        run(&mut s, ch(-1.0, 1.0, -1.0), 1.2);
        run(&mut s, ch(0.0, 0.0, -1.0), 0.1);
        run(&mut s, ch(-1.0, -1.0, -1.0), 1.2); // disarm
        assert_eq!(run(&mut s, ch(-1.0, -1.0, -1.0), 3.0)[4], -1.0);
    }

    #[test]
    fn reset_disarms() {
        let mut s = StickArm::default();
        run(&mut s, ch(-1.0, 1.0, -1.0), 1.2);
        s.reset();
        assert_eq!(run(&mut s, ch(0.0, 0.0, -1.0), 0.1)[4], -1.0);
    }
}
