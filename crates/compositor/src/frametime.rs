//! O tempo dos quadros, para os jogos e os vídeos:
//!
//! - `wp_presentation` (relógio CLOCK_MONOTONIC): cada quadro de um app recebe `presented`
//!   com a hora em que foi para a tela (no DRM, a do vblank, com a sequência e as marcas
//!   VSYNC, HW_CLOCK e HW_COMPLETION; ZERO_COPY quando mostrado direto do buffer dele), ou
//!   `discarded` quando foi trocado por outro antes de aparecer.
//! - `wp_fifo_manager_v1` e `wp_commit_timing_manager_v1`: o smithay segura o commit (um
//!   bloqueio) até a barreira do quadro anterior ou a hora pedida; aqui as barreiras são
//!   soltas a cada quadro da tela e, sem quadros (a janela escondida ou nada mudando), por
//!   uma "bomba" no ritmo da tela, para o app nunca travar.
//! - `wp_content_type_manager_v1`: o tipo do conteúdo (jogo, vídeo, foto) fica na janela.

use std::time::{Duration, Instant};

use smithay::backend::renderer::element::RenderElementStates;
use smithay::desktop::utils::{surface_presentation_feedback_flags_from_states, OutputPresentationFeedback};
use smithay::desktop::Window;
use smithay::output::Output;
use smithay::reexports::calloop::timer::{TimeoutAction, Timer};
use smithay::reexports::wayland_protocols::wp::content_type::v1::server::wp_content_type_v1;
use smithay::reexports::wayland_server::protocol::wl_surface::WlSurface;
use smithay::reexports::wayland_server::{Client, Resource};
use smithay::utils::{Clock, Monotonic, Time};
use smithay::wayland::commit_timing::{CommitTimerBarrierStateUserData, CommitTimerStateUserData, Timestamp};
use smithay::wayland::compositor::{with_states, CompositorHandler, SurfaceData};
use smithay::wayland::seat::WaylandFocus;
use smithay::wayland::content_type::ContentTypeSurfaceCachedState;
use smithay::wayland::fifo::{FifoBarrierCachedState, FifoCachedState};

use crate::state::Glove;

smithay::delegate_presentation!(Glove);
smithay::delegate_fifo!(Glove);
smithay::delegate_commit_timing!(Glove);
smithay::delegate_content_type!(Glove);

/// Os globais do tempo dos quadros.
pub fn create_globals(dh: &smithay::reexports::wayland_server::DisplayHandle) {
    let _ = smithay::wayland::presentation::PresentationState::new::<Glove>(dh, libc::CLOCK_MONOTONIC as u32);
    let _ = smithay::wayland::fifo::FifoManagerState::new::<Glove>(dh);
    let _ = smithay::wayland::commit_timing::CommitTimingManagerState::new::<Glove>(dh);
    let _ = smithay::wayland::content_type::ContentTypeState::new::<Glove>(dh);
}

/// A hora de agora no relógio do `wp_presentation`.
pub fn now() -> Time<Monotonic> {
    Clock::<Monotonic>::new().now()
}

/// O estado da bomba das barreiras.
#[derive(Default)]
pub struct Pump {
    /// Já há uma bomba agendada.
    scheduled: bool,
    /// A última vez que as barreiras foram soltas (por um quadro ou pela bomba).
    last: Option<Instant>,
}

/// Solta as barreiras de uma superfície: o fifo (o quadro anterior já foi para a tela) e os
/// temporizadores com hora até `target`. Devolve (soltou alguma, a próxima hora pendente).
fn release(states: &SurfaceData, target: Timestamp) -> (bool, Option<Timestamp>) {
    let mut cleared = false;
    if let Some(b) = states.cached_state.get::<FifoBarrierCachedState>().current().barrier.take() {
        b.signal();
        cleared = true;
    }
    let mut next = None;
    if let Some(t) = states.data_map.get::<CommitTimerBarrierStateUserData>() {
        let mut t = t.lock().unwrap();
        cleared |= t.signal_until(target);
        next = t.next_deadline();
    }
    (cleared, next)
}

/// A superfície pede o fifo ou uma hora neste commit (o pré-commit).
pub fn wants_timing(states: &SurfaceData) -> bool {
    let fifo = states.cached_state.get::<FifoCachedState>().pending().wait_barrier;
    let timer = states.data_map.get::<CommitTimerStateUserData>().is_some_and(|t| t.borrow().timestamp.is_some());
    fifo || timer
}

/// O tipo do conteúdo de uma janela (o que o app disse: jogo, vídeo, foto ou nada).
pub fn content_type(w: &Window) -> wp_content_type_v1::Type {
    let Some(s) = w.wl_surface() else { return wp_content_type_v1::Type::None };
    with_states(&s, |st| *st.cached_state.get::<ContentTypeSurfaceCachedState>().current().content_type())
}

