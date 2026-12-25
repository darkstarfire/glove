//! The configuration in a file (`.glovekbd`): a JSON with the names of the keys, so it goes
//! from one version of the firmware to another.

use std::io::Write;
use std::path::{Path, PathBuf};

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::definition::Part;
use crate::extras::{encode_all, Entry, Macro, Step, KINDS};
use crate::keycodes::Code;
use crate::lights::Lights;
use crate::settings::{setting, Setting};
use crate::protocol::{Change, State};

pub const EXTENSION: &str = "glovekbd";
const FORMAT: &str = "glove-keyboard";
const VERSION: u32 = 1;
const MAX_FILE: u64 = 4 * 1024 * 1024;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Profile {
    format: String,
    version: u32,
    /// The model of the firmware, in hexadecimal.
    pub uid: String,
    pub name: String,
    extended_protocol: u32,
    pub rows: u8,
    pub cols: u8,
    /// By layer, row and column.
    layers: Vec<Vec<Vec<String>>>,
    /// By layer and knob: clockwise and counterclockwise.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    knobs: Vec<Vec<[String; 2]>>,
    #[serde(default)]
    options: u32,
    /// Not there in the files made before the macros: what the keyboard has stays.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    macros: Option<Vec<Vec<StepText>>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    tap_dances: Option<Vec<EntryText>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    combos: Option<Vec<EntryText>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    overrides: Option<Vec<EntryText>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    alternate_repeats: Option<Vec<EntryText>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    lights: Option<Lights>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    settings: Option<BTreeMap<String, u32>>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum StepText {
    /// The keys as the US layout types them.
    Type(String),
    Tap(String),
    Down(String),
    Up(String),
    Pause(u16),
    Raw(Vec<u8>),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct EntryText {
    keys: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    numbers: Vec<u16>,
}

fn macro_text(m: &Macro) -> Vec<StepText> {
    m.iter()
        .map(|s| match s {
            Step::Type(t) => StepText::Type(t.clone()),
            Step::Tap(c) => StepText::Tap(c.name()),
            Step::Down(c) => StepText::Down(c.name()),
            Step::Up(c) => StepText::Up(c.name()),
            Step::Pause(n) => StepText::Pause(*n),
            Step::Raw(b) => StepText::Raw(b.clone()),
        })
        .collect()
}

fn macro_of(m: &[StepText], code: &impl Fn(&str) -> Option<Code>, same_numbers: bool) -> Option<Macro> {
    m.iter()
        .map(|s| {
            Some(match s {
                StepText::Type(t) => Step::Type(t.clone()),
                StepText::Tap(c) => Step::Tap(code(c)?),
                StepText::Down(c) => Step::Down(code(c)?),
                StepText::Up(c) => Step::Up(code(c)?),
                StepText::Pause(n) => Step::Pause(*n),
                StepText::Raw(b) => Step::Raw(same_numbers.then(|| b.clone())?),
            })
        })
        .collect()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FileError {
    Io(String),
    /// Not a configuration file, or a damaged one.
    Format,
    /// Made by a newer version of the program.
    Newer,
}

/// What restoring a file would do.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Plan {
    pub changes: Vec<Change>,
    /// Keys, macros, entries and settings of the file that this keyboard does not have or does not know.
    pub skipped: usize,
}

pub fn uid_text(uid: u64) -> String {
    format!("{uid:016x}")
}

impl Profile {
    pub fn of(s: &State, name: &str) -> Self {
        let d = &s.definition;
        let code = |layer, part| s.code(layer, part).map(Code::name).unwrap_or_default();
        let mut p = Self {
            macros: None,
            tap_dances: None,
            combos: None,
            overrides: None,
            alternate_repeats: None,
            lights: None,
            settings: None,
            format: FORMAT.into(),
            version: VERSION,
            uid: uid_text(s.uid),
            name: name.into(),
            extended_protocol: s.extended,
            rows: d.rows,
            cols: d.cols,
            layers: (0..s.layers).map(|l| (0..d.rows).map(|row| (0..d.cols).map(|col| code(l, Part::Key { row, col })).collect()).collect()).collect(),
            knobs: if d.knobs == 0 {
                Vec::new()
            } else {
                (0..s.layers).map(|l| (0..d.knobs).map(|index| [0, 1].map(|dir| code(l, Part::Knob { index, dir }))).collect()).collect()
            },
            options: s.options,
        };
        p.complete(s);
        p
    }

    /// Puts in what the keyboard has and the file does not say. True: something was missing.
    pub fn complete(&mut self, s: &State) -> bool {
        let mut new = false;
        if self.macros.is_none() && !s.macros.is_empty() {
            self.macros = Some(s.macros.iter().map(macro_text).collect());
            new = true;
        }
        if self.lights.is_none() && !s.lights.is_none() {
            self.lights = Some(s.lights);
            new = true;
        }
        if self.settings.is_none() && !s.settings.is_empty() {
            self.settings = Some(s.settings.iter().filter_map(|(id, v)| Some((setting(*id)?.name.to_string(), *v))).collect());
            new = true;
        }
        for (k, list) in KINDS.into_iter().zip(self.entry_lists()) {
            let e = s.entries(k);
            if list.is_none() && !e.is_empty() {
                *list = Some(e.iter().map(|e| EntryText { keys: e.codes.iter().map(|c| c.name()).collect(), numbers: e.numbers.clone() }).collect());
                new = true;
            }
        }
        new
    }

    /// In the order of `KINDS`.
    fn entry_lists(&mut self) -> [&mut Option<Vec<EntryText>>; 4] {
        [&mut self.tap_dances, &mut self.combos, &mut self.overrides, &mut self.alternate_repeats]
    }

    pub fn load(path: &Path) -> Result<Self, FileError> {
        let io = |e: std::io::Error| FileError::Io(e.to_string());
        if std::fs::metadata(path).map_err(io)?.len() > MAX_FILE {
            return Err(FileError::Format);
        }
        Self::parse(&std::fs::read(path).map_err(io)?)
    }

    pub fn parse(b: &[u8]) -> Result<Self, FileError> {
        let v: serde_json::Value = serde_json::from_slice(b).map_err(|_| FileError::Format)?;
        if v["format"] != FORMAT {
            return Err(FileError::Format);
        }
        if v["version"].as_u64().is_some_and(|n| n > VERSION as u64) {
            return Err(FileError::Newer);
        }
        serde_json::from_value(v).map_err(|_| FileError::Format)
    }

    /// Whole or not at all: written beside and renamed.
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        let mut text = serde_json::to_vec_pretty(self)?;
        text.push(b'\n');
        let mut tmp = path.as_os_str().to_owned();
        tmp.push(".part");
        let tmp = PathBuf::from(tmp);
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(&text)?;
        f.sync_all()?;
        std::fs::rename(&tmp, path)
    }

    pub fn same_model(&self, s: &State) -> bool {
        self.uid == uid_text(s.uid)
    }

    /// What has to change in the keyboard for it to be as the file says.
    pub fn plan(&self, s: &State) -> Plan {
        let mut p = Plan::default();
        // A number without a name only means the same in the same version.
        let same_numbers = (self.extended_protocol >= 6) == (s.extended >= 6);
        let read = |text: &str| Code::parse(text).filter(|c| (same_numbers || !matches!(c, Code::Raw(_))) && c.encode(s.proto()).is_some());
        let mut one = |layer: usize, part: Part, text: &str| {
            let now = u8::try_from(layer).ok().and_then(|l| s.code(l, part));
            let code = read(text);
            match (now, code) {
                (Some(now), Some(code)) if now != code => p.changes.push(Change::Key { layer: layer as u8, part, code }),
                (Some(_), Some(_)) => {}
                _ => p.skipped += 1,
            }
        };
        for (l, rows) in self.layers.iter().enumerate() {
            for (r, cols) in rows.iter().enumerate() {
                for (c, t) in cols.iter().enumerate() {
                    one(l, Part::Key { row: r.min(255) as u8, col: c.min(255) as u8 }, t);
                }
            }
        }
        for (l, knobs) in self.knobs.iter().enumerate() {
            for (i, k) in knobs.iter().enumerate() {
                for (dir, t) in k.iter().enumerate() {
                    one(l, Part::Knob { index: i.min(255) as u8, dir: dir as u8 }, t);
                }
            }
        }
        if self.same_model(s) && !s.definition.choices.is_empty() && self.options != s.options {
            p.changes.push(Change::Options(self.options));
        }
        for (k, list) in KINDS.into_iter().zip([&self.tap_dances, &self.combos, &self.overrides, &self.alternate_repeats]) {
            for (i, t) in list.iter().flatten().enumerate() {
                let codes: Option<Vec<Code>> = t.keys.iter().map(|c| read(c)).collect();
                let entry = codes.map(|codes| Entry { kind: k, codes, numbers: t.numbers.clone() }).filter(|e| e.encode(s.proto()).is_some());
                match (s.entries(k).get(i), entry) {
                    (Some(now), Some(entry)) if *now != entry => p.changes.push(Change::Entry { index: i as u8, entry }),
                    (Some(_), Some(_)) => {}
                    // An empty one that does not fit is not missed.
                    (None, Some(e)) if e.is_empty() => {}
                    _ => p.skipped += 1,
                }
            }
        }
        if let Some(l) = &self.lights {
            let mut l = l.for_keyboard(&s.lights);
            // An effect this keyboard does not have: the one it has stays.
            if let (Some(new), Some(now)) = (&mut l.matrix, s.lights.matrix)
                && !s.effects.contains(&new.effect)
            {
                *new = now;
                p.skipped += 1;
            }
            if l != s.lights {
                p.changes.push(Change::Lights(l));
            }
        }
        let mut list = Vec::new();
        for (name, v) in self.settings.iter().flatten() {
            match Setting::by_name(name).and_then(|x| Some((x, s.setting(x.id)?))) {
                Some((x, now)) if x.fits(*v) => {
                    if now != *v {
                        list.push((x.id, *v));
                    }
                }
                _ => p.skipped += 1,
            }
        }
        if !list.is_empty() {
            p.changes.push(Change::Settings(list));
        }
        if let Some(list) = &self.macros {
            let mut new = s.macros.clone();
            for (i, t) in list.iter().enumerate() {
                match (new.get_mut(i), macro_of(t, &read, same_numbers)) {
                    (Some(m), Some(t)) => *m = t,
                    (None, _) if t.is_empty() => {}
                    _ => p.skipped += 1,
                }
            }
            match encode_all(&new, s.proto()) {
                Some(b) if b.len() <= s.macro_size => {
                    if new != s.macros {
                        p.changes.push(Change::Macros(new));
                    }
                }
                // Too big for this keyboard, or damaged: they stay as they are.
                _ if new != s.macros => p.skipped += list.iter().filter(|m| !m.is_empty()).count(),
                _ => {}
            }
        }
        p
    }
}
