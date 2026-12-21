//! Exposé (10.3): F9 espalha todas as janelas lado a lado, F10 só as do app da
//! frente, F11 afasta todas para as bordas e mostra a mesa. Clique traz a
//! janela à frente; Esc ou a mesma tecla voltam. Animado no compositor.
//! Os cantos da tela podem disparar os mesmos modos (config `hot_corners`).

use std::time::{Duration, Instant};

use glove_paint::chrome;
use smithay::{
    backend::renderer::element::solid::SolidColorBuffer,
    desktop::Window,
    reexports::calloop::timer::{TimeoutAction, Timer},
    utils::{Logical, Point, Rectangle},
};

use crate::{
    shell::{app_display_name, deco_top, to_tex, window_info, Tex},
    state::Glove,
};

/// Duração da animação (quase nada com "Reduzir efeitos").
fn anim() -> Duration {
    glove_config::anim(Duration::from_millis(280))
}
/// Duração do deslize das janelas ao trocar de mesa no Exposé.
fn slide_anim() -> Duration {
    glove_config::anim(Duration::from_millis(340))
}
/// De 0 a 1 desde `since` em `d`, começando rápido e freando no fim.
fn ease(since: Instant, d: Duration) -> f64 {
    let t = (since.elapsed().as_secs_f64() / d.as_secs_f64().max(0.001)).clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}
/// O botão de fechar (×) no canto de cima, à esquerda, da janela sob o mouse.
pub fn close_rect(r: Rectangle<f64, Logical>) -> Rectangle<f64, Logical> {
    let c = glove_paint::widgets::CLOSE as f64;
    Rectangle::new((r.loc.x - c / 2.0 + 2.0, r.loc.y - c / 2.0 + 2.0).into(), (c, c).into())
}
/// Quanto da janela fica à vista na borda, no modo mesa.
const PEEK: f64 = 14.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExposeMode {
    All,
    App,
    Desktop,
}

impl ExposeMode {
    pub fn from_word(s: &str) -> Option<Self> {
        Some(match s {
            "all" => Self::All,
            "app" => Self::App,
            "desktop" => Self::Desktop,
            _ => return None,
        })
    }
}

pub struct ExposeItem {
    pub window: Window,
    /// Moldura (com a barra de título) antes e no Exposé.
    pub from: Rectangle<f64, Logical>,
    pub to: Rectangle<f64, Logical>,
    /// Onde estava no Exposé quando as outras se reorganizaram (uma fechou ou saiu).
    pub was: Rectangle<f64, Logical>,
}

pub struct Expose {
    pub mode: ExposeMode,
    pub items: Vec<ExposeItem>,
    start: Instant,
    /// Voltando: quando começou e a janela a trazer à frente.
    leaving: Option<(Instant, Option<Window>)>,
    pub hover: Option<usize>,
    pub dim: SolidColorBuffer,
    pub label: Option<(usize, Tex)>,
    /// Arrastando uma janela: (item, onde apertou, onde está o mouse, já andou).
    pub drag: Option<(usize, Point<f64, Logical>, Point<f64, Logical>, bool)>,
    /// Mesa virtual da faixa sob o mouse.
    pub desk_hover: Option<usize>,
    /// Molduras e nomes da faixa de mesas: (chave, canto, textura).
    pub strip: Option<(u64, Point<i32, Logical>, Tex)>,
    /// As janelas indo para os lugares novos (uma fechou ou foi para outra mesa).
    relayout: Option<Instant>,
    /// Trocando de mesa: (quanto o conteúdo anda, quando começou, as janelas da mesa
    /// que ficou para trás e onde estavam). As novas chegam do outro lado.
    pub slide: Option<(f64, Instant, Vec<(Window, Rectangle<f64, Logical>)>)>,
    /// O botão de fechar (escala, textura).
    pub close_tex: Option<(u32, Tex)>,
}

/// Faixa das mesas virtuais no alto do Exposé: altura das miniaturas e o espaço todo.
const MINI_H: f64 = 64.0;
pub const STRIP_H: f64 = MINI_H + 40.0;