/// O nome do tipo, para o registro e o comando de teste `windows`.
pub fn content_type_name(t: wp_content_type_v1::Type) -> &'static str {
    match t {
        wp_content_type_v1::Type::Game => "jogo",
        wp_content_type_v1::Type::Video => "vídeo",
        wp_content_type_v1::Type::Photo => "foto",
        _ => "",
    }
}

impl Glove {
    /// Os pedidos de retorno das janelas desta tela, para o quadro que acabou de ser
    /// montado (`states` diz quais saíram direto do buffer do app).
    pub fn take_presentation_feedback(&self, output: &Output, states: &RenderElementStates) -> OutputPresentationFeedback {
        let mut fb = OutputPresentationFeedback::new(output);
        let primary = |_: &WlSurface, _: &SurfaceData| Some(output.clone());
        let flags = |s: &WlSurface, _: &SurfaceData| surface_presentation_feedback_flags_from_states(s, states);
        for w in self.space.elements().filter(|w| crate::render::frame_output(self, w).is_none_or(|o| o == *output)) {
            w.take_presentation_feedback(&mut fb, primary, flags);
        }
        for w in &self.x11_overlays {
            w.take_presentation_feedback(&mut fb, primary, flags);
        }
        fb
    }

    /// Todas as janelas que podem ter barreiras: as da mesa, as minimizadas, as ocultas e as
    /// das outras mesas.
    fn timing_windows(&self) -> Vec<Window> {
        let mut v: Vec<Window> = self.space.elements().cloned().collect();
        v.extend(self.minimized.iter().map(|(w, _)| w.clone()));
        v.extend(self.hidden.iter().map(|(w, _)| w.clone()));
        v.extend(self.mesas.away.iter().map(|(w, _, _)| w.clone()));
        v.extend(self.x11_overlays.iter().cloned());
        v
    }

    /// Um quadro foi para a tela (ou a bomba bateu): solta as barreiras dos apps e libera os
    /// commits que esperavam por elas. `refresh` é o tempo de um quadro da tela.
    pub fn release_frame_barriers(&mut self, refresh: Duration) {
        self.frame_pump.last = Some(Instant::now());
        let target: Timestamp = Time::<Monotonic>::from(Duration::from(now()) + refresh).into();
        let mut clients: Vec<Client> = Vec::new();
        let mut pending = None::<Timestamp>;
        for w in self.timing_windows() {
            w.with_surfaces(|s, states| {
                let (cleared, next) = release(states, target);
                if cleared
                    && let Some(c) = s.client()
                    && !clients.contains(&c)
                {
                    clients.push(c);
                }
                if let Some(n) = next {
                    pending = Some(pending.map_or(n, |p: Timestamp| p.min(n)));
                }
            });
        }
        let dh = self.display_handle.clone();
        for c in clients {
            self.client_compositor_state(&c).blocker_cleared(self, &dh);
        }
        // Uma hora pedida mais adiante: a bomba volta perto dela.
        if let Some(n) = pending {
            let at = Duration::from(Time::<Monotonic>::from(n)).saturating_sub(Duration::from(now()));
            self.schedule_frame_pump(at.saturating_sub(refresh).max(Duration::from_millis(1)));
        }
    }

    /// Um app pediu o fifo ou uma hora: se nenhum quadro vier (nada mudando na tela, a janela
    /// escondida), a bomba solta as barreiras no ritmo da tela.
    pub fn schedule_frame_pump(&mut self, after: Duration) {
        if self.frame_pump.scheduled {
            return;
        }
        self.frame_pump.scheduled = true;
        let _ = self.loop_handle.insert_source(Timer::from_duration(after), |_, _, data| {
            let st = &mut data.state;
            st.frame_pump.scheduled = false;
            let refresh = st.refresh_time();
            // Um quadro de verdade acabou de soltar: a bomba só cobre a falta deles.
            if st.frame_pump.last.is_some_and(|t| t.elapsed() < refresh / 2) {
                st.schedule_frame_pump(refresh);
            } else {
                st.release_frame_barriers(refresh);
            }
            TimeoutAction::Drop
        });
    }

    /// O tempo de um quadro da tela principal (16,7 ms sem saber).
    pub fn refresh_time(&self) -> Duration {
        self.primary()
            .and_then(|o| o.current_mode())
            .filter(|m| m.refresh > 0)
            .map_or(Duration::from_micros(16_667), |m| Duration::from_secs_f64(1000.0 / m.refresh as f64))
    }
}
