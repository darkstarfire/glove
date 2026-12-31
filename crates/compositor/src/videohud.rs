//! Os controles do Vídeo sobre a imagem, como no QuickTime.
//!
//! O Vídeo (glove-video) é duas janelas de dois processos: a imagem é do mpv (app_id
//! `glove.VideoScreen`, filho do glove-video), a janela do Vídeo com a barra de título, e os
//! controles são a janela principal do glove-video, sem moldura (app_id `glove.Video`). O
//! Glove prende os controles sobre a imagem, sempre logo acima dela:
//! - a barra dos controles (até [`BAR_MAX_H`] de altura): centrada embaixo, da largura que
//!   cabe; enquanto o vídeo toca (o título dos controles termina em [`AUTOHIDE`]) ela
//!   aparece quando o mouse mexe sobre o vídeo e some esmaecendo com ele parado (ou quando
//!   ele sai), menos com o mouse em cima dela; pausado ou parado, ela fica;
//! - o painel do vídeo vazio (mais alto que isso): no meio da imagem, do tamanho dele.
//!
//! Arrastar os controles arrasta o vídeo. Sem imagem, os controles são uma janela solta.

use std::time::{Duration, Instant};

use smithay::desktop::Window;
use smithay::reexports::calloop::timer::{TimeoutAction, Timer};
use smithay::utils::{IsAlive, Logical, Point, Rectangle, Size};
use smithay::wayland::compositor::with_states;
use smithay::wayland::shell::xdg::XdgToplevelSurfaceData;

use crate::shell::{is_ssd, window_info, window_surface};
use crate::state::Glove;

/// O app_id da janela da imagem (o mpv aberto pelo Vídeo).
pub const SCREEN_ID: &str = "glove.VideoScreen";
/// O app_id do Vídeo (a janela dos controles).
pub const VIDEO_ID: &str = "glove.Video";
/// O fim do título dos controles enquanto o vídeo toca: eles podem sumir (WORD JOINER, que
/// não aparece).
pub const AUTOHIDE: char = '\u{2060}';
/// A barra dos controles vai até esta altura; mais alto, é o painel do vídeo vazio.
const BAR_MAX_H: i32 = 100;
/// Quanto tempo os controles ficam com o mouse parado sobre o vídeo.
const SHOW_FOR: Duration = Duration::from_millis(2500);
/// O esmaecer: aparecer e sumir.
const FADE_IN: Duration = Duration::from_millis(180);
const FADE_OUT: Duration = Duration::from_millis(420);
/// Distância da borda de baixo da imagem (pontos).
const MARGIN: i32 = 18;
/// The window buttons over the picture: their pill's size and its distance from the corner.
pub const BUTTONS_SIZE: (i32, i32) = (68, glove_paint::theme::TITLE_H);
pub const BUTTONS_INSET: i32 = 8;
/// Onde ficam os controles escondidos: longe de todo monitor (não pegam o mouse).
const HIDDEN: Point<i32, Logical> = Point::new(-60_000, -60_000);

/// Os controles `hud` presos na imagem `screen`.
pub struct Pin {
    pub screen: Window,
    pub hud: Window,
    /// O último movimento do mouse sobre o vídeo.
    last_move: Instant,
    /// Quando o vídeo abriu (os controles aparecem um pouco logo de início).
    created: Instant,
    /// Aparecendo (`true`) ou sumindo, desde quando e de que transparência.
    showing: bool,
    fade: (Instant, f32),
    /// O tamanho já pedido aos controles.
    asked: Option<Size<i32, Logical>>,
    /// A largura que os controles tinham antes de serem presos.
    home_w: i32,
    /// Onde os controles estavam antes de serem presos (voltam para lá se a imagem fechar).
    home: Option<Point<i32, Logical>>,
}

impl Pin {
    /// A opacidade agora (0 a 1), com a curva suave.
    fn alpha(&self, now: Instant) -> f32 {
        let (since, from) = self.fade;
        let (to, d) = if self.showing { (1.0, FADE_IN) } else { (0.0, FADE_OUT) };
        let t = (now.duration_since(since).as_secs_f32() / d.as_secs_f32()).clamp(0.0, 1.0);
        let t = t * t * (3.0 - 2.0 * t);
        from + (to - from) * t
    }