impl Expose {
    /// Progresso de 0 (lugar normal) a 1 (Exposé), já suavizado.
    pub fn progress(&self) -> f64 {
        let t = |since: Instant| (since.elapsed().as_secs_f64() / anim().as_secs_f64()).clamp(0.0, 1.0);
        let p = match &self.leaving {
            Some((since, _)) => 1.0 - t(*since),
            None => t(self.start),
        };
        // Começa rápido e freia no fim.
        1.0 - (1.0 - p).powi(3)
    }

    pub fn current(&self, i: usize) -> Rectangle<f64, Logical> {
        let it = &self.items[i];
        let mut r = lerp_rect(it.from, self.target(i), self.progress());
        if let Some((dx, since, _)) = &self.slide {
            // As da mesa nova chegam do lado de onde o conteúdo vem.
            r.loc.x -= dx * (1.0 - ease(*since, slide_anim()));
        }
        r
    }

    /// O lugar no Exposé (no meio da reorganização, se as outras estão se mexendo).
    fn target(&self, i: usize) -> Rectangle<f64, Logical> {
        let it = &self.items[i];
        match self.relayout {
            Some(since) if self.leaving.is_none() => lerp_rect(it.was, it.to, ease(since, anim())),
            _ => it.to,
        }
    }

    /// Ainda se mexendo (entrando, reorganizando ou trocando de mesa).
    fn animating(&self) -> bool {
        self.start.elapsed() < anim() || self.relayout.is_some_and(|t| t.elapsed() < anim()) || self.slide.as_ref().is_some_and(|s| s.1.elapsed() < slide_anim())
    }

    /// As janelas da mesa que ficou para trás, onde estão agora.
    pub fn leaving_desk(&self) -> Vec<(Window, Rectangle<f64, Logical>)> {
        let Some((dx, since, old)) = &self.slide else { return Vec::new() };
        let k = ease(*since, slide_anim());
        old.iter().map(|(w, r)| (w.clone(), Rectangle::new((r.loc.x + dx * k, r.loc.y).into(), r.size))).collect()
    }

    /// O botão de fechar aparece (na janela sob o mouse, parada no lugar).
    pub fn close_shown(&self) -> Option<usize> {
        let i = self.hover?;
        (self.mode != ExposeMode::Desktop && self.leaving.is_none() && self.drag.is_none_or(|d| !d.3) && !self.animating()).then_some(i)
    }

    pub fn is_leaving(&self) -> bool {
        self.leaving.is_some()
    }

    /// Onde a janela aparece: a animação, mais o arrasto.
    pub fn shown(&self, i: usize) -> Rectangle<f64, Logical> {
        let mut r = self.current(i);
        if let Some((d, from, to, true)) = self.drag {
            if d == i {
                r.loc += to - from;
                // Sobre a faixa das mesas: encolhe em volta do mouse, para ver onde cai.
                if self.desk_hover.is_some() && r.size.w > 0.0 {
                    let k = (180.0 / r.size.w).min(1.0);
                    r.loc.x = to.x - (to.x - r.loc.x) * k;
                    r.loc.y = to.y - (to.y - r.loc.y) * k;
                    r.size.w *= k;
                    r.size.h *= k;
                }
            }
        }
        r
    }

    pub fn item_of(&self, w: &Window) -> Option<usize> {
        self.items.iter().position(|it| &it.window == w)
    }
}

fn lerp_rect(a: Rectangle<f64, Logical>, b: Rectangle<f64, Logical>, p: f64) -> Rectangle<f64, Logical> {
    let lerp = |a: f64, b: f64| a + (b - a) * p;
    Rectangle::new((lerp(a.loc.x, b.loc.x), lerp(a.loc.y, b.loc.y)).into(), (lerp(a.size.w, b.size.w), lerp(a.size.h, b.size.h)).into())
}

