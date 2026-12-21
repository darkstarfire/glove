//! O teclado dos jogos e a tela acesa:
//!
//! - `zwp_keyboard_shortcuts_inhibit_manager_v1` (e o `zwp_xwayland_keyboard_grab_manager_v1`
//!   dos apps X11): um jogo pede todas as teclas, Super e Super+Tab incluídos. Em tela cheia,
//!   vale na hora; numa janela, só depois de o usuário permitir num alerta (janela própria).
//!   Mesmo assim o Glove fica com Super+Esc (devolve os atalhos e solta o mouse), Forçar
//!   Encerrar, a troca de console e as teclas de volume e brilho. Um clique no jogo depois do
//!   Super+Esc devolve as teclas a ele.
//! - `zwp_idle_inhibit_manager_v1`: enquanto um app visível pede (um vídeo tocando, uma cena
//!   longa de um jogo), a tela não apaga, o protetor não começa e o computador não dorme.

use std::collections::{HashMap, HashSet};

use smithay::reexports::wayland_protocols::xwayland::keyboard_grab::zv1::server::zwp_xwayland_keyboard_grab_v1::ZwpXwaylandKeyboardGrabV1;
use smithay::reexports::wayland_server::protocol::wl_surface::WlSurface;
use smithay::reexports::wayland_server::Resource;
use smithay::desktop::Window;
use smithay::input::Seat;
use smithay::wayland::idle_inhibit::IdleInhibitHandler;
use smithay::wayland::keyboard_shortcuts_inhibit::{KeyboardShortcutsInhibitHandler, KeyboardShortcutsInhibitState, KeyboardShortcutsInhibitor};
use smithay::wayland::seat::WaylandFocus;
use smithay::wayland::xwayland_keyboard_grab::{XWaylandKeyboardGrab, XWaylandKeyboardGrabHandler};

use crate::handlers::focus::KbFocus;
use crate::state::Glove;

/// Um pedido de todas as teclas.
struct KeyRequest {
    surface: WlSurface,
    /// O do Wayland (avisa o app quando vale e quando não vale).
    wl: Option<KeyboardShortcutsInhibitor>,
    /// O do Xwayland (sem aviso: vale enquanto o objeto existir).
    x: Option<ZwpXwaylandKeyboardGrabV1>,
    active: bool,
}

impl KeyRequest {
    fn alive(&self) -> bool {
        self.surface.is_alive() && self.wl.as_ref().is_none_or(|w| w.wl_surface().is_alive()) && self.x.as_ref().is_none_or(|x| x.is_alive())
    }
}

/// O estado dos pedidos de teclas e de tela acesa.
pub struct Inhibit {
    pub state: KeyboardShortcutsInhibitState,
    keys: Vec<KeyRequest>,
    /// Apps que o usuário deixou receber as teclas numa janela (até sair da sessão).
    allowed: HashSet<String>,
    /// Apps que o usuário não deixou (não pergunta de novo nesta sessão).
    denied: HashSet<String>,
    /// Os alertas abertos: o pid do alerta e o app.
    asking: HashMap<u32, String>,
    /// Super+Esc: esta superfície só volta a receber as teclas depois de um clique nela.
    released: Option<WlSurface>,
    /// Os apps que já viram o aviso de como devolver os atalhos.
    told: HashSet<String>,
    /// As superfícies que pedem a tela acesa.
    idle: Vec<WlSurface>,
}

impl Inhibit {
    pub fn new(dh: &smithay::reexports::wayland_server::DisplayHandle) -> Self {
        let state = KeyboardShortcutsInhibitState::new::<Glove>(dh);
        smithay::wayland::xwayland_keyboard_grab::XWaylandKeyboardGrabState::new::<Glove>(dh);
        smithay::wayland::idle_inhibit::IdleInhibitManagerState::new::<Glove>(dh);
        Self {
            state,
            keys: Vec::new(),
            allowed: HashSet::new(),
            denied: HashSet::new(),
            asking: HashMap::new(),
            released: None,
            told: HashSet::new(),
            idle: Vec::new(),
        }
    }
}

impl KeyboardShortcutsInhibitHandler for Glove {
    fn keyboard_shortcuts_inhibit_state(&mut self) -> &mut KeyboardShortcutsInhibitState {
        &mut self.inhibit.state
    }

