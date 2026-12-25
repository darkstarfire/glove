//! What the keyboard says about itself: the matrix and where each key is. It comes from
//! outside, so everything has a limit and is checked.

use std::io::Read;

use serde_json::Value;

use crate::lights::Declared;
use crate::{invalid, Error, Result};

/// The most the keyboard may send, compressed and not.
pub const MAX_PACKED: usize = 64 * 1024;
const MAX_JSON: u64 = 1024 * 1024;
const MAX_DICT: u64 = 64 * 1024 * 1024;
const MAX_KEYS: usize = 1024;
/// Farthest a key may be, in key widths.
const MAX_POS: f32 = 200.0;

/// A key or one direction of a knob, in key widths.
#[derive(Clone, Debug, PartialEq)]
pub struct Key {
    pub what: Part,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    /// Turned by `r` degrees (clockwise) around (`rx`, `ry`).
    pub r: f32,
    pub rx: f32,
    pub ry: f32,
    /// Only in one of the choices of assembly: (which option, which choice).
    pub option: Option<(usize, u32)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Part {
    Key { row: u8, col: u8 },
    /// A knob and the direction (0 clockwise, 1 counterclockwise).
    Knob { index: u8, dir: u8 },
}

/// A choice of how the keyboard is assembled (a split space bar…).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Choice {
    pub name: String,
    /// Empty: yes or no.
    pub options: Vec<String>,
}

