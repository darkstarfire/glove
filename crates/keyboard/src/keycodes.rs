//! What a key does: the number the keyboard keeps, taken apart. The numbers changed between
//! the versions of the protocol; `Code` is the same in both. Whatever is not known stays as
//! the number it is, and goes back unchanged.

use crate::table::TABLE;

/// Which numbers the keyboard uses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Proto {
    /// Extended protocol up to 5.
    Old,
    /// Extended protocol 6.
    New,
}

/// The modifiers in the five bits of the firmware.
pub const CTRL: u8 = 1;
pub const SHIFT: u8 = 2;
pub const ALT: u8 = 4;
pub const SUPER: u8 = 8;
/// The ones of the right side (all of them).
pub const RIGHT: u8 = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LayerOp {
    /// Goes to the layer and stays.
    To,
    /// While held.
    Hold,
    /// The layer the keyboard starts from, until it is unplugged.
    Default,
    /// The same, kept in the keyboard.
    KeptDefault,
    /// Turns it on and off.
    Toggle,
    /// For the next key only.
    OneShot,
    /// While held; tapped several times, stays on.
    TapToggle,
}

/// Name in the file, number of each version.
const OPS: [(LayerOp, &str, u16, Option<u16>); 7] = [
    (LayerOp::To, "TO", 0x5200, Some(0x5010)),
    (LayerOp::Hold, "MO", 0x5220, Some(0x5100)),
    (LayerOp::Default, "DF", 0x5240, Some(0x5200)),
    (LayerOp::Toggle, "TG", 0x5260, Some(0x5300)),
    (LayerOp::OneShot, "OSL", 0x5280, Some(0x5400)),
    (LayerOp::TapToggle, "TT", 0x52C0, Some(0x5800)),
    (LayerOp::KeptDefault, "PDF", 0x52E0, None),
];

/// The keys inside another code (held, with modifiers) are the ones of one byte, in the
/// numbers of the protocol 6.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Code {
    /// A key of the table (its number in the protocol 6).
    Named(u16),
    /// A key together with modifiers.
    Mods { mods: u8, key: u8 },
    /// A key when tapped, modifiers when held.
    ModTap { mods: u8, key: u8 },
    /// A key when tapped, a layer when held.
    LayerTap { layer: u8, key: u8 },
    /// A layer with modifiers, while held.
    LayerMod { layer: u8, mods: u8 },
    Layer(LayerOp, u8),
    /// Modifiers for the next key only.
    OneShotMod(u8),
    TapDance(u8),
    /// A number with no name here.
    Raw(u16),
}

pub const NONE: Code = Code::Named(0);
/// What the layer below has.
pub const BELOW: Code = Code::Named(1);
/// Puts the keyboard in the mode of writing the firmware.
pub const BOOTLOADER: Code = Code::Named(0x7C00);

fn by_new(v: u16) -> Option<usize> {
    TABLE.binary_search_by_key(&v, |e| e.1).ok()
}

/// The number in the protocol 6 of a number of the table in `p`.
fn to_new(v: u16, p: Proto) -> Option<u16> {
    match p {
        Proto::New => by_new(v).map(|_| v),
        Proto::Old => TABLE.iter().find(|e| e.2 == Some(v)).map(|e| e.1),
    }
}

fn from_new(v: u16, p: Proto) -> Option<u16> {
    let e = &TABLE[by_new(v)?];
    match p {
        Proto::New => Some(e.1),
        Proto::Old => e.2,
    }
}

fn key_to_new(b: u8, p: Proto) -> Option<u8> {
    to_new(b as u16, p).and_then(|v| u8::try_from(v).ok())
}

fn key_from_new(b: u8, p: Proto) -> Option<u16> {
    from_new(b as u16, p).filter(|v| *v < 0x100)
}

/// The number of a named key (panics for a name that does not exist: only for the ones
/// written in this program, all checked by a test).
pub fn key(name: &str) -> Code {
    named(name).unwrap_or_else(|| panic!("no key {name}"))
}

/// Every key with a name.
pub fn all() -> impl Iterator<Item = Code> {
    TABLE.iter().map(|e| Code::Named(e.1))
}

fn named(name: &str) -> Option<Code> {
    TABLE.iter().find(|e| e.0 == name).map(|e| Code::Named(e.1))
}

impl Code {
    pub fn decode(v: u16, p: Proto) -> Code {
        Self::known(v, p).unwrap_or(Code::Raw(v))
    }

