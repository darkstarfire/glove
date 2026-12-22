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
        let game = crate::vrr::game_like(crate::frametime::content_type(&w), crate::tearing::wants_tearing(&w), self.pointer_constrained(), self.keys_inhibited());
        game.then(|| (crate::shell::window_info(&w).1, self.window_pid(&w).map(|p| p as i32)))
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
        if let Some(g) = self.game_mode.take() {
            let held = self.avisos.unread.saturating_sub(g.unread);
            tracing::info!("modo jogo: desligado ({}, {} s, {held} avisos guardados)", g.app, g.since.elapsed().as_secs());
            if let Some(pid) = g.pid {
                gamemode_call("UnregisterGame", pid);
            }
            glove_config::set_reduce_effects(self.config.appearance.reduce_effects);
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
            self.game_mode = Some(GameMode { app, pid, since: Instant::now(), unread: self.avisos.unread });
        }
    }

    /// Depois de reler a configuração (que refaz "Reduzir efeitos"), o modo jogo continua.
    pub fn keep_game_mode_effects(&self) {
        if self.game_mode.is_some() {
            glove_config::set_reduce_effects(true);
        }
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
