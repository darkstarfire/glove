//! Apps X11 pelo Xwayland: o Glove é o gerenciador de janelas delas. As
//! janelas normais ganham a moldura do Glove; menus e dicas (override-redirect)
//! ficam por cima, onde o app pedir.

use smithay::{
    desktop::Window,
    utils::{Logical, Rectangle, SERIAL_COUNTER},
    wayland::xwayland_shell::{XWaylandShellHandler, XWaylandShellState},
    xwayland::{
        xwm::{Reorder, ResizeEdge as X11ResizeEdge, XwmId},
        X11Surface, X11Wm, XWayland, XWaylandEvent, XwmHandler,
    },
};

use crate::{state::Glove, CalloopData};

impl XWaylandShellHandler for Glove {
    fn xwayland_shell_state(&mut self) -> &mut XWaylandShellState {
        &mut self.xwayland_shell_state
    }
}
smithay::delegate_xwayland_shell!(Glove);

impl XWaylandShellHandler for CalloopData {
    fn xwayland_shell_state(&mut self) -> &mut XWaylandShellState {
        &mut self.state.xwayland_shell_state
    }
}

/// A janela do Glove que mostra essa superfície X11.
fn find(state: &Glove, x: &X11Surface) -> Option<Window> {
    state.space.elements().chain(state.stashed()).find(|w| w.x11_surface() == Some(x)).cloned()
}

impl Glove {
    /// Liga o Xwayland (se existir). Os apps abertos depois recebem o DISPLAY.
    pub fn start_xwayland(&mut self) {
        if self.greeter || std::env::var_os("GLOVE_NO_X11").is_some() || !self.config.x11_apps {
            return;
        }
        let spawned = XWayland::spawn(
            &self.display_handle,
            None,
            std::iter::empty::<(String, String)>(),
            true,
            std::process::Stdio::null(),
            std::process::Stdio::null(),
            |_| (),
        );
        let (xwayland, client) = match spawned {
            Ok(v) => v,
            Err(e) => {
                tracing::info!("sem apps X11 (Xwayland não abriu: {e})");
                return;
            }
        };
        let res = self.loop_handle.insert_source(xwayland, move |event, _, data: &mut CalloopData| match event {
            XWaylandEvent::Ready { x11_socket, display_number } => {
                match X11Wm::start_wm(data.state.loop_handle.clone(), x11_socket, client.clone()) {
                    Ok(wm) => {
                        data.state.xwm = Some(wm);
                        data.state.xdisplay = Some(display_number);
                        data.state.xwayland_client = Some(client.clone());
                        data.state.update_xwayland_scale();
                        tracing::info!("apps X11 no display :{display_number}");
                        if !data.state.nested && !data.state.greeter {
                            crate::state::export_session_env(&data.state.socket_name, Some(display_number));
                        }
                    }
                    Err(e) => tracing::warn!("gerenciador de janelas X11 não iniciou: {e}"),
                }
            }
            XWaylandEvent::Error => tracing::warn!("o Xwayland saiu ao iniciar"),
        });
        if let Err(e) = res {
            tracing::warn!("Xwayland: {e}");
        }
    }

    /// The scale of the X11 apps: with `x11_native`, the screen's (Xwayland sees the monitor
    /// in its real pixels, and so do the games: 3840 × 2160 at 1.5×, not 2560 × 1440); without
    /// it, 1 (the X11 apps drawn small and enlarged by Glove). The outputs are sent again, in
    /// the new size.
    pub fn update_xwayland_scale(&mut self) {
        let Some(client) = &self.xwayland_client else { return };
        let Some(data) = client.get_data::<smithay::xwayland::XWaylandClientData>() else { return };
        let want = self.x11_scale();
        if (data.compositor_state.client_scale() - want).abs() < 1e-6 {
            return;
        }
        data.compositor_state.set_client_scale(want);
        tracing::info!("apps X11: escala {want}");
        let outputs: Vec<_> = self.space.outputs().cloned().collect();
        for o in outputs {
            o.change_current_state(None, None, None, None);
        }
        // The X11 windows: their places and sizes in the new units.
        let windows: Vec<_> = self.space.elements().filter(|w| w.x11_surface().is_some()).cloned().collect();
        for w in windows {
            self.sync_x11(&w);
        }
    }

