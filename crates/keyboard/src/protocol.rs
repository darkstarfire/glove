//! Reading and changing the configuration of a keyboard.

use std::sync::Arc;
use std::time::Duration;

use crate::definition::{Definition, Part, MAX_PACKED};
use crate::extras::{decode_all, encode_all, Entry, Kind, Macro, KINDS};
use crate::keycodes::{Code, Proto, BOOTLOADER};
use crate::lights::{Back, Color, Lights};
use crate::settings::setting;
use crate::transport::{Msg, Transport, MSG};
use crate::{invalid, Error, Result};

/// The basic protocol this program speaks, and the newest extended one.
const BASIC: u16 = 9;
const EXTENDED: u32 = 6;
const TRIES: usize = 3;
const TIMEOUT: Duration = Duration::from_millis(500);
/// How often to ask whether the keys of the unlock are held.
pub const UNLOCK_POLL: Duration = Duration::from_millis(150);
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
    /// The keys to hold to unlock it (row, column).
    pub unlock_keys: Vec<(u8, u8)>,
    pub macros: Vec<Macro>,
    /// Bytes for all the macros.
    pub macro_size: usize,
    /// Tap dances, combos, overrides and alternate repeats, in the order of `KINDS`.
    entries: [Vec<Entry>; 4],
    pub lights: Lights,
    /// The effects of the light of each key, and its brightest.
    pub effects: Vec<u16>,
    pub brightest: u8,
    /// The settings it has, of the ones known here: the number and the value.
    pub settings: Vec<(u16, u32)>,
}

/// One change to the configuration.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Change {
    Key { layer: u8, part: Part, code: Code },
    Options(u32),
    /// All of them: they share the space.
    Macros(Vec<Macro>),
    Entry { index: u8, entry: Entry },
    /// Set and kept.
    Lights(Lights),
    Settings(Vec<(u16, u32)>),
    /// All the settings as the firmware brings them.
    ResetSettings,
}

impl Change {
    /// The keyboard has to be unlocked for it.
    pub fn needs_unlock(&self) -> bool {
        match self {
            Change::Key { code, .. } => *code == BOOTLOADER,
            Change::Options(_) | Change::Lights(_) | Change::Settings(_) | Change::ResetSettings => false,
            Change::Macros(_) => true,
            Change::Entry { entry, .. } => entry.needs_unlock(),
        }
    }
}

/// Whether what may be dangerous can be changed.
#[derive(Clone, Debug, PartialEq)]
pub struct Lock {
    pub unlocked: bool,
    /// An unlock was started: until it ends (or the cable goes out) the keyboard takes no
    /// other change.
    pub waiting: bool,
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

    pub fn setting(&self, id: u16) -> Option<u32> {
        self.settings.iter().find(|s| s.0 == id).map(|s| s.1)
    }

    /// Can the keyboard tell which keys are pressed? (They have to fit in one answer.)
    pub fn can_test(&self) -> bool {
        (self.definition.cols as usize / 8 + 1) * self.definition.rows as usize <= CHUNK
    }

    pub fn entries(&self, k: Kind) -> &[Entry] {
        &self.entries[k.index()]
    }

