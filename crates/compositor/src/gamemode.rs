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
        if known_game(&crate::shell::window_info(w).1) {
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

#[cfg(test)]
mod tests {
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
