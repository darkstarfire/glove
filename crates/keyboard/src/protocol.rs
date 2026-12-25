//! Reading and changing the configuration of a keyboard.

use std::sync::Arc;
use std::time::Duration;

use crate::definition::{Definition, Part, MAX_PACKED};
use crate::keycodes::{Code, Proto, BOOTLOADER};
use crate::transport::{Msg, Transport, MSG};
use crate::{invalid, Error, Result};

/// The basic protocol this program speaks, and the newest extended one.
const BASIC: u16 = 9;
const EXTENDED: u32 = 6;
const TRIES: usize = 3;
const TIMEOUT: Duration = Duration::from_millis(500);
/// The most of the map that fits in an answer.
const CHUNK: usize = 28;

/// The configuration of a keyboard, as it is in the keyboard.
#[derive(Clone, Debug, PartialEq)]
pub struct State {
    /// The number of the model of the firmware.
    pub uid: u64,
    pub basic: u16,
    pub extended: u32,
    pub definition: Arc<Definition>,
    pub layers: u8,
    /// By layer, row and column.
    keys: Vec<u16>,
    /// By layer and knob: clockwise and counterclockwise.
    knobs: Vec<[u16; 2]>,
    pub options: u32,
    /// It asks to be unlocked for what may be dangerous.
    pub locked: bool,
}

/// One change to the configuration.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    Key { layer: u8, part: Part, code: Code },
    Options(u32),
}

impl State {
    pub fn proto(&self) -> Proto {
        if self.extended >= 6 { Proto::New } else { Proto::Old }
    }

    fn key_index(&self, layer: u8, row: u8, col: u8) -> Option<usize> {
        let (r, c) = (self.definition.rows, self.definition.cols);
        (layer < self.layers && row < r && col < c).then(|| (layer as usize * r as usize + row as usize) * c as usize + col as usize)
    }

    fn knob_index(&self, layer: u8, index: u8) -> Option<usize> {
        (layer < self.layers && index < self.definition.knobs).then(|| layer as usize * self.definition.knobs as usize + index as usize)
    }

    pub fn code(&self, layer: u8, part: Part) -> Option<Code> {
        let v = match part {
            Part::Key { row, col } => self.keys[self.key_index(layer, row, col)?],
            Part::Knob { index, dir } => *self.knobs[self.knob_index(layer, index)?].get(dir as usize)?,
        };
        Some(Code::decode(v, self.proto()))
    }

    /// The change that undoes `c` in this state.
    pub fn undo_of(&self, c: Change) -> Option<Change> {
        match c {
            Change::Key { layer, part, .. } => Some(Change::Key { layer, part, code: self.code(layer, part)? }),
            Change::Options(_) => Some(Change::Options(self.options)),
        }
    }

    fn put(&mut self, layer: u8, part: Part, v: u16) {
        match part {
            Part::Key { row, col } => {
                if let Some(i) = self.key_index(layer, row, col) {
                    self.keys[i] = v;
                }
            }
            Part::Knob { index, dir } => {
                if let Some(i) = self.knob_index(layer, index) {
                    self.knobs[i][dir as usize & 1] = v;
                }
            }
        }
    }
}

pub struct Keyboard<T> {
    transport: T,
    pub state: State,
}

/// Sends a question until a good answer comes. The first `echo` bytes of an answer repeat the
/// question: when they do not, it was for someone else.
fn ask(t: &mut impl Transport, q: &[u8], echo: usize) -> Result<Msg> {
    let mut m = [0u8; MSG];
    m[..q.len()].copy_from_slice(q);
    let mut last = Error::Timeout;
    for _ in 0..TRIES {
        match t.exchange(&m, TIMEOUT) {
            Ok(a) if a[..echo] == m[..echo] => return Ok(a),
            Ok(_) => last = Error::Invalid("answer to another question".into()),
            Err(e @ (Error::Timeout | Error::Invalid(_))) => last = e,
            Err(e) => return Err(e),
        }
    }
    Err(last)
}

fn be(a: &[u8]) -> u16 {
    u16::from_be_bytes([a[0], a[1]])
}

fn le32(a: &[u8]) -> u32 {
    u32::from_le_bytes([a[0], a[1], a[2], a[3]])
}

