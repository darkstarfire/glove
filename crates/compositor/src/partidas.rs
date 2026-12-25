//! The summary of each game played (game mode): how many frames the game made and how
//! steady they were, how many went to the screen straight (scanout) and how long Glove
//! spent on each one. Written when the game mode ends, to the session log and to
//! `~/.local/state/glove/jogos.jsonl` (read by Informações do Sistema ▸ Jogos).
//!
//! The game's frames are its commits with a new buffer (one per frame drawn). A gap over
//! a second is a pause (a loading screen, the game behind the Exposé): left out of the
//! numbers, so the average is that of the time played.

use std::time::{Duration, Instant, SystemTime};

use smithay::desktop::Window;
use smithay::output::Output;

use crate::Glove;

/// A gap longer than this is a pause, not a slow frame.
const PAUSE: Duration = Duration::from_secs(1);
/// Shorter games (or with fewer frames) leave no summary.
const MIN_PLAYED: Duration = Duration::from_secs(20);
const MIN_FRAMES: usize = 300;
/// The processor's mode is read this long into the game: GameMode has answered by then.
const READ_CPU_AFTER: Duration = Duration::from_secs(10);
/// The summaries kept in the file (the newest).
const KEEP: usize = 100;
/// The intervals kept in memory (some 3 hours at 144 fps; then only the counts go on).
const MAX_INTERVALS: usize = 1_600_000;

pub struct Partida {
    title: String,
    app: String,
    started: SystemTime,
    last: Option<Instant>,
    /// The time between the game's frames, in microseconds (pauses left out).
    intervals: Vec<u32>,
    /// Frames of the screen while the game was on it: straight from its buffer, or composed.
    direct: u64,
    composed: u64,
    /// Glove's time on those frames (building and sending them), in microseconds.
    glove_us: u64,
    /// The screen's refresh rate (Hz), for the summary.
    refresh: f64,
    /// The processor's mode during the game (empty: not read, or the system does not say).
    governor: Option<String>,
}

impl Partida {
    pub fn new(title: String, app: String) -> Self {
        Partida { title, app, started: SystemTime::now(), last: None, intervals: Vec::new(), direct: 0, composed: 0, glove_us: 0, refresh: 0.0, governor: None }
    }

    /// A new frame from the game.
    pub fn game_frame(&mut self, now: Instant) {
        if let Some(last) = self.last.replace(now) {
            let gap = now - last;
            if gap < PAUSE && self.intervals.len() < MAX_INTERVALS {
                self.intervals.push(gap.as_micros() as u32);
            }
        }
    }

    /// A frame of the screen with the game on it.
    pub fn screen_frame(&mut self, direct: bool, glove: Duration, refresh: f64) {
        if direct {
            self.direct += 1;
        } else {
            self.composed += 1;
        }
        self.glove_us += glove.as_micros() as u64;
        self.refresh = refresh;
    }

    /// The summary, if the game was played long enough to say something.
    pub fn summary(&self) -> Option<Summary> {
        let played_us: u64 = self.intervals.iter().map(|&i| i as u64).sum();
        if self.intervals.len() < MIN_FRAMES || played_us < MIN_PLAYED.as_micros() as u64 {
            return None;
        }
        let mut sorted = self.intervals.clone();
        sorted.sort_unstable();
        let n = sorted.len();
        let fps = n as f64 / (played_us as f64 / 1e6);
        // 1% low: the average of the slowest 1% of the frames, as frames per second.
        let worst = &sorted[n - (n / 100).max(1)..];
        let worst_avg = worst.iter().map(|&i| i as f64).sum::<f64>() / worst.len() as f64;
        let low1 = 1e6 / worst_avg;
        // A hitch: a frame that took more than twice the usual one.
        let median = sorted[n / 2] as u64;
        let hitches = sorted.iter().filter(|&&i| i as u64 > 2 * median).count();
        let screen = self.direct + self.composed;
        let started = self.started.duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_secs());
        Some(Summary {
            title: self.title.clone(),
            app: self.app.clone(),
            start: started,
            minutes: played_us as f64 / 6e7,
            fps,
            low1,
            hitches,
            direct_pct: if screen > 0 { self.direct as f64 * 100.0 / screen as f64 } else { 0.0 },
            glove_ms: if screen > 0 { self.glove_us as f64 / screen as f64 / 1000.0 } else { 0.0 },
            refresh: self.refresh,
            governor: self.governor.clone().unwrap_or_default(),
        })
    }
}

#[derive(serde::Serialize, serde::Deserialize, Debug, Clone, PartialEq)]
pub struct Summary {
    pub title: String,
    pub app: String,
    /// When it started (seconds since 1970).
    pub start: u64,
    /// Time played (pauses left out).
    pub minutes: f64,
    pub fps: f64,
    pub low1: f64,
    /// Frames that took more than twice the usual one.
    pub hitches: usize,
    /// The screen's frames that went straight from the game's buffer.
    pub direct_pct: f64,
    /// Glove's time on each frame of the screen, in milliseconds.
    pub glove_ms: f64,
    pub refresh: f64,
    /// The processor's mode during the game (`performance` with GameMode working).
    #[serde(default)]
    pub governor: String,
}

impl Summary {
    pub fn line(&self) -> String {
        format!(
            "{}: {:.0} min, média {:.0} fps, 1% low {:.0} fps, {} engasgos, {:.0}% direto na tela, o Glove {:.2} ms por quadro (tela a {:.0} Hz), processador em {}",
            if self.title.is_empty() { &self.app } else { &self.title },
            self.minutes,
            self.fps,
            self.low1,
            self.hitches,
            self.direct_pct,
            self.glove_ms,
            self.refresh,
            if self.governor.is_empty() { "?" } else { &self.governor }
        )
    }
}

