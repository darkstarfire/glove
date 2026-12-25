//! The pages of the editor for the keyboard as a whole: its lights, the settings of its
//! firmware and the test of the keys.

use std::collections::HashSet;
use std::time::{Duration, Instant};

use glove_keyboard::lights::{Color, Lights};
use glove_keyboard::settings::{setting, Kind as Shape, Setting};
use glove_ui::paint::draw::rgba;

use super::extras::Mode;
use super::*;

/// The lights while they are chosen: shown at once, kept when the mouse is let go.
#[derive(Default)]
pub(super) struct Choosing {
    pub lights: Option<Lights>,
    shown: Option<Instant>,
}

const SHOW_EVERY: Duration = Duration::from_millis(40);

/// The test of the keys: what was seen stays until another one starts.
#[derive(Default)]
pub(super) struct Testing {
    pub id: String,
    /// Between the button and the answer that it is over.
    pub live: bool,
    pub pressed: HashSet<Part>,
    pub seen: HashSet<Part>,
}

/// A number being typed: whose, the text and who had the keyboard.
pub(super) struct Typing {
    id: u16,
    text: String,
    focus: Option<u64>,
}

/// The effects of the lights behind the case, by the numbers of the firmware.
fn glow_name(n: u16) -> String {
    match n {
        0 => tr!("Desligadas").into(),
        1 => tr!("Cor fixa").into(),
        2..=5 => tr!("Respirar {}", n - 1),
        6..=8 => tr!("Todas as cores {}", n - 5),
        9..=14 => tr!("Arco-íris girando {}", n - 8),
        15..=20 => tr!("Cobrinha {}", n - 14),
        21..=23 => tr!("Vai e vem {}", n - 20),
        24 => tr!("Natal").into(),
        25..=34 => tr!("Degradê {}", n - 24),
        35 => tr!("Vermelho, verde e azul").into(),
        36 => tr!("Alternando").into(),
        37..=42 => tr!("Cintilar {}", n - 36),
        _ => tr!("Efeito {}", n),
    }
}
const GLOWS: u16 = 43;

/// The effects of the light of each key, by the numbers of the protocol.
fn matrix_name(n: u16) -> String {
    match n {
        0 => tr!("Desligadas"),
        1 => tr!("Comandadas por um programa"),
        2 => tr!("Cor fixa"),
        3 => tr!("Letras e modificadores"),
        4 => tr!("Degradê de cima para baixo"),
        5 => tr!("Degradê da esquerda para a direita"),
        6 => tr!("Respirar"),
        7 => tr!("Faixa mais clara"),
        8 => tr!("Faixa mais forte"),
        9 => tr!("Cata-vento mais claro"),
        10 => tr!("Cata-vento mais forte"),
        11 => tr!("Espiral mais clara"),
        12 => tr!("Espiral mais forte"),
        13 => tr!("Todas as cores"),
        14 => tr!("Cores da esquerda para a direita"),
        15 => tr!("Cores de cima para baixo"),
        16 => tr!("Arco-íris em seta"),
        17 => tr!("Cores de fora para dentro"),
        18 => tr!("Cores de fora para dois centros"),
        19 => tr!("Cores em cata-vento"),
        20 => tr!("Cores em espiral"),
        21 => tr!("Farol de duas cores"),
        22 => tr!("Farol arco-íris"),
        23 => tr!("Cata-ventos arco-íris"),
        24 => tr!("Gotas"),
        25 => tr!("Gotas coloridas"),
        26 => tr!("Cor que respira"),
        27 => tr!("Cor em pêndulo"),
        28 => tr!("Cor em onda"),
        29 => tr!("Mapa de calor do que se digita"),
        30 => tr!("Chuva digital"),
        31 => tr!("Acender ao tocar"),
        32 => tr!("Mudar de cor ao tocar"),
        33 => tr!("Mancha ao tocar"),
        34 => tr!("Manchas ao tocar"),
        35 => tr!("Cruz ao tocar"),
        36 => tr!("Cruzes ao tocar"),
        37 => tr!("Linhas ao tocar"),
        38 => tr!("Muitas linhas ao tocar"),
        39 => tr!("Respingo"),
        40 => tr!("Respingos"),
        41 => tr!("Respingo de uma cor"),
        42 => tr!("Respingos de uma cor"),
        43 => tr!("Chuva de pontos"),
        44 => tr!("Fractal"),
        _ => return tr!("Efeito {}", n),
    }
    .into()
}