    fn fading(&self, now: Instant) -> bool {
        let a = self.alpha(now);
        if self.showing { a < 1.0 } else { a > 0.0 }
    }

    fn set_showing(&mut self, on: bool, now: Instant) {
        if self.showing != on {
            self.fade = (now, self.alpha(now));
            self.showing = on;
        }
    }
}

/// O app_id que a própria janela deu (sem o nome canônico do Glove). Do mpv pelo X11
/// (quando ele não abre pelo Wayland), o nome que o Vídeo deu a ele (`--x11-name`).
pub fn raw_app_id(w: &Window) -> Option<String> {
    if let Some(x) = w.x11_surface() {
        return Some(x.instance()).filter(|i| i == SCREEN_ID);
    }
    let s = window_surface(w)?;
    with_states(s, |st| st.data_map.get::<XdgToplevelSurfaceData>().and_then(|d| d.lock().ok().and_then(|d| d.app_id.clone())))
}

/// O processo pai (Linux: /proc/<pid>/stat; o 4º campo, depois do nome entre parênteses).
fn parent_pid(pid: u32) -> Option<u32> {
    let t = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    t.rsplit_once(')')?.1.split_whitespace().nth(1)?.parse().ok()
}

impl Glove {
    /// O processo dono de uma janela da imagem (o glove-video que abriu o mpv).
    pub fn video_owner_pid(&self, screen: &Window) -> Option<u32> {
        self.window_pid(screen).and_then(parent_pid)
    }

    /// A picture with its controls pinned on it (no title bar: the buttons float over it).
    pub fn is_video_screen(&self, w: &Window) -> bool {
        self.video_pins.iter().any(|p| &p.screen == w)
    }

    /// The opacity of the buttons over a picture: they show and hide with its controls.
    pub fn video_buttons_alpha(&self, w: &Window) -> f32 {
        if crate::shell::is_fullscreen(w) {
            return 0.0;
        }
        let now = Instant::now();
        self.video_pins.iter().find(|p| &p.screen == w).map_or(0.0, |p| p.alpha(now))
    }

    /// Where the buttons over a picture are, while they show.
    pub fn video_buttons_rect(&self, w: &Window) -> Option<Rectangle<i32, Logical>> {
        if self.video_buttons_alpha(w) <= 0.0 {
            return None;
        }
        let geo = self.space.element_geometry(w)?;
        Some(Rectangle::new(geo.loc + Point::from((BUTTONS_INSET, BUTTONS_INSET)), BUTTONS_SIZE.into()))
    }

    pub fn is_video_hud(&self, w: &Window) -> bool {
        self.video_pins.iter().any(|p| &p.hud == w)
    }

    /// A opacidade de uma janela: a dos controles do Vídeo esmaecendo; as outras, 1.
    pub fn window_alpha(&self, w: &Window) -> f32 {
        if self.video_pins.is_empty() {
            return 1.0;
        }
        let now = Instant::now();
        self.video_pins.iter().find(|p| &p.hud == w).map_or(1.0, |p| p.alpha(now))
    }

    /// A imagem de uns controles presos, ou os controles de uma imagem.
    pub fn video_partner(&self, w: &Window) -> Option<Window> {
        self.video_pins.iter().find_map(|p| if &p.hud == w { Some(p.screen.clone()) } else if &p.screen == w { Some(p.hud.clone()) } else { None })
    }