impl Choice {
    pub fn count(&self) -> u32 {
        if self.options.is_empty() { 2 } else { self.options.len() as u32 }
    }
    fn bits(&self) -> u32 {
        32 - (self.count() - 1).leading_zeros()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Definition {
    pub rows: u8,
    pub cols: u8,
    pub keys: Vec<Key>,
    pub choices: Vec<Choice>,
    pub knobs: u8,
    pub lights: Declared,
}

/// The dictionary an xz file asks for (its first block header), to refuse one that would take
/// all the memory before reading it.
fn dict_size(d: &[u8]) -> Option<u64> {
    if d.get(..6)? != b"\xfd7zXZ\0" {
        return None;
    }
    let flags = *d.get(13)?;
    // One filter only.
    if flags & 0x3F != 0 {
        return None;
    }
    let mut i = 14;
    for bit in [0x40, 0x80] {
        if flags & bit != 0 {
            while *d.get(i)? & 0x80 != 0 {
                i += 1;
            }
            i += 1;
        }
    }
    let (filter, size, bits) = (*d.get(i)?, *d.get(i + 1)?, *d.get(i + 2)? as u64);
    (filter == 0x21 && size == 1 && bits < 40).then(|| (2 | bits & 1) << (bits / 2 + 11))
}

impl Definition {
    /// From what the keyboard sent: an xz file with a JSON inside.
    pub fn unpack(packed: &[u8]) -> Result<Self> {
        if packed.len() > MAX_PACKED || !dict_size(packed).is_some_and(|d| d <= MAX_DICT) {
            return invalid("description: not a compressed file it can read");
        }
        let mut json = Vec::new();
        lzma_rust2::XzReader::new(packed, false).take(MAX_JSON + 1).read_to_end(&mut json).map_err(|e| Error::Invalid(format!("description: {e}")))?;
        if json.len() as u64 > MAX_JSON {
            return invalid("description: too big");
        }
        Self::parse(&json)
    }

    pub fn parse(json: &[u8]) -> Result<Self> {
        let v: Value = serde_json::from_slice(json).map_err(|e| Error::Invalid(format!("description: {e}")))?;
        let size = |k: &str| v["matrix"][k].as_u64().filter(|n| (1..=64).contains(n)).map(|n| n as u8);
        let (Some(rows), Some(cols)) = (size("rows"), size("cols")) else { return invalid("description: matrix") };
        let choices = v["layouts"]["labels"].as_array().map(|a| a.iter().map(choice).collect::<Option<Vec<_>>>()).unwrap_or(Some(Vec::new()));
        let Some(choices) = choices.filter(|c| c.iter().map(Choice::bits).sum::<u32>() <= 32) else { return invalid("description: options") };
        let Some(map) = v["layouts"]["keymap"].as_array() else { return invalid("description: no keys") };
        let mut keys = place(map)?;
        for k in &keys {
            match k.what {
                Part::Key { row, col } if row >= rows || col >= cols => return invalid(format!("description: key {row},{col} outside the matrix")),
                Part::Knob { index, dir } if index >= 32 || dir > 1 => return invalid("description: knob"),
                _ => {}
            }
            if k.option.is_some_and(|(i, c)| i >= choices.len() || c >= choices[i].count()) {
                return invalid("description: option of a key");
            }
        }
        if keys.is_empty() {
            return invalid("description: no keys");
        }
        align_options(&mut keys);
        let knobs = keys.iter().filter_map(|k| if let Part::Knob { index, .. } = k.what { Some(index + 1) } else { None }).max().unwrap_or(0);
        Ok(Self { rows, cols, keys, choices, knobs, lights: Declared::parse(&v["lighting"]) })
    }

    /// The choices of assembly in the number the keyboard keeps: the last one in the low bits.
    pub fn split_options(&self, mut v: u32) -> Vec<u32> {
        let mut out: Vec<u32> = self
            .choices
            .iter()
            .rev()
            .map(|c| {
                let b = c.bits();
                let n = v & ((1u64 << b) - 1) as u32;
                v = v.checked_shr(b).unwrap_or(0);
                n.min(c.count() - 1)
            })
            .collect();
        out.reverse();
        out
    }

    pub fn join_options(&self, picks: &[u32]) -> u32 {
        self.choices.iter().zip(picks).fold(0u64, |v, (c, p)| v << c.bits() | *p as u64) as u32
    }

    /// The keys of the assembly in use.
    pub fn visible(&self, options: u32) -> impl Iterator<Item = &Key> {
        let picks = self.split_options(options);
        self.keys.iter().filter(move |k| k.option.is_none_or(|(i, c)| picks.get(i) == Some(&c)))
    }
}

fn choice(v: &Value) -> Option<Choice> {
    match v {
        Value::String(s) => Some(Choice { name: s.clone(), options: Vec::new() }),
        Value::Array(a) if (3..=65).contains(&a.len()) => {
            let mut t = a.iter().map(|s| s.as_str().map(String::from)).collect::<Option<Vec<_>>>()?;
            let name = t.remove(0);
            Some(Choice { name, options: t })
        }
        _ => None,
    }
}

/// The positions, in the format of the keyboard-layout-editor: rows of texts (a key) and
/// objects (what changes for the next key).
fn place(rows: &[Value]) -> Result<Vec<Key>> {
    let mut keys = Vec::new();
    let (mut x, mut y, mut r, mut rx, mut ry) = (0f32, 0f32, 0f32, 0f32, 0f32);
    for row in rows {
        // An object outside a row is the title of the drawing.
        let Some(items) = row.as_array() else { continue };
        let (mut w, mut h, mut decal) = (1f32, 1f32, false);
        for it in items {
            match it {
                Value::Object(o) => {
                    let num = |k: &str| o.get(k).and_then(Value::as_f64).map(|v| v as f32);
                    r = num("r").unwrap_or(r);
                    if let Some(v) = num("rx") {
                        rx = v;
                        x = rx;
                        y = ry;
                    }
                    if let Some(v) = num("ry") {
                        ry = v;
                        x = rx;
                        y = ry;
                    }
                    x += num("x").unwrap_or(0.0);
                    y += num("y").unwrap_or(0.0);
                    w = num("w").unwrap_or(w);
                    h = num("h").unwrap_or(h);
                    decal = o.get("d").and_then(Value::as_bool).unwrap_or(decal);
                }
                Value::String(s) => {
                    if keys.len() >= MAX_KEYS {
                        return invalid("description: too many keys");
                    }
                    let ok = |v: f32| v.is_finite() && v.abs() <= MAX_POS;
                    if ![x, y, rx, ry].into_iter().all(ok) || !(r.is_finite() && r.abs() <= 360.0) || ![w, h].into_iter().all(|v| (0.1..=40.0).contains(&v)) {
                        return invalid("description: position of a key");
                    }
                    if let Some((what, option)) = labels(s)? {
                        keys.push(Key { what, x, y, w, h, r, rx, ry, option });
                    } else if !decal {
                        return invalid("description: key without a place in the matrix");
                    }
                    x += w;
                    (w, h, decal) = (1.0, 1.0, false);
                }
                _ => return invalid("description: row of keys"),
            }
        }
        y += 1.0;
        x = rx;
    }
    Ok(keys)
}

/// The texts of a key: "row,column" at the top left, "option,choice" at the bottom right and
/// "e" in the middle for a knob. `None`: a drawing that is not a key.
#[allow(clippy::type_complexity)]
fn labels(s: &str) -> Result<Option<(Part, Option<(usize, u32)>)>> {
    let t: Vec<&str> = s.split('\n').collect();
    let pair = |i: usize| -> Option<(u32, u32)> {
        let (a, b) = t.get(i)?.trim().split_once(',')?;
        Some((a.trim().parse().ok()?, b.trim().parse().ok()?))
    };
    let Some((a, b)) = pair(0) else { return Ok(None) };
    let (Ok(a), Ok(b)) = (u8::try_from(a), u8::try_from(b)) else { return invalid("description: number of a key") };
    let knob = t.get(9).is_some_and(|s| s.trim() == "e");
    let what = if knob { Part::Knob { index: a, dir: b } } else { Part::Key { row: a, col: b } };
    Ok(Some((what, pair(3).map(|(i, c)| (i as usize, c)))))
}

/// The keys of the other choices of an option are drawn beside the keyboard in the
/// description: they go to the place of the first choice.
fn align_options(keys: &mut [Key]) {
    let corner = |keys: &[Key], o: (usize, u32)| {
        keys.iter().filter(|k| k.option == Some(o)).fold(None, |m: Option<(f32, f32)>, k| Some(m.map_or((k.x, k.y), |m| (m.0.min(k.x), m.1.min(k.y)))))
    };
    let mut others: Vec<(usize, u32)> = keys.iter().filter_map(|k| k.option).filter(|o| o.1 > 0).collect();
    others.sort_unstable();
    others.dedup();
    for o in others {
        let (Some(to), Some(from)) = (corner(keys, (o.0, 0)), corner(keys, o)) else { continue };
        let (dx, dy) = (to.0 - from.0, to.1 - from.1);
        for k in keys.iter_mut().filter(|k| k.option == Some(o)) {
            k.x += dx;
            k.y += dy;
            k.rx += dx;
            k.ry += dy;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn def(keymap: &str, labels: &str) -> Result<Definition> {
        Definition::parse(format!(r#"{{"matrix":{{"rows":4,"cols":4}},"layouts":{{"labels":{labels},"keymap":{keymap}}}}}"#).as_bytes())
    }

    #[test]
    fn silakka54() {
        let d = Definition::unpack(include_bytes!("../tests/data/silakka54.definition.xz")).unwrap();
        assert_eq!((d.rows, d.cols, d.keys.len(), d.knobs), (10, 6, 54, 0));
        let k = d.keys.iter().find(|k| k.what == Part::Key { row: 0, col: 0 }).unwrap();
        assert_eq!((k.x, k.y), (0.0, 0.25));
        // The last thumb key of the right half.
        let k = d.keys.last().unwrap();
        assert_eq!(k.what, Part::Key { row: 9, col: 3 });
        let mut all: Vec<_> = d.keys.iter().map(|k| k.what).collect();
        all.dedup();
        assert_eq!(all.len(), 54);
    }

    #[test]
    fn turned_keys_and_knobs() {
        let d = def(r#"[["0,0",{"w":2},"0,1"],[{"r":15,"rx":3,"ry":4,"y":-1,"x":0.5},"1,0"],[{"r":0,"rx":0,"ry":0},"0,1\n\n\n\n\n\n\n\n\ne"]]"#, "[]").unwrap();
        assert_eq!((d.keys[1].x, d.keys[1].w), (1.0, 2.0));
        let k = &d.keys[2];
        assert_eq!((k.x, k.y, k.r, k.rx, k.ry), (3.5, 3.0, 15.0, 3.0, 4.0));
        assert_eq!(d.keys[3].what, Part::Knob { index: 0, dir: 1 });
        assert_eq!(d.knobs, 1);
    }

    #[test]
    fn assembly_options() {
        let labels = r#"["Split",["Bottom","a","b","c"]]"#;
        let d = def(r#"[["0,0\n\n\n0,0",{"x":5},"0,1\n\n\n0,1","0,2\n\n\n0,1"],["1,0\n\n\n1,2","1,1"]]"#, labels).unwrap();
        assert_eq!(d.split_options(0b110), [1, 2]);
        assert_eq!(d.join_options(&[1, 2]), 0b110);
        let seen: Vec<_> = d.visible(0b100).map(|k| k.what).collect();
        assert_eq!(seen, [Part::Key { row: 0, col: 1 }, Part::Key { row: 0, col: 2 }, Part::Key { row: 1, col: 1 }]);
        // The other choice goes to the place of the first.
        assert_eq!((d.keys[1].x, d.keys[2].x), (0.0, 1.0));
    }

    #[test]
    fn refuses_what_makes_no_sense() {
        for bad in [
            r#"[["4,0"]]"#, r#"[["0,4"]]"#, r#"[["300,0"]]"#, r#"[]"#, r#"[[]]"#, r#"[["x"]]"#, r#"[[5]]"#, r#"[[{"x":1e30},"0,0"]]"#,
            r#"[[{"w":0},"0,0"]]"#, r#"[["0,0\n\n\n0,0"]]"#, r#"[["0,2\n\n\n\n\n\n\n\n\ne"]]"#, "7",
        ] {
            assert!(def(bad, "[]").is_err(), "{bad}");
        }
        assert!(def(r#"[["0,0"]]"#, "[7]").is_err());
        for bad in ["", "{", "[]", r#"{"matrix":{"rows":0,"cols":4}}"#, r#"{"matrix":{"rows":65,"cols":4}}"#] {
            assert!(Definition::parse(bad.as_bytes()).is_err(), "{bad}");
        }
        assert!(Definition::parse("[".repeat(100_000).as_bytes()).is_err());
    }

    #[test]
    fn refuses_broken_files() {
        let good = include_bytes!("../tests/data/silakka54.definition.xz");
        for n in 0..good.len() {
            assert!(Definition::unpack(&good[..n]).is_err(), "cut at {n}");
        }
        for i in 0..good.len() {
            let mut b = good.to_vec();
            b[i] ^= 0x55;
            let _ = Definition::unpack(&b);
        }
        // A dictionary of 4 GiB.
        let mut b = good.to_vec();
        b[16] = 40;
        assert!(Definition::unpack(&b).is_err());
        assert!(Definition::unpack(&vec![0; MAX_PACKED + 1]).is_err());
    }
}