    fn new_inhibitor(&mut self, inhibitor: KeyboardShortcutsInhibitor) {
        let surface = inhibitor.wl_surface().clone();
        self.inhibit.keys.push(KeyRequest { surface, wl: Some(inhibitor), x: None, active: false });
        self.update_key_inhibit();
    }

    fn inhibitor_destroyed(&mut self, inhibitor: KeyboardShortcutsInhibitor) {
        self.inhibit.keys.retain(|k| k.wl.as_ref() != Some(&inhibitor));
        self.update_key_inhibit();
    }
}

impl XWaylandKeyboardGrabHandler for Glove {
    /// O Xwayland pede o teclado para uma janela X11: vale como um pedido de todas as
    /// teclas, com as mesmas regras (sem prender o foco nela).
    fn grab(&mut self, surface: WlSurface, _seat: Seat<Self>, grab: XWaylandKeyboardGrab<Self>) {
        self.inhibit.keys.push(KeyRequest { surface, wl: None, x: Some(grab.grab().clone()), active: false });
        self.update_key_inhibit();
    }

    fn keyboard_focus_for_xsurface(&self, surface: &WlSurface) -> Option<KbFocus> {
        self.space.elements().find_map(|w| w.x11_surface().filter(|x| x.wl_surface().as_ref() == Some(surface)).map(|x| KbFocus::X11(x.clone())))
    }
}

impl IdleInhibitHandler for Glove {
    fn inhibit(&mut self, surface: WlSurface) {
        if !self.inhibit.idle.contains(&surface) {
            tracing::info!("tela acesa: pedida por {}", self.window_of_surface(&surface).map(|w| crate::shell::window_info(&w).1).unwrap_or_default());
            self.inhibit.idle.push(surface);
        }
    }

    fn uninhibit(&mut self, surface: WlSurface) {
        self.inhibit.idle.retain(|s| *s != surface);
        if self.inhibit.idle.is_empty() {
            tracing::info!("tela acesa: ninguém pede mais");
            // O tempo parado conta a partir de agora.
            self.idle.last_input = Some(std::time::Instant::now());
        }
    }
}

smithay::delegate_keyboard_shortcuts_inhibit!(Glove);
smithay::delegate_xwayland_keyboard_grab!(Glove);
smithay::delegate_idle_inhibit!(Glove);

/// A superfície de cima de uma subsuperfície (a da janela).
fn root_surface(s: &WlSurface) -> WlSurface {
    let mut s = s.clone();
    while let Some(p) = smithay::wayland::compositor::get_parent(&s) {
        s = p;
    }
    s
}

impl Glove {
    /// A janela de uma superfície (a dela ou a de uma subsuperfície dela).
    fn window_of_surface(&self, s: &WlSurface) -> Option<Window> {
        let root = root_surface(s);
        self.space.elements().find(|w| w.wl_surface().as_deref() == Some(&root)).cloned()
    }

    /// Algum app visível pede a tela acesa? (Uma janela na mesa de agora, não minimizada.)
    pub fn idle_inhibited(&mut self) -> bool {
        let before = self.inhibit.idle.len();
        self.inhibit.idle.retain(|s| s.is_alive());
        // O app que pedia fechou sem desfazer o pedido: o tempo parado conta a partir de agora.
        if before > 0 && self.inhibit.idle.is_empty() {
            tracing::info!("tela acesa: o app que pedia fechou");
            self.idle.last_input = Some(std::time::Instant::now());
        }
        let surfaces = self.inhibit.idle.clone();
        surfaces.iter().any(|s| self.window_of_surface(s).is_some())
    }

    /// O jogo em foco recebe todas as teclas agora?
    pub fn keys_inhibited(&self) -> bool {
        if !self.inhibit.keys.iter().any(|k| k.active) {
            return false;
        }
        let Some(w) = self.focused_window() else { return false };
        self.inhibit.keys.iter().any(|k| k.active && self.window_of_surface(&k.surface).as_ref() == Some(&w))
    }