/// Lado a lado na área, na ordem em que estão (muda o `to` de cada uma).
fn layout(items: &mut [ExposeItem], area: Rectangle<f64, Logical>) {
    if items.is_empty() {
        return;
    }
    let pad = 24.0;
    let (ax, ay, aw, ah) = (area.loc.x + pad, area.loc.y + pad, area.size.w - 2.0 * pad, area.size.h - 2.0 * pad);
    let sizes: Vec<(f64, f64)> = items.iter().map(|i| (i.from.size.w, i.from.size.h)).collect();
    let (cols, rows) = grid(&sizes, (aw, ah));
    let (cw, ch) = (aw / cols as f64, ah / rows as f64);
    let n = items.len();
    for (k, it) in items.iter_mut().enumerate() {
        let (r, c) = (k / cols, k % cols);
        // Última linha incompleta fica centralizada.
        let in_row = if r == rows - 1 { n - r * cols } else { cols };
        let x0 = ax + (aw - in_row as f64 * cw) / 2.0;
        let s = (cw * 0.88 / it.from.size.w).min(ch * 0.88 / it.from.size.h).min(1.0);
        let (w, h) = (it.from.size.w * s, it.from.size.h * s);
        it.to = Rectangle::new((x0 + c as f64 * cw + (cw - w) / 2.0, ay + r as f64 * ch + (ch - h) / 2.0).into(), (w, h).into());
    }
}

/// Grade que aproveita melhor a área: (colunas, linhas).
fn grid(sizes: &[(f64, f64)], area: (f64, f64)) -> (usize, usize) {
    let n = sizes.len().max(1);
    let mut best = (1, n, 0.0);
    for cols in 1..=n {
        let rows = n.div_ceil(cols);
        let (cw, ch) = (area.0 / cols as f64, area.1 / rows as f64);
        let total: f64 = sizes.iter().map(|(w, h)| {
            let s = (cw * 0.88 / w).min(ch * 0.88 / h).min(1.0);
            w * h * s * s
        }).sum();
        if total > best.2 {
            best = (cols, rows, total);
        }
    }
    (best.0, best.1)
}

impl Glove {
    fn frame_rect(&self, w: &Window) -> Option<Rectangle<f64, Logical>> {
        let loc = self.space.element_location(w)?;
        let size = w.geometry().size;
        let top = deco_top(w);
        Some(Rectangle::new((loc.x, loc.y - top).into(), (size.w, size.h + top).into()).to_f64())
    }

    /// F9/F10/F11 (ou canto): entra no modo; o mesmo modo de novo volta.
    pub fn toggle_expose(&mut self, mode: ExposeMode) {
        if let Some(e) = &self.expose {
            if e.leaving.is_none() && e.mode == mode {
                self.leave_expose(None);
                return;
            }
            // Outro modo: troca na hora.
            self.expose = None;
        }
        self.close_menu();
        self.close_search();
        let focused_pid = self.focused_pid();
        let windows: Vec<Window> = self
            .space
            .elements()
            .filter(|w| mode != ExposeMode::App || (focused_pid.is_some() && self.window_pid(w) == focused_pid))
            // The notes lie on the desk: they stay where they are, out of Exposé.
            .filter(|w| crate::shell::note_id(w).is_none() && !self.is_video_hud(w))
            .cloned()
            .collect();
        // Com mais de uma mesa virtual, o Exposé abre mesmo sem janelas (para ir a outra).
        let strip = mode == ExposeMode::All && self.desk_count() > 1;
        if windows.is_empty() && !strip {
            return;
        }
        let mut items: Vec<ExposeItem> = windows.into_iter().filter_map(|w| self.frame_rect(&w).map(|r| ExposeItem { window: w, from: r, to: r, was: r })).collect();
        let area = self.expose_area(strip);
        let (sw, sh) = self.output_size();
        match mode {
            ExposeMode::Desktop => {
                // Cada janela vai para a borda (esquerda ou direita) mais perto, quase toda fora.
                for it in &mut items {
                    let cx = it.from.loc.x + it.from.size.w / 2.0;
                    it.to.loc.x = if cx < sw as f64 / 2.0 { PEEK - it.from.size.w } else { sw as f64 - PEEK };
                }
            }
            _ => {
                // Ordem pela posição (de cima para baixo, da esquerda para a direita).
                items.sort_by(|a, b| (a.from.loc.y + a.from.size.h / 2.0).partial_cmp(&(b.from.loc.y + b.from.size.h / 2.0)).unwrap().then(a.from.loc.x.partial_cmp(&b.from.loc.x).unwrap()));
                layout(&mut items, area);
            }
        }
        let _ = sh;
        self.expose = Some(Expose { mode, items, start: Instant::now(), leaving: None, hover: None, dim: SolidColorBuffer::new((sw, sh), [0.0, 0.0, 0.0, 0.45]), label: None, drag: None, desk_hover: None, strip: None, relayout: None, slide: None, close_tex: None });
        self.dirty = true;
        self.expose_timer();
    }

