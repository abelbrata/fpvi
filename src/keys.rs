//! Key combos such as "ctrl+alt+f". Matching is exact on the modifiers, so Ctrl+Alt+Shift+F
//! does not fire Ctrl+Alt+F.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Combo {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub vk: u32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Mods {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
}

impl Combo {
    pub const fn new(ctrl: bool, alt: bool, shift: bool, vk: u32) -> Self {
        Self { ctrl, alt, shift, vk }
    }

    pub fn parse(s: &str) -> Option<Combo> {
        let mut c = Combo { ctrl: false, alt: false, shift: false, vk: 0 };
        for part in s.split('+').map(|p| p.trim().to_ascii_lowercase()) {
            match part.as_str() {
                "ctrl" | "control" => c.ctrl = true,
                "alt" => c.alt = true,
                "shift" => c.shift = true,
                "" => return None,
                key => c.vk = vk_of(key)?,
            }
        }
        (c.vk != 0).then_some(c)
    }

    /// Like `matches`, but plus and minus are also the ones of the number pad, and plus may be typed with Shift.
    pub fn matches_sign(&self, vk: u32, m: Mods) -> bool {
        let (vk, shift) = match vk {
            0xBB => (vk, self.shift),
            0x6B if self.vk == 0xBB => (0xBB, m.shift),
            0x6D if self.vk == 0xBD => (0xBD, m.shift),
            _ => (vk, m.shift),
        };
        self.matches(vk, Mods { shift, ..m })
    }

    /// Two keys for one thing: "pageup or ctrl+plus". One alone counts for both.
    pub fn parse_two(s: &str) -> Option<[Combo; 2]> {
        let mut p = s.split(" or ").map(Combo::parse);
        let a = p.next()??;
        let b = p.next().unwrap_or(Some(a))?;
        p.next().is_none().then_some([a, b])
    }

    /// Like `matches`, for a flight: the game does not see the keyboard then, and Windows' own key state may
    /// miss Ctrl. Alt comes with the key itself, so Alt and the letter are enough for a Ctrl+Alt combo.
    pub fn matches_loosely(&self, vk: u32, m: Mods) -> bool {
        self.matches(vk, m) || (self.vk == vk && self.ctrl && self.alt && m.alt && self.shift == m.shift)
    }

    pub fn matches(&self, vk: u32, m: Mods) -> bool {
        self.vk == vk && self.ctrl == m.ctrl && self.alt == m.alt && self.shift == m.shift
    }
}

fn vk_of(name: &str) -> Option<u32> {
    let b = name.as_bytes();
    if b.len() == 1 && (b[0].is_ascii_lowercase() || b[0].is_ascii_digit()) {
        return Some(b[0].to_ascii_uppercase() as u32);
    }
    if let Some(n) = name.strip_prefix('f') {
        if let Ok(n) = n.parse::<u32>() {
            if (1..=24).contains(&n) {
                return Some(0x6F + n);
            }
        }
    }
    Some(match name {
        "enter" | "return" => 0x0D,
        "space" => 0x20,
        "tab" => 0x09,
        "esc" | "escape" => 0x1B,
        "insert" => 0x2D,
        "delete" => 0x2E,
        "home" => 0x24,
        "end" => 0x23,
        "pageup" => 0x21,
        "pagedown" => 0x22,
        "left" => 0x25,
        "up" => 0x26,
        "right" => 0x27,
        "down" => 0x28,
        "comma" | "," => 0xBC,
        "period" | "." => 0xBE,
        "plus" | "=" => 0xBB,
        "minus" | "-" => 0xBD,
        "num*" => 0x6A,
        "num+" => 0x6B,
        "num-" => 0x6D,
        "num/" => 0x6F,
        _ => {
            let n = name.strip_prefix("num")?.parse::<u32>().ok()?;
            if n <= 9 { 0x60 + n } else { return None }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_the_agreed_defaults() {
        assert_eq!(Combo::parse("ctrl+alt+d"), Some(Combo::new(true, true, false, b'D' as u32)));
        assert_eq!(Combo::parse("Ctrl + Alt + F"), Some(Combo::new(true, true, false, b'F' as u32)));
        assert_eq!(Combo::parse("f3"), Some(Combo::new(false, false, false, 0x72)));
        assert_eq!(Combo::parse("c"), Some(Combo::new(false, false, false, b'C' as u32)));
    }

    #[test]
    fn two_keys_and_every_plus() {
        let [a, b] = Combo::parse_two("pageup or ctrl+plus").unwrap();
        let ctrl = Mods { ctrl: true, ..Default::default() };
        assert!(a.matches_sign(0x21, Mods::default()));
        assert!(b.matches_sign(0xBB, ctrl) && b.matches_sign(0x6B, ctrl) && b.matches_sign(0xBB, Mods { shift: true, ..ctrl }));
        assert!(!b.matches_sign(0xBB, Mods::default()) && !b.matches_sign(0xBD, ctrl));
        assert!(Combo::parse("ctrl+minus").unwrap().matches_sign(0x6D, ctrl));
        let [a, b] = Combo::parse_two("t").unwrap();
        assert_eq!(a, b);
        assert!(Combo::parse_two("t or ").is_none() && Combo::parse_two("a or b or c").is_none());
    }

    #[test]
    fn rejects_garbage() {
        assert_eq!(Combo::parse(""), None);
        assert_eq!(Combo::parse("ctrl+"), None);
        assert_eq!(Combo::parse("ctrl+alt"), None);
        assert_eq!(Combo::parse("f99"), None);
        assert_eq!(Combo::parse("hyper+x"), None);
    }

    #[test]
    fn modifiers_must_match_exactly() {
        let c = Combo::parse("ctrl+alt+f").unwrap();
        let on = Mods { ctrl: true, alt: true, shift: false };
        assert!(c.matches(b'F' as u32, on));
        assert!(!c.matches(b'F' as u32, Mods { shift: true, ..on }));
        assert!(!c.matches(b'F' as u32, Mods::default()));
        assert!(!c.matches(b'G' as u32, on));
    }
}
