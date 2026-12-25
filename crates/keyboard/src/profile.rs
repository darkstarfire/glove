//! The configuration in a file (`.glovekbd`): a JSON with the names of the keys, so it goes
//! from one version of the firmware to another.

use std::io::Write;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::definition::Part;
use crate::keycodes::Code;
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
    /// Keys of the file that this keyboard does not have, or whose code it does not know.
    pub skipped: usize,
}

pub fn uid_text(uid: u64) -> String {
    format!("{uid:016x}")
}

impl Profile {
    pub fn of(s: &State, name: &str) -> Self {
        let d = &s.definition;
        let code = |layer, part| s.code(layer, part).map(Code::name).unwrap_or_default();
        Self {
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
        }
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
        let mut one = |layer: usize, part: Part, text: &str| {
            let now = u8::try_from(layer).ok().and_then(|l| s.code(l, part));
            let code = Code::parse(text).filter(|c| (same_numbers || !matches!(c, Code::Raw(_))) && c.encode(s.proto()).is_some());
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
        p
    }
}
