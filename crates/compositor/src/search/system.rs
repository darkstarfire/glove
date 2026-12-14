//! System actions of the Quick Search: lock, sleep, volume, trash… found by name.

use glove_config::tr;
use glove_paint::icons::Icon;

use crate::state::Glove;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Sys {
    Lock,
    Sleep,
    Restart,
    ShutDown,
    LogOut,
    Saver,
    OpenTrash,
    EmptyTrash,
    Mute,
    VolumeUp,
    VolumeDown,
    Volume(u8),
    PlayPause,
    NextTrack,
    PrevTrack,
    ShowDesktop,
    ToggleDark,
    HideOthers,
    /// Arranging the window in use.
    Tile(crate::tile::Tile),
}

pub const ALL: [Sys; 45] = [
    Sys::Lock,
    Sys::Sleep,
    Sys::Restart,
    Sys::ShutDown,
    Sys::LogOut,
    Sys::Saver,
    Sys::OpenTrash,
    Sys::EmptyTrash,
    Sys::Mute,
    Sys::VolumeUp,
    Sys::VolumeDown,
    Sys::Volume(0),
    Sys::Volume(25),
    Sys::Volume(50),
    Sys::Volume(75),
    Sys::Volume(100),
    Sys::PlayPause,
    Sys::NextTrack,
    Sys::PrevTrack,
    Sys::ShowDesktop,
    Sys::ToggleDark,
    Sys::HideOthers,
    Sys::Tile(crate::tile::Tile::LeftHalf),
    Sys::Tile(crate::tile::Tile::RightHalf),
    Sys::Tile(crate::tile::Tile::TopHalf),
    Sys::Tile(crate::tile::Tile::BottomHalf),
    Sys::Tile(crate::tile::Tile::TopLeft),
    Sys::Tile(crate::tile::Tile::TopRight),
    Sys::Tile(crate::tile::Tile::BottomLeft),
    Sys::Tile(crate::tile::Tile::BottomRight),
    Sys::Tile(crate::tile::Tile::FirstThird),
    Sys::Tile(crate::tile::Tile::CenterThird),
    Sys::Tile(crate::tile::Tile::LastThird),
    Sys::Tile(crate::tile::Tile::FirstTwoThirds),
    Sys::Tile(crate::tile::Tile::LastTwoThirds),
    Sys::Tile(crate::tile::Tile::Maximize),
    Sys::Tile(crate::tile::Tile::AlmostMaximize),
    Sys::Tile(crate::tile::Tile::Center),
    Sys::Tile(crate::tile::Tile::MaximizeHeight),
    Sys::Tile(crate::tile::Tile::MaximizeWidth),
    Sys::Tile(crate::tile::Tile::Larger),
    Sys::Tile(crate::tile::Tile::Smaller),
    Sys::Tile(crate::tile::Tile::NextDisplay),
    Sys::Tile(crate::tile::Tile::PrevDisplay),
    Sys::Tile(crate::tile::Tile::Restore),
];

impl Sys {
    /// The name kept in the preferences (favourites, nicknames).
    pub fn id(self) -> String {
        match self {
            Sys::Tile(t) => t.id().into(),
            Sys::Lock => "lock".into(),
            Sys::Sleep => "sleep".into(),
            Sys::Restart => "restart".into(),
            Sys::ShutDown => "shutdown".into(),
            Sys::LogOut => "logout".into(),
            Sys::Saver => "screensaver".into(),
            Sys::OpenTrash => "open-trash".into(),
            Sys::EmptyTrash => "empty-trash".into(),
            Sys::Mute => "mute".into(),
            Sys::VolumeUp => "volume-up".into(),
            Sys::VolumeDown => "volume-down".into(),
            Sys::Volume(n) => format!("volume-{n}"),
            Sys::PlayPause => "play-pause".into(),
            Sys::NextTrack => "next-track".into(),
            Sys::PrevTrack => "previous-track".into(),
            Sys::ShowDesktop => "show-desktop".into(),
            Sys::ToggleDark => "toggle-dark".into(),
            Sys::HideOthers => "hide-others".into(),
        }
    }

    pub fn name(self) -> String {
        match self {
            Sys::Tile(t) => t.name().into(),
            Sys::Lock => tr!("Bloquear a Tela").into(),
            Sys::Sleep => tr!("Dormir").into(),
            Sys::Restart => tr!("Reiniciar…").into(),
            Sys::ShutDown => tr!("Desligar…").into(),
            Sys::LogOut => tr!("Encerrar Sessão…").into(),
            Sys::Saver => tr!("Protetor de Tela").into(),
            Sys::OpenTrash => tr!("Abrir o Lixo").into(),
            Sys::EmptyTrash => tr!("Esvaziar o Lixo…").into(),
            Sys::Mute => tr!("Mudo").into(),
            Sys::VolumeUp => tr!("Aumentar o Volume").into(),
            Sys::VolumeDown => tr!("Diminuir o Volume").into(),
            Sys::Volume(n) => tr!("Volume em {}%", n),
            Sys::PlayPause => tr!("Tocar ou Pausar").into(),
            Sys::NextTrack => tr!("Próxima Faixa").into(),
            Sys::PrevTrack => tr!("Faixa Anterior").into(),
            Sys::ShowDesktop => tr!("Mostrar a Mesa").into(),
            Sys::ToggleDark => tr!("Alternar Claro e Escuro").into(),
            Sys::HideOthers => tr!("Ocultar os Outros").into(),
        }
    }