    /// A size as big as one of the monitors (the whole of it, in points).
    pub fn covers_a_monitor(&self, size: smithay::utils::Size<i32, Logical>) -> bool {
        self.space.outputs().filter_map(|o| self.space.output_geometry(o)).any(|g| size.w >= g.size.w && size.h >= g.size.h)
    }

    /// A geometry as Smithay 0.7 gives it when an X11 window is born, in the screen's units:
    /// there it is turned into them with the scale of the X11 apps cut to a whole number (1.5
    /// becomes 1, `Rectangle::to_logical(scale as i32)`), and everywhere else with the scale
    /// itself.
    pub fn born_geometry(&self, g: Rectangle<i32, Logical>) -> Rectangle<i32, Logical> {
        let s = self.x11_scale();
        let cut = (s as i32).max(1) as f64;
        if (s - cut).abs() < 1e-6 {
            return g;
        }
        let k = cut / s;
        let f = |v: i32| (v as f64 * k).round() as i32;
        Rectangle::new((f(g.loc.x), f(g.loc.y)).into(), (f(g.size.w), f(g.size.h)).into())
    }

    /// Where a menu or tooltip of an X11 app is: its geometry, set right when it was born and
    /// not moved since (`born_geometry`).
    pub fn x11_geometry(&self, x: &X11Surface) -> Rectangle<i32, Logical> {
        let g = x.geometry();
        match self.x11_born.get(&x.window_id()) {
            Some(born) if *born == g => self.born_geometry(g),
            _ => g,
        }
    }

    /// Avisa o app X11 da posição e do tamanho que ele tem na tela.
    pub fn sync_x11(&self, w: &Window) {
        let Some(x) = w.x11_surface() else { return };
        if let Some(loc) = self.space.element_location(w) {
            let _ = x.configure(Rectangle::<i32, Logical>::new(loc, x.geometry().size));
        }
    }

    fn x11_overlay_index(&self, x: &X11Surface) -> Option<usize> {
        self.x11_overlays.iter().position(|w| w.x11_surface() == Some(x))
    }
}

impl XwmHandler for Glove {
    fn xwm_state(&mut self, _xwm: XwmId) -> &mut X11Wm {
        self.xwm.as_mut().expect("X11Wm")
    }

    /// A new X11 window: its geometry in the units of the screen (`born_geometry`).
    fn new_window(&mut self, _xwm: XwmId, window: X11Surface) {
        let g = window.geometry();
        let fixed = self.born_geometry(g);
        if fixed != g {
            // The same pixels for the app; only the size Glove keeps changes.
            let _ = window.configure(fixed);
        }
    }

    /// The clipboard between the X11 and the Wayland apps (Glove keeps both sides).
    fn allow_selection_access(&mut self, _xwm: XwmId, _selection: smithay::wayland::selection::SelectionTarget) -> bool {
        true
    }
    fn new_selection(&mut self, _xwm: XwmId, selection: smithay::wayland::selection::SelectionTarget, mime_types: Vec<String>) {
        if selection == smithay::wayland::selection::SelectionTarget::Clipboard {
            self.clip_from_x11(mime_types);
        }
    }
    fn send_selection(&mut self, _xwm: XwmId, selection: smithay::wayland::selection::SelectionTarget, mime_type: String, fd: std::os::fd::OwnedFd) {
        if selection == smithay::wayland::selection::SelectionTarget::Clipboard {
            self.clip_send_to_x11(mime_type, fd);
        }
    }
    fn cleared_selection(&mut self, _xwm: XwmId, selection: smithay::wayland::selection::SelectionTarget) {
        if selection == smithay::wayland::selection::SelectionTarget::Clipboard {
            self.clip_x11_cleared();
        }
    }
    fn new_override_redirect_window(&mut self, _xwm: XwmId, window: X11Surface) {
        // A menu cannot be configured: Glove keeps where it was born, and draws it in the
        // right place until the app moves it (`x11_geometry`).
        self.x11_born.insert(window.window_id(), window.geometry());
    }