    fn expose_timer(&mut self) {
        self.loop_handle
            .insert_source(Timer::from_duration(Duration::from_millis(16)), |_, _, data| {
                let st = &mut data.state;
                st.dirty = true;
                let Some(e) = &st.expose else { return TimeoutAction::Drop };
                match &e.leaving {
                    Some((since, _)) if since.elapsed() >= anim() => {
                        let focus = e.leaving.as_ref().and_then(|l| l.1.clone());
                        st.expose = None;
                        if let Some(w) = focus {
                            st.focus_window(Some(w));
                        }
                        TimeoutAction::Drop
                    }
                    None if !e.animating() => TimeoutAction::Drop,
                    _ => TimeoutAction::ToDuration(Duration::from_millis(16)),
                }
            })
            .ok();
    }

    /// Volta ao normal, trazendo `focus` à frente no fim.
    pub fn leave_expose(&mut self, focus: Option<Window>) {
        let Some(e) = &mut self.expose else { return };
        if e.leaving.is_some() {
            return;
        }
        // Se ainda estava entrando, volta do ponto em que está.
        let p = e.progress();
        // Volta de onde estão (mesmo no meio de uma reorganização ou troca de mesa).
        for i in 0..e.items.len() {
            let mut t = e.target(i);
            if let Some((dx, since, _)) = &e.slide {
                t.loc.x -= dx * (1.0 - ease(*since, slide_anim()));
            }
            e.items[i].to = t;
        }
        e.relayout = None;
        e.slide = None;
        let back = Instant::now() - anim().mul_f64(1.0 - p.clamp(0.0, 1.0));
        e.leaving = Some((back, focus.clone()));
        e.label = None;
        if let Some(w) = &focus {
            self.space.raise_element(w, true);
        }
        self.dirty = true;
        self.expose_timer();
    }

    /// A área onde as janelas ficam lado a lado (abaixo da faixa das mesas, se há).
    fn expose_area(&self, strip: bool) -> Rectangle<f64, Logical> {
        let mut area = self.work_area().to_f64();
        if strip {
            area.loc.y += STRIP_H;
            area.size.h -= STRIP_H;
        }
        area
    }

    /// Uma janela saiu do Exposé (fechou ou foi para outra mesa): as outras vão,
    /// animadas, para os lugares novos.
    fn expose_relayout(&mut self) {
        let strip = self.desk_count() > 1;
        let Some(e) = &self.expose else { return };
        if e.leaving.is_some() || e.mode == ExposeMode::Desktop {
            return;
        }
        if e.items.is_empty() && !(strip && e.mode == ExposeMode::All) {
            self.leave_expose(None);
            return;
        }
        let area = self.expose_area(strip && e.mode == ExposeMode::All);
        let Some(e) = &mut self.expose else { return };
        for i in 0..e.items.len() {
            e.items[i].was = e.target(i);
        }
        layout(&mut e.items, area);
        e.relayout = Some(Instant::now());
        e.hover = None;
        e.label = None;
        e.drag = None;
        self.dirty = true;
        self.expose_timer();
    }

