//! A keyboard that does not exist, for the tests and to see the editor without one
//! (`GLOVE_FAKE_KEYBOARD=1`). It answers as the silakka54 the protocol was read from, and
//! can fail in every way a real one can.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use crate::transport::{Msg, Transport, MSG};
use crate::{Error, Result};

/// The next answer goes wrong.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    /// None in time.
    Late,
    /// Of another question.
    Other,
    /// All zeros.
    Empty,
    /// The cable is out, from now on.
    Gone,
    /// The change is answered, but not made.
    Ignored,
}

pub struct Firmware {
    pub basic: u16,
    pub extended: u32,
    pub uid: u64,
    pub packed: Vec<u8>,
    pub layers: u8,
    pub map: Vec<u8>,
    pub knobs: u8,
    pub knob_codes: Vec<[u8; 4]>,
    pub options: u32,
    pub unlocked: bool,
    /// An unlock was started; the calls missing; the keys are held.
    pub waiting: bool,
    pub unlock_left: u8,
    pub holding: bool,
    pub macro_count: u8,
    pub macros: Vec<u8>,
    /// Tap dances, combos, overrides and alternate repeats.
    pub entries: [Vec<[u8; 10]>; 4],
    /// Level and breathing.
    pub back: [u8; 2],
    /// Effect, speed, hue, saturation and brightness.
    pub glow: [u8; 5],
    /// The same, with the effect in two bytes; the effects it has, the brightest.
    pub matrix: Option<[u8; 6]>,
    pub effects: Vec<u16>,
    pub brightest: u8,
    /// What is kept when the cable goes out.
    pub kept: ([u8; 2], [u8; 5], Option<[u8; 6]>),
    pub settings: Vec<(u16, [u8; 4])>,
    /// Keys pressed (row, column).
    pub pressed: Vec<(u8, u8)>,
    pub faults: VecDeque<Fault>,
    pub gone: bool,
    pub boot: Boot,
    /// The cable goes out after this many messages.
    pub gone_after: Option<usize>,
    /// Changes received.
    pub writes: usize,
    pub messages: usize,
}

/// The writing mode of the fake chip.
#[derive(Default)]
pub struct Boot {
    /// The writing disks connected, by name.
    pub disks: Vec<String>,
    /// Goes into the writing mode by itself, a moment after it is asked for.
    pub auto: bool,
    pub asked: Option<std::time::Instant>,
    /// What was written, and to which disk.
    pub written: Vec<(String, Vec<u8>)>,
    /// The write stops after this many bytes.
    pub cut: Option<usize>,
    /// The keyboard does not come back.
    pub dead: bool,
    /// Bytes for each step of the progress take this long.
    pub slow: Duration,
}

/// The same firmware can be opened again, as when the cable goes back in.
#[derive(Clone)]
pub struct Sim(pub Arc<Mutex<Firmware>>);

pub const SILAKKA54: &[u8] = include_bytes!("../tests/data/silakka54.definition.xz");

/// Fewer than in a real one (50), for the tests not to wait.
const UNLOCK_CALLS: u8 = 4;

/// The settings of the firmware as it comes: numbers and times of QMK, and one this program
/// does not know.
fn default_settings() -> Vec<(u16, [u8; 4])> {
    let mut v: Vec<(u16, [u8; 4])> = crate::settings::SETTINGS
        .iter()
        .map(|s| {
            let v: u32 = match s.id {
                2 => 50,
                4 | 7 | 25 => 175 + (s.id != 4) as u32 * 25,
                5 | 20 => 5,
                6 => 5000,
                _ => 0,
            };
            (s.id, v.to_le_bytes())
        })
        .collect();
    v.push((999, [1; 4]));
    v
}

/// The numbers after `last`, as many as fit; 0xFF where there are no more.
fn list(out: &mut [u8], all: &[u16], last: u16) {
    out.fill(0xFF);
    for (o, v) in out.chunks_exact_mut(2).zip(all.iter().filter(|v| **v > last)) {
        o.copy_from_slice(&v.to_le_bytes());
    }
}

impl Default for Sim {
    fn default() -> Self {
        Self::new()
    }
}

impl Sim {
    pub fn new() -> Self {
        // A plain map: letters on the first layer, a few keys on the second.
        let mut map = vec![0u8; 4 * 60 * 2];
        for (i, k) in map.chunks_exact_mut(2).enumerate() {
            let v: u16 = match i {
                0..60 => LETTERS[i],
                66..76 => 0x3A + (i - 66) as u16,
                _ => 1,
            };
            k.copy_from_slice(&v.to_be_bytes());
        }
        Self(Arc::new(Mutex::new(Firmware {
            basic: 9,
            extended: 6,
            uid: 0x1122_3344_5566_7788,
            packed: SILAKKA54.to_vec(),
            layers: 4,
            map,
            knobs: 0,
            knob_codes: Vec::new(),
            options: 0,
            unlocked: false,
            waiting: false,
            unlock_left: 0,
            holding: false,
            macro_count: 16,
            macros: vec![0; 2580],
            back: [0; 2],
            glow: [0; 5],
            matrix: None,
            effects: Vec::new(),
            brightest: 200,
            kept: Default::default(),
            settings: default_settings(),
            pressed: Vec::new(),
            entries: [vec![[0; 10]; 32], vec![[0; 10]; 32], vec![[0; 10]; 32], Vec::new()],
            faults: VecDeque::new(),
            gone: false,
            boot: Boot::default(),
            gone_after: None,
            writes: 0,
            messages: 0,
        })))
    }