    /// Acha os pares novos, larga os que fecharam e põe os controles no lugar.
    /// A cada quadro (antes de desenhar) e a cada movimento do mouse.
    pub fn pin_video_huds(&mut self) {
        let mapped: Vec<Window> = self.space.elements().cloned().collect();
        // Largar os pares cuja imagem ou controles não existem mais.
        let mut gone = Vec::new();
        self.video_pins.retain(|p| {
            let ok = p.screen.alive() && p.hud.alive();
            if !ok && p.hud.alive() {
                gone.push((p.hud.clone(), p.home, p.home_w));
            }
            ok
        });
        for (hud, home, home_w) in gone {
            // Os controles voltam a ser uma janela solta, onde estavam e da largura de antes.
            if let Some(t) = hud.toplevel() {
                let h = hud.geometry().size.h;
                if hud.geometry().size.w != home_w && h > 0 {
                    t.with_pending_state(|st| st.size = Some(Size::from((home_w, h))));
                    t.send_pending_configure();
                }
            }
            let loc = home.or_else(|| self.primary().and_then(|o| self.space.output_geometry(o)).map(|r| r.loc + Point::from((r.size.w / 3, r.size.h / 3))));
            if let Some(loc) = loc {
                if self.space.elements().any(|e| e == &hud) {
                    self.space.map_element(hud, loc, false);
                }
            }
            self.dirty = true;
        }
        // Pares novos: cada imagem com os controles do processo que a abriu.
        for screen in mapped.iter().filter(|w| raw_app_id(w).as_deref() == Some(SCREEN_ID)) {
            if self.video_pins.iter().any(|p| &p.screen == screen) {
                continue;
            }
            let owner = self.video_owner_pid(screen);
            let hud = mapped.iter().find(|w| {
                raw_app_id(w).as_deref() == Some(VIDEO_ID)
                    && !is_ssd(w)
                    && w.toplevel().is_some_and(|t| t.parent().is_none())
                    && (owner.is_none() || self.window_pid(w) == owner)
                    && !self.video_pins.iter().any(|p| &p.hud == *w)
            });
            // Só com a imagem e os controles já de tamanho (o mpv às vezes abre uma janela
            // pelo Wayland, desiste e abre outra pelo X11).
            let sized = |w: &Window| w.geometry().size.w > 1 && w.geometry().size.h > 1;
            if let Some(hud) = hud.filter(|h| sized(h) && sized(screen)) {
                let now = Instant::now();
                let home = self.space.element_location(hud);
                let home_w = hud.geometry().size.w;
                self.video_pins.push(Pin { screen: screen.clone(), hud: hud.clone(), last_move: now, created: now, showing: true, fade: (now, 0.0), asked: None, home_w, home });
                self.space.raise_element(hud, false);
                // A imagem já com o teclado (ela abriu agora): ele passa para os controles.
                if self.focused_window().as_ref() == Some(screen) {
                    self.focus_window(Some(screen.clone()));
                }
            }
        }
        if self.video_pins.is_empty() {
            return;
        }
        self.place_video_huds();
        self.start_video_timer();
    }

    /// Os controles visíveis no lugar deles (ou escondidos), e a largura que cabe.
    fn place_video_huds(&mut self) {
        let now = Instant::now();
        let pointer = self.pointer_pos.to_i32_round::<i32>();
        let order: Vec<Window> = self.space.elements().cloned().collect();
        for i in 0..self.video_pins.len() {
            let (screen, hud) = (self.video_pins[i].screen.clone(), self.video_pins[i].hud.clone());
            let Some(geo) = self.space.element_geometry(&screen) else {
                // A imagem minimizada ou noutra mesa: os controles também saem, de uma vez.
                self.video_pins[i].showing = false;
                self.video_pins[i].fade = (now, 0.0);
                self.park_hud(&hud);
                continue;
            };
            let hsize = hud.geometry().size;
            let bar = hsize.h <= BAR_MAX_H;
            // A barra: a largura da imagem menos as margens, entre 340 e 620 pontos.
            if bar {
                let want = Size::from(((geo.size.w - 2 * MARGIN).clamp(340, 620), hsize.h));
                if self.video_pins[i].asked != Some(want) && hsize.w != want.w {
                    self.video_pins[i].asked = Some(want);
                    if let Some(t) = hud.toplevel() {
                        t.with_pending_state(|s| s.size = Some(want));
                        t.send_pending_configure();
                    }
                }
            } else {
                self.video_pins[i].asked = None;
            }
            let target = if bar {
                Point::from((geo.loc.x + (geo.size.w - hsize.w) / 2, geo.loc.y + geo.size.h - hsize.h - MARGIN))
            } else {
                Point::from((geo.loc.x + (geo.size.w - hsize.w) / 2, geo.loc.y + (geo.size.h - hsize.h) / 2))
            };
            let hud_rect = Rectangle::new(target, hsize);
            let visible = self.video_pins[i].alpha(now) > 0.0;
            let buttons = Rectangle::new(geo.loc + Point::from((BUTTONS_INSET, BUTTONS_INSET)), BUTTONS_SIZE.into());
            let in_hud = visible && (hud_rect.contains(pointer) || buttons.contains(pointer));
            let in_video = geo.contains(pointer);
            // Uma janela de outro app por cima do vídeo, onde ficam os controles: eles somem.
            let owner = self.window_pid(&hud);
            let si = order.iter().position(|w| w == &screen).unwrap_or(0);
            let covered = order[si + 1..].iter().any(|w| w != &hud && self.window_pid(w) != owner && self.space.element_geometry(w).is_some_and(|g| g.overlaps(hud_rect)));
            // Tocando: com o mouse em cima deles, mexendo sobre o vídeo e logo que ele abre.
            // Pausado, parado ou vazio: sempre.
            let playing = window_info(&hud).0.ends_with(AUTOHIDE);
            let fresh = now.duration_since(self.video_pins[i].last_move) < SHOW_FOR;
            let opened = now.duration_since(self.video_pins[i].created) < SHOW_FOR;
            let show = !covered && (!playing || in_hud || (fresh && in_video) || opened);
            self.video_pins[i].set_showing(show, now);
            if self.video_pins[i].fading(now) {
                self.dirty = true;
            }
            if self.video_pins[i].alpha(now) > 0.0 {
                let loc = target - hud.geometry().loc;
                if self.space.element_location(&hud) != Some(loc) {
                    self.space.map_element(hud.clone(), loc, false);
                    self.dirty = true;
                }
                // Logo acima da imagem (e acima dela os diálogos dos controles).
                let hi = order.iter().position(|w| w == &hud).unwrap_or(0);
                if hi < si {
                    self.space.raise_element(&hud, false);
                    self.dirty = true;
                }
            } else {
                self.park_hud(&hud);
            }
        }
    }

