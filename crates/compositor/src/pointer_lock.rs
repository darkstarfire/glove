//! O mouse dos jogos: `zwp_pointer_constraints_v1` (prender o ponteiro num lugar ou numa
//! área da janela) e `zwp_relative_pointer_manager_v1` (o movimento relativo, com e sem a
//! aceleração). Um jogo em primeira pessoa prende o ponteiro e gira a câmera pelo
//! movimento relativo; o Xwayland usa os dois para os jogos X11.
//!
//! A trava só vale na janela em foco, com o ponteiro sobre ela (e dentro da região pedida).
//! Ela se solta ao trocar de janela, minimizar, abrir o Exposé ou a Grade (o ponteiro sai
//! da superfície: o smithay solta) e com Super+Esc, que nenhum app pode pegar; depois do
//! Super+Esc, a janela só prende de novo depois de um clique nela. Na primeira trava de cada
//! app, um aviso diz como soltar.

use smithay::input::pointer::{PointerHandle, RelativeMotionEvent};
use smithay::reexports::wayland_server::protocol::wl_surface::WlSurface;
use smithay::reexports::wayland_server::Resource;
use smithay::utils::{Logical, Point};
use smithay::wayland::pointer_constraints::{with_pointer_constraint, PointerConstraint, PointerConstraintsHandler};
use smithay::wayland::seat::WaylandFocus;

use crate::state::Glove;

/// O estado das travas do mouse.
#[derive(Default)]
pub struct PointerLock {
    /// Soltou com Super+Esc: esta superfície só prende de novo depois de um clique nela.
    released: Option<WlSurface>,
    /// Onde o app quer o ponteiro ao soltar (no lugar da trava), relativo à superfície.
    hint: Option<(WlSurface, Point<f64, Logical>)>,
    /// Os apps que já viram o aviso de como soltar.
    told: std::collections::HashSet<String>,
}

/// O que a trava ativa faz com o movimento.
enum Kind {
    /// O ponteiro fica parado; só vai o movimento relativo.
    Locked,
    /// O ponteiro anda, mas não sai da região (pontos, relativos à superfície).
    Confined(Option<smithay::wayland::compositor::RegionAttributes>),
}

impl PointerConstraintsHandler for Glove {
    fn new_constraint(&mut self, _surface: &WlSurface, _pointer: &PointerHandle<Self>) {
        self.update_pointer_constraint();
    }

    fn cursor_position_hint(&mut self, surface: &WlSurface, _pointer: &PointerHandle<Self>, location: Point<f64, Logical>) {
        self.pointer_lock.hint = Some((surface.clone(), location));
    }
}

smithay::delegate_pointer_constraints!(Glove);
smithay::delegate_relative_pointer!(Glove);

/// O tamanho da superfície em pontos (o do último buffer).
fn surface_size(s: &WlSurface) -> Option<smithay::utils::Size<i32, Logical>> {
    smithay::backend::renderer::utils::with_renderer_surface_state(s, |st| st.surface_size()).flatten()
}

/// `p` (relativo à superfície de `size`) está na região, ou na superfície toda sem região.
/// O tamanho vem de fora: dentro de `with_pointer_constraint` o estado da superfície já está
/// preso, e lê-lo de novo trava o compositor.
fn inside(size: Option<smithay::utils::Size<i32, Logical>>, region: Option<&smithay::wayland::compositor::RegionAttributes>, p: Point<f64, Logical>) -> bool {
    let Some(size) = size else { return false };
    let on_surface = p.x >= 0.0 && p.y >= 0.0 && p.x < size.w as f64 && p.y < size.h as f64;
    on_surface && region.is_none_or(|r| r.contains(p.to_i32_floor()))
}

impl Glove {
    /// A superfície sob o ponteiro (a que tem o foco dele) e onde ela começa na tela.
    fn pointer_surface(&self) -> Option<(WlSurface, Point<f64, Logical>)> {
        let pointer = self.seat.get_pointer()?;
        let focus = pointer.current_focus()?;
        self.surface_under(self.pointer_pos).filter(|(s, _)| *s == focus)
    }

    /// A trava ativa na superfície sob o ponteiro, se houver.
    fn active_constraint(&self) -> Option<(WlSurface, Point<f64, Logical>, Kind)> {
        let pointer = self.seat.get_pointer()?;
        let (s, origin) = self.pointer_surface()?;
        let kind = with_pointer_constraint(&s, &pointer, |c| {
            c.filter(|c| c.is_active()).map(|c| match &*c {
                PointerConstraint::Locked(_) => Kind::Locked,
                PointerConstraint::Confined(c) => Kind::Confined(c.region().cloned()),
            })
        })?;
        Some((s, origin, kind))
    }

    /// Há uma trava do mouse ativa (algum jogo prendeu o ponteiro)?
    pub fn pointer_constrained(&self) -> bool {
        self.active_constraint().is_some()
    }

