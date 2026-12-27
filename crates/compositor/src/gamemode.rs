//! Modo jogo: com um jogo em tela cheia na frente (a janela em foco, em tela cheia, que
//! conta como jogo, veja `vrr::game_like`) e sem o Glove por cima:
//! - sem animações do Glove (como "Reduzir efeitos");
//! - os avisos vão direto para a central, sem balões; ao sair, um aviso diz quantos
//!   chegaram;
//! - o `gamemode` (Feral), se estiver instalado, recebe o processo do jogo
//!   (`RegisterGame`), que ajusta a CPU e a prioridade.

use std::time::Instant;

use crate::Glove;
use glove_config::tr;

/// O jogo em modo jogo agora.
pub struct GameMode {
    pub app: String,
    pid: Option<i32>,
    /// The window of the game (the mode holds while it stays in front, in fullscreen).
    window: Option<smithay::desktop::Window>,
    since: Instant,
    /// Avisos não lidos ao entrar (os que chegarem depois foram guardados).
    unread: u32,
}

impl Glove {
    /// O jogo que pede o modo jogo agora (app e processo), se algum.
    fn game_in_front(&self) -> Option<(String, Option<i32>)> {
        if self.over_the_apps() {
            return None;
        }
        let w = self.focused_window().filter(crate::shell::is_fullscreen)?;
        self.is_game(&w).then(|| (crate::shell::window_info(&w).1, self.window_pid(&w).map(|p| p as i32)))
    }

    /// A focused fullscreen window counts as a game: by who it is (a Steam game, a Windows
    /// program under Wine or Proton), by what it asks (the content type, tearing, the
    /// mouse held, every key), or because it already was one and is still the same window
    /// in front (a game lets the mouse go in its menus: the mode does not flip with it).
    pub fn is_game(&self, w: &smithay::desktop::Window) -> bool {
        let app = crate::shell::window_info(w).1;
        if known_game(&app) {
            return true;
        }
        // A native game started by Steam (Counter-Strike 2, Dota 2) or by a launcher that runs
        // the games through umu (Heroic, Lutris): its name is its own, but its process says it.
        if !app.to_ascii_lowercase().starts_with("steam") && self.window_pid(w).is_some_and(launched_as_game) {
            return true;
        }
        if self.game_mode.as_ref().is_some_and(|g| g.window.as_ref() == Some(w)) {
            return true;
        }
        crate::vrr::game_like(crate::frametime::content_type(w), crate::tearing::wants_tearing(w), self.pointer_constrained(), self.keys_inhibited())
    }

    /// A window just born from another program (the Steam client, a notice, a helper) while a
    /// game is in front: it does not take the keyboard and the mouse from the game (the game
    /// would stop answering until an Alt+Tab). The game's own windows (the same process) do.
    pub fn keeps_game_focus(&self, new: &smithay::desktop::Window) -> bool {
        // Only the X11 ones (the Steam client, the helpers of Wine): a window of a Glove app
        // (a terminal, Preferences) comes from the person, who opened it to use it.
        if new.x11_surface().is_none() {
            return false;
        }
        let Some(g) = self.game_window() else { return false };
        if self.focused_window().as_ref() != Some(g) || g == new {
            return false;
        }
        let (gp, np) = (self.window_pid(g), self.window_pid(new));
        let keep = gp.is_none() || gp != np;
        if keep {
            tracing::info!("janela nova de {} ({np:?}) não tirou o foco do jogo", crate::shell::window_info(new).1);
        }
        keep
    }

    /// The game's window, in game mode.
    pub fn game_window(&self) -> Option<&smithay::desktop::Window> {
        self.game_mode.as_ref()?.window.as_ref()
    }

    /// Os avisos seguram os balões no modo jogo.
    pub fn game_mode_on(&self) -> bool {
        self.game_mode.is_some()
    }

    /// Entra ou sai do modo jogo (a cada quadro: é barato e pega toda mudança).
    pub fn update_game_mode(&mut self) {
        let now = self.game_in_front();
        let same = match (&self.game_mode, &now) {
            (Some(g), Some((app, pid))) => g.app == *app && g.pid == *pid,
            (None, None) => true,
            _ => false,
        };
        if same {
            return;
        }
        if self.game_mode.is_some() {
            self.partida_end();
        }
        if let Some(g) = self.game_mode.take() {
            let held = self.avisos.unread.saturating_sub(g.unread);
            tracing::info!("modo jogo: desligado ({}, {} s, {held} avisos guardados)", g.app, g.since.elapsed().as_secs());
            if let Some(pid) = g.pid {
                gamemode_call("UnregisterGame", pid);
            }
            glove_config::set_reduce_effects(self.config.appearance.reduce_effects);
            self.hide_game_cursor(false);
            if held > 0 && now.is_none() {
                self.show_text_notice(if held == 1 { tr!("1 aviso chegou durante o jogo").to_string() } else { tr!("{} avisos chegaram durante o jogo", held) });
            }
        }
        if let Some((app, pid)) = now {
            tracing::info!("modo jogo: ligado ({app})");
            if let Some(pid) = pid {
                gamemode_call("RegisterGame", pid);
            }
            glove_config::set_reduce_effects(true);
            // The arrow goes away until the mouse moves (it stood in the middle of the game).
            self.hide_game_cursor(true);
            let window = self.focused_window();
            self.partida_start(window.as_ref());
            self.game_mode = Some(GameMode { app, pid, window, since: Instant::now(), unread: self.avisos.unread });
        }
    }

