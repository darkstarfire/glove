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
    /// The camera bubble over the screen.
    pub camera: bool,
    /// Its device (`/dev/video0`); empty = the first camera.
    pub camera_device: String,
    /// Its size in points (`CAMERA_MIN`..=`CAMERA_MAX`).
    pub camera_width: u32,
    pub camera_height: u32,
    /// From square corners (0) to fully round (100: the radius is half the smaller side).
    pub camera_corners: u32,
    /// Mirrored, as in a mirror (the way people expect to see themselves).
    pub camera_mirror: bool,
    /// The top left corner in the global logical space of the screens; `None` = the
    /// bottom right of the main screen.
    pub camera_x: Option<i32>,
    pub camera_y: Option<i32>,
}

/// The limits of the bubble's sides, in points.
pub const CAMERA_MIN: u32 = 120;
pub const CAMERA_MAX: u32 = 800;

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
            camera: false,
            camera_device: String::new(),
            camera_width: 240,
            camera_height: 240,
            camera_corners: 100,
            camera_mirror: true,
            camera_x: None,
            camera_y: None,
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
        s.camera_width = s.camera_width.clamp(CAMERA_MIN, CAMERA_MAX);
        s.camera_height = s.camera_height.clamp(CAMERA_MIN, CAMERA_MAX);
        s.camera_corners = s.camera_corners.min(100);
        s
    }

    /// The bubble's corner radius in points.
    pub fn camera_radius(&self) -> f64 {
        self.camera_width.min(self.camera_height) as f64 / 2.0 * self.camera_corners as f64 / 100.0
    }

    /// Saves, keeping the bubble's place as it is on disk: the compositor writes it when
    /// the bubble is dragged, and the panel must not put back an old one.
    pub fn save_keeping_camera_place(&mut self) {
        let disk = Self::load();
        self.camera_x = disk.camera_x;
        self.camera_y = disk.camera_y;
        self.save();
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
            camera: true,
            camera_device: "/dev/video0".into(),
            camera_width: 320,
            camera_height: 180,
            camera_corners: 30,
            camera_mirror: false,
            camera_x: Some(-200),
            camera_y: Some(40),
        };
        s.save_to(&p);
        let back = RecordingSettings::load_from(&p);
        // A broken value falls back to the default for it.
        std::fs::write(&p, "fps = 45\nwhat = 9\nformat = \"hevc\"\ncamera_width = 5000\ncamera_corners = 300\n").unwrap();
        let odd = RecordingSettings::load_from(&p);
        let _ = std::fs::remove_file(&p);
        assert_eq!(back, s);
        assert_eq!((odd.fps, odd.what, odd.format), (30, 2, Format::Hevc));
        assert_eq!((odd.camera_width, odd.camera_corners), (CAMERA_MAX, 100));
        // A round bubble: the radius is half the smaller side.
        assert_eq!(odd.camera_radius(), 120.0);
    }
}
