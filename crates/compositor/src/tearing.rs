//! `wp_tearing_control_v1` (o smithay 0.7 não tem): o app diz se aceita rasgos na imagem
//! (`async`) em troca de menos atraso, ou se quer cada quadro inteiro (`vsync`, o padrão).
//!
//! A dica é guardada por superfície, valendo no commit (como pede o protocolo). Ela conta
//! como "é um jogo" para a taxa variável. O page flip fora do vblank ainda não existe no
//! smithay 0.7: a dica é aceita sem erro e o quadro segue com vsync (o log diz uma vez).

use std::cell::Cell;

use smithay::{
    desktop::Window,
    reexports::{
        wayland_protocols::wp::tearing_control::v1::server::{
            wp_tearing_control_manager_v1::{self, WpTearingControlManagerV1},
            wp_tearing_control_v1::{self, WpTearingControlV1},
        },
        wayland_server::{
            backend::ClientId, protocol::wl_surface::WlSurface, Client, DataInit, Dispatch, DisplayHandle, GlobalDispatch, New, Resource,
            WEnum, Weak,
        },
    },
    wayland::{
        compositor::{with_states, Cacheable},
        seat::WaylandFocus,
    },
};

use crate::Glove;

/// A dica de uma superfície (duplamente guardada: vale no commit).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TearingHint {
    pub tearing: bool,
}

impl Cacheable for TearingHint {
    fn commit(&mut self, _dh: &DisplayHandle) -> Self {
        *self
    }
    fn merge_into(self, into: &mut Self, _dh: &DisplayHandle) {
        *into = self;
    }
}

/// A superfície já tem um `wp_tearing_control_v1` (o protocolo só deixa um).
struct HasControl(Cell<bool>);

pub fn create_global(dh: &DisplayHandle) {
    let _ = dh.create_global::<Glove, WpTearingControlManagerV1, ()>(1, ());
}

/// A janela aceita rasgos (pediu `async` na superfície dela).
pub fn wants_tearing(w: &Window) -> bool {
    let Some(s) = w.wl_surface() else { return false };
    with_states(&s, |st| st.cached_state.get::<TearingHint>().current().tearing)
}

fn set_pending(surface: &WlSurface, tearing: bool) {
    with_states(surface, |st| st.cached_state.get::<TearingHint>().pending().tearing = tearing);
}

fn forget(surface: &Weak<WlSurface>) {
    if let Ok(s) = surface.upgrade() {
        set_pending(&s, false);
        with_states(&s, |st| {
            if let Some(h) = st.data_map.get::<HasControl>() {
                h.0.set(false);
            }
        });
    }
}

impl GlobalDispatch<WpTearingControlManagerV1, ()> for Glove {
    fn bind(_: &mut Self, _: &DisplayHandle, _: &Client, resource: New<WpTearingControlManagerV1>, _: &(), data_init: &mut DataInit<'_, Self>) {
        data_init.init(resource, ());
    }
}

impl Dispatch<WpTearingControlManagerV1, ()> for Glove {
    fn request(
        _: &mut Self,
        _: &Client,
        resource: &WpTearingControlManagerV1,
        request: wp_tearing_control_manager_v1::Request,
        _: &(),
        _: &DisplayHandle,
        data_init: &mut DataInit<'_, Self>,
    ) {
        match request {
            wp_tearing_control_manager_v1::Request::GetTearingControl { id, surface } => {
                let exists = with_states(&surface, |st| {
                    st.data_map.insert_if_missing(|| HasControl(Cell::new(false)));
                    st.data_map.get::<HasControl>().is_some_and(|h| h.0.replace(true))
                });
                if exists {
                    resource.post_error(wp_tearing_control_manager_v1::Error::TearingControlExists, "a superfície já tem um wp_tearing_control_v1");
                    return;
                }
                data_init.init(id, surface.downgrade());
            }
            wp_tearing_control_manager_v1::Request::Destroy => {}
            _ => {}
        }
    }
}

impl Dispatch<WpTearingControlV1, Weak<WlSurface>> for Glove {
    fn request(
        _: &mut Self,
        _: &Client,
        _: &WpTearingControlV1,
        request: wp_tearing_control_v1::Request,
        surface: &Weak<WlSurface>,
        _: &DisplayHandle,
        _: &mut DataInit<'_, Self>,
    ) {
        match request {
            wp_tearing_control_v1::Request::SetPresentationHint { hint } => {
                if let Ok(s) = surface.upgrade() {
                    set_pending(&s, matches!(hint, WEnum::Value(wp_tearing_control_v1::PresentationHint::Async)));
                }
            }
            wp_tearing_control_v1::Request::Destroy => forget(surface),
            _ => {}
        }
    }

    fn destroyed(_: &mut Self, _: ClientId, _: &WpTearingControlV1, surface: &Weak<WlSurface>) {
        forget(surface);
    }
}