    /// Depois de reler a configuração (que refaz "Reduzir efeitos"), o modo jogo continua.
    pub fn keep_game_mode_effects(&self) {
        if self.game_mode.is_some() {
            glove_config::set_reduce_effects(true);
        }
    }
}

/// The app id (or X11 class) of a game: Steam names its games' windows `steam_app_<id>`,
/// and Wine (Proton, Lutris, Heroic) names a Windows program by its `.exe`.
pub fn known_game(app: &str) -> bool {
    let a = app.to_ascii_lowercase();
    a.starts_with("steam_app_") || (a.ends_with(".exe") && a != "explorer.exe" && !a.starts_with("steam"))
}

/// The process was started as a game: Steam gives every game it runs (native or under
/// Proton) its number in `SteamAppId` / `SteamGameId`, and umu (Heroic, Lutris) in `GAMEID`.
fn launched_as_game(pid: u32) -> bool {
    game_id(pid).is_some()
}

/// The number of the game that started process `pid` (see `launched_as_game`). Read once per
/// process (the environment of a process does not change).
pub fn game_id(pid: u32) -> Option<String> {
    use std::cell::RefCell;
    use std::collections::HashMap;
    thread_local! {
        static SEEN: RefCell<HashMap<u32, Option<String>>> = RefCell::new(HashMap::new());
    }
    SEEN.with(|s| {
        let mut s = s.borrow_mut();
        if let Some(v) = s.get(&pid) {
            return v.clone();
        }
        let v = std::fs::read(format!("/proc/{pid}/environ")).ok().and_then(|env| game_env(&env));
        if s.len() > 256 {
            s.clear();
        }
        s.insert(pid, v.clone());
        v
    })
}

/// The game's number in an environment (`SteamAppId` first: `GAMEID` of umu is "umu-<n>").
fn game_env(env: &[u8]) -> Option<String> {
    let mut found = None;
    for kv in env.split(|b| *b == 0) {
        let Some(i) = kv.iter().position(|b| *b == b'=') else { continue };
        let (k, v) = (&kv[..i], &kv[i + 1..]);
        if !matches!(k, b"SteamAppId" | b"SteamGameId" | b"GAMEID") || v.is_empty() || v == b"0" {
            continue;
        }
        let v = String::from_utf8_lossy(v).into_owned();
        if k == b"SteamAppId" {
            return Some(v);
        }
        found.get_or_insert(v);
    }
    found
}

#[cfg(test)]
mod tests {
    #[test]
    fn games_by_their_environment() {
        assert_eq!(super::game_env(b"HOME=/h\0SteamAppId=730\0").as_deref(), Some("730"));
        assert_eq!(super::game_env(b"GAMEID=umu-1234\0SteamGameId=99\0").as_deref(), Some("umu-1234"));
        assert_eq!(super::game_env(b"GAMEID=umu-1\0SteamAppId=730\0").as_deref(), Some("730"));
        assert!(super::game_env(b"SteamAppId=0\0HOME=/h\0").is_none());
        assert!(super::game_env(b"HOME=/h\0PATH=/bin\0").is_none());
    }

    #[test]
    fn steam_and_wine_games_by_name() {
        assert!(super::known_game("steam_app_1332010"));
        assert!(super::known_game("Stray-Win64-Shipping.exe"));
        assert!(!super::known_game("explorer.exe"));
        assert!(!super::known_game("steamwebhelper.exe"));
        assert!(!super::known_game("steam"));
        assert!(!super::known_game("firefox-esr"));
    }
}

/// `com.feralinteractive.GameMode` no barramento da sessão, numa thread (sem o gamemode
/// instalado, a chamada falha e nada acontece).
fn gamemode_call(method: &'static str, pid: i32) {
    std::thread::spawn(move || {
        let r = zbus::blocking::Connection::session().and_then(|c| {
            c.call_method(Some("com.feralinteractive.GameMode"), "/com/feralinteractive/GameMode", Some("com.feralinteractive.GameMode"), method, &(pid,))
                .and_then(|m| m.body().deserialize::<i32>())
        });
        match r {
            Ok(0) => tracing::info!("gamemode: {method} {pid}"),
            Ok(v) => tracing::info!("gamemode: {method} {pid} recusado ({v})"),
            Err(e) => tracing::debug!("gamemode: {method} {pid}: {e}"),
        }
    });
}
