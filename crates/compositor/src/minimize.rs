//! Minimizar com o efeito "Escala" (a janela encolhe até o lugar dela no Dock e
//! volta do mesmo jeito) e a miniatura viva da janela minimizada no Dock, com o
//! ícone do app no canto. As minimizadas recebem quadros no máximo 2×/s, e só
//! quando mudam (app parado não acorda nada).

use std::{
    rc::Rc,
    time::{Duration, Instant},
};

use smithay::{
    desktop::Window,
    reexports::calloop::timer::{TimeoutAction, Timer},
    utils::{Logical, Rectangle},
};

use crate::{
    shell::{deco_top, to_tex, window_info, Tex},
    state::Glove,
};

/// Duração da animação (quase nada com "Reduzir efeitos"): a Lâmpada Mágica é mais
/// lenta (duas fases, como no Mac) que a Escala.
fn anim_for(genie: bool) -> Duration {
    glove_config::anim(Duration::from_millis(if genie { GENIE_MS } else { 420 }))
}

/// Lâmpada Mágica: 500 ms; o funil (só a parte de baixo, o topo parado) nos primeiros 200 ms
/// e a janela sugada para o ícone nos outros 300 (restaurar é o inverso).
pub const GENIE_MS: u64 = 500;
pub const GENIE_FUNNEL_MS: u64 = 200;
/// Intervalo mínimo entre quadros para as janelas minimizadas.
pub const MINIMIZED_FRAME: Duration = Duration::from_millis(500);
/// Selos (ícone do app no canto da miniatura) guardados no máximo.
const BADGES: usize = 32;

pub struct MinAnim {
    pub window: Window,
    start: Instant,
    /// Voltando do Dock (senão, indo).
    pub restoring: bool,
    /// Moldura na tela (com a barra de título).
    pub frame: Rectangle<f64, Logical>,
    /// Foto da janela para a Lâmpada Mágica (tirada no primeiro quadro).
    pub snapshot: std::cell::RefCell<Option<smithay::backend::renderer::gles::GlesTexture>>,
    /// Com a Lâmpada Mágica (mais longa, em duas fases).
    pub genie: bool,
}

impl MinAnim {
    /// 0 = na tela, 1 = no Dock (suavizado nos dois extremos).
    pub fn progress(&self) -> f64 {
        let t = self.linear();
        let e = t * t * (3.0 - 2.0 * t);
        if self.restoring { 1.0 - e } else { e }
    }
    /// O tempo andado, de 0 a 1, sem suavizar.
    fn linear(&self) -> f64 {
        (self.start.elapsed().as_secs_f64() / anim_for(self.genie).as_secs_f64().max(1e-3)).clamp(0.0, 1.0)
    }
    /// Lâmpada Mágica: 0 = na tela, 1 = no Dock, sem suavizar (as fases suavizam cada uma).
    /// Ao restaurar, o mesmo caminho ao contrário.
    pub fn genie_progress(&self) -> f64 {
        let t = self.linear();
        if self.restoring { 1.0 - t } else { t }
    }
    pub fn done(&self) -> bool {
        self.start.elapsed() >= anim_for(self.genie)
    }
}

fn lerp_rect(a: Rectangle<f64, Logical>, b: Rectangle<f64, Logical>, p: f64) -> Rectangle<f64, Logical> {
    let l = |x: f64, y: f64| x + (y - x) * p;
    Rectangle::new((l(a.loc.x, b.loc.x), l(a.loc.y, b.loc.y)).into(), (l(a.size.w, b.size.w), l(a.size.h, b.size.h)).into())
}

/// Moldura que cabe num quadrado (mantendo a proporção), centrada nele.
pub fn fit(frame: (f64, f64), slot: Rectangle<f64, Logical>) -> Rectangle<f64, Logical> {
    let s = (slot.size.w * 0.92 / frame.0).min(slot.size.h * 0.92 / frame.1);
    let (w, h) = (frame.0 * s, frame.1 * s);
    Rectangle::new((slot.loc.x + (slot.size.w - w) / 2.0, slot.loc.y + (slot.size.h - h) / 2.0).into(), (w, h).into())
}