/// The settings by subject. One that is not here is not shown.
fn subjects() -> [(&'static str, &'static [u16]); 8] {
    [
        (tr!("Tocar e segurar"), &[7, 22, 23, 26, 24, 25, 27]),
        (tr!("Camadas"), &[20]),
        (tr!("Só para a próxima tecla"), &[5, 6]),
        (tr!("Combinações"), &[2]),
        (tr!("Shift automático"), &[3, 4]),
        (tr!("Trocas de teclas"), &[21]),
        (tr!("Esc com acento grave"), &[1]),
        (tr!("Mouse pelo teclado"), &[9, 10, 11, 12, 13, 14, 15, 16, 17]),
    ]
}
/// These go with the last subject that has something: how keys are sent.
const SENDING: [u16; 2] = [18, 19];

fn setting_name(id: u16) -> &'static str {
    match id {
        2 => tr!("Tempo para apertar as teclas juntas"),
        4 => tr!("Tempo segurando para sair maiúscula"),
        5 => tr!("Toques para ficar ligada (0: nunca)"),
        6 => tr!("Tempo de espera pela próxima tecla (0: sem limite)"),
        7 => tr!("Tempo para contar como segurar"),
        9 => tr!("Espera antes de o ponteiro repetir"),
        10 => tr!("Intervalo entre os movimentos"),
        11 => tr!("Tamanho do passo"),
        12 => tr!("Velocidade máxima"),
        13 => tr!("Passos até a velocidade máxima"),
        14 => tr!("Espera antes de a rolagem repetir"),
        15 => tr!("Intervalo entre as rolagens"),
        16 => tr!("Velocidade máxima da rolagem"),
        17 => tr!("Passos até a velocidade máxima da rolagem"),
        18 => tr!("Quanto dura um toque mandado pelo teclado"),
        19 => tr!("Quanto dura o toque do Caps Lock"),
        20 => tr!("Toques para a camada ficar ligada"),
        22 => tr!("Segurar vale se outra tecla for tocada inteira nesse tempo"),
        23 => tr!("Segurar vale assim que outra tecla for apertada"),
        24 => tr!("Segurar sem apertar outra tecla conta como toque"),
        25 => tr!("Tempo para tocar de novo e repetir a tecla"),
        26 => tr!("Segurar só vale com uma tecla da outra mão"),
        27 => tr!("Digitando rápido, sempre toque, até (0: desligado)"),
        _ => "",
    }
}

fn bit_names(id: u16) -> &'static [&'static str] {
    // The texts are taken in the language of the moment, once for each program.
    static ESC: std::sync::OnceLock<Vec<&'static str>> = std::sync::OnceLock::new();
    static SHIFT: std::sync::OnceLock<Vec<&'static str>> = std::sync::OnceLock::new();
    static SWAPS: std::sync::OnceLock<Vec<&'static str>> = std::sync::OnceLock::new();
    match id {
        1 => ESC.get_or_init(|| vec![tr!("Com Alt, sempre Esc"), tr!("Com Ctrl, sempre Esc"), tr!("Com Super, sempre Esc"), tr!("Com Shift, sempre Esc")]),
        3 => SHIFT.get_or_init(|| {
            vec![
                tr!("Segurar uma tecla faz a maiúscula"),
                tr!("Também com modificadores"),
                tr!("Menos nos símbolos"),
                tr!("Menos nos números"),
                tr!("Menos nas letras"),
                tr!("Repetir ao tocar e segurar"),
                tr!("Não repetir ao continuar segurando"),
            ]
        }),
        21 => SWAPS.get_or_init(|| {
            vec![
                tr!("Trocar Caps Lock e Ctrl esquerdo"),
                tr!("Caps Lock vira Ctrl"),
                tr!("Trocar Alt e Super esquerdos"),
                tr!("Trocar Alt e Super direitos"),
                tr!("Desligar as teclas Super"),
                tr!("Trocar acento grave e Esc"),
                tr!("Trocar barra invertida e Backspace"),
                tr!("Muitas teclas ao mesmo tempo (NKRO)"),
                tr!("Trocar Ctrl e Super esquerdos"),
                tr!("Trocar Ctrl e Super direitos"),
            ]
        }),
        _ => &[],
    }
}

