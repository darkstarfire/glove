//! Sincronia explícita (`linux-drm-syncobj-v1`): o app diz quando o buffer fica pronto (o
//! ponto de aquisição) e o Glove avisa quando terminou de usá-lo (o ponto de liberação).
//! É o que o driver NVIDIA 555 em diante e o Mesa usam para jogos sem esperas implícitas.
//!
//! O global só existe quando a placa tem `syncobj_eventfd`; sem ele (NVIDIA 550), o log diz
//! por quê, uma vez. A liberação é feita pelo smithay quando o buffer deixa de ser usado.

use smithay::{
    backend::drm::DrmDeviceFd,
    delegate_drm_syncobj,
    reexports::{calloop::LoopHandle, wayland_server::{protocol::wl_surface::WlSurface, DisplayHandle, Resource}},
    wayland::{
        compositor::{add_blocker, with_states, BufferAssignment, CompositorHandler, SurfaceAttributes},
        drm_syncobj::{supports_syncobj_eventfd, DrmSyncobjCachedState, DrmSyncobjHandler, DrmSyncobjState},
    },
};

use crate::{CalloopData, Glove};
use glove_config::tr;

impl DrmSyncobjHandler for Glove {
    fn drm_syncobj_state(&mut self) -> Option<&mut DrmSyncobjState> {
        self.syncobj.as_mut()
    }
}
delegate_drm_syncobj!(Glove);

/// O que a placa tem de sincronia explícita: `Ok(())` se dá para ligar, ou o motivo.
pub fn support(fd: &DrmDeviceFd) -> Result<(), String> {
    use smithay::reexports::drm::{Device as _, DriverCapability};
    if fd.get_driver_capability(DriverCapability::SyncObj).unwrap_or(0) == 0 {
        return Err(tr!("driver sem syncobj").to_string());
    }
    if fd.get_driver_capability(DriverCapability::TimelineSyncObj).unwrap_or(0) == 0 {
        return Err(tr!("driver sem syncobj de linha do tempo").to_string());
    }
    if !supports_syncobj_eventfd(fd) {
        return Err(tr!("driver sem syncobj_eventfd").to_string());
    }
    Ok(())
}

/// Liga o global com a placa da sessão, ou diz no log por que não.
pub fn init(state: &mut Glove, dh: &DisplayHandle, fd: &DrmDeviceFd) {
    if std::env::var_os("GLOVE_NO_SYNCOBJ").is_some() {
        tracing::info!("sincronia explícita: desligada (GLOVE_NO_SYNCOBJ)");
        return;
    }
    match support(fd) {
        Ok(()) => {
            state.syncobj = Some(DrmSyncobjState::new::<Glove>(dh, fd.clone()));
            tracing::info!("sincronia explícita: ligada");
        }
        Err(why) => tracing::info!(
            "sincronia explícita: {why}; os apps usam a sincronia implícita (o aviso “failed to create signaled syncobj” do smithay vem disso e não é um erro)"
        ),
    }
}

/// O ponto de aquisição de um commit: o novo estado só vale quando ele é sinalizado.
/// Devolve `true` se o commit ficou esperando por ele (e então o dmabuf não precisa).
pub fn block_on_acquire(handle: &LoopHandle<'static, CalloopData>, surface: &WlSurface) -> bool {
    let (point, new_buffer) = with_states(surface, |s| {
        let point = s.cached_state.get::<DrmSyncobjCachedState>().pending().acquire_point.clone();
        let new_buffer = matches!(s.cached_state.get::<SurfaceAttributes>().pending().buffer, Some(BufferAssignment::NewBuffer(_)));
        (point, new_buffer)
    });
    // O scanout direto na NVIDIA só vale para quem usa a sincronia explícita.
    crate::scanout::note_syncobj(surface, new_buffer, point.is_some());
    let Some(point) = point else { return false };
    let Ok((blocker, source)) = point.generate_blocker() else { return false };
    let Some(client) = surface.client() else { return false };
    let added = handle.insert_source(source, move |_, _, data| {
        let dh = data.display_handle.clone();
        data.state.client_compositor_state(&client).blocker_cleared(&mut data.state, &dh);
        Ok(())
    });
    if added.is_err() {
        return false;
    }
    add_blocker(surface, blocker);
    true
}

/// Uma superfície que ficou sem buffer (`attach(None)`): o ponto de liberação do buffer que ela
/// mostrava é sinalizado agora. O smithay só o sinaliza quando outro buffer com pontos entra
/// no lugar, e com o vazio ele ficava para sempre por sinalizar: o driver da NVIDIA, ao
/// reaproveitar a superfície (as faixas da lista do Glove UI guardadas para depois), esperava
/// esse buffer no eglSwapBuffers, e o app congelava (o Arquivos ao entrar numa pasta).
/// Chamado no commit já aplicado, antes do buffer sair do estado.
pub fn release_on_detach(surface: &WlSurface) {
    with_states(surface, |s| {
        let detached = matches!(s.cached_state.get::<SurfaceAttributes>().current().buffer, Some(BufferAssignment::Removed));
        if !detached {
            return;
        }
        let mut cached = s.cached_state.get::<DrmSyncobjCachedState>();
        let current = cached.current();
        if let Some(release) = current.release_point.take() {
            if let Err(e) = release.signal() {
                tracing::warn!("sincronia explícita: o ponto de liberação de uma superfície sem buffer: {e}");
            }
        }
        current.acquire_point = None;
    });
}