impl Glove {
    fn frame_of(&self, w: &Window, loc: smithay::utils::Point<i32, Logical>) -> Rectangle<f64, Logical> {
        let size = w.geometry().size;
        let top = deco_top(w);
        Rectangle::new((loc.x, loc.y - top).into(), (size.w, size.h + top).into()).to_f64()
    }

    /// Quadrado do ícone da janela minimizada no Dock (coordenadas da tela).
    /// In the Dock of the monitor the window was on (each Dock has only its own).
    pub fn dock_slot(&self, w: &Window) -> Option<Rectangle<f64, Logical>> {
        let i = self.minimized.iter().position(|(m, _)| m == w)?;
        let area = self.minimized_area(i)?;
        let before = (0..i).filter(|&k| self.minimized_area(k) == Some(area)).count();
        let idx = self.config.dock_apps.len() + self.running_unpinned().len() + before;
        let (l, d) = self.dock_of(area)?;
        let (x, y, s) = *l.items.get(idx)?;
        Some(Rectangle::new((d.x as f64 + x as f64, d.y as f64 + y as f64).into(), (s as f64, s as f64).into()))
    }

    /// Onde a janela minimizada aparece no Dock (já com a proporção dela).
    pub fn thumbnail_rect(&self, w: &Window) -> Option<Rectangle<f64, Logical>> {
        let slot = self.dock_slot(w)?;
        let size = w.geometry().size;
        Some(fit((size.w as f64, (size.h + deco_top(w)) as f64), slot))
    }

    /// Começa a animação de minimizar (a janela já saiu da tela).
    pub fn animate_minimize(&mut self, w: &Window, loc: smithay::utils::Point<i32, Logical>) {
        let frame = self.frame_of(w, loc);
        self.min_anims.retain(|a| &a.window != w);
        let genie = self.genie_on();
        self.min_anims.push(MinAnim { window: w.clone(), start: Instant::now(), restoring: false, frame, snapshot: Default::default(), genie });
        self.min_anim_timer();
    }

    /// Começa a animação de voltar do Dock (a janela já voltou para a tela).
    pub fn animate_restore(&mut self, w: &Window, loc: smithay::utils::Point<i32, Logical>, from_slot: Option<Rectangle<f64, Logical>>) {
        let frame = self.frame_of(w, loc);
        self.min_anims.retain(|a| &a.window != w);
        if from_slot.is_some() {
            self.restore_slots.retain(|(x, _)| x != w);
            self.restore_slots.push((w.clone(), from_slot.unwrap()));
        }
        let genie = self.genie_on();
        self.min_anims.push(MinAnim { window: w.clone(), start: Instant::now(), restoring: true, frame, snapshot: Default::default(), genie });
        self.min_anim_timer();
    }

    /// The timer of the window animations (these and the glides of `geoanim`).
    pub fn min_anim_timer(&mut self) {
        self.dirty = true;
        if self.min_anim_timer_on {
            return;
        }
        self.min_anim_timer_on = true;
        self.loop_handle
            .insert_source(Timer::from_duration(Duration::from_millis(16)), |_, _, data| {
                let st = &mut data.state;
                st.dirty = true;
                let done: Vec<Window> = st.min_anims.iter().filter(|a| a.done()).map(|a| a.window.clone()).collect();
                st.min_anims.retain(|a| !a.done());
                st.restore_slots.retain(|(w, _)| !done.contains(w));
                st.geo_anims.retain(|a| !a.done());
                st.close_anims.retain(|a| !a.done());
                if st.min_anims.is_empty() && st.geo_anims.is_empty() && st.close_anims.is_empty() {
                    st.min_anim_timer_on = false;
                    TimeoutAction::Drop
                } else {
                    TimeoutAction::ToDuration(Duration::from_millis(16))
                }
            })
            .ok();
    }