    /// As janelas fechadas saem (e as outras se reorganizam); uma janela nova (como o
    /// "salvar antes de fechar?") encerra o Exposé e fica na frente.
    fn expose_sync(&mut self) {
        let Some(e) = &self.expose else { return };
        if e.leaving.is_some() {
            return;
        }
        let gone: Vec<usize> = (0..e.items.len()).filter(|&i| !self.space.elements().any(|w| w == &e.items[i].window)).collect();
        let fresh = (e.mode == ExposeMode::All).then(|| self.space.elements().rev().find(|w| e.item_of(w).is_none()).cloned()).flatten();
        if let Some(w) = fresh {
            self.leave_expose(Some(w));
            return;
        }
        if gone.is_empty() {
            return;
        }
        if let Some(e) = &mut self.expose {
            for i in gone.into_iter().rev() {
                e.items.remove(i);
            }
        }
        self.expose_relayout();
    }

    /// Vai a outra mesa sem sair do Exposé: as janelas desta deslizam para fora e as
    /// da outra entram pelo outro lado (indo para a direita, o conteúdo anda para a
    /// esquerda, como se fosse arrastado).
    pub fn expose_go_desk(&mut self, j: usize) {
        let cur = self.mesas.cur;
        if j >= self.desk_count() || j == cur {
            self.show_desk_hud();
            return;
        }
        let (sw, _) = self.output_size();
        let dx = if j > cur { -(sw as f64) } else { sw as f64 };
        let old: Vec<(Window, Rectangle<f64, Logical>)> = self.expose.as_ref().map(|e| (0..e.items.len()).map(|i| (e.items[i].window.clone(), e.current(i))).collect()).unwrap_or_default();
        self.expose = None;
        self.switch_desk(j, None);
        self.mesas.slide = None;
        self.hide_desk_hud();
        self.toggle_expose(ExposeMode::All);
        if let Some(e) = &mut self.expose {
            // Já aberto: só o deslize.
            e.start = Instant::now() - anim();
            e.slide = Some((dx, Instant::now(), old));
        }
        self.dirty = true;
    }

    pub fn expose_active(&self) -> bool {
        self.expose.is_some()
    }

    /// Janela do Exposé sob o ponto (a de cima primeiro).
    pub fn expose_hit(&self, pos: Point<f64, Logical>) -> Option<usize> {
        let e = self.expose.as_ref()?;
        for w in self.space.elements().rev() {
            if let Some(i) = e.item_of(w) {
                if e.shown(i).contains(pos) {
                    return Some(i);
                }
            }
        }
        None
    }

    pub fn expose_motion(&mut self, pos: Point<f64, Logical>) {
        let desk = self.expose_desk_at(pos);
        let dragging = self.expose.as_ref().is_some_and(|e| e.drag.is_some());
        // Sobre o botão de fechar (que sai um pouco da janela), continua nela.
        let on_close = self.expose.as_ref().and_then(|e| e.hover.filter(|&i| close_rect(e.shown(i)).contains(pos)));
        let hit = if dragging { None } else { on_close.or_else(|| self.expose_hit(pos)) };
        if let Some(e) = &mut self.expose {
            if let Some((_, from, to, moved)) = &mut e.drag {
                *to = pos;
                if !*moved && (pos.x - from.x).abs() + (pos.y - from.y).abs() > 5.0 {
                    *moved = true;
                    e.label = None;
                }
                self.dirty = true;
            }
            if e.hover != hit && e.mode != ExposeMode::Desktop {
                e.hover = hit;
                self.dirty = true;
            }
            if e.desk_hover != desk {
                e.desk_hover = desk;
                self.dirty = true;
            }
        }
    }

    /// Apertou: numa mesa da faixa vai até ela; numa janela começa a arrastar
    /// (ou, soltando sem andar, traz ela); fora volta como estava.
    pub fn expose_press(&mut self, pos: Point<f64, Logical>) {
        if self.expose.as_ref().is_none_or(|e| e.leaving.is_some()) {
            return;
        }
        if let Some(d) = self.expose_desk_at(pos) {
            if d != self.mesas.cur {
                self.expose_go_desk(d);
            }
            return;
        }
        // O × fecha a janela; quando ela some, as outras se reorganizam.
        let close = self.expose.as_ref().and_then(|e| e.close_shown().filter(|&i| close_rect(e.shown(i)).contains(pos)).map(|i| e.items[i].window.clone()));
        if let Some(w) = close {
            self.close_window(&w);
            return;
        }
        match self.expose_hit(pos) {
            Some(i) => {
                if let Some(e) = &mut self.expose {
                    e.drag = Some((i, pos, pos, false));
                }
            }
            None => self.leave_expose(None),
        }
    }