    /// Um movimento do mouse de verdade (`delta`, e `unaccel` sem a aceleração), indo para
    /// `to`: manda o movimento relativo ao app sob o ponteiro e devolve para onde o ponteiro
    /// vai — o mesmo lugar com a trava, dentro da região quando confinado, `to` sem trava.
    pub fn constrain_motion(&mut self, to: Point<f64, Logical>, delta: Point<f64, Logical>, unaccel: Point<f64, Logical>, utime: u64) -> Point<f64, Logical> {
        let Some(pointer) = self.seat.get_pointer() else { return to };
        let focus = self.pointer_surface();
        pointer.relative_motion(self, focus, &RelativeMotionEvent { delta, delta_unaccel: unaccel, utime });
        match self.active_constraint() {
            None => to,
            Some((_, _, Kind::Locked)) => self.pointer_pos,
            Some((s, origin, Kind::Confined(region))) => {
                let from = self.pointer_pos;
                let size = surface_size(&s);
                let ok = |p: Point<f64, Logical>| inside(size, region.as_ref(), p - origin);
                // Passando da borda, ele encosta nela; numa região recortada, desliza pela borda
                // (anda só no eixo que cabe).
                let edge = size.map(|sz| Point::<f64, Logical>::from((to.x.clamp(origin.x, origin.x + sz.w as f64 - 1.0), to.y.clamp(origin.y, origin.y + sz.h as f64 - 1.0))));
                [Some(to), edge, Some((to.x, from.y).into()), Some((from.x, to.y).into())].into_iter().flatten().find(|p| ok(*p)).unwrap_or(from)
            }
        }
    }

    /// Liga a trava da superfície sob o ponteiro quando ela pode valer (janela em foco, o
    /// ponteiro dentro da região, sem o Super+Esc pendente) e solta a que não pode mais.
    pub fn update_pointer_constraint(&mut self) {
        let Some(pointer) = self.seat.get_pointer() else { return };
        // A superfície com o foco do mouse; se outra janela ficou por cima dela (trocou de
        // janela), a trava não pode valer.
        let Some(s) = pointer.current_focus() else { return };
        let origin = self.pointer_surface().map(|(_, o)| o);
        let focused = origin.is_some() && self.focused_window().and_then(|w| w.wl_surface().map(|w| w.client() == s.client())).unwrap_or(false);
        let held = self.pointer_lock.released.as_ref() == Some(&s) || self.over_the_apps();
        let local = self.pointer_pos - origin.unwrap_or_default();
        let size = surface_size(&s);
        let mut started = false;
        with_pointer_constraint(&s, &pointer, |c| {
            let Some(c) = c else { return };
            let can = focused && !held && inside(size, c.region(), local);
            if can && !c.is_active() {
                c.activate();
                started = true;
            } else if (!focused || held) && c.is_active() {
                c.deactivate();
            }
        });
        if started {
            let kind = if self.pointer_constrained_locked() { "presa" } else { "confinada" };
            tracing::info!("mouse: {kind} em {}", self.app_id_of_surface(&s));
            let app = self.app_id_of_surface(&s);
            if self.pointer_lock.told.insert(app) {
                self.show_text_notice(glove_config::tr!("Super+Esc solta o mouse").to_string());
            }
        }
    }

    /// Algo do Glove por cima dos apps (Exposé, Grade, Painel, troca de apps, um menu, a
    /// captura de área, a tela bloqueada): o mouse é dele, nenhuma trava vale.
    fn over_the_apps(&self) -> bool {
        self.expose_active() || self.grade_active() || self.dashboard_active() || self.locked() || self.switcher.is_some() || self.chrome.menu.is_some() || self.region.is_some() || self.greeter
    }

        fn pointer_constrained_locked(&self) -> bool {
        matches!(self.active_constraint(), Some((_, _, Kind::Locked)))
    }

    /// O app de uma superfície (para o aviso de uma vez por app e o registro).
    fn app_id_of_surface(&self, s: &WlSurface) -> String {
        self.space
            .elements()
            .find(|w| w.wl_surface().is_some_and(|ws| ws.client() == s.client()))
            .map(|w| crate::shell::window_info(w).0)
            .unwrap_or_default()
    }

    /// Super+Esc: solta a trava ativa (e o ponteiro vai para onde o app pediu). Verdadeiro
    /// quando havia uma.
    pub fn release_pointer_constraint(&mut self) -> bool {
        let Some(pointer) = self.seat.get_pointer() else { return false };
        let Some((s, origin, _)) = self.active_constraint() else { return false };
        with_pointer_constraint(&s, &pointer, |c| {
            if let Some(c) = c {
                c.deactivate();
            }
        });
        self.pointer_lock.released = Some(s.clone());
        if let Some((hs, at)) = self.pointer_lock.hint.take() {
            if hs == s {
                let pos = self.clamp_to_outputs(origin + at);
                self.pointer_pos = pos;
                self.dirty = true;
            }
        }
        tracing::info!("mouse: solto com Super+Esc");
        self.show_text_notice(glove_config::tr!("O mouse está livre").to_string());
        true
    }

    /// Um clique: na superfície solta pelo Super+Esc, ela pode prender de novo.
    pub fn pointer_constraint_click(&mut self) {
        if self.pointer_lock.released.is_some() && self.pointer_surface().map(|(s, _)| s) == self.pointer_lock.released {
            self.pointer_lock.released = None;
            self.update_pointer_constraint();
        }
    }
}
