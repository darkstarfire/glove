//! Taxa de atualização variável (VRR): com a opção ligada em Preferências ▸ Telas e um
//! monitor que a tenha, ela vale só enquanto a janela de cima daquela tela está em tela
//! cheia e é um jogo ou vídeo. Na mesa fica desligada: animações com a taxa variando
//! tremem.

use smithay::{output::Output, reexports::wayland_protocols::wp::content_type::v1::server::wp_content_type_v1::Type};

use crate::Glove;

/// Uma janela que conta como jogo ou vídeo: disse o tipo, aceita rasgos, prende o mouse ou
/// recebe todas as teclas.
pub fn game_like(kind: Type, tearing: bool, mouse_held: bool, all_keys: bool) -> bool {
    matches!(kind, Type::Game | Type::Video) || tearing || mouse_held || all_keys
}

impl Glove {
    /// O app que pede a taxa variável nesta tela agora, se algum.
    pub fn wants_vrr(&self, output: &Output) -> Option<String> {
        if !self.config.monitor.vrr || self.over_the_apps() {
            return None;
        }
        let w = self.focused_window().filter(crate::shell::is_fullscreen)?;
        if crate::render::frame_output(self, &w).as_ref() != Some(output) {
            return None;
        }
        let game = game_like(crate::frametime::content_type(&w), crate::tearing::wants_tearing(&w), self.pointer_constrained(), self.keys_inhibited());
        game.then(|| crate::shell::window_info(&w).1)
    }

    /// Um app em tela cheia pediu rasgos: o Glove ainda não troca o quadro fora do vblank
    /// (o smithay 0.7 não faz); o log diz isso uma vez por app.
    pub fn note_tearing(&mut self, output: &Output) {
        let Some(w) = self.focused_window().filter(crate::shell::is_fullscreen) else { return };
        if !crate::tearing::wants_tearing(&w) || crate::render::frame_output(self, &w).as_ref() != Some(output) {
            return;
        }
        let app = crate::shell::window_info(&w).1;
        if self.tearing_told.insert(app.clone()) {
            tracing::info!("{app}: pediu rasgos (menos atraso); o page flip fora do vblank ainda não existe no Glove, segue com vsync");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn games_and_videos_count_but_the_desktop_does_not() {
        assert!(game_like(Type::Game, false, false, false));
        assert!(game_like(Type::Video, false, false, false));
        assert!(game_like(Type::None, true, false, false));
        assert!(game_like(Type::None, false, true, false));
        assert!(game_like(Type::None, false, false, true));
        assert!(!game_like(Type::None, false, false, false));
        assert!(!game_like(Type::Photo, false, false, false));
    }
}