    fn known(v: u16, p: Proto) -> Option<Code> {
        let mods = (v >> 8) as u8 & 0x1F;
        let low = v as u8;
        let some_mod = |m: u8| (m & 0xF != 0).then_some(m);
        let tap = if p == Proto::New { 0x2000..=0x3FFF } else { 0x6000..=0x7FFF };
        match v {
            0x0100..=0x1FFF => return Some(Code::Mods { mods: some_mod(mods)?, key: key_to_new(low, p)? }),
            v if tap.contains(&v) => return Some(Code::ModTap { mods: some_mod(mods)?, key: key_to_new(low, p)? }),
            0x4000..=0x4FFF => return Some(Code::LayerTap { layer: mods & 0xF, key: key_to_new(low, p)? }),
            0x5700..=0x57FF => return Some(Code::TapDance(low)),
            _ => {}
        }
        match p {
            Proto::New => match v {
                0x5000..=0x51FF => return Some(Code::LayerMod { layer: (v >> 5) as u8 & 0xF, mods: some_mod(low & 0x1F)? }),
                0x52A0..=0x52BF => return Some(Code::OneShotMod(some_mod(low & 0x1F)?)),
                _ => {}
            },
            Proto::Old => match v {
                0x5900..=0x59FF => return Some(Code::LayerMod { layer: low >> 4, mods: some_mod(low & 0xF)? }),
                0x5500..=0x551F => return Some(Code::OneShotMod(some_mod(low)?)),
                _ => {}
            },
        }
        for (op, _, new, old) in OPS {
            let (base, n) = match (p, old) {
                (Proto::New, _) => (new, 32),
                (Proto::Old, Some(old)) => (old, if op == LayerOp::To { 16 } else { 32 }),
                (Proto::Old, None) => continue,
            };
            if v >= base && v - base < n {
                return Some(Code::Layer(op, (v - base) as u8));
            }
        }
        to_new(v, p).map(Code::Named)
    }

    /// The number for the keyboard; `None` when its protocol has no such thing.
    pub fn encode(self, p: Proto) -> Option<u16> {
        let old = p == Proto::Old;
        let v = match self {
            Code::Named(v) => from_new(v, p)?,
            Code::Mods { mods, key } => (mods as u16 & 0x1F) << 8 | key_from_new(key, p)?,
            Code::ModTap { mods, key } => (if old { 0x6000 } else { 0x2000 }) | (mods as u16 & 0x1F) << 8 | key_from_new(key, p)?,
            Code::LayerTap { layer, key } if layer < 16 => 0x4000 | (layer as u16) << 8 | key_from_new(key, p)?,
            Code::LayerMod { layer, mods } if layer < 16 && !old => 0x5000 | (layer as u16) << 5 | (mods as u16 & 0x1F),
            Code::LayerMod { layer, mods } if layer < 16 && mods < 16 => 0x5900 | (layer as u16) << 4 | mods as u16,
            Code::Layer(op, layer) => {
                let o = OPS.iter().find(|o| o.0 == op)?;
                let max = if old && op == LayerOp::To { 16 } else { 32 };
                (if old { o.3? } else { o.2 }) + (layer < max).then_some(layer as u16)?
            }
            Code::OneShotMod(m) => (if old { 0x5500 } else { 0x52A0 }) | (m as u16 & 0x1F),
            Code::TapDance(n) => 0x5700 | n as u16,
            Code::Raw(v) => v,
            _ => return None,
        };
        // What another reading of the same number would be is not what was asked.
        (Self::decode(v, p) == self).then_some(v)
    }

    /// The name in the configuration file, as QMK writes it.
    pub fn name(self) -> String {
        let key = |k: u8| by_new(k as u16).map_or("KC_NO", |i| TABLE[i].0);
        match self {
            Code::Named(v) => by_new(v).map_or_else(|| format!("0x{v:04X}"), |i| TABLE[i].0.to_string()),
            Code::Mods { mods, key: k } => format!("MODS({},{})", mods_name(mods), key(k)),
            Code::ModTap { mods, key: k } => format!("MT({},{})", mods_name(mods), key(k)),
            Code::LayerTap { layer, key: k } => format!("LT({layer},{})", key(k)),
            Code::LayerMod { layer, mods } => format!("LM({layer},{})", mods_name(mods)),
            Code::Layer(op, l) => format!("{}({l})", OPS.iter().find(|o| o.0 == op).map_or("", |o| o.1)),
            Code::OneShotMod(m) => format!("OSM({})", mods_name(m)),
            Code::TapDance(n) => format!("TD({n})"),
            Code::Raw(v) => format!("0x{v:04X}"),
        }
    }