fn step(s: &Setting) -> (u32, u32, u32) {
    match s.kind {
        Shape::Time(a, b) => (a, b, if b > 10_000 { 500 } else { 5 }),
        Shape::Number(a, b) => (a, b, 1),
        _ => (0, 1, 1),
    }
}

/// The colors, brightest and fastest of a colored light.
struct Limits {
    speed: u8,
    brightness: u8,
}

fn color_controls(ui: &mut Ui, c: &mut Color, max: &Limits) -> bool {
    let was = *c;
    let line = |ui: &mut Ui, name: &str, v: &mut u8, top: u8| {
        ui.form_row(name, 140.0, |ui| {
            let mut f = *v as f32;
            if ui.slider(&mut f, 0.0, top as f32, 300.0) {
                *v = f.round() as u8;
            }
        });
        ui.space(4.0);
    };
    if c.effect != 0 {
        let (x, y) = ui.cursor();
        let (r, g, b) = glove_ui::hsv_to_rgb(c.hue as f32 * 360.0 / 256.0, c.saturation as f32 / 255.0, 1.0);
        let well = Rect::new(x + 148.0, y, 284.0, 20.0);
        let border = ui.theme.control_border;
        glove_ui::paint::draw::true_colors(ui.c, |cv| {
            cv.fill(rrect(well.x, well.y, well.w, well.h, 5.0), &solid(rgba(r, g, b, 255)));
            cv.stroke(rrect(well.x + 0.5, well.y + 0.5, well.w - 1.0, well.h - 1.0, 5.0), &solid(border), 1.0);
        });
        ui.space(28.0);
        line(ui, tr!("Cor"), &mut c.hue, 255);
        line(ui, tr!("Saturação"), &mut c.saturation, 255);
        line(ui, tr!("Brilho"), &mut c.brightness, max.brightness);
        line(ui, tr!("Velocidade do efeito"), &mut c.speed, max.speed);
    }
    *c != was
}

impl Keyboards {
    pub(super) fn lights_page(&mut self, ui: &mut Ui, state: &State, r: Rect) {
        let mut l = self.choosing.lights.unwrap_or(state.lights);
        let was = l;
        let both = l.glow.is_some() && l.matrix.is_some();
        let on_glow = l.matrix.is_none() || (both && self.glow_open);
        let color = if on_glow { &mut l.glow } else { &mut l.matrix };
        let mut form = r;
        if let Some(c) = color {
            let mut effects: Vec<(u16, String)> = if !on_glow {
                state.effects.iter().filter(|n| **n != 1).map(|n| (*n, matrix_name(*n))).collect()
            } else if state.definition.lights.effects.is_empty() {
                (0..GLOWS).map(|n| (n, glow_name(n))).collect()
            } else {
                state.definition.lights.effects.iter().map(|(t, n)| (*n as u16, t.clone())).collect()
            };
            if !effects.iter().any(|e| e.0 == c.effect) {
                effects.push((c.effect, if on_glow { glow_name(c.effect) } else { matrix_name(c.effect) }));
            }
            let mut sel = effects.iter().position(|e| e.0 == c.effect);
            let names: Vec<String> = effects.iter().map(|e| e.1.clone()).collect();
            ui.push_id(if on_glow { "glow" } else { "matrix" }, |ui| {
                ui.area(Rect::new(r.x, r.y, 290.0, r.h), |ui| {
                    ui.list(&mut sel, &names, 290.0, r.h);
                });
            });
            if let Some(i) = sel {
                c.effect = effects[i].0;
            }
            form = Rect::new(r.x + 314.0, r.y, r.w - 314.0, r.h);
        }
        let mut go = None;
        ui.area(form, |ui| {
            if both {
                go = ui.segmented_text(&[tr!("Luz das teclas"), tr!("Luzes do gabinete")], Some(on_glow as usize));
                ui.space(12.0);
            }
            if let Some(c) = if on_glow { &mut l.glow } else { &mut l.matrix } {
                ui.heading(if on_glow { tr!("Luzes do gabinete") } else { tr!("Luz das teclas") });
                let max = if on_glow { Limits { speed: 3, brightness: 255 } } else { Limits { speed: 255, brightness: state.brightest.max(1) } };
                color_controls(ui, c, &max);
                ui.space(16.0);
            }
            if let Some(b) = &mut l.back {
                ui.heading(tr!("Luz de fundo"));
                ui.form_row(tr!("Brilho"), 140.0, |ui| {
                    let mut f = b.level as f32;
                    if ui.slider(&mut f, 0.0, 255.0, 300.0) {
                        b.level = f.round() as u8;
                    }
                });
                ui.form_row("", 140.0, |ui| {
                    ui.checkbox(&mut b.breathing, tr!("Respirar"));
                });
            }
        });
        if let Some(i) = go {
            self.glow_open = i == 1;
            ui.redraw = true;
        }
        if l != was {
            self.status = None;
            self.choosing.lights = Some(l);
            // As it is moved, only seen; the last one goes when the mouse is let go.
            if ui.mouse_down()
                && self.choosing.shown.is_none_or(|t| t.elapsed() >= SHOW_EVERY)
                && let (Some(w), Some(b)) = (&self.worker, self.board())
            {
                w.show(&b.dev.id, l);
                self.choosing.shown = Some(Instant::now());
            }
            ui.redraw = true;
        }
        if !ui.mouse_down()
            && self.idle()
            && let Some(l) = self.choosing.lights
        {
            self.send(vec![Change::Lights(l)], Why::Edit);
        }
    }