    pub fn with<R>(&self, f: impl FnOnce(&mut Firmware) -> R) -> R {
        f(&mut self.0.lock().unwrap_or_else(|e| e.into_inner()))
    }
}

/// QWERTY on the matrix of the silakka54 (rows 0 to 4 on the left, 5 to 9 on the right, the
/// right ones from the outside in), with layer keys on the thumbs.
const LETTERS: [u16; 60] = [
    0x29, 0x1E, 0x1F, 0x20, 0x21, 0x22, 0x2B, 0x14, 0x1A, 0x08, 0x15, 0x17, 0x39, 0x04, 0x16, 0x07, 0x09, 0x0A, 0xE1, 0x1D, 0x1B, 0x06, 0x19, 0x05, 0,
    0, 0, 0xE3, 0x5221, 0x2C, 0x2A, 0x27, 0x26, 0x25, 0x24, 0x23, 0x2F, 0x13, 0x12, 0x0C, 0x18, 0x1C, 0x34, 0x33, 0x0F, 0x0E, 0x0D, 0x0B, 0x2138, 0x37,
    0x36, 0x10, 0x11, 0x2D, 0, 0, 0, 0xE6, 0x4228, 0x28,
];

impl Transport for Sim {
    fn exchange(&mut self, m: &Msg, _: Duration) -> Result<Msg> {
        self.with(|f| {
            f.messages += 1;
            let fault = f.faults.pop_front();
            let last = f.gone_after == Some(0);
            f.gone_after = f.gone_after.map(|n| n.saturating_sub(1));
            if fault == Some(Fault::Gone) || last {
                f.gone = true;
            }
            if f.gone {
                return Err(Error::Gone);
            }
            match fault {
                Some(Fault::Late) => return Err(Error::Timeout),
                Some(Fault::Other) => return Ok([0x5A; MSG]),
                Some(Fault::Empty) => return Ok([0; MSG]),
                _ => {}
            }
            Ok(f.answer(m, fault == Some(Fault::Ignored)))
        })
    }
}

