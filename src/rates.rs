//! Stick -> angular rate curves (Betaflight "actual rates" style).
//! Input is a stick position in -1..1, output is degrees per second.

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rates {
    /// Center sensitivity (1.0 = 200 deg/s at full stick before super rate).
    pub rc_rate: f32,
    /// 0..1, softens the center of the stick.
    pub expo: f32,
    /// 0..0.99, extra rate near full deflection.
    pub super_rate: f32,
}

impl Rates {
    pub const fn new(rc_rate: f32, expo: f32, super_rate: f32) -> Self {
        Self { rc_rate, expo, super_rate }
    }

    pub fn deg_per_sec(&self, stick: f32) -> f32 {
        let s = stick.clamp(-1.0, 1.0);
        let a = s.abs();
        let curved = s * a * a * a * self.expo + s * (1.0 - self.expo);
        let mut rate = 200.0 * self.rc_rate * curved;
        let sup = 1.0 / (1.0 - (curved.abs() * self.super_rate)).clamp(0.01, 1.0);
        rate *= sup;
        rate
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn center_is_zero_and_symmetric() {
        let r = Rates::new(1.0, 0.2, 0.7);
        assert_eq!(r.deg_per_sec(0.0), 0.0);
        assert!((r.deg_per_sec(0.6) + r.deg_per_sec(-0.6)).abs() < 1e-4);
    }

    #[test]
    fn plain_linear_rate() {
        let r = Rates::new(1.0, 0.0, 0.0);
        assert!((r.deg_per_sec(1.0) - 200.0).abs() < 1e-3);
        assert!((r.deg_per_sec(0.5) - 100.0).abs() < 1e-3);
    }

    #[test]
    fn super_rate_raises_the_top_end() {
        let flat = Rates::new(1.0, 0.0, 0.0).deg_per_sec(1.0);
        let sup = Rates::new(1.0, 0.0, 0.7).deg_per_sec(1.0);
        assert!(sup > flat * 2.0);
    }
}