    fn map_window_request(&mut self, _xwm: XwmId, window: X11Surface) {
        if window.set_mapped(true).is_err() {
            return;
        }
        let st = self;
        let w = Window::new_x11_window(window.clone());
        let area = st.work_area();
        let keep = st.keeps_game_focus(&w);
        st.space.map_element(w.clone(), (area.loc.x + 80, area.loc.y + 40), !keep);
        if window.is_maximized() && !crate::shell::fixed_size(&w) {
            st.mark_born_zoomed(&w);
        }
        // Diálogos e janelas pequenas também passam pelo posicionamento do Glove.
        st.place_new_window(&w);
        st.sync_x11(&w);
        if keep {
            // Behind the game, which keeps the keyboard and the mouse.
            if let Some(g) = st.game_window().cloned() {
                st.space.raise_element(&g, true);
            }
            st.dirty = true;
            return;
        }
        st.focus_window(Some(w.clone()));
        // Born minimized (WM_HINTS initial state iconic, ICCCM): a Wine game that started
        // while Steam was in front asks for it, and turned down the keyboard while Glove
        // showed it as normal. It goes to the Dock, as asked; a game comes back from there at
        // once, as a click on it would bring it (Wine restores it, in front, with the keys).
        let iconic = matches!(window.hints().and_then(|h| h.initial_state), Some(smithay::reexports::x11rb::properties::WmHintsState::Iconic));
        if iconic {
            tracing::info!("X11: {} nasce minimizada", window.title());
            st.minimize_window(&w);
            let app = crate::shell::window_info(&w).1.to_lowercase();
            if app.starts_with("steam_app_") || app.ends_with(".exe") {
                use smithay::reexports::calloop::timer::{TimeoutAction, Timer};
                let _ = st.loop_handle.insert_source(Timer::from_duration(std::time::Duration::from_millis(400)), move |_, _, data| {
                    let st = &mut data.state;
                    if let Some(i) = st.minimized.iter().position(|(m, _)| *m == w) {
                        tracing::info!("X11: o jogo volta do Dock");
                        st.restore_minimized(i);
                    }
                    TimeoutAction::Drop
                });
            }
        }
    }

    fn mapped_override_redirect_window(&mut self, _xwm: XwmId, window: X11Surface) {
        let st = self;
        if st.x11_overlay_index(&window).is_none() {
            st.x11_overlays.push(Window::new_x11_window(window));
        }
        st.dirty = true;
    }

    fn unmapped_window(&mut self, _xwm: XwmId, window: X11Surface) {
        let st = self;
        if let Some(i) = st.x11_overlay_index(&window) {
            st.x11_overlays.remove(i);
        }
        if let Some(w) = find(st, &window) {
            let was_focused = st.focused_window().as_ref() == Some(&w);
            st.space.unmap_elem(&w);
            st.minimized.retain(|(m, _)| *m != w);
            st.hidden.retain(|(h, _)| *h != w);
            st.mesas.away.retain(|(h, _, _)| *h != w);
            if was_focused {
                st.focus_topmost(None);
            }
        }
        if !window.is_override_redirect() {
            let _ = window.set_mapped(false);
        }
        st.dirty = true;
    }

    fn destroyed_window(&mut self, _xwm: XwmId, window: X11Surface) {
        self.x11_born.remove(&window.window_id());
        if let Some(i) = self.x11_overlay_index(&window) {
            self.x11_overlays.remove(i);
        }
        self.dirty = true;
    }