impl Firmware {
    fn answer(&mut self, m: &Msg, ignore: bool) -> Msg {
        let mut a = *m;
        let cols = 6;
        if self.waiting && !(m[0] == 0xFE && matches!(m[1], 0..=2 | 5..=7)) {
            return a;
        }
        match m[0] {
            0x01 => a[1..3].copy_from_slice(&self.basic.to_be_bytes()),
            0x02 if m[1] == 2 => a[2..6].copy_from_slice(&self.options.to_be_bytes()),
            0x03 if m[1] == 2 => {
                self.writes += 1;
                if !ignore {
                    self.options = u32::from_be_bytes([m[2], m[3], m[4], m[5]]);
                }
            }
            // Locked, the question goes back as it came.
            0x02 if m[1] == 3 => {
                for (r, c) in self.pressed.iter().filter(|_| self.unlocked) {
                    a[2 + *r as usize] |= 1 << c;
                }
            }
            0x07 => {
                self.writes += 1;
                match m[1] {
                    // Four steps of brightness.
                    0x09 => self.back[0] = (m[2] as u16 * 4 / 255 * 255 / 4) as u8,
                    0x0A => self.back[1] = m[2],
                    0x81 => self.glow[0] = m[2],
                    0x82 if self.glow[0] > 0 => self.glow[1] = m[2],
                    0x83 if self.glow[0] > 0 => self.glow[2..4].copy_from_slice(&m[2..4]),
                    0x80 if self.glow[0] > 0 => self.glow[4] = m[2],
                    0x41 => {
                        let mut v: [u8; 6] = m[2..8].try_into().unwrap_or_default();
                        v[5] = v[5].min(self.brightest);
                        self.matrix = self.matrix.map(|_| v);
                    }
                    _ => {}
                }
            }
            0x08 => match m[1] {
                0x09 => a[2] = self.back[0],
                0x0A => a[2] = self.back[1],
                0x81 => a[2] = self.glow[0],
                0x82 => a[2] = self.glow[1],
                0x83 => a[2..4].copy_from_slice(&self.glow[2..4]),
                0x80 => a[2] = self.glow[4],
                0x40 => a[2..5].copy_from_slice(&[1, 0, self.brightest]),
                0x41 => a[2..8].copy_from_slice(&self.matrix.unwrap_or_default()),
                0x42 => list(&mut a[2..], &self.effects, u16::from_le_bytes([m[2], m[3]])),
                _ => {}
            },
            0x09 => self.kept = (self.back, self.glow, self.matrix),
            0x05 => {
                self.writes += 1;
                let i = ((m[1] as usize * 10 + m[2] as usize) * cols + m[3] as usize) * 2;
                if !ignore && i + 2 <= self.map.len() {
                    let boot = [m[4], m[5]] == [0x7C, 0] && !self.unlocked;
                    self.map[i..i + 2].copy_from_slice(if boot { &[0, 0] } else { &m[4..6] });
                }
            }
            0x0C => a[1] = self.macro_count,
            0x0D => a[1..3].copy_from_slice(&(self.macros.len() as u16).to_be_bytes()),
            0x0E => {
                let (at, n) = (u16::from_be_bytes([m[1], m[2]]) as usize, (m[3] as usize).min(28));
                for i in 0..n {
                    a[4 + i] = self.macros.get(at + i).copied().unwrap_or(0);
                }
            }
            0x0F => {
                self.writes += 1;
                let (at, n) = (u16::from_be_bytes([m[1], m[2]]) as usize, (m[3] as usize).min(28));
                if self.unlocked && !ignore && at + n <= self.macros.len() {
                    self.macros[at..at + n].copy_from_slice(&m[4..4 + n]);
                }
            }
            0x11 => a[1] = self.layers,
            0x12 => {
                let (at, n) = (u16::from_be_bytes([m[1], m[2]]) as usize, (m[3] as usize).min(28));
                for i in 0..n {
                    a[4 + i] = self.map.get(at + i).copied().unwrap_or(0);
                }
            }
            0xFE if self.extended <= 6 => {
                a = [0; MSG];
                match m[1] {
                    0x00 => {
                        a[..4].copy_from_slice(&self.extended.to_le_bytes());
                        a[4..12].copy_from_slice(&self.uid.to_le_bytes());
                        a[12] = self.matrix.is_some() as u8;
                    }
                    0x01 => a[..4].copy_from_slice(&(self.packed.len() as u32).to_le_bytes()),
                    0x02 => {
                        let at = u32::from_le_bytes([m[2], m[3], m[4], m[5]]) as usize * MSG;
                        for (i, b) in self.packed.iter().skip(at).take(MSG).enumerate() {
                            a[i] = *b;
                        }
                    }
                    0x03 => {
                        if let Some(k) = self.knob_codes.get(m[2] as usize * self.knobs as usize + m[3] as usize) {
                            a[..4].copy_from_slice(k);
                        }
                    }
                    0x04 => {
                        self.writes += 1;
                        if let Some(k) = self.knob_codes.get_mut(m[2] as usize * self.knobs as usize + m[3] as usize) {
                            k[m[4] as usize * 2..][..2].copy_from_slice(&m[5..7]);
                        }
                    }
                    0x05 => {
                        a = [0xFF; MSG];
                        a[..6].copy_from_slice(&[self.unlocked as u8, self.waiting as u8, 0, 0, 0, 1]);
                    }
                    0x06 => (self.waiting, self.unlock_left) = (true, UNLOCK_CALLS),
                    0x07 => {
                        if self.waiting {
                            self.unlock_left = if self.holding { self.unlock_left - 1 } else { UNLOCK_CALLS };
                            if self.unlock_left == 0 {
                                (self.waiting, self.unlocked) = (false, true);
                            }
                        }
                        a[..3].copy_from_slice(&[self.unlocked as u8, self.waiting as u8, self.unlock_left]);
                    }
                    0x08 => self.unlocked = false,
                    0x09 => {
                        let ids: Vec<u16> = self.settings.iter().map(|s| s.0).collect();
                        list(&mut a, &ids, u16::from_le_bytes([m[2], m[3]]));
                    }
                    0x0A | 0x0B => {
                        let id = u16::from_le_bytes([m[2], m[3]]);
                        match self.settings.iter_mut().find(|s| s.0 == id) {
                            Some(s) if m[1] == 0x0B => {
                                self.writes += 1;
                                if !ignore {
                                    s.1.copy_from_slice(&m[4..8]);
                                }
                            }
                            Some(s) => a[1..5].copy_from_slice(&s.1),
                            None => a[0] = 0xFF,
                        }
                    }
                    0x0C => {
                        self.writes += 1;
                        self.settings = default_settings();
                    }
                    0x0D if m[2] == 0 => {
                        for (a, e) in a.iter_mut().zip(&self.entries) {
                            *a = e.len() as u8;
                        }
                    }
                    0x0D => {
                        let write = m[2] % 2 == 0;
                        self.writes += write as usize;
                        match self.entries.get_mut((m[2] as usize - 1) / 2).and_then(|k| k.get_mut(m[3] as usize)) {
                            Some(e) if write && !ignore => e.copy_from_slice(&m[4..14]),
                            Some(e) => a[1..11].copy_from_slice(e),
                            None => a[0] = 0xFF,
                        }
                    }
                    _ => {}
                }
            }
            _ => a[0] = 0xFF,
        }
        a
    }
}
