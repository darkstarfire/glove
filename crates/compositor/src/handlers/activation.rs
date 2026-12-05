//! xdg-activation: an app asks for one of its windows to come to the front. The browser
//! does it when another app hands it a link (Ctrl+click in VS Code, in the Terminal, in
//! the Glove Writer), so the page shows up in front instead of behind.
//!
//! What goes through: a token asked for at most `RECENT` ago, while the user has just used
//! the keyboard or the mouse (the click that opened the link). A window does not jump to
//! the front by itself minutes later, and nothing comes over the locked screen.

use std::time::{Duration, Instant};

use smithay::{
    delegate_xdg_activation,
    reexports::wayland_server::protocol::wl_surface::WlSurface,
    wayland::xdg_activation::{XdgActivationHandler, XdgActivationState, XdgActivationToken, XdgActivationTokenData},
};

use crate::state::Glove;

/// How old a token, and the last thing the user did, may be.
const RECENT: Duration = Duration::from_secs(10);

/// Whether an activation asked now goes through.
pub(crate) fn allowed(now: Instant, token_at: Instant, last_input: Option<Instant>, locked: bool) -> bool {
    !locked && now.duration_since(token_at) <= RECENT && last_input.is_some_and(|t| now.duration_since(t) <= RECENT)
}

impl XdgActivationHandler for Glove {
    fn activation_state(&mut self) -> &mut XdgActivationState {
        &mut self.activation_state
    }

    fn request_activation(&mut self, token: XdgActivationToken, token_data: XdgActivationTokenData, surface: WlSurface) {
        let now = Instant::now();
        // Old tokens are of no use any more.
        self.activation_state.retain_tokens(|_, d| now.duration_since(d.timestamp) <= RECENT);
        if !allowed(now, token_data.timestamp, self.idle.last_input, self.lock.is_some()) {
            return;
        }
        let of = |w: &smithay::desktop::Window| crate::shell::window_surface(w) == Some(&surface);
        let window = self
            .space
            .elements()
            .find(|w| of(w))
            .or_else(|| self.minimized.iter().map(|(w, _)| w).find(|w| of(w)))
            .or_else(|| self.hidden.iter().map(|(w, _)| w).find(|w| of(w)))
            .cloned();
        if let Some(w) = window {
            self.bring_window(w);
            self.activation_state.remove_token(&token);
        }
    }
}
delegate_xdg_activation!(Glove);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_right_after_the_user_did_something() {
        let now = Instant::now();
        let ago = |s| now - Duration::from_secs(s);
        // The click on the link, and the browser's token right after it.
        assert!(allowed(now, ago(1), Some(ago(2)), false));
        // Nothing done by the user for a minute: the window stays where it is.
        assert!(!allowed(now, ago(1), Some(ago(60)), false));
        // An old token.
        assert!(!allowed(now, ago(30), Some(ago(1)), false));
        // Locked screen.
        assert!(!allowed(now, ago(1), Some(ago(1)), true));
        assert!(!allowed(now, ago(1), None, false));
    }
}