    /// The change that undoes `c` in this state.
    pub fn undo_of(&self, c: &Change) -> Option<Change> {
        match c {
            Change::Key { layer, part, .. } => Some(Change::Key { layer: *layer, part: *part, code: self.code(*layer, *part)? }),
            Change::Options(_) => Some(Change::Options(self.options)),
            Change::Macros(_) => Some(Change::Macros(self.macros.clone())),
            Change::Lights(_) => Some(Change::Lights(self.lights)),
            Change::Settings(v) => Some(Change::Settings(v.iter().map(|(id, _)| Some((*id, self.setting(*id)?))).collect::<Option<_>>()?)),
            Change::ResetSettings => Some(Change::Settings(self.settings.clone())),
            Change::Entry { index, entry } => Some(Change::Entry { index: *index, entry: self.entries(entry.kind).get(*index as usize)?.clone() }),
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
        // Waiting for the keys of an unlock, it gives every other question back as it came.
        let first = ask(&mut t, &[0x01], 1)?;
        if first[1..] == [0; MSG - 1] && read_lock(&mut t)?.0.waiting {
            return Err(Error::Waiting);
        }
        let basic = be(&first[1..]);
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
        let (lock, unlock_keys) = read_lock(&mut t)?;
        let proto = if extended >= 6 { Proto::New } else { Proto::Old };
        // The older firmwares wrote the macros in another way.
        let macro_count = if extended >= 2 { ask(&mut t, &[0x0C], 1)?[1] } else { 0 };
        let macro_size = if macro_count > 0 { be(&ask(&mut t, &[0x0D], 1)?[1..]) as usize } else { 0 };
        let macro_count = if macro_size == 0 { 0 } else { macro_count };
        let macros = decode_all(&read_macros(&mut t, macro_size)?, macro_count, proto);
        let mut entries: [Vec<Entry>; 4] = Default::default();
        if extended >= 4 {
            let n = ask(&mut t, &[0xFE, 0x0D, 0x00], 0)?;
            for k in KINDS {
                for i in 0..n[k.index()] {
                    entries[k.index()].push(read_entry(&mut t, k, i, proto)?);
                }
            }
        }
        // Newer firmwares say it beside the number of the model too.
        let d = &definition.lights;
        let matrix = d.matrix || a[12] & 1 != 0;
        let has = Lights { back: d.back.then(Back::default), glow: d.glow.then(Color::default), matrix: matrix.then(Color::default) };
        let lights = read_lights(&mut t, &has)?;
        let (mut effects, mut brightest) = (Vec::new(), 255);
        if matrix {
            brightest = ask(&mut t, &[0x08, 0x40], 2)?[4];
            effects = read_ids(&mut t, &[0x08, 0x42], 2)?;
            // Zero is after no other.
            effects.insert(0, 0);
        }
        let mut settings = Vec::new();
        if extended >= 4 {
            for id in read_ids(&mut t, &[0xFE, 0x09], 0)? {
                if let Some(v) = read_setting(&mut t, id)? {
                    settings.push((id, v));
                }
            }
        }
        let state = State { uid, basic, extended, definition, layers, keys, knobs, options, locked: !lock.unlocked, unlock_keys, macros, macro_size, entries, lights, effects, brightest, settings };
        Ok(Self { transport: t, state })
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
            Change::Macros(m) => self.set_macros(&m),
            Change::Entry { index, entry } => self.set_entry(index, &entry),
            Change::Lights(l) => {
                self.show_lights(&l)?;
                ask(&mut self.transport, &[0x09], 0)?;
                self.state.lights = read_lights(&mut self.transport, &self.state.lights)?;
                if l.taken(&self.state.lights) { Ok(()) } else { Err(Error::Rejected) }
            }
            Change::Settings(list) => list.into_iter().try_for_each(|(id, v)| self.set_setting(id, v)),
            Change::ResetSettings => {
                ask(&mut self.transport, &[0xFE, 0x0C], 0)?;
                for s in &mut self.state.settings {
                    if let Some(v) = read_setting(&mut self.transport, s.0)? {
                        s.1 = v;
                    }
                }
                Ok(())
            }
        }
    }

    /// Sets the lights without keeping them: another setting, or the cable out, and they are
    /// gone.
    pub fn show_lights(&mut self, l: &Lights) -> Result<()> {
        let has = self.state.lights;
        if (l.back.is_some(), l.glow.is_some(), l.matrix.is_some()) != (has.back.is_some(), has.glow.is_some(), has.matrix.is_some()) {
            return invalid("no such light");
        }
        let t = &mut self.transport;
        if let Some(b) = l.back {
            ask(t, &[0x07, 0x09, b.level], 2)?;
            ask(t, &[0x07, 0x0A, b.breathing as u8], 2)?;
        }
        if let Some(c) = l.glow {
            // The effect first: off, the firmware takes no color.
            ask(t, &[0x07, 0x81, c.effect as u8], 2)?;
            if c.effect != 0 {
                ask(t, &[0x07, 0x82, c.speed], 2)?;
                ask(t, &[0x07, 0x83, c.hue, c.saturation], 2)?;
                ask(t, &[0x07, 0x80, c.brightness], 2)?;
            }
        }
        if let Some(c) = l.matrix {
            let [lo, hi] = c.effect.to_le_bytes();
            ask(t, &[0x07, 0x41, lo, hi, c.speed, c.hue, c.saturation, c.brightness.min(self.state.brightest)], 2)?;
        }
        Ok(())
    }

