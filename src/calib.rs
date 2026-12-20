//! Radio setup wizard: finds which axis is which by asking the pilot to move one control at a time.
//! Pure logic (no game calls), driven by `game.rs` once per frame.
//!
//! Flow: rest (sticks centered, throttle down, switches off) -> roll right -> pitch forward ->
//! throttle up -> yaw right -> arm switch on -> angle switch on. A control is found when one axis
//! (or button) moves clearly and stays there for a moment. Direction gives the invert flag.
//! The rest position gives each stick's center. Enter skips a step, Esc cancels.

use crate::rc::{AXES, Device, Snapshot, Source};

/// A deflection of this fraction of the travel counts as "moved" (a centered stick only has half
/// the travel on each side, so a full push is about 0.5).
const MOVED: f32 = 0.4;
/// Back to rest means every free axis within this fraction of its rest value.
const RESTED: f32 = 0.2;
/// How long the same control must stay moved.
const HOLD: f32 = 0.35;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Rest,
    Roll,
    Pitch,
    Throttle,
    Yaw,
    Arm,
    Angle,
    Done,
}

const ORDER: [Step; 8] = [Step::Rest, Step::Roll, Step::Pitch, Step::Throttle, Step::Yaw, Step::Arm, Step::Angle, Step::Done];

impl Step {
    pub fn prompt(self) -> &'static str {
        match self {
            Step::Rest => "Sticks centered, throttle down, switches off. Press Enter",
            Step::Roll => "Move the ROLL stick fully RIGHT and hold",
            Step::Pitch => "Push the PITCH stick fully FORWARD and hold",
            Step::Throttle => "Push the THROTTLE fully UP and hold",
            Step::Yaw => "Move the YAW stick fully RIGHT and hold",
            Step::Arm => "Flip the ARM switch ON (Enter: no switch, arm with sticks)",
            Step::Angle => "Switch the ANGLE-mode switch ON and leave it (Enter to skip)",
            Step::Done => "Done",
        }
    }

    fn key(self) -> Option<&'static str> {
        Some(match self {
            Step::Roll => "radio.roll",
            Step::Pitch => "radio.pitch",
            Step::Throttle => "radio.throttle",
            Step::Yaw => "radio.yaw",
            Step::Arm => "radio.aux1",
            Step::Angle => "radio.aux2",
            _ => return None,
        })
    }

    fn is_stick(self) -> bool {
        matches!(self, Step::Roll | Step::Pitch | Step::Yaw)
    }

    fn is_switch(self) -> bool {
        matches!(self, Step::Arm | Step::Angle)
    }
}

pub struct Wizard {
    ranges: [(f32, f32); AXES],
    axes: u32,
    pub step: Step,
    rest: Option<Snapshot>,
    found: Vec<(Step, Source)>,
    held: Option<(Source, f32)>,
    wait_rest: bool,
}

fn span(r: (f32, f32)) -> f32 {
    (r.1 - r.0).abs().max(1.0)
}

impl Wizard {
    pub fn new(dev: &Device) -> Self {
        Wizard { ranges: dev.ranges, axes: dev.axes.min(AXES as u32), step: Step::Rest, rest: None, found: Vec::new(), held: None, wait_rest: false }
    }

    pub fn finished(&self) -> bool {
        self.step == Step::Done
    }

    pub fn progress(&self) -> (usize, usize) {
        (ORDER.iter().position(|s| *s == self.step).unwrap_or(0), ORDER.len() - 1)
    }

    /// The control that is moving right now and how far along its hold is (0..1), for the progress bar.
    pub fn moving(&self) -> Option<(Source, f32)> {
        self.held.map(|(s, t)| (s, (t / HOLD).min(1.0)))
    }

    /// True while waiting for the sticks to come back to rest.
    pub fn waiting_for_rest(&self) -> bool {
        self.wait_rest
    }

    /// What was found so far, for the on-screen list.
    pub fn found(&self) -> &[(Step, Source)] {
        &self.found
    }

    fn advance(&mut self) {
        let n = ORDER.iter().position(|s| *s == self.step).unwrap_or(0);
        self.step = ORDER[(n + 1).min(ORDER.len() - 1)];
        self.held = None;
        // Sticks must come back before the next control is looked for. Switches stay where they are.
        self.wait_rest = self.step != Step::Done;
    }

    /// Enter: confirms the rest position at the first step, skips the control at the others.
    pub fn confirm(&mut self, snap: &Snapshot) {
        match self.step {
            Step::Rest => {
                self.rest = Some(*snap);
                self.advance();
                self.wait_rest = false;
            }
            Step::Done => {}
            // No arm or angle switch on this radio: say so, so nothing stale is left in the ini.
            Step::Arm | Step::Angle => {
                self.found.push((self.step, Source::None));
                self.advance();
            }
            _ => self.advance(),
        }
    }