fn file() -> Option<std::path::PathBuf> {
    let base = std::env::var_os("XDG_STATE_HOME")
        .map(std::path::PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".local/state")))?;
    Some(base.join("glove").join("jogos.jsonl"))
}

/// Adds the summary to the file, keeping the newest `KEEP`.
fn save(s: &Summary) {
    let Some(path) = file() else { return };
    let old = std::fs::read_to_string(&path).unwrap_or_default();
    let mut lines: Vec<String> = old.lines().filter(|l| !l.trim().is_empty()).map(str::to_string).collect();
    if let Ok(l) = serde_json::to_string(s) {
        lines.push(l);
    }
    let skip = lines.len().saturating_sub(KEEP);
    let text = lines[skip..].join("\n") + "\n";
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let tmp = path.with_extension("jsonl.tmp");
    if std::fs::write(&tmp, text).is_ok() {
        let _ = std::fs::rename(&tmp, &path);
    }
}

impl Glove {
    /// The game in game mode starts being measured.
    pub fn partida_start(&mut self, w: Option<&Window>) {
        let (title, app) = w.map(crate::shell::window_info).unwrap_or_default();
        self.partida = Some(Partida::new(title, app));
    }

    /// Game mode ended: the summary, if there is one.
    pub fn partida_end(&mut self) {
        let Some(p) = self.partida.take() else { return };
        match p.summary() {
            Some(s) => {
                tracing::info!("partida: {}", s.line());
                std::thread::spawn(move || save(&s));
            }
            None => tracing::info!("partida: {} curta demais para um resumo", p.app),
        }
    }

    /// After a commit of a window's surface: a frame of the game?
    pub fn partida_commit(&mut self, w: &Window, new_buffer: bool) {
        if !new_buffer || self.partida.is_none() || self.game_window() != Some(w) {
            return;
        }
        if let Some(p) = &mut self.partida {
            p.game_frame(Instant::now());
            if p.governor.is_none() && p.started.elapsed().is_ok_and(|t| t >= READ_CPU_AFTER) {
                p.governor = Some(glove_power::gamemode::governor().unwrap_or_default());
            }
        }
    }

    /// A frame of a screen went out: counted if the game is on it.
    pub fn partida_screen_frame(&mut self, output: &Output, direct: bool, glove: Duration) {
        if self.partida.is_none() {
            return;
        }
        let Some(w) = self.game_window().cloned() else { return };
        if crate::render::frame_output(self, &w).as_ref() != Some(output) {
            return;
        }
        let refresh = output.current_mode().filter(|m| m.refresh > 0).map_or(0.0, |m| m.refresh as f64 / 1000.0);
        if let Some(p) = &mut self.partida {
            p.screen_frame(direct, glove, refresh);
        }
    }

    /// The game covering this screen (game mode, in fullscreen on it): the windows behind
    /// it are not seen.
    pub fn game_covering(&self, output: &Output) -> Option<Window> {
        let w = self.game_window()?.clone();
        if !crate::shell::is_fullscreen(&w) || self.over_the_apps() {
            return None;
        }
        (crate::render::frame_output(self, &w).as_ref() == Some(output)).then_some(w)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn play(fps: f64, secs: f64, hitch_every: usize) -> Partida {
        let mut p = Partida::new("Jogo".into(), "steam_app_1".into());
        let mut t = Instant::now();
        let frame = Duration::from_secs_f64(1.0 / fps);
        let n = (fps * secs) as usize;
        for i in 0..n {
            t += if hitch_every > 0 && i % hitch_every == hitch_every - 1 { frame * 3 } else { frame };
            p.game_frame(t);
            p.screen_frame(true, Duration::from_micros(300), 60.0);
        }
        p
    }

    #[test]
    fn a_steady_game_has_its_rate_as_average_and_low() {
        let s = play(60.0, 30.0, 0).summary().unwrap();
        assert!((s.fps - 60.0).abs() < 0.5, "{}", s.fps);
        assert!((s.low1 - 60.0).abs() < 0.5, "{}", s.low1);
        assert_eq!(s.hitches, 0);
        assert_eq!(s.direct_pct, 100.0);
        assert!((s.glove_ms - 0.3).abs() < 0.01);
    }

    #[test]
    fn hitches_pull_the_one_percent_low_down() {
        let s = play(60.0, 30.0, 50).summary().unwrap();
        assert!(s.hitches > 30);
        assert!(s.low1 < 25.0, "{}", s.low1);
        assert!(s.fps < 60.0 && s.fps > 50.0, "{}", s.fps);
    }

    #[test]
    fn pauses_are_left_out_and_short_games_say_nothing() {
        let mut p = play(60.0, 30.0, 0);
        let later = Instant::now() + Duration::from_secs(600);
        p.game_frame(later);
        p.game_frame(later + Duration::from_micros(16_667));
        let s = p.summary().unwrap();
        assert!((s.minutes - 0.5).abs() < 0.02, "{}", s.minutes);
        assert!(play(60.0, 5.0, 0).summary().is_none());
    }

    #[test]
    fn the_summary_survives_the_file() {
        let s = play(60.0, 30.0, 0).summary().unwrap();
        let back: Summary = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
        assert_eq!(back, s);
        // The summaries of before, without the processor's mode, are still read.
        let mut old = serde_json::to_value(&s).unwrap();
        old.as_object_mut().unwrap().remove("governor");
        assert_eq!(serde_json::from_value::<Summary>(old).unwrap().governor, "");
        assert!(s.line().starts_with("Jogo: ") && s.line().contains("média 60 fps"), "{}", s.line());
    }
}