    /// Nothing is being done in the keyboard.
    pub(super) fn idle(&self) -> bool {
        self.sent.is_none() && !self.testing.live
    }

    pub(super) fn settings_page(&mut self, ui: &mut Ui, state: &State, r: Rect) {
        let has = |id: &u16| state.setting(*id).is_some();
        let mut groups: Vec<(&str, Vec<u16>)> = subjects().into_iter().map(|(n, ids)| (n, ids.iter().copied().filter(has).collect())).collect();
        groups.push((tr!("Envio das teclas"), SENDING.into_iter().filter(has).collect()));
        groups.retain(|g: &(&str, Vec<u16>)| !g.1.is_empty());
        let names: Vec<String> = groups.iter().map(|g| g.0.to_string()).collect();
        self.entry_list(ui, Rect::new(r.x, r.y, 250.0, r.h - 40.0), &names);
        let mut reset = false;
        ui.area(Rect::new(r.x, r.y + r.h - 28.0, 250.0, 28.0), |ui| reset = ui.button(tr!("Voltar Todos ao Padrão")));
        let at = (*self.at()).min(groups.len() - 1);
        let form = Rect::new(r.x + 274.0, r.y, r.w - 274.0, r.h);
        let mut typing = self.typing.take();
        // A field left with a new number keeps it.
        let mut set = typing.take_if(|t| t.focus.is_some() && ui.focus_token() != t.focus).and_then(|t| typed(&t));
        let name_w = form.w - 210.0;
        let mut y = form.y;
        for id in &groups[at].1 {
            let (Some(s), Some(v)) = (setting(*id), state.setting(*id)) else { continue };
            ui.push_id(s.name, |ui| match s.kind {
                Shape::Toggle | Shape::Bits(_) => {
                    let one = [setting_name(*id)];
                    let names = if s.kind == Shape::Toggle { &one[..] } else { bit_names(*id) };
                    for (bit, name) in names.iter().enumerate() {
                        ui.area(Rect::new(form.x, y, form.w, 26.0), |ui| {
                            let mut on = v & 1 << bit != 0;
                            if ui.checkbox(&mut on, name) {
                                set = Some((*id, v ^ 1 << bit));
                            }
                        });
                        y += 30.0;
                    }
                }
                Shape::Number(..) | Shape::Time(..) => {
                    let (min, max, by) = step(s);
                    let t = ui.fonts.ellipsize(setting_name(*id), 13.0, false, name_w - 10.0);
                    ui.fonts.draw(ui.c, &t, form.x, y + 18.0, 13.0, false, ui.theme.text);
                    ui.tooltip_if_cut(Rect::new(form.x, y, name_w, 26.0), setting_name(*id), 13.0, false, name_w - 10.0);
                    let x = form.x + name_w;
                    let button = |ui: &mut Ui, x: f32, t: &str| cap(ui, Rect::new(x, y, 26.0, 26.0), Turn::default(), &Label { main: t.into(), ..Default::default() }, Look::Plain, 0.9, false);
                    if button(ui, x, "−") {
                        set = Some((*id, v.saturating_sub(by).max(min)));
                    }
                    let mine = typing.as_ref().filter(|t| t.id == *id);
                    let mut text = mine.map_or_else(|| v.to_string(), |t| t.text.clone());
                    let (changed, enter) = ui.text_field_in(Rect::new(x + 32.0, y + 1.0, 64.0, 24.0), &mut text, false);
                    if changed {
                        typing = Some(Typing { id: *id, text, focus: ui.focus_token() });
                    }
                    if enter {
                        set = typing.take().filter(|t| t.id == *id).and_then(|t| typed(&t)).or(set);
                    }
                    if button(ui, x + 102.0, "+") {
                        set = Some((*id, (v + by).min(max)));
                    }
                    if matches!(s.kind, Shape::Time(..)) {
                        ui.fonts.draw(ui.c, "ms", x + 138.0, y + 18.0, 12.0, false, ui.theme.text_dim);
                    }
                    y += 34.0;
                }
            });
        }
        self.typing = typing;
        if reset {
            self.typing = None;
            self.send(vec![Change::ResetSettings], Why::Edit);
        } else if let Some((id, v)) = set.filter(|(id, v)| state.setting(*id) != Some(*v)) {
            self.status = None;
            self.send(vec![Change::Settings(vec![(id, v)])], Why::Edit);
            ui.redraw = true;
        }
    }