    pub fn parse(s: &str) -> Option<Code> {
        let s = s.trim();
        if let Some(h) = s.strip_prefix("0x") {
            return u16::from_str_radix(h, 16).ok().map(Code::Raw);
        }
        let Some((f, rest)) = s.split_once('(') else { return named(s) };
        let args: Vec<&str> = rest.strip_suffix(')')?.split(',').map(str::trim).collect();
        let key = |s: &str| match named(s)? {
            Code::Named(v) => u8::try_from(v).ok(),
            _ => None,
        };
        let layer = |s: &str, max: u8| s.parse::<u8>().ok().filter(|l| *l < max);
        Some(match (f, args.as_slice()) {
            ("MODS", [m, k]) => Code::Mods { mods: mods_parse(m)?, key: key(k)? },
            ("MT", [m, k]) => Code::ModTap { mods: mods_parse(m)?, key: key(k)? },
            ("LT", [l, k]) => Code::LayerTap { layer: layer(l, 16)?, key: key(k)? },
            ("LM", [l, m]) => Code::LayerMod { layer: layer(l, 16)?, mods: mods_parse(m)? },
            ("OSM", [m]) => Code::OneShotMod(mods_parse(m)?),
            ("TD", [n]) => Code::TapDance(n.parse().ok()?),
            (op, [l]) => Code::Layer(OPS.iter().find(|o| o.1 == op)?.0, layer(l, 32)?),
            _ => return None,
        })
    }

    /// The layer this key leads to.
    pub fn layer(self) -> Option<u8> {
        match self {
            Code::Layer(_, l) | Code::LayerTap { layer: l, .. } | Code::LayerMod { layer: l, .. } => Some(l),
            _ => None,
        }
    }
}

const MODS: [(u8, &str); 4] = [(CTRL, "CTL"), (SHIFT, "SFT"), (ALT, "ALT"), (SUPER, "GUI")];

fn mods_name(m: u8) -> String {
    let side = if m & RIGHT != 0 { 'R' } else { 'L' };
    MODS.iter().filter(|(b, _)| m & b != 0).map(|(_, n)| format!("MOD_{side}{n}")).collect::<Vec<_>>().join("|")
}

fn mods_parse(s: &str) -> Option<u8> {
    let mut m = 0;
    let mut right = None;
    for t in s.split('|') {
        let t = t.trim().strip_prefix("MOD_")?;
        let (side, name) = (t.get(..1)?, t.get(1..)?);
        let r = match side {
            "R" => true,
            "L" => false,
            _ => return None,
        };
        if right.is_some_and(|x| x != r) {
            return None;
        }
        right = Some(r);
        m |= MODS.iter().find(|x| x.1 == name)?.0;
    }
    Some(m | if right? { RIGHT } else { 0 })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_is_in_order() {
        assert!(TABLE.windows(2).all(|w| w[0].1 < w[1].1));
    }

    /// Every number of both versions goes back as it came, and through the name too.
    #[test]
    fn every_number_survives() {
        for p in [Proto::Old, Proto::New] {
            for v in 0..=0xFFFFu16 {
                let c = Code::decode(v, p);
                assert_eq!(c.encode(p), Some(v), "{p:?} {v:04X} {c:?}");
                assert_eq!(Code::parse(&c.name()), Some(c), "{p:?} {v:04X} {}", c.name());
            }
        }
    }

    #[test]
    fn known_numbers() {
        // From the macros of QMK: LT(1, KC_A), MT(MOD_LCTL, KC_A), MO(1), TO(2), OSM(MOD_LSFT).
        let a = 4;
        for (c, new, old) in [
            (Code::LayerTap { layer: 1, key: a }, 0x4104, 0x4104),
            (Code::ModTap { mods: CTRL, key: a }, 0x2104, 0x6104),
            (Code::Layer(LayerOp::Hold, 1), 0x5221, 0x5101),
            (Code::Layer(LayerOp::To, 2), 0x5202, 0x5012),
            (Code::Layer(LayerOp::Toggle, 3), 0x5263, 0x5303),
            (Code::Layer(LayerOp::TapToggle, 1), 0x52C1, 0x5801),
            (Code::OneShotMod(SHIFT), 0x52A2, 0x5502),
            (Code::Mods { mods: CTRL | SHIFT, key: a }, 0x0304, 0x0304),
            (Code::LayerMod { layer: 1, mods: ALT }, 0x5024, 0x5914),
            (key("QK_MOUSE_CURSOR_UP"), 0x00CD, 0x00F0),
            (BOOTLOADER, 0x7C00, 0x5C00),
        ] {
            assert_eq!(c.encode(Proto::New), Some(new), "{c:?}");
            assert_eq!(c.encode(Proto::Old), Some(old), "{c:?}");
        }
        assert_eq!(key("QK_CAPS_WORD_TOGGLE").encode(Proto::Old), None);
        assert_eq!(Code::LayerTap { layer: 16, key: a }.encode(Proto::New), None);
    }

    #[test]
    fn bad_names() {
        for s in ["", "KC_NOPE", "MO(32)", "MO(x)", "LT(1)", "MT(MOD_LCTL|MOD_RSFT,KC_A)", "MT(,KC_A)", "0xZZ", "LT(1,QK_BOOTLOADER)", "MODS(MOD_é,KC_A)"] {
            assert_eq!(Code::parse(s), None, "{s}");
        }
    }
}
