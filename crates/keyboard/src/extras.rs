//! What a keyboard keeps besides the keys: macros, and the entries of keys with more than
//! one use (tap dances, combos, key overrides and alternate repeats).

use crate::keycodes::{Code, Proto, BOOTLOADER, NONE};

/// A piece of a macro.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Step {
    /// Keys written as the US layout types them, one byte each: positions, not letters
    /// (`Legends::type_out` and `Legends::read_back` go from and to the layout in use).
    Type(String),
    Tap(Code),
    Down(Code),
    Up(Code),
    /// Milliseconds.
    Pause(u16),
    /// A whole macro this program does not understand, kept as it is.
    Raw(Vec<u8>),
}

pub type Macro = Vec<Step>;

pub const MAX_PAUSE: u16 = 254 + 254 * 255;

/// Marks of the firmware inside the text of a macro.
const MARK: u8 = 1;
const TAP: u8 = 1;
const PAUSE: u8 = 4;
/// The same as tap, down and up, for codes of two bytes.
const WIDE: u8 = 4;

fn step_key(what: u8, c: Code) -> Option<Step> {
    Some(match what {
        1 => Step::Tap(c),
        2 => Step::Down(c),
        3 => Step::Up(c),
        _ => return None,
    })
}

fn decode(b: &[u8], p: Proto) -> Option<Macro> {
    let mut out = Macro::new();
    let mut it = b.iter().copied();
    while let Some(c) = it.next() {
        if c != MARK {
            if !c.is_ascii() {
                return None;
            }
            match out.last_mut() {
                Some(Step::Type(s)) => s.push(c as char),
                _ => out.push(Step::Type((c as char).to_string())),
            }
            continue;
        }
        let what = it.next()?;
        let a = it.next()?;
        out.push(match what {
            1..=3 => step_key(what, Code::decode(a as u16, p))?,
            PAUSE => Step::Pause((a as u16 - 1) + (it.next()? as u16 - 1) * 255),
            5..=7 => {
                let v = u16::from_le_bytes([a, it.next()?]);
                // A zero would end the macro: the codes with a zero in the low byte go swapped.
                step_key(what - WIDE, Code::decode(if v > 0xFF00 { v << 8 } else { v }, p))?
            }
            _ => return None,
        });
    }
    Some(out)
}

/// The bytes of a macro, without the zero at the end. `None`: the keyboard cannot keep it.
pub fn encode(m: &[Step], p: Proto) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    for s in m {
        let (what, c) = match s {
            Step::Type(t) if t.bytes().all(|b| b.is_ascii() && b > MARK) => {
                out.extend_from_slice(t.as_bytes());
                continue;
            }
            Step::Pause(ms) if *ms <= MAX_PAUSE => {
                out.extend_from_slice(&[MARK, PAUSE, (ms % 255) as u8 + 1, (ms / 255) as u8 + 1]);
                continue;
            }
            Step::Raw(b) if !b.contains(&0) => {
                out.extend_from_slice(b);
                continue;
            }
            Step::Type(_) | Step::Pause(_) | Step::Raw(_) => return None,
            Step::Tap(c) => (TAP, c),
            Step::Down(c) => (TAP + 1, c),
            Step::Up(c) => (TAP + 2, c),
        };
        match c.encode(p)?.to_le_bytes() {
            [0, 0] => return None,
            [lo, 0] => out.extend_from_slice(&[MARK, what, lo]),
            [_, 0xFF] => return None,
            [0, hi] => out.extend_from_slice(&[MARK, what + WIDE, hi, 0xFF]),
            [lo, hi] => out.extend_from_slice(&[MARK, what + WIDE, lo, hi]),
        }
    }
    Some(out)
}

/// The macros one after the other, each with a zero at the end.
pub fn decode_all(b: &[u8], count: u8, p: Proto) -> Vec<Macro> {
    let mut parts = b.split(|b| *b == 0);
    (0..count)
        .map(|_| {
            let b = parts.next().unwrap_or_default();
            // Only what goes back exactly as it was is taken apart.
            match decode(b, p) {
                Some(m) if encode(&m, p).as_deref() == Some(b) => m,
                _ => vec![Step::Raw(b.to_vec())],
            }
        })
        .collect()
}

pub fn encode_all(m: &[Macro], p: Proto) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    for m in m {
        out.extend(encode(m, p)?);
        out.push(0);
    }
    Some(out)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    /// One key: tapped, held, tapped twice, tapped and held.
    Dance,
    /// Keys pressed together become another.
    Combo,
    /// A key with some modifiers becomes another.
    Override,
    /// What the alternate repeat key does after a key.
    Repeat,
}

pub const KINDS: [Kind; 4] = [Kind::Dance, Kind::Combo, Kind::Override, Kind::Repeat];

impl Kind {
    pub fn index(self) -> usize {
        self as usize
    }
    /// How many keys it has.
    pub fn codes(self) -> usize {
        [4, 5, 2, 2][self.index()]
    }
    /// The sizes, in bytes, of the numbers after the keys.
    fn widths(self) -> &'static [usize] {
        match self {
            Kind::Dance => &[2],
            Kind::Combo => &[],
            Kind::Override => &[2, 1, 1, 1, 1],
            Kind::Repeat => &[1, 1],
        }
    }
    /// The number of the operation that reads it; the next one writes.
    pub(crate) fn op(self) -> u8 {
        self as u8 * 2 + 1
    }
}