    fn set_setting(&mut self, id: u16, v: u32) -> Result<()> {
        let at = self.state.settings.iter().position(|s| s.0 == id);
        let (Some(at), Some(s)) = (at, setting(id).filter(|s| s.fits(v))) else { return invalid("no such setting") };
        let [lo, hi] = id.to_le_bytes();
        let mut q = vec![0xFE, 0x0B, lo, hi];
        q.extend(s.encode(v));
        ask(&mut self.transport, &q, 0)?;
        let got = read_setting(&mut self.transport, id)?;
        if let Some(got) = got {
            self.state.settings[at].1 = got;
        }
        if got == Some(v) { Ok(()) } else { Err(Error::Rejected) }
    }

    /// The keys pressed now. Only unlocked: it would tell what is typed.
    pub fn pressed(&mut self) -> Result<Vec<(u8, u8)>> {
        let (rows, cols) = (self.state.definition.rows, self.state.definition.cols);
        let a = ask(&mut self.transport, &[0x02, 0x03], 2)?;
        let width = (cols as usize).div_ceil(8);
        let mut out = Vec::new();
        for row in 0..rows {
            let at = 2 + row as usize * width;
            // The most significant byte comes first.
            let Some(b) = a.get(at..at + width) else { return invalid("keys pressed") };
            out.extend((0..cols).filter(|c| b[width - 1 - *c as usize / 8] & 1 << (c % 8) != 0).map(|c| (row, c)));
        }
        Ok(out)
    }

    fn unlocked(&mut self) -> Result<()> {
        if self.lock_state()?.unlocked { Ok(()) } else { Err(Error::Locked) }
    }

    pub fn lock_state(&mut self) -> Result<Lock> {
        let (l, _) = read_lock(&mut self.transport)?;
        self.state.locked = !l.unlocked;
        Ok(l)
    }

    /// Starts waiting for the keys of the unlock. There is no way back but holding them or
    /// taking the cable out.
    pub fn unlock_start(&mut self) -> Result<()> {
        ask(&mut self.transport, &[0xFE, 0x06], 0).map(|_| ())
    }

    /// Is it unlocked, and how many calls with the keys held are missing. Not more often than
    /// `UNLOCK_POLL`: sooner than 100 ms the firmware starts the count again.
    pub fn unlock_poll(&mut self) -> Result<(bool, u8)> {
        let a = ask(&mut self.transport, &[0xFE, 0x07], 0)?;
        self.state.locked = a[0] != 1;
        Ok((a[0] == 1, a[2]))
    }

    pub fn lock(&mut self) -> Result<()> {
        ask(&mut self.transport, &[0xFE, 0x08], 0)?;
        self.lock_state().map(|_| ())
    }

    fn set_macros(&mut self, m: &[Macro]) -> Result<()> {
        let (size, proto) = (self.state.macro_size, self.state.proto());
        let Some(mut new) = encode_all(m, proto).filter(|b| b.len() <= size && m.len() == self.state.macros.len()) else { return Err(Error::Rejected) };
        self.unlocked()?;
        new.resize(size, 0);
        let old = read_macros(&mut self.transport, size)?;
        if old != new {
            // While the last byte is not zero the firmware plays no macro: one half written
            // is never played.
            self.write_macros(size - 1, &[0xFF])?;
            let last = size - 1;
            for (i, (a, b)) in new[..last].chunks(CHUNK).zip(old[..last].chunks(CHUNK)).enumerate() {
                if a != b {
                    self.write_macros(i * CHUNK, a)?;
                }
            }
            self.write_macros(last, &new[last..])?;
        }
        let got = read_macros(&mut self.transport, size)?;
        self.state.macros = decode_all(&got, m.len() as u8, proto);
        if got == new { Ok(()) } else { Err(Error::Rejected) }
    }

    fn write_macros(&mut self, at: usize, b: &[u8]) -> Result<()> {
        let [hi, lo] = (at as u16).to_be_bytes();
        let mut q = vec![0x0F, hi, lo, b.len() as u8];
        q.extend_from_slice(b);
        ask(&mut self.transport, &q, 4).map(|_| ())
    }

    fn set_entry(&mut self, index: u8, e: &Entry) -> Result<()> {
        let proto = self.state.proto();
        if index as usize >= self.state.entries(e.kind).len() {
            return invalid("no such entry");
        }
        let Some(b) = e.encode(proto) else { return Err(Error::Rejected) };
        if e.needs_unlock() {
            self.unlocked()?;
        }
        let mut q = vec![0xFE, 0x0D, e.kind.op() + 1, index];
        q.extend(b);
        ask(&mut self.transport, &q, 0)?;
        let got = read_entry(&mut self.transport, e.kind, index, proto)?;
        let ok = got == *e;
        self.state.entries[e.kind.index()][index as usize] = got;
        if ok { Ok(()) } else { Err(Error::Rejected) }
    }

