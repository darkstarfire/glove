//! Fechar uma janela como no Mac: ela encolhe um pouco e some num esmaecer rápido. O app já
//! não desenha nada quando a janela fecha, então a última imagem dela (as texturas que a placa
//! de vídeo já tem, da superfície e das subsuperfícies) é guardada no momento em que ela some
//! e a placa anima essa cópia; nada é pintado na CPU.

use std::time::{Duration, Instant};

use smithay::{
    backend::renderer::{
        gles::GlesTexture,
        utils::{with_renderer_surface_state, RendererSurfaceStateUserData},
    },
    desktop::Window,
    reexports::wayland_server::protocol::wl_surface::WlSurface,
    utils::{Logical, Point, Rectangle, Transform},
    wayland::compositor::{with_surface_tree_downward, TraversalAction},
};

use crate::state::Glove;

/// Como no Mac: rápido (é uma resposta ao clique, não um espetáculo).
const MS: u64 = 200;
/// Quanto ela encolhe até sumir.
pub const SHRINK: f64 = 0.92;

fn duration() -> Duration {
    glove_config::anim(Duration::from_millis(MS))
}

/// Um pedaço da janela: a textura e onde ela fica (relativo ao canto do conteúdo).
pub struct Piece {
    pub tex: GlesTexture,
    pub at: Point<i32, Logical>,
    pub size: smithay::utils::Size<i32, Logical>,
    pub src: Rectangle<f64, Logical>,
    pub scale: i32,
    pub transform: Transform,
}

pub struct CloseAnim {
    /// A janela (já morta): a barra de título e as sombras dela continuam guardadas nela.
    pub window: Window,
    start: Instant,
    /// O canto do conteúdo na tela, e a moldura inteira (com a barra) — o centro do encolher.
    pub loc: Point<i32, Logical>,
    pub frame: Rectangle<f64, Logical>,
    /// De trás para a frente (a superfície e depois as filhas).
    pub pieces: Vec<Piece>,
    /// O fundo desfocado que estava atrás dela (`fundo`) e a região dele, relativa ao
    /// conteúdo: encolhe e some com ela.
    pub blur: Option<(GlesTexture, Rectangle<i32, Logical>)>,
}

impl CloseAnim {
    /// 0 = como estava, 1 = sumiu (desacelerando no fim).
    pub fn progress(&self) -> f64 {
        let t = (self.start.elapsed().as_secs_f64() / duration().as_secs_f64().max(1e-3)).clamp(0.0, 1.0);
        1.0 - (1.0 - t) * (1.0 - t)
    }

    pub fn done(&self) -> bool {
        self.start.elapsed() >= duration()
    }

    /// O quanto ela está encolhida e a opacidade agora.
    pub fn zoom_alpha(&self) -> (f64, f32) {
        let p = self.progress();
        (1.0 - (1.0 - SHRINK) * p, (1.0 - p) as f32)
    }
}

/// As texturas que a placa já tem da superfície e das filhas (subsuperfícies), cada uma no
/// seu lugar.
fn pieces(root: &WlSurface, ctx: &smithay::backend::renderer::ContextId<GlesTexture>) -> Vec<Piece> {
    let mut out = Vec::new();
    with_surface_tree_downward(
        root,
        Point::<i32, Logical>::from((0, 0)),
        |_, states, loc| {
            let Some(data) = states.data_map.get::<RendererSurfaceStateUserData>() else { return TraversalAction::SkipChildren };
            let data = data.lock().unwrap();
            match data.view() {
                Some(v) => TraversalAction::DoChildren(*loc + v.offset),
                None => TraversalAction::SkipChildren,
            }
        },
        // (The states given here, already locked: asking for them again would wait forever.)
        |_, states, loc| {
            let Some(data) = states.data_map.get::<RendererSurfaceStateUserData>() else { return };
            let s = data.lock().unwrap();
            let (Some(v), Some(tex)) = (s.view(), s.texture::<GlesTexture>(ctx.clone())) else { return };
            out.push(Piece { tex: tex.clone(), at: *loc + v.offset, size: v.dst, src: v.src, scale: s.buffer_scale(), transform: s.buffer_transform() });
        },
        |_, _, _| true,
    );
    out
}

/// The last pictures of a window, kept at each frame it is drawn (only the handles of the
/// textures the GPU has anyway: no copy): when it closes, the app may have taken them away
/// already (some destroy the surface before the window).
#[derive(Default)]
pub struct LastPieces(pub std::cell::RefCell<Vec<Piece>>);

/// Keeps the textures `w` is drawn with now (after its elements were made: imported).
pub fn remember(w: &Window, ctx: &smithay::backend::renderer::ContextId<GlesTexture>) {
    let Some(root) = w.toplevel().map(|t| t.wl_surface().clone()) else { return };
    let now = pieces(&root, ctx);
    if now.is_empty() {
        return;
    }
    w.user_data().insert_if_missing(LastPieces::default);
    if let Some(last) = w.user_data().get::<LastPieces>() {
        *last.0.borrow_mut() = now;
    }
}

impl Glove {
    /// A janela vai sumir (o app a fechou ou a escondeu): guarda a última imagem dela e
    /// começa a animação. Chamado antes de as texturas irem embora.
    pub fn start_close_anim(&mut self, w: &Window) {
        if self.greeter || self.close_anims.iter().any(|a| &a.window == w) || self.min_animating(w) || self.expose.is_some() {
            return;
        }
        let Some(ctx) = self.gl_ctx.borrow().clone() else { return };
        let Some(root) = w.toplevel().map(|t| t.wl_surface().clone()) else { return };
        let Some(geo) = self.space.element_geometry(w) else { return };
        // Fora da mesa em que se está (ou sem nada desenhado): nada a animar.
        if !self.space.outputs().any(|o| self.space.output_geometry(o).is_some_and(|a| a.overlaps(geo))) {
            return;
        }
        let mut pieces = pieces(&root, &ctx);
        if pieces.is_empty() {
            pieces = w.user_data().get::<LastPieces>().map(|l| std::mem::take(&mut *l.0.borrow_mut())).unwrap_or_default();
        }
        if pieces.is_empty() {
            return;
        }
        let top = crate::shell::deco_top(w);
        let loc = geo.loc - w.geometry().loc;
        let frame = Rectangle::<f64, Logical>::new((geo.loc.x as f64, (geo.loc.y - top) as f64).into(), (geo.size.w as f64, (geo.size.h + top) as f64).into());
        let blur = crate::fundo::kept(&mut self.blur_caches.borrow_mut(), &root).map(|(t, _, r)| (t, r));
        self.close_anims.push(CloseAnim { window: w.clone(), start: Instant::now(), loc, frame, pieces, blur });
        self.min_anim_timer();
    }

    /// O commit de `surface` tira a imagem da janela (um buffer nulo): ela está sumindo.
    pub fn close_anim_on_unmap(&mut self, surface: &WlSurface) {
        use smithay::wayland::compositor::{with_states, BufferAssignment, SurfaceAttributes};
        let removed = with_states(surface, |s| matches!(s.cached_state.get::<SurfaceAttributes>().current().buffer, Some(BufferAssignment::Removed)));
        if !removed {
            return;
        }
        let has = with_renderer_surface_state(surface, |s| s.view().is_some()).unwrap_or(false);
        if !has {
            return;
        }
        use smithay::wayland::seat::WaylandFocus;
        let Some(w) = self.space.elements().find(|w| w.toplevel().is_some() && w.wl_surface().is_some_and(|s| *s == *surface)).cloned() else { return };
        self.start_close_anim(&w);
    }
}