impl<T: Transport> Keyboard<T> {
    /// Reads everything. Nothing is changed in the keyboard.
    pub fn open(mut t: T) -> Result<Self> {
        let basic = be(&ask(&mut t, &[0x01], 1)?[1..]);
        if basic != BASIC {
            return Err(Error::NotCompatible);
        }
        let a = ask(&mut t, &[0xFE, 0x00], 0)?;
        let extended = le32(&a);
        // A firmware without the extended protocol answers 0xFF.
        if extended > EXTENDED {
            return Err(Error::NotCompatible);
        }
        let uid = u64::from_le_bytes(a[4..12].try_into().unwrap_or_default());
        let size = le32(&ask(&mut t, &[0xFE, 0x01], 0)?) as usize;
        if size == 0 || size > MAX_PACKED {
            return invalid("description: size");
        }
        let mut packed = Vec::with_capacity(size + MSG);
        for block in 0..size.div_ceil(MSG) as u32 {
            let b = block.to_le_bytes();
            packed.extend_from_slice(&ask(&mut t, &[0xFE, 0x02, b[0], b[1], b[2], b[3]], 0)?);
        }
        packed.truncate(size);
        let definition = Arc::new(Definition::unpack(&packed)?);
        let layers = ask(&mut t, &[0x11], 1)?[1];
        let bytes = layers as usize * definition.rows as usize * definition.cols as usize * 2;
        if !(1..=32).contains(&layers) || bytes > u16::MAX as usize {
            return invalid("number of layers");
        }
        let mut map = Vec::with_capacity(bytes);
        while map.len() < bytes {
            let n = (bytes - map.len()).min(CHUNK);
            map.extend_from_slice(&read_map(&mut t, map.len(), n)?[4..4 + n]);
        }
        let keys = map.chunks_exact(2).map(be).collect();
        let mut knobs = Vec::new();
        for layer in 0..layers {
            for i in 0..definition.knobs {
                let a = ask(&mut t, &[0xFE, 0x03, layer, i], 0)?;
                knobs.push([be(&a), be(&a[2..])]);
            }
        }
        let options = if definition.choices.is_empty() { 0 } else { read_options(&mut t)? };
        let locked = ask(&mut t, &[0xFE, 0x05], 0)?[0] != 1;
        Ok(Self { transport: t, state: State { uid, basic, extended, definition, layers, keys, knobs, options, locked } })
    }

    /// Makes a change and reads it back: the state always has what is in the keyboard.
    pub fn apply(&mut self, change: Change) -> Result<()> {
        match change {
            Change::Key { layer, part, code } => self.set(layer, part, code),
            Change::Options(v) => {
                let b = v.to_be_bytes();
                ask(&mut self.transport, &[0x03, 0x02, b[0], b[1], b[2], b[3]], 2)?;
                self.state.options = read_options(&mut self.transport)?;
                if self.state.options == v { Ok(()) } else { Err(Error::Rejected) }
            }
        }
    }

    fn set(&mut self, layer: u8, part: Part, code: Code) -> Result<()> {
        if self.state.code(layer, part).is_none() {
            return invalid("no such key");
        }
        let Some(v) = code.encode(self.state.proto()) else { return Err(Error::Rejected) };
        // Locked, the firmware puts nothing in the place of this one.
        if code == BOOTLOADER {
            self.state.locked = ask(&mut self.transport, &[0xFE, 0x05], 0)?[0] != 1;
            if self.state.locked {
                return Err(Error::Locked);
            }
        }
        let [hi, lo] = v.to_be_bytes();
        let got = match part {
            Part::Key { row, col } => {
                ask(&mut self.transport, &[0x05, layer, row, col, hi, lo], 4)?;
                let at = self.state.key_index(layer, row, col).unwrap_or(0) * 2;
                be(&read_map(&mut self.transport, at, 2)?[4..])
            }
            Part::Knob { index, dir } => {
                ask(&mut self.transport, &[0xFE, 0x04, layer, index, dir, hi, lo], 0)?;
                be(&ask(&mut self.transport, &[0xFE, 0x03, layer, index], 0)?[dir as usize * 2..])
            }
        };
        self.state.put(layer, part, got);
        if got == v { Ok(()) } else { Err(Error::Rejected) }
    }
}

fn read_map(t: &mut impl Transport, at: usize, n: usize) -> Result<Msg> {
    let [hi, lo] = (at as u16).to_be_bytes();
    ask(t, &[0x12, hi, lo, n as u8], 4)
}

fn read_options(t: &mut impl Transport) -> Result<u32> {
    let a = ask(t, &[0x02, 0x02], 2)?;
    Ok(u32::from_be_bytes([a[2], a[3], a[4], a[5]]))
}
