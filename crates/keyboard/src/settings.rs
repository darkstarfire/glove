//! The settings of the firmware that can be changed without writing another one. The keyboard
//! says which it has; the ones without a line here are left alone.

/// What a setting is, to be shown and checked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Toggle,
    /// On and off, one for each of the first bits.
    Bits(u8),
    /// From, to.
    Number(u32, u32),
    /// Milliseconds, from, to.
    Time(u32, u32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Setting {
    pub id: u16,
    /// Name in the file.
    pub name: &'static str,
    /// Bytes.
    width: usize,
    pub kind: Kind,
}

const fn s(id: u16, name: &'static str, width: usize, kind: Kind) -> Setting {
    Setting { id, name, width, kind }
}

const MS: Kind = Kind::Time(0, 10_000);

pub const SETTINGS: [Setting; 26] = [
    s(1, "grave_escape", 1, Kind::Bits(4)),
    s(2, "combo_term", 2, MS),
    s(3, "auto_shift", 1, Kind::Bits(7)),
    s(4, "auto_shift_timeout", 2, MS),
    s(5, "one_shot_tap_toggle", 1, Kind::Number(0, 50)),
    s(6, "one_shot_timeout", 2, Kind::Time(0, 60_000)),
    s(7, "tapping_term", 2, MS),
    s(9, "mouse_delay", 2, MS),
    s(10, "mouse_interval", 2, MS),
    s(11, "mouse_step", 2, Kind::Number(0, 1000)),
    s(12, "mouse_max_speed", 2, Kind::Number(0, 1000)),
    s(13, "mouse_time_to_max", 2, Kind::Number(0, 1000)),
    s(14, "wheel_delay", 2, MS),
    s(15, "wheel_interval", 2, MS),
    s(16, "wheel_max_speed", 2, Kind::Number(0, 1000)),
    s(17, "wheel_time_to_max", 2, Kind::Number(0, 1000)),
    s(18, "tap_code_delay", 2, Kind::Time(0, 1000)),
    s(19, "tap_hold_caps_delay", 2, Kind::Time(0, 1000)),
    s(20, "tapping_toggle", 1, Kind::Number(0, 100)),
    s(21, "swaps", 4, Kind::Bits(10)),
    s(22, "permissive_hold", 1, Kind::Toggle),
    s(23, "hold_on_other_key_press", 1, Kind::Toggle),
    s(24, "retro_tapping", 1, Kind::Toggle),
    s(25, "quick_tap_term", 2, MS),
    s(26, "chordal_hold", 1, Kind::Toggle),
    s(27, "flow_tap_term", 2, MS),
];

pub fn setting(id: u16) -> Option<&'static Setting> {
    SETTINGS.iter().find(|s| s.id == id)
}

impl Setting {
    pub fn by_name(name: &str) -> Option<&'static Setting> {
        SETTINGS.iter().find(|s| s.name == name)
    }

    pub fn fits(&self, v: u32) -> bool {
        match self.kind {
            Kind::Toggle => v <= 1,
            Kind::Bits(n) => v < 1 << n,
            Kind::Number(a, b) | Kind::Time(a, b) => (a..=b).contains(&v),
        }
    }

    pub(crate) fn decode(&self, b: &[u8]) -> u32 {
        b[..self.width].iter().rev().fold(0, |v, b| v << 8 | *b as u32)
    }

    pub(crate) fn encode(&self, v: u32) -> Vec<u8> {
        v.to_le_bytes()[..self.width].to_vec()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers() {
        assert!(SETTINGS.windows(2).all(|w| w[0].id < w[1].id));
        for s in SETTINGS {
            assert_eq!(Setting::by_name(s.name), Some(&s));
            let top = match s.kind {
                Kind::Toggle => 1,
                Kind::Bits(n) => (1 << n) - 1,
                Kind::Number(_, b) | Kind::Time(_, b) => b,
            };
            assert!(s.fits(top) && !s.fits(top + 1));
            // The biggest one fits in its bytes.
            assert_eq!(s.decode(&s.encode(top)), top, "{}", s.name);
        }
        assert_eq!(setting(7).unwrap().encode(200), [200, 0]);
        assert_eq!(setting(8), None);
    }
}