    pub fn expose_release(&mut self, pos: Point<f64, Logical>) {
        let Some(e) = &mut self.expose else { return };
        let Some((i, _, _, moved)) = e.drag.take() else { return };
        self.dirty = true;
        let w = e.items[i].window.clone();
        if !moved {
            self.leave_expose(Some(w));
            return;
        }
        // Soltou numa mesa da faixa: a janela vai para lá.
        if let Some(d) = self.expose_desk_at(pos).filter(|d| *d != self.mesas.cur) {
            if let Some(e) = &mut self.expose {
                e.items.remove(i);
                e.hover = None;
                e.label = None;
            }
            self.send_to_desk(&w, d);
            self.expose_relayout();
        }
    }

    /// As miniaturas das mesas na faixa (vazio sem faixa).
    pub fn expose_desk_rects(&self) -> Vec<Rectangle<f64, Logical>> {
        let n = self.desk_count();
        if n < 2 || self.expose.as_ref().is_none_or(|e| e.mode != ExposeMode::All) {
            return Vec::new();
        }
        let area = self.work_area().to_f64();
        let (sw, sh) = self.output_size();
        let mw = (MINI_H * sw as f64 / sh.max(1) as f64).round();
        let gap = 26.0;
        let total = n as f64 * mw + (n as f64 - 1.0) * gap;
        let x0 = (area.loc.x + (area.size.w - total) / 2.0).round();
        let y = area.loc.y + 14.0;
        (0..n).map(|i| Rectangle::new((x0 + i as f64 * (mw + gap), y).into(), (mw, MINI_H).into())).collect()
    }

    fn expose_desk_at(&self, pos: Point<f64, Logical>) -> Option<usize> {
        self.expose_desk_rects().iter().position(|r| {
            let mut r = *r;
            r.loc -= Point::from((6.0, 6.0));
            r.size += smithay::utils::Size::from((12.0, 26.0));
            r.contains(pos)
        })
    }

    /// Janelas de uma mesa, de baixo para cima, com o lugar delas.
    pub fn desk_windows(&self, d: usize) -> Vec<(Window, Point<i32, Logical>)> {
        if d == self.mesas.cur {
            self.space.elements().filter_map(|w| self.space.element_location(w).map(|l| (w.clone(), l))).collect()
        } else {
            self.mesas.away.iter().filter(|(_, _, k)| *k == d).map(|(w, l, _)| (w.clone(), *l)).collect()
        }
    }

    /// Molduras e nomes das mesas da faixa (as miniaturas são desenhadas no render).
    fn prepare_expose_strip(&mut self) {
        let rects = self.expose_desk_rects();
        let sc = self.scale() as f32;
        let cur = self.mesas.cur;
        let tgen = self.theme_gen ^ sc.to_bits() as u64;
        let Some(e) = &mut self.expose else { return };
        if rects.is_empty() {
            e.strip = None;
            return;
        }
        let target = e.desk_hover;
        use std::hash::{Hash, Hasher};
        let mut k = std::collections::hash_map::DefaultHasher::new();
        (tgen, cur, target, rects.len(), rects[0].loc.x as i32, rects[0].size.w as i32).hash(&mut k);
        let key = k.finish();
        if e.strip.as_ref().is_some_and(|s| s.0 == key) {
            return;
        }
        let m = 6.0;
        let first = rects[0];
        let last = rects[rects.len() - 1];
        let origin = Point::<i32, Logical>::from(((first.loc.x - m) as i32, (first.loc.y - m) as i32));
        let w = (last.loc.x + last.size.w - first.loc.x + 2.0 * m) as f32;
        let h = (MINI_H + m + 30.0) as f32;
        e.strip = chrome::desk_strip(&self.fonts, &rects.iter().map(|r| ((r.loc.x - origin.x as f64) as f32, (r.loc.y - origin.y as f64) as f32, r.size.w as f32, r.size.h as f32)).collect::<Vec<_>>(), cur, target, w, h, sc).map(|c| (key, origin, to_tex(c)));
    }