    /// Retângulo da janela agora, na animação (None se não está animando).
    pub fn min_anim_rect(&self, w: &Window) -> Option<Rectangle<f64, Logical>> {
        let a = self.min_anims.iter().find(|a| &a.window == w)?;
        let size = w.geometry().size;
        let frame_size = (size.w as f64, (size.h + deco_top(w)) as f64);
        // O lugar no Dock: o atual (indo) ou o que ela tinha (voltando).
        let slot = if a.restoring {
            self.restore_slots.iter().find(|(x, _)| x == w).map(|(_, r)| fit(frame_size, *r))?
        } else {
            self.thumbnail_rect(w)?
        };
        Some(lerp_rect(a.frame, slot, a.progress()))
    }

    /// Lâmpada Mágica: a moldura na tela, o lugar no Dock e o andamento. None = efeito
    /// Escala.
    pub fn genie_params(&self, w: &Window) -> Option<(Rectangle<f64, Logical>, Rectangle<f64, Logical>, f64)> {
        if !self.genie_on() {
            return None;
        }
        let a = self.min_anims.iter().find(|a| &a.window == w)?;
        let slot = if a.restoring { self.restore_slots.iter().find(|(x, _)| x == w).map(|(_, r)| *r)? } else { self.dock_slot(w)? };
        Some((a.frame, slot, a.genie_progress()))
    }

    /// O efeito de minimizar é a Lâmpada Mágica (com o Dock em qualquer lado: o shader
    /// gira a conta para o lado dele).
    fn genie_on(&self) -> bool {
        self.config.dock.minimize_effect == "genie"
    }

    pub fn min_animating(&self, w: &Window) -> bool {
        self.min_anims.iter().any(|a| &a.window == w)
    }

    /// Ícone do app no canto da miniatura.
    pub fn badge_tex(&mut self, w: &Window, size: f32) -> Option<Rc<Tex>> {
        let app_id = window_info(w).1;
        let icon = glove_config::known_app(&self.config.dock_apps, &app_id).map(|a| glove_paint::icons::Icon::from_name(&a.icon))?;
        let sc = self.scale() as f32;
        // Com o tema na chave: trocado o tema, o selo é desenhado de novo.
        let key = (format!("{icon:?}"), size.round() as i32, sc.to_bits(), self.theme_gen);
        // O usado agora vai para o fim: os do começo são os usados há mais tempo.
        if let Some(i) = self.badges.iter().position(|(k, _)| *k == key) {
            let e = self.badges.remove(i);
            let t = e.1.clone();
            self.badges.push(e);
            return Some(t);
        }
        let mut c = glove_paint::chrome::gpu_canvas(size, size, sc)?;
        glove_paint::icons::draw(&mut c, &self.fonts, icon, 0.0, 0.0, size, None);
        let t = Rc::new(to_tex(c));
        // A ampliação do Dock muda o tamanho a cada quadro: no máximo BADGES selos guardados.
        self.badges.retain(|(k, _)| k.3 == self.theme_gen);
        while self.badges.len() >= BADGES {
            self.badges.remove(0);
        }
        self.badges.push((key, t.clone()));
        Some(t)
    }

    /// Selos dos apps das minimizadas (preparados antes de desenhar).
    pub fn prepare_minimized(&mut self) {
        let wins: Vec<Window> = self.minimized.iter().map(|(w, _)| w.clone()).collect();
        let mut out = Vec::new();
        // While the Dock magnifies, the size changes at every frame: one picture at the
        // largest size, that the GPU reduces (each size in between was drawn again on the
        // CPU, up to ~51 ms in one frame). Still, the exact size, sharp.
        let zooming = self.chrome.dock_zoom > 0.0 || self.chrome.dock_zoom_anim.is_some();
        let largest = self.config.dock.max_size.clamp(24, 256) as f32 * 0.42;
        for w in wins {
            let Some(slot) = self.dock_slot(&w) else { continue };
            let size = (slot.size.w * 0.42) as f32;
            let drawn = if zooming { largest.max(size).ceil() } else { size };
            if let Some(t) = self.badge_tex(&w, drawn) {
                let x = slot.loc.x + slot.size.w - size as f64;
                let y = slot.loc.y + slot.size.h - size as f64;
                out.push((w, (x.round() as i32, y.round() as i32), size, t));
            }
        }
        self.badge_places = out;
    }
}