    /// More words to find it by, in both languages, already normalized.
    pub fn keywords(self) -> &'static str {
        match self {
            Sys::Tile(t) => t.keywords(),
            Sys::Lock => "lock screen travar senha",
            Sys::Sleep => "sleep suspender repouso",
            Sys::Restart => "restart reboot",
            Sys::ShutDown => "shut down shutdown power off",
            Sys::LogOut => "log out logout sair sessao",
            Sys::Saver => "screen saver screensaver",
            Sys::OpenTrash => "trash lixeira",
            Sys::EmptyTrash => "empty trash lixeira limpar",
            Sys::Mute => "mute silenciar som sound",
            Sys::VolumeUp | Sys::VolumeDown | Sys::Volume(_) => "volume som sound",
            Sys::PlayPause => "play pause musica music media",
            Sys::NextTrack => "next track musica music media",
            Sys::PrevTrack => "previous track musica music media",
            Sys::ShowDesktop => "show desktop area de trabalho",
            Sys::ToggleDark => "dark light mode modo escuro claro tema aparencia appearance",
            Sys::HideOthers => "hide others esconder",
        }
    }

    pub fn icon(self) -> Icon {
        match self {
            Sys::OpenTrash | Sys::EmptyTrash => Icon::Trash,
            Sys::PlayPause | Sys::NextTrack | Sys::PrevTrack => Icon::Music,
            Sys::Saver | Sys::ShowDesktop => Icon::Display,
            Sys::Lock => Icon::Keychain,
            Sys::Tile(_) => Icon::Window,
            _ => Icon::Settings,
        }
    }

    /// The window that asks before the action is done, for the ones that lose work or
    /// files. These actions MUST only ever run through it.
    pub fn asks_with(self, nested: bool) -> Option<&'static str> {
        match self {
            Sys::Restart => Some("glove-logout restart"),
            Sys::ShutDown => Some("glove-logout shutdown"),
            Sys::LogOut => Some(if nested { "glove-logout quit" } else { "glove-logout logout" }),
            Sys::EmptyTrash => Some("glove-files --empty-trash"),
            _ => None,
        }
    }

    /// Restart, shut down, log out and empty the trash.
    pub fn destructive(self) -> bool {
        matches!(self, Sys::Restart | Sys::ShutDown | Sys::LogOut | Sys::EmptyTrash)
    }
}

/// A call to the first media player of the session (MPRIS).
fn media_command(method: &str) -> String {
    format!(
        "p=$(dbus-send --session --print-reply --dest=org.freedesktop.DBus /org/freedesktop/DBus org.freedesktop.DBus.ListNames 2>/dev/null | grep -o 'org\\.mpris\\.MediaPlayer2\\.[^\"]*' | head -n 1); [ -n \"$p\" ] && dbus-send --session --dest=\"$p\" /org/mpris/MediaPlayer2 org.mpris.MediaPlayer2.Player.{method}"
    )
}

impl Glove {
    pub fn run_sys(&mut self, s: Sys) {
        // Whatever loses work or files goes through the window that asks.
        if let Some(asking) = s.asks_with(self.nested) {
            self.spawn(asking);
            if s == Sys::EmptyTrash {
                self.chrome.trash_full.1 = None;
            }
            return;
        }
        match s {
            Sys::Lock => self.lock_screen(),
            Sys::Sleep => self.sleep(),
            Sys::Saver => self.start_saver(None, false),
            Sys::OpenTrash => {
                let c = self.config.trash_command.clone();
                self.spawn(&c);
            }
            Sys::Mute => self.toggle_mute(),
            Sys::VolumeUp => self.step_volume(1.0),
            Sys::VolumeDown => self.step_volume(-1.0),
            Sys::Volume(n) => self.set_volume(n as f32 / 100.0, true),
            Sys::PlayPause => self.spawn(&media_command("PlayPause")),
            Sys::NextTrack => self.spawn(&media_command("Next")),
            Sys::PrevTrack => self.spawn(&media_command("Previous")),
            Sys::ShowDesktop => self.toggle_expose(crate::expose::ExposeMode::Desktop),
            Sys::ToggleDark => {
                use glove_paint::theme::Variant;
                // From the dark one, back to the look that was in use before (the Modern one
                // when the session started dark).
                let now = self.theme.variant;
                let next = if now == Variant::ModernoEscuro { self.search.light_look.take().unwrap_or(Variant::Moderno) } else { Variant::ModernoEscuro };
                if next == Variant::ModernoEscuro {
                    self.search.light_look = Some(now);
                }
                self.set_theme(next);
            }
            Sys::HideOthers => {
                if let Some(pid) = self.focused_pid() {
                    self.hide_others(pid);
                }
            }
            Sys::Tile(t) => self.tile_window(t),
            Sys::Restart | Sys::ShutDown | Sys::LogOut | Sys::EmptyTrash => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Restart, shut down, log out and empty the trash never run without the window that
    /// asks; nothing else asks.
    #[test]
    fn destructive_actions_always_ask() {
        for s in ALL {
            for nested in [false, true] {
                assert_eq!(s.asks_with(nested).is_some(), s.destructive(), "{s:?}");
            }
        }
        assert_eq!(ALL.iter().filter(|s| s.destructive()).count(), 4);
    }

    #[test]
    fn ids_are_unique() {
        let mut ids: Vec<String> = ALL.iter().map(|s| s.id()).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), ALL.len());
    }
}