    fn set(&mut self, layer: u8, part: Part, code: Code) -> Result<()> {
        if self.state.code(layer, part).is_none() {
            return invalid("no such key");
        }
        let Some(v) = code.encode(self.state.proto()) else { return Err(Error::Rejected) };
        // Locked, the firmware puts nothing in the place of this one.
        if code == BOOTLOADER {
            self.unlocked()?;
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

/// The state of the lock and the keys that open it.
fn read_lock(t: &mut impl Transport) -> Result<(Lock, Vec<(u8, u8)>)> {
    let a = ask(t, &[0xFE, 0x05], 0)?;
    let keys = a[2..].chunks_exact(2).take_while(|k| k[0] != 0xFF).map(|k| (k[0], k[1])).collect();
    Ok((Lock { unlocked: a[0] == 1, waiting: a[1] == 1 }, keys))
}

fn read_macros(t: &mut impl Transport, size: usize) -> Result<Vec<u8>> {
    let mut b = Vec::with_capacity(size);
    while b.len() < size {
        let n = (size - b.len()).min(CHUNK);
        let [hi, lo] = (b.len() as u16).to_be_bytes();
        b.extend_from_slice(&ask(t, &[0x0E, hi, lo, n as u8], 4)?[4..4 + n]);
    }
    Ok(b)
}

fn read_entry(t: &mut impl Transport, k: Kind, i: u8, p: Proto) -> Result<Entry> {
    let a = ask(t, &[0xFE, 0x0D, k.op(), i], 0)?;
    if a[0] != 0 {
        return invalid("entry");
    }
    Ok(Entry::decode(k, &a[1..], p))
}

/// The lights now, of the kinds in `has`.
fn read_lights(t: &mut impl Transport, has: &Lights) -> Result<Lights> {
    let mut l = Lights::default();
    if has.back.is_some() {
        l.back = Some(Back { level: ask(t, &[0x08, 0x09], 2)?[2], breathing: ask(t, &[0x08, 0x0A], 2)?[2] != 0 });
    }
    if has.glow.is_some() {
        let c = ask(t, &[0x08, 0x83], 2)?;
        l.glow = Some(Color {
            effect: ask(t, &[0x08, 0x81], 2)?[2] as u16,
            speed: ask(t, &[0x08, 0x82], 2)?[2],
            hue: c[2],
            saturation: c[3],
            brightness: ask(t, &[0x08, 0x80], 2)?[2],
        });
    }
    if has.matrix.is_some() {
        let a = ask(t, &[0x08, 0x41], 2)?;
        l.matrix = Some(Color { effect: u16::from_le_bytes([a[2], a[3]]), speed: a[4], hue: a[5], saturation: a[6], brightness: a[7] });
    }
    Ok(l)
}

/// A list of numbers told in pieces: each question asks for the ones after the last.
fn read_ids(t: &mut impl Transport, q: &[u8], echo: usize) -> Result<Vec<u16>> {
    let mut out: Vec<u16> = Vec::new();
    loop {
        let last = out.last().copied().unwrap_or(0);
        let mut m = q.to_vec();
        m.extend(last.to_le_bytes());
        let a = ask(t, &m, echo)?;
        let new: Vec<u16> = a[echo..].chunks_exact(2).map(|b| u16::from_le_bytes([b[0], b[1]])).take_while(|v| *v != 0xFFFF).collect();
        // They always go up: anything else would go round forever.
        let up = new.iter().fold((true, last), |(ok, l), v| (ok && *v > l, *v)).0;
        if new.is_empty() {
            return Ok(out);
        }
        if !up || out.len() + new.len() > 1024 {
            return invalid("list");
        }
        out.extend(new);
    }
}

fn read_setting(t: &mut impl Transport, id: u16) -> Result<Option<u32>> {
    let Some(s) = setting(id) else { return Ok(None) };
    let [lo, hi] = id.to_le_bytes();
    let a = ask(t, &[0xFE, 0x0A, lo, hi], 0)?;
    Ok((a[0] == 0).then(|| s.decode(&a[1..])))
}
