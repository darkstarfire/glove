//! Scanout direto: um jogo ou vídeo em tela cheia vai do buffer do app para a tela, sem o
//! Glove compor o quadro (menos atraso e menos trabalho da placa).
//!
//! Decide a cada quadro e por tela: só a janela em foco, em tela cheia nesta tela e sem o
//! Glove por cima (Exposé, Grade, menus, bloqueio). O smithay ainda confere o resto (o
//! buffer cobre a tela, é opaco, num formato que o plano aceita, nada desenhado por cima);
//! se não der, o quadro é composto como sempre. Na NVIDIA sem sincronia implícita, só se o
//! app usa a sincronia explícita: sem ela, o buffer iria à tela ainda sendo desenhado.

use std::cell::Cell;

use smithay::{
    backend::drm::compositor::FrameFlags,
    wayland::seat::WaylandFocus,
    output::Output,
    reexports::wayland_server::protocol::wl_surface::WlSurface,
    wayland::compositor::with_states,
};

use crate::Glove;

/// Até onde uma tela pode mostrar os buffers dos apps direto.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Direct {
    /// Nunca (`GLOVE_NO_SCANOUT=1` ou depois de a placa recusar).
    Off,
    /// A janela em tela cheia, sempre que o smithay aceitar (Intel, AMD).
    Always,
    /// Só se ela usa a sincronia explícita (NVIDIA).
    WithSyncobj,
}

/// Marca na superfície: o último buffer veio com um ponto de aquisição (syncobj).
pub struct SyncobjUsed(pub Cell<bool>);

/// Guarda, a cada commit com buffer novo, se ele veio com sincronia explícita.
pub fn note_syncobj(surface: &WlSurface, new_buffer: bool, acquire: bool) {
    if !new_buffer {
        return;
    }
    with_states(surface, |s| {
        s.data_map.insert_if_missing(|| SyncobjUsed(Cell::new(false)));
        if let Some(u) = s.data_map.get::<SyncobjUsed>() {
            u.0.set(acquire);
        }
    });
}

fn uses_syncobj(surface: &WlSurface) -> bool {
    with_states(surface, |s| s.data_map.get::<SyncobjUsed>().is_some_and(|u| u.0.get()))
}

/// A janela que pode ir direto à tela: (app, usa syncobj), ou o motivo de não haver.
pub struct Candidate {
    pub app: String,
    pub syncobj: bool,
}

impl Glove {
    pub fn direct_candidate(&self, output: &Output) -> Result<Candidate, String> {
        if self.over_the_apps() {
            return Err("o Glove por cima".to_string());
        }
        if self.config.access.screen_effects() {
            return Err("efeitos de tela do Acesso Universal".to_string());
        }
        let Some(w) = self.focused_window().filter(crate::shell::is_fullscreen) else {
            return Err("sem janela em tela cheia".to_string());
        };
        if crate::render::frame_output(self, &w).as_ref() != Some(output) {
            return Err("sem janela em tela cheia".to_string());
        }
        let app = crate::shell::window_info(&w).1;
        let syncobj = w.wl_surface().is_some_and(|s| uses_syncobj(&s));
        Ok(Candidate { app, syncobj })
    }
}

/// Os planos deste quadro e, se houver, o app que pode ir direto (ou o motivo do não).
pub fn decide(cursor: bool, direct: Direct, cand: Result<Candidate, String>) -> (FrameFlags, Result<String, String>) {
    let base = if cursor { FrameFlags::ALLOW_CURSOR_PLANE_SCANOUT } else { FrameFlags::empty() };
    let go = match (direct, cand) {
        (Direct::Off, _) => Err("desligado".to_string()),
        (_, Err(why)) => Err(why),
        (Direct::WithSyncobj, Ok(c)) if !c.syncobj => Err(format!("{} sem sincronia explícita", c.app)),
        (_, Ok(c)) => Ok(c.app),
    };
    let flags = match (&go, direct) {
        (Ok(_), Direct::Always) => base | FrameFlags::ALLOW_PRIMARY_PLANE_SCANOUT | FrameFlags::ALLOW_OVERLAY_PLANE_SCANOUT,
        // Na NVIDIA, só o buffer do jogo (com syncobj): um menu dele num plano extra
        // poderia vir sem.
        (Ok(_), _) => base | FrameFlags::ALLOW_PRIMARY_PLANE_SCANOUT,
        (Err(_), _) => base,
    };
    (flags, go)
}

/// O que se escreve no log quando uma tela muda (`None`: nada mudou que valha dizer).
/// `was`: o app que estava direto; `now`: o app direto agora ou o motivo de compor.
pub fn transition(name: &str, was: Option<&str>, now: &Result<String, String>) -> Option<String> {
    match (was, now) {
        (Some(a), Ok(b)) if a == b => None,
        (_, Ok(b)) => Some(format!("{name}: scanout direto ({b})")),
        (Some(_), Err(why)) => Some(format!("{name}: composta ({why})")),
        (None, Err(_)) => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn jogo(syncobj: bool) -> Result<Candidate, String> {
        Ok(Candidate { app: "jogo".into(), syncobj })
    }

    #[test]
    fn a_fullscreen_game_goes_straight_to_the_screen_on_mesa() {
        let (f, go) = decide(true, Direct::Always, jogo(false));
        assert!(f.contains(FrameFlags::ALLOW_PRIMARY_PLANE_SCANOUT | FrameFlags::ALLOW_CURSOR_PLANE_SCANOUT));
        assert_eq!(go, Ok("jogo".into()));
    }

    #[test]
    fn nvidia_needs_explicit_sync_and_only_the_primary_plane() {
        let (f, go) = decide(true, Direct::WithSyncobj, jogo(false));
        assert_eq!(f, FrameFlags::ALLOW_CURSOR_PLANE_SCANOUT);
        assert!(go.is_err());
        let (f, go) = decide(true, Direct::WithSyncobj, jogo(true));
        assert_eq!(f, FrameFlags::ALLOW_CURSOR_PLANE_SCANOUT | FrameFlags::ALLOW_PRIMARY_PLANE_SCANOUT);
        assert!(go.is_ok());
    }

    #[test]
    fn without_a_candidate_or_switched_off_the_frame_is_composed() {
        let (f, _) = decide(true, Direct::Always, Err("x".into()));
        assert_eq!(f, FrameFlags::ALLOW_CURSOR_PLANE_SCANOUT);
        let (f, go) = decide(false, Direct::Off, jogo(true));
        assert_eq!(f, FrameFlags::empty());
        assert!(go.is_err());
    }

    #[test]
    fn the_log_says_each_change_once() {
        let ok = Ok("jogo".to_string());
        let no: Result<String, String> = Err("o Glove por cima".into());
        assert_eq!(transition("HDMI-A-1", None, &ok).as_deref(), Some("HDMI-A-1: scanout direto (jogo)"));
        assert_eq!(transition("HDMI-A-1", Some("jogo"), &ok), None);
        assert_eq!(transition("HDMI-A-1", Some("jogo"), &no).as_deref(), Some("HDMI-A-1: composta (o Glove por cima)"));
        assert_eq!(transition("HDMI-A-1", None, &no), None);
    }
}
