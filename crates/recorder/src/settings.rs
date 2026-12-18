//! The recording choices, remembered for the next time: the panel saves them when the
//! user clicks Gravar, and the compositor reads them when a recording starts (also from
//! the shortcuts that skip the panel).

use crate::{EncoderChoice, Format, Quality};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct RecordingSettings {
    /// What to record: 0 = the whole screen, 1 = an area, 2 = a window.
    pub what: u8,
    pub system_audio: bool,
    pub microphone: bool,
    pub encoder: EncoderChoice,
    pub format: Format,
    pub quality: Quality,
    /// 30 or 60.
    pub fps: u32,
    /// The mouse pointer in the video.
    pub cursor: bool,
}

impl Default for RecordingSettings {
    fn default() -> Self {
        RecordingSettings {
            what: 0,
            system_audio: false,
            microphone: false,
            encoder: EncoderChoice::Auto,
            format: Format::H264,
            quality: Quality::High,
            fps: 30,
            cursor: true,
        }
    }
}

impl RecordingSettings {
    pub fn path() -> PathBuf {
        glove_config::dir().join("screen-recording.toml")
    }

    pub fn load() -> Self {
        Self::load_from(&Self::path())
    }

    pub fn save(&self) {
        self.save_to(&Self::path());
    }

    fn load_from(p: &Path) -> Self {
        let mut s: RecordingSettings =
            std::fs::read_to_string(p).ok().and_then(|t| toml::from_str(&t).ok()).unwrap_or_default();
        if s.fps != 60 {
            s.fps = 30;
        }
        s.what = s.what.min(2);
        s
    }

    fn save_to(&self, p: &Path) {
        let Ok(text) = toml::to_string(self) else { return };
        if let Some(d) = p.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        let tmp = p.with_extension("tmp");
        if std::fs::write(&tmp, text).is_ok() {
            let _ = std::fs::rename(&tmp, p);
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn the_choices_come_back() {
        let p = std::env::temp_dir().join(format!("glove-recorder-settings-{}.toml", std::process::id()));
        let _ = std::fs::remove_file(&p);
        assert_eq!(RecordingSettings::load_from(&p), RecordingSettings::default());
        let s = RecordingSettings {
            what: 1,
            system_audio: false,
            microphone: true,
            encoder: EncoderChoice::Gpu,
            format: Format::Hevc,
            quality: Quality::High,
            fps: 60,
            cursor: false,
        };
        s.save_to(&p);
        let back = RecordingSettings::load_from(&p);
        // A broken value falls back to the default for it.
        std::fs::write(&p, "fps = 45\nwhat = 9\nformat = \"hevc\"\n").unwrap();
        let odd = RecordingSettings::load_from(&p);
        let _ = std::fs::remove_file(&p);
        assert_eq!(back, s);
        assert_eq!((odd.fps, odd.what, odd.format), (30, 2, Format::Hevc));
    }
}