    fn configure_request(&mut self, _xwm: XwmId, window: X11Surface, x: Option<i32>, y: Option<i32>, w: Option<u32>, h: Option<u32>, _reorder: Option<Reorder>) {
        // Tamanho: o que o app pedir. Posição: só antes de aparecer (depois quem move é o usuário).
        let mut geo = window.geometry();
        let mapped = find(self, &window);
        if mapped.is_none() {
            if let Some(x) = x {
                geo.loc.x = x;
            }
            if let Some(y) = y {
                geo.loc.y = y;
            }
        } else if let Some(loc) = mapped.as_ref().and_then(|m| self.space.element_location(m)) {
            geo.loc = loc;
        }
        if let Some(w) = w {
            geo.size.w = w as i32;
        }
        if let Some(h) = h {
            geo.size.h = h as i32;
        }
        let _ = window.configure(geo);
        // A game "in full screen" the old way (BioShock Infinite, Unreal 3 games under Wine):
        // a window born small grows to the whole monitor without asking for the full screen
        // state. Taken as one: it fills the monitor, not hanging below the menu bar.
        if let Some(m) = &mapped
            && !window.is_override_redirect()
            && window.is_transient_for().is_none()
            && !crate::shell::is_fullscreen(m)
            && self.covers_a_monitor(geo.size)
        {
            tracing::info!("X11: {} pede o monitor inteiro: tela cheia", window.title());
            self.set_fullscreen(m, true);
            self.dirty = true;
            return;
        }
        // Janela recém-aberta que mudou de tamanho: volta para o centro.
        if let Some(m) = mapped {
            self.recenter_if_fresh(&m);
        }
        self.dirty = true;
    }

    fn configure_notify(&mut self, _xwm: XwmId, window: X11Surface, _geometry: Rectangle<i32, Logical>, _above: Option<u32>) {
        // Smithay has the geometry right from here on.
        self.x11_born.remove(&window.window_id());
        // Menus e dicas se posicionam sozinhos: só redesenha.
        if window.is_override_redirect() {
            self.dirty = true;
        }
    }

    fn maximize_request(&mut self, _xwm: XwmId, window: X11Surface) {
        if let Some(w) = find(self, &window) {
            if !window.is_maximized() {
                self.toggle_zoom(&w);
            }
        }
    }

    fn unmaximize_request(&mut self, _xwm: XwmId, window: X11Surface) {
        if let Some(w) = find(self, &window) {
            if window.is_maximized() {
                self.toggle_zoom(&w);
            }
        }
    }

    fn fullscreen_request(&mut self, _xwm: XwmId, window: X11Surface) {
        if let Some(w) = find(self, &window) {
            self.set_fullscreen(&w, true);
        }
    }

    fn unfullscreen_request(&mut self, _xwm: XwmId, window: X11Surface) {
        if let Some(w) = find(self, &window) {
            self.set_fullscreen(&w, false);
        }
    }

    fn minimize_request(&mut self, _xwm: XwmId, window: X11Surface) {
        let w = self.space.elements().find(|w| w.x11_surface() == Some(&window)).cloned();
        if let Some(w) = w {
            self.minimize_window(&w);
        }
    }

    fn resize_request(&mut self, _xwm: XwmId, window: X11Surface, _button: u32, edge: X11ResizeEdge) {
        let Some(w) = self.space.elements().find(|w| w.x11_surface() == Some(&window)).cloned() else { return };
        use crate::grabs::resize_grab::ResizeEdge;
        let e = match edge {
            X11ResizeEdge::Top => ResizeEdge::TOP,
            X11ResizeEdge::Bottom => ResizeEdge::BOTTOM,
            X11ResizeEdge::Left => ResizeEdge::LEFT,
            X11ResizeEdge::Right => ResizeEdge::RIGHT,
            X11ResizeEdge::TopLeft => ResizeEdge::TOP_LEFT,
            X11ResizeEdge::TopRight => ResizeEdge::TOP_RIGHT,
            X11ResizeEdge::BottomLeft => ResizeEdge::BOTTOM_LEFT,
            X11ResizeEdge::BottomRight => ResizeEdge::BOTTOM_RIGHT,
        };
        self.start_resize(w, e, SERIAL_COUNTER.next_serial());
    }