    /// Liga e desliga os pedidos de teclas: valem na janela em foco, em tela cheia ou
    /// permitida, sem nada do Glove por cima e sem o Super+Esc pendente. Numa janela que
    /// ainda não foi permitida, abre o alerta.
    pub fn update_key_inhibit(&mut self) {
        self.inhibit.keys.retain(KeyRequest::alive);
        if self.inhibit.keys.is_empty() {
            return;
        }
        let focused = self.focused_window();
        let over = self.over_the_apps();
        let mut ask = Vec::new();
        let mut started = Vec::new();
        for i in 0..self.inhibit.keys.len() {
            let surface = self.inhibit.keys[i].surface.clone();
            let win = self.window_of_surface(&surface);
            let app = win.as_ref().map(|w| crate::shell::window_info(w).1).unwrap_or_default();
            let is_focused = win.is_some() && win == focused;
            let full = win.as_ref().is_some_and(crate::shell::is_fullscreen);
            let allowed = full || self.inhibit.allowed.contains(&app);
            let want = is_focused && allowed && !over && self.inhibit.released.as_ref() != Some(&surface);
            let k = &mut self.inhibit.keys[i];
            if want != k.active {
                k.active = want;
                if let Some(wl) = &k.wl {
                    if want {
                        wl.activate();
                    } else {
                        wl.inactivate();
                    }
                }
                tracing::info!("teclas: {} {}", app, if want { "recebe todas" } else { "volta aos atalhos do Glove" });
                if want {
                    started.push(app.clone());
                }
            }
            if is_focused
                && !allowed
                && !over
                && !self.inhibit.denied.contains(&app)
                && !self.inhibit.asking.values().any(|a| *a == app)
                && let Some(w) = &win
            {
                // O nome do app; um sem nome próprio (só "Glove") vai pelo título.
                let name = crate::shell::app_display_name(w);
                let title = crate::shell::window_info(w).0;
                ask.push((app.clone(), if (name.is_empty() || name == "Glove") && !title.is_empty() { title } else { name }));
            }
        }
        for app in started {
            if self.inhibit.told.insert(app) {
                self.show_text_notice(glove_config::tr!("Este app recebe todas as teclas. Super+Esc devolve os atalhos.").to_string());
            }
        }
        for (app, name) in ask {
            self.ask_all_keys(app, name);
        }
    }

    /// O alerta "permitir que o app receba todas as teclas?" (o glove-logout, numa janela
    /// própria); a resposta vem pelo código de saída dele (`key_alert_done`).
    fn ask_all_keys(&mut self, app: String, name: String) {
        let quoted = format!("'{}'", name.replace('\'', "'\\''"));
        let Some(pid) = self.spawn_child(&format!("glove-logout keys {quoted}")) else { return };
        tracing::info!("teclas: {app} pede todas; perguntando");
        self.inhibit.asking.insert(pid, app);
    }

    /// Um filho terminou (o laço principal recolhe todos): se era um alerta das teclas, a
    /// resposta é o código de saída (0 = Permitir).
    pub fn key_alert_done(&mut self, pid: u32, status: i32) {
        let Some(app) = self.inhibit.asking.remove(&pid) else { return };
        let yes = libc::WIFEXITED(status) && libc::WEXITSTATUS(status) == 0;
        tracing::info!("teclas: {app} {}", if yes { "permitido" } else { "não permitido" });
        if yes {
            self.inhibit.allowed.insert(app);
        } else {
            self.inhibit.denied.insert(app);
        }
        self.update_key_inhibit();
    }

    /// Super+Esc: o jogo em foco devolve os atalhos. Verdadeiro quando ele os tinha.
    pub fn release_key_inhibit(&mut self) -> bool {
        let Some(w) = self.focused_window() else { return false };
        let Some(s) = self.inhibit.keys.iter().find(|k| k.active && self.window_of_surface(&k.surface).as_ref() == Some(&w)).map(|k| k.surface.clone()) else {
            return false;
        };
        self.inhibit.released = Some(s);
        self.update_key_inhibit();
        tracing::info!("teclas: devolvidas com Super+Esc");
        true
    }

    /// Um clique na janela que devolveu as teclas com o Super+Esc: elas voltam a ela.
    pub fn key_inhibit_click(&mut self) {
        let Some(s) = self.inhibit.released.clone() else { return };
        let under = self.surface_under(self.pointer_pos).map(|(u, _)| root_surface(&u));
        if under == Some(root_surface(&s)) {
            self.inhibit.released = None;
            self.update_key_inhibit();
        }
    }
}