    /// Os controles sumidos de todo: longe dos monitores (não pegam o mouse).
    fn park_hud(&mut self, hud: &Window) {
        if self.space.element_location(hud) != Some(HIDDEN) && self.space.elements().any(|e| e == hud) {
            self.space.map_element(hud.clone(), HIDDEN, false);
            self.dirty = true;
        }
    }

    /// O mouse mexeu: sobre um vídeo, os controles dele aparecem de novo.
    pub fn video_hud_motion(&mut self, pos: Point<f64, Logical>) {
        if self.video_pins.is_empty() {
            return;
        }
        let p = pos.to_i32_round::<i32>();
        let now = Instant::now();
        for i in 0..self.video_pins.len() {
            let screen = self.video_pins[i].screen.clone();
            if self.space.element_geometry(&screen).is_some_and(|g| g.contains(p)) {
                self.video_pins[i].last_move = now;
            }
        }
        self.place_video_huds();
    }

    /// Enquanto houver controles presos: esmaecendo, um quadro atrás do outro; parados,
    /// de vez em quando, para ver se é hora de escondê-los.
    fn start_video_timer(&mut self) {
        if self.video_timer {
            return;
        }
        self.video_timer = true;
        let _ = self.loop_handle.insert_source(Timer::from_duration(Duration::from_millis(16)), |_, _, data| {
            let st = &mut data.state;
            if st.video_pins.is_empty() {
                st.video_timer = false;
                return TimeoutAction::Drop;
            }
            st.place_video_huds();
            let now = Instant::now();
            let fading = st.video_pins.iter().any(|p| p.fading(now));
            TimeoutAction::ToDuration(Duration::from_millis(if fading { 16 } else { 200 }))
        });
    }

    /// Foco numa imagem ou nos controles: os dois vêm para a frente, os controles por cima.
    pub fn raise_video_pair(&mut self, w: &Window) {
        let Some(p) = self.video_pins.iter().position(|p| &p.screen == w || &p.hud == w) else { return };
        let (screen, hud) = (self.video_pins[p].screen.clone(), self.video_pins[p].hud.clone());
        if &hud == w {
            self.space.raise_element(&screen, false);
        }
        self.space.raise_element(&hud, false);
        self.raise_children(&hud);
        self.video_pins[p].last_move = Instant::now();
    }

    /// Arrastar os controles presos arrasta a imagem (eles vão junto).
    pub fn video_move_target(&self, w: &Window) -> Option<Window> {
        self.video_pins.iter().find(|p| &p.hud == w).map(|p| p.screen.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parent_of_this_process() {
        if std::path::Path::new("/proc/self/stat").exists() {
            assert_eq!(parent_pid(std::process::id()), Some(std::os::unix::process::parent_id()));
        }
    }
}