    fn move_request(&mut self, _xwm: XwmId, window: X11Surface, _button: u32) {
        let Some(w) = self.space.elements().find(|w| w.x11_surface() == Some(&window)).cloned() else { return };
        self.start_move(w, SERIAL_COUNTER.next_serial());
    }
}

/// O gerenciador de janelas X11 recebe os eventos com os dados do laço;
/// tudo vai para o `Glove`.
impl XwmHandler for CalloopData {
    fn xwm_state(&mut self, xwm: XwmId) -> &mut X11Wm {
        self.state.xwm_state(xwm)
    }
    fn new_window(&mut self, xwm: XwmId, window: X11Surface) {
        self.state.new_window(xwm, window)
    }
    fn allow_selection_access(&mut self, xwm: XwmId, selection: smithay::wayland::selection::SelectionTarget) -> bool {
        self.state.allow_selection_access(xwm, selection)
    }
    fn new_selection(&mut self, xwm: XwmId, selection: smithay::wayland::selection::SelectionTarget, mime_types: Vec<String>) {
        XwmHandler::new_selection(&mut self.state, xwm, selection, mime_types)
    }
    fn send_selection(&mut self, xwm: XwmId, selection: smithay::wayland::selection::SelectionTarget, mime_type: String, fd: std::os::fd::OwnedFd) {
        XwmHandler::send_selection(&mut self.state, xwm, selection, mime_type, fd)
    }
    fn cleared_selection(&mut self, xwm: XwmId, selection: smithay::wayland::selection::SelectionTarget) {
        XwmHandler::cleared_selection(&mut self.state, xwm, selection)
    }
    fn new_override_redirect_window(&mut self, xwm: XwmId, window: X11Surface) {
        self.state.new_override_redirect_window(xwm, window)
    }
    fn map_window_request(&mut self, xwm: XwmId, window: X11Surface) {
        self.state.map_window_request(xwm, window)
    }
    fn mapped_override_redirect_window(&mut self, xwm: XwmId, window: X11Surface) {
        self.state.mapped_override_redirect_window(xwm, window)
    }
    fn unmapped_window(&mut self, xwm: XwmId, window: X11Surface) {
        self.state.unmapped_window(xwm, window)
    }
    fn destroyed_window(&mut self, xwm: XwmId, window: X11Surface) {
        self.state.destroyed_window(xwm, window)
    }
    fn configure_request(&mut self, xwm: XwmId, window: X11Surface, x: Option<i32>, y: Option<i32>, w: Option<u32>, h: Option<u32>, reorder: Option<Reorder>) {
        self.state.configure_request(xwm, window, x, y, w, h, reorder)
    }
    fn configure_notify(&mut self, xwm: XwmId, window: X11Surface, geometry: Rectangle<i32, Logical>, above: Option<u32>) {
        self.state.configure_notify(xwm, window, geometry, above)
    }
    fn maximize_request(&mut self, xwm: XwmId, window: X11Surface) {
        self.state.maximize_request(xwm, window)
    }
    fn unmaximize_request(&mut self, xwm: XwmId, window: X11Surface) {
        self.state.unmaximize_request(xwm, window)
    }
    fn minimize_request(&mut self, xwm: XwmId, window: X11Surface) {
        self.state.minimize_request(xwm, window)
    }
    fn fullscreen_request(&mut self, xwm: XwmId, window: X11Surface) {
        self.state.fullscreen_request(xwm, window)
    }
    fn unfullscreen_request(&mut self, xwm: XwmId, window: X11Surface) {
        self.state.unfullscreen_request(xwm, window)
    }
    fn resize_request(&mut self, xwm: XwmId, window: X11Surface, button: u32, edge: X11ResizeEdge) {
        self.state.resize_request(xwm, window, button, edge)
    }
    fn move_request(&mut self, xwm: XwmId, window: X11Surface, button: u32) {
        self.state.move_request(xwm, window, button)
    }
}