    pub fn prepare_expose(&mut self) {
        self.expose_sync();
        self.prepare_expose_strip();
        let sc = self.scale() as f32;
        let (sw, sh) = self.output_size();
        let Some(e) = &mut self.expose else { return };
        if e.slide.as_ref().is_some_and(|s| s.1.elapsed() >= slide_anim()) {
            e.slide = None;
        }
        if e.close_tex.as_ref().is_none_or(|t| t.0 != sc.to_bits()) {
            e.close_tex = glove_paint::widgets::close_button(sc).map(|c| (sc.to_bits(), to_tex(c)));
        }
        // Moving (coming in, going back, the others moving to new places, another desk):
        // the next frame at the screen's vblank. The timer only backs it up and ends it.
        if e.animating() || e.leaving.is_some() {
            self.dirty = true;
        }
        e.dim.resize((sw, sh));
        // A cor muda com a animação (muda também o "commit", senão a tela não é refeita).
        let a = (0.45 * e.progress()) as f32;
        e.dim.set_color([0.0, 0.0, 0.0, a]);
        match e.hover {
            Some(i) if e.leaving.is_none() && e.drag.is_none_or(|d| !d.3) => {
                if e.label.as_ref().map(|l| l.0) != Some(i) {
                    let w = &e.items[i].window;
                    let (title, _) = window_info(w);
                    let text = if title.is_empty() { app_display_name(w) } else { title };
                    e.label = chrome::expose_label(&self.fonts, &text, sc).map(|c| (i, to_tex(c)));
                }
            }
            _ => e.label = None,
        }
    }

    // -----------------------------------------------------------------------
    // Cantos ativos
    // -----------------------------------------------------------------------

    /// Mouse encostado num canto: dispara o modo configurado (uma vez por chegada).
    pub fn hot_corner(&mut self, pos: Point<f64, Logical>) {
        let (w, h) = self.output_size();
        let (w, h) = (w as f64 - 1.0, h as f64 - 1.0);
        let near = |a: f64, b: f64| (a - b).abs() <= 1.0;
        let hc = &self.config.hot_corners;
        // Com outro monitor ao lado, a borda de passagem não é canto.
        let open = |dx: f64, dy: f64| self.output_rect_at((pos.x + dx, pos.y + dy).into()).is_none();
        let corner = if !(open(-2.0, 0.0) || open(2.0, 0.0)) || !(open(0.0, -2.0) || open(0.0, 2.0)) {
            None
        } else if near(pos.x, 0.0) && near(pos.y, 0.0) {
            Some(hc.top_left.clone())
        } else if near(pos.x, w) && near(pos.y, 0.0) {
            Some(hc.top_right.clone())
        } else if near(pos.x, 0.0) && near(pos.y, h) {
            Some(hc.bottom_left.clone())
        } else if near(pos.x, w) && near(pos.y, h) {
            Some(hc.bottom_right.clone())
        } else {
            None
        };
        let armed = corner.is_none();
        if let Some(action) = corner {
            if self.corner_armed {
                if let Some(mode) = ExposeMode::from_word(&action) {
                    self.toggle_expose(mode);
                } else if action == "dashboard" {
                    self.toggle_dashboard();
                } else if action == "apps" {
                    self.toggle_grade();
                } else if action == "screensaver" {
                    self.start_saver(None, false);
                }
            }
        }
        self.corner_armed = armed;
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn grade() {
        // Quatro janelas iguais numa área larga: 2×2 ou 4×1, nunca 1×4.
        let s = vec![(800.0, 600.0); 4];
        let (c, r) = super::grid(&s, (1600.0, 900.0));
        assert!(c >= 2 && c * r >= 4);
        assert_eq!(super::grid(&[(400.0, 300.0)], (1600.0, 900.0)), (1, 1));
    }
}