    fn assigned_axis(&self, a: usize) -> Option<Step> {
        self.found.iter().find_map(|(s, src)| matches!(src, Source::Axis(n, _) if *n == a).then_some(*s))
    }

    fn deflection(&self, snap: &Snapshot, rest: &Snapshot, a: usize) -> f32 {
        (snap.axes[a] - rest.axes[a]) / span(self.ranges[a])
    }

    /// Which control moved, if one did.
    fn candidate(&self, snap: &Snapshot, rest: &Snapshot) -> Option<Source> {
        let mut best: Option<(usize, f32)> = None;
        for a in 0..self.axes as usize {
            if self.assigned_axis(a).is_some() {
                continue;
            }
            let d = self.deflection(snap, rest, a);
            if d.abs() >= MOVED && best.is_none_or(|(_, b)| d.abs() > b.abs()) {
                best = Some((a, d));
            }
        }
        if let Some((a, d)) = best {
            return Some(Source::Axis(a, d < 0.0));
        }
        if self.step.is_switch() {
            // A button already taken by an earlier step stays pressed; it is not the next switch.
            let taken = self.found.iter().fold(0u32, |m, (_, src)| match src {
                Source::Button(b) => m | (1 << (b - 1)),
                _ => m,
            });
            let newly = snap.buttons & !rest.buttons & !taken;
            if newly != 0 {
                return Some(Source::Button(newly.trailing_zeros() + 1));
            }
        }
        None
    }

    /// Call every frame with the current radio reading and the frame time in seconds.
    pub fn update(&mut self, snap: &Snapshot, dt: f32) {
        let Some(rest) = self.rest else { return };
        if self.step == Step::Done {
            return;
        }
        if self.wait_rest {
            let free_still = (0..self.axes as usize).all(|a| {
                let keep = matches!(self.assigned_axis(a), Some(s) if s.is_switch());
                keep || self.deflection(snap, &rest, a).abs() < RESTED
            });
            if free_still {
                self.wait_rest = false;
            }
            return;
        }
        match self.candidate(snap, &rest) {
            Some(src) => {
                let t = match self.held {
                    Some((s, t)) if s == src => t + dt,
                    _ => dt,
                };
                self.held = Some((src, t));
                if t >= HOLD {
                    self.found.push((self.step, src));
                    self.advance();
                }
            }
            None => self.held = None,
        }
    }