/// The numbers of an override, in order.
pub const LAYERS: usize = 0;
pub const MODS: usize = 1;
pub const NOT_MODS: usize = 2;
pub const HIDDEN_MODS: usize = 3;
pub const OPTIONS: usize = 4;
pub const OVERRIDE_ON: u16 = 0x80;
/// Starts with the key, with the modifier, or when one of the unwanted is let go: the
/// usual way.
pub const OVERRIDE_USUAL: u16 = 0x07;
/// The numbers of an alternate repeat.
pub const REPEAT_MODS: usize = 0;
pub const REPEAT_OPTIONS: usize = 1;
pub const REPEAT_ON: u16 = 0x08;

/// One entry: its keys and, after them, its numbers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub kind: Kind,
    pub codes: Vec<Code>,
    pub numbers: Vec<u16>,
}

impl Entry {
    pub fn empty(kind: Kind) -> Self {
        Self { kind, codes: vec![NONE; kind.codes()], numbers: vec![0; kind.widths().len()] }
    }

    pub fn is_empty(&self) -> bool {
        self.codes.iter().all(|c| *c == NONE)
    }

    pub(crate) fn decode(kind: Kind, b: &[u8], p: Proto) -> Self {
        let n = kind.codes();
        let codes = b.chunks_exact(2).take(n).map(|c| Code::decode(u16::from_le_bytes([c[0], c[1]]), p)).collect();
        let mut at = n * 2;
        let numbers = kind.widths().iter().map(|w| {
            let v = if *w == 2 { u16::from_le_bytes([b[at], b[at + 1]]) } else { b[at] as u16 };
            at += w;
            v
        });
        Self { kind, codes, numbers: numbers.collect() }
    }

    /// `None`: a key or a number that does not fit.
    pub fn encode(&self, p: Proto) -> Option<Vec<u8>> {
        if self.codes.len() != self.kind.codes() || self.numbers.len() != self.kind.widths().len() {
            return None;
        }
        let mut out = Vec::new();
        for c in &self.codes {
            out.extend(c.encode(p)?.to_le_bytes());
        }
        for (v, w) in self.numbers.iter().zip(self.kind.widths()) {
            if *w == 2 {
                out.extend(v.to_le_bytes());
            } else {
                out.push(u8::try_from(*v).ok()?);
            }
        }
        Some(out)
    }

    pub(crate) fn needs_unlock(&self) -> bool {
        self.codes.contains(&BOOTLOADER)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keycodes::{key, CTRL};

    #[test]
    fn macros_go_and_come_back() {
        let m = vec![
            vec![
                Step::Type("Oi; [a".into()),
                Step::Down(key("KC_LEFT_CTRL")),
                Step::Tap(key("KC_C")),
                Step::Up(key("KC_LEFT_CTRL")),
                Step::Pause(500),
                Step::Tap(Code::Mods { mods: CTRL, key: 6 }),
                // The low byte is a zero.
                Step::Tap(key("QK_MACRO_0")),
            ],
            vec![],
            vec![Step::Pause(0), Step::Pause(MAX_PAUSE)],
        ];
        let b = encode_all(&m, Proto::New).unwrap();
        assert_eq!(b.iter().filter(|b| **b == 0).count(), 3);
        assert_eq!(&b[..6], b"Oi; [a");
        let pause = [1, 4, 500u16.rem_euclid(255) as u8 + 1, 2];
        assert!(b.windows(4).any(|w| w == pause));
        assert_eq!(decode_all(&b, 3, Proto::New), m);
        assert!(encode(&[Step::Tap(NONE)], Proto::New).is_none());
        assert!(encode(&[Step::Type("ç".into())], Proto::New).is_none());
        assert!(encode(&[Step::Pause(MAX_PAUSE + 1)], Proto::New).is_none());
    }

    /// Whatever is in the memory goes back as it was.
    #[test]
    fn unknown_macros_are_kept() {
        for b in [&[1u8, 9, 9][..], &[1], &[1, 1], &[1, 4, 5], &[1, 5, 4], &[0xFF, 0xFF], b"a\x01", &[1, 5, 4, 0xFF, 1, 5, 4, 1], &[1, 6, 9, 9]] {
            let m = decode_all(b, 1, Proto::New);
            assert_eq!(encode(&m[0], Proto::New).as_deref(), Some(b), "{b:?} {m:?}");
        }
        let mut seed = 7u32;
        for _ in 0..20_000 {
            let b: Vec<u8> = (0..8)
                .map(|_| {
                    seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12345);
                    let v = (seed >> 16) as u8;
                    if v < 128 { v % 8 + 1 } else { v }
                })
                .collect();
            for p in [Proto::Old, Proto::New] {
                assert_eq!(encode(&decode_all(&b, 1, p)[0], p).as_deref(), Some(&b[..]));
            }
        }
        assert_eq!(decode_all(b"a", 3, Proto::New).len(), 3);
    }

    #[test]
    fn entries_go_and_come_back() {
        let b: Vec<u8> = (1..=10).collect();
        for k in KINDS {
            let e = Entry::decode(k, &b, Proto::New);
            let out = e.encode(Proto::New).unwrap();
            assert_eq!(out, b[..out.len()], "{k:?}");
            assert_eq!(out.len(), if k == Kind::Repeat { 6 } else { 10 });
        }
        let e = Entry { kind: Kind::Dance, codes: vec![key("KC_A"), Code::Layer(crate::keycodes::LayerOp::Hold, 1), NONE, NONE], numbers: vec![200] };
        assert_eq!(e.encode(Proto::New).unwrap(), [4, 0, 0x21, 0x52, 0, 0, 0, 0, 200, 0]);
        assert!(Entry::empty(Kind::Combo).is_empty());
    }
}
