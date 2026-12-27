use crate::{grabs::resize_grab, state::{ClientState, Glove}};
use smithay::{
    backend::renderer::utils::on_commit_buffer_handler,
    delegate_compositor, delegate_shm,
    reexports::{
        calloop::Interest,
        wayland_server::{
            protocol::{wl_buffer, wl_surface::WlSurface},
            Client, Resource,
        },
    },
    wayland::{
        buffer::BufferHandler,
        compositor::{
            add_blocker, add_pre_commit_hook, get_parent, is_sync_subsurface, with_states, BufferAssignment, CompositorClientState, CompositorHandler, CompositorState,
            SurfaceAttributes,
        },
        dmabuf::get_dmabuf,
        shm::{ShmHandler, ShmState},
    },
};

use super::xdg_shell;

impl CompositorHandler for Glove {
    fn compositor_state(&mut self) -> &mut CompositorState {
        &mut self.compositor_state
    }

    fn client_compositor_state<'a>(&self, client: &'a Client) -> &'a CompositorClientState {
        // O Xwayland é um cliente com os dados do próprio Smithay.
        if let Some(x) = client.get_data::<smithay::xwayland::XWaylandClientData>() {
            return &x.compositor_state;
        }
        &client.get_data::<ClientState>().expect("cliente sem dados").compositor_state
    }

    /// Buffers da placa (dmabuf): o novo estado da superfície só vale quando o app termina
    /// de desenhar nele. Sem isso, compor a tela esperava a placa do app (um app pesado
    /// atrasava o quadro da mesa toda). Sem suporte a isso no kernel/driver (ou já
    /// pronto), segue como antes, sem esperar.
    fn new_surface(&mut self, surface: &WlSurface) {
        // Fifo e hora do commit (jogos, vídeos): sem quadros, a bomba solta as barreiras.
        add_pre_commit_hook::<Self, _>(surface, |state, _dh, surface| {
            if with_states(surface, crate::frametime::wants_timing) {
                let r = state.refresh_time();
                state.schedule_frame_pump(r);
            }
        });
        add_pre_commit_hook::<Self, _>(surface, |state, _dh, surface| {
            // Sincronia explícita: espera o ponto de aquisição em vez do dmabuf.
            if crate::syncobj::block_on_acquire(&state.loop_handle, surface) {
                return;
            }
            let dmabuf = with_states(surface, |data| {
                match data.cached_state.get::<SurfaceAttributes>().pending().buffer.as_ref() {
                    Some(BufferAssignment::NewBuffer(buffer)) => get_dmabuf(buffer).cloned().ok(),
                    _ => None,
                }
            });
            let Some(dmabuf) = dmabuf else { return };
            let Ok((blocker, source)) = dmabuf.generate_blocker(Interest::READ) else { return };
            let Some(client) = surface.client() else { return };
            let added = state.loop_handle.insert_source(source, move |_, _, data| {
                let dh = data.display_handle.clone();
                data.state.client_compositor_state(&client).blocker_cleared(&mut data.state, &dh);
                Ok(())
            });
            if added.is_ok() {
                add_blocker(surface, blocker);
            }
        });
    }

    fn commit(&mut self, surface: &WlSurface) {
        // A game's frame (its summary counts them): a new buffer, seen before it is taken.
        let new_buffer = self.partida.is_some()
            && smithay::wayland::compositor::with_states(surface, |s| {
                matches!(s.cached_state.get::<smithay::wayland::compositor::SurfaceAttributes>().current().buffer, Some(smithay::wayland::compositor::BufferAssignment::NewBuffer(_)))
            });
        // A window taking its picture away: its last one goes on, fading (before the
        // textures go).
        self.close_anim_on_unmap(surface);
        crate::syncobj::release_on_detach(surface);
        on_commit_buffer_handler::<Self>(surface);
        crate::fundo::commit(surface);
        if !is_sync_subsurface(surface) {
            let mut root = surface.clone();
            while let Some(parent) = get_parent(&root) {
                root = parent;
            }
            use smithay::wayland::seat::WaylandFocus;
            let window = self.space.elements().find(|w| w.wl_surface().is_some_and(|s| *s == root)).cloned();
            if let Some(window) = window {
                window.on_commit();
                self.partida_commit(&window, new_buffer);
                self.place_new_window(&window);
                self.keep_on_screen_after_resize(&window);
            } else if let Some(window) = { let found = self.stashed().find(|w| w.wl_surface().is_some_and(|s| *s == root)).cloned(); found } {
                // Minimizada (miniatura viva no Dock) ou oculta: o conteúdo mudou.
                window.on_commit();
                if self.minimized.iter().any(|(w, _)| *w == window) {
                    self.min_commit_pending = true;
                }
            }
        };
        self.dirty = true;

        xdg_shell::handle_commit(&mut self.popups, &self.space, surface);
        resize_grab::handle_commit(&mut self.space, surface);
        // Popup com grab que acabou de aparecer (ou mudou) embaixo do mouse parado:
        // o mouse passa a apontar para ele já, sem esperar mexer (senão o clique
        // seguinte iria para a janela de baixo).
        if self.popup_grab.is_some() && self.popups.find_popup(surface).is_some() {
            self.refresh_pointer_focus();
        }
    }
}

impl BufferHandler for Glove {
    fn buffer_destroyed(&mut self, _buffer: &wl_buffer::WlBuffer) {}
}

impl ShmHandler for Glove {
    fn shm_state(&self) -> &ShmState {
        &self.shm_state
    }
}

delegate_compositor!(Glove);
delegate_shm!(Glove);