    /// `(key, value)` lines for fpvi.ini: where each found control comes from, and the stick centers.
    pub fn results(&self) -> Vec<(String, String)> {
        let mut out = Vec::new();
        for (step, src) in &self.found {
            let Some(key) = step.key() else { continue };
            let value = match src {
                Source::Axis(a, inv) => format!("{}axis{a}", if *inv { "-" } else { "" }),
                Source::Button(b) => format!("button{b}"),
                Source::None => "none".to_string(),
            };
            out.push((key.to_string(), value));
            if let (Source::Axis(a, _), Some(rest)) = (src, self.rest) {
                let (lo, hi) = self.ranges[*a];
                let mid = (lo + hi) / 2.0;
                if step.is_stick() && (rest.axes[*a] - mid).abs() <= span(self.ranges[*a]) * 0.15 {
                    out.push((format!("radio.axis{a}.center"), format!("{:.0}", rest.axes[*a])));
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dev() -> Device {
        Device { id: 0, name: "t".into(), vid: 0, pid: 0, axes: 6, buttons: 16, ranges: [(0.0, 2047.0); AXES] }
    }

    /// Roll 0 centered, pitch 1 centered, throttle 2 low, yaw 3 centered, switches 4 and 5 off.
    fn rest() -> Snapshot {
        Snapshot { axes: [1020.0, 1030.0, 0.0, 1025.0, 0.0, 0.0], buttons: 0 }
    }

    fn hold(w: &mut Wizard, s: &Snapshot) {
        for _ in 0..30 {
            w.update(s, 0.02);
        }
    }

    #[test]
    fn finds_a_whole_radio_with_inverted_pitch() {
        let mut w = Wizard::new(&dev());
        w.update(&rest(), 0.02);
        assert_eq!(w.step, Step::Rest); // nothing happens before Enter
        w.confirm(&rest());
        assert_eq!(w.step, Step::Roll);

        let mut s = rest();
        s.axes[0] = 2047.0;
        hold(&mut w, &s);
        assert_eq!(w.step, Step::Pitch);
        hold(&mut w, &rest()); // sticks back, still on Pitch
        assert_eq!(w.step, Step::Pitch);

        let mut s = rest();
        s.axes[1] = 0.0; // forward reads low on this radio
        hold(&mut w, &s);
        assert_eq!(w.step, Step::Throttle);
        hold(&mut w, &rest());

        let mut s = rest();
        s.axes[2] = 2047.0;
        hold(&mut w, &s);
        assert_eq!(w.step, Step::Yaw);
        hold(&mut w, &rest());

        let mut s = rest();
        s.axes[3] = 2047.0;
        hold(&mut w, &s);
        assert_eq!(w.step, Step::Arm);
        hold(&mut w, &rest());

        let mut s = rest();
        s.axes[4] = 2047.0;
        hold(&mut w, &s);
        assert_eq!(w.step, Step::Angle);
        let mut s2 = s;
        s2.axes[5] = 2047.0;
        hold(&mut w, &s2);
        assert!(w.finished());

        let r = w.results();
        let get = |k: &str| r.iter().find(|(key, _)| key == k).map(|(_, v)| v.as_str());
        assert_eq!(get("radio.roll"), Some("axis0"));
        assert_eq!(get("radio.pitch"), Some("-axis1"));
        assert_eq!(get("radio.throttle"), Some("axis2"));
        assert_eq!(get("radio.yaw"), Some("axis3"));
        assert_eq!(get("radio.aux1"), Some("axis4"));
        assert_eq!(get("radio.aux2"), Some("axis5"));
        assert_eq!(get("radio.axis0.center"), Some("1020"));
        assert_eq!(get("radio.axis1.center"), Some("1030"));
        assert_eq!(get("radio.axis2.center"), None); // throttle has no center
    }

    #[test]
    fn a_brief_touch_is_not_enough() {
        let mut w = Wizard::new(&dev());
        w.confirm(&rest());
        let mut s = rest();
        s.axes[0] = 2047.0;
        w.update(&s, 0.1);
        w.update(&rest(), 0.1);
        w.update(&s, 0.1);
        assert_eq!(w.step, Step::Roll);
    }

    #[test]
    fn small_movement_is_ignored() {
        let mut w = Wizard::new(&dev());
        w.confirm(&rest());
        let mut s = rest();
        s.axes[0] += 400.0;
        hold(&mut w, &s);
        assert_eq!(w.step, Step::Roll);
    }

    #[test]
    fn a_stick_is_not_taken_twice() {
        let mut w = Wizard::new(&dev());
        w.confirm(&rest());
        let mut s = rest();
        s.axes[0] = 2047.0;
        hold(&mut w, &s);
        // roll axis still deflected while looking for pitch: must not be found again
        hold(&mut w, &s);
        assert_eq!(w.step, Step::Pitch);
        assert_eq!(w.found().len(), 1);
    }

    #[test]
    fn button_switch_and_skip() {
        let mut w = Wizard::new(&dev());
        w.confirm(&rest());
        for _ in 0..4 {
            w.confirm(&rest()); // skip roll, pitch, throttle, yaw
        }
        assert_eq!(w.step, Step::Arm);
        let mut s = rest();
        s.buttons = 1 << 4;
        hold(&mut w, &s);
        assert_eq!(w.step, Step::Angle);
        w.confirm(&s);
        assert!(w.finished());
        assert_eq!(
            w.results(),
            vec![("radio.aux1".to_string(), "button5".to_string()), ("radio.aux2".to_string(), "none".to_string())]
        );
    }

    #[test]
    fn off_center_rest_gives_no_center() {
        let mut w = Wizard::new(&dev());
        let mut r = rest();
        r.axes[0] = 100.0; // far from the middle: a bad rest, do not store it as the center
        w.confirm(&r);
        let mut s = r;
        s.axes[0] = 2047.0;
        hold(&mut w, &s);
        assert!(w.results().iter().all(|(k, _)| k != "radio.axis0.center"));
    }

    #[test]
    fn a_button_is_not_given_to_two_switches() {
        let mut w = Wizard::new(&dev());
        w.confirm(&rest());
        for _ in 0..4 {
            w.confirm(&rest());
        }
        let mut s = rest();
        s.buttons = 1 << 5; // arm switch on: button 6
        hold(&mut w, &s);
        assert_eq!(w.step, Step::Angle);
        hold(&mut w, &s); // still on while the angle switch is looked for
        assert_eq!(w.step, Step::Angle);
        s.buttons |= 1 << 6; // now the angle switch too: button 7
        hold(&mut w, &s);
        assert!(w.finished());
        let r = w.results();
        let get = |k: &str| r.iter().find(|(key, _)| key == k).map(|(_, v)| v.as_str());
        assert_eq!((get("radio.aux1"), get("radio.aux2")), (Some("button6"), Some("button7")));
    }
}