    pub(super) fn start_test(&mut self) {
        if !self.idle() {
            return;
        }
        let Some(id) = self.board().map(|b| b.dev.id.clone()) else { return };
        if let Some(w) = &self.worker {
            w.test(&id);
            self.status = None;
            self.testing = Testing { id, live: true, ..Default::default() };
        }
    }

    /// Ends a test, or an unlock, that nobody sees any more.
    pub(super) fn stop(&mut self) {
        if (self.testing.live || self.unlocking.is_some())
            && let Some(w) = &self.worker
        {
            w.cancel();
        }
    }

    pub(super) fn test_page(&mut self, ui: &mut Ui, state: &State, r: Rect) {
        let live = self.testing.live;
        if live {
            // What is typed is for the drawing.
            ui.drop_focus();
        }
        self.drawing(ui, state, Rect::new(r.x, r.y, r.w, r.h - 130.0));
        let all = state.definition.visible(state.options).filter(|k| matches!(k.what, Part::Key { .. })).count();
        let seen = self.testing.seen.len();
        let mut go = false;
        ui.area(Rect::new(r.x + 20.0, r.y + r.h - 116.0, r.w - 40.0, 116.0), |ui| {
            ui.paragraph(&if live && seen == all {
                tr!("Todas as {} teclas funcionam.", all)
            } else if live {
                tr!("Aperte cada tecla: ela acende no desenho e fica marcada. {} de {} testadas.", seen, all)
            } else if seen > 0 {
                tr!("Teste terminado: {} de {} teclas responderam. As sem marca não foram apertadas ou não funcionam.", seen, all)
            } else {
                tr!("Mostra no desenho cada tecla que você aperta. Para começar, o teclado pede para segurar as teclas de desbloqueio; ao terminar, ele é bloqueado de novo.").to_string()
            });
            if live {
                ui.small_wrapped(tr!("Os atalhos do sistema continuam valendo durante o teste. Sem apertar nada por 2 minutos, ele termina sozinho."));
            }
            ui.space(6.0);
            go = if live { ui.button(tr!("Terminar o Teste")) } else { ui.default_button(tr!("Começar o Teste")) };
        });
        if go {
            if live { self.stop() } else { self.start_test() }
            ui.redraw = true;
        }
    }

    /// The editor was closed: nothing is left waiting in the keyboard.
    pub fn closed(&mut self) {
        self.stop();
    }
}

/// The number typed, if it can be one.
fn typed(t: &Typing) -> Option<(u16, u32)> {
    let s = setting(t.id)?;
    let (min, max, _) = step(s);
    Some((t.id, t.text.trim().parse::<u32>().ok()?.clamp(min, max)))
}

/// The pages of this file that the keyboard has something for.
pub(super) fn pages(state: &State) -> Vec<(Mode, &'static str)> {
    let mut v = Vec::new();
    if !state.lights.is_none() {
        v.push((Mode::Lights, tr!("Luzes")));
    }
    if !state.settings.is_empty() {
        v.push((Mode::Settings, tr!("Ajustes")));
    }
    if state.can_test() && !state.unlock_keys.is_empty() {
        v.push((Mode::Test, tr!("Teste")));
    }
    v
}
