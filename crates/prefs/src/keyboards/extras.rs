//! The pages of the editor for what a keyboard has besides the keys: macros, and keys with
//! more than one use. The palette below fills the place chosen in them.

use glove_keyboard::extras::{encode_all, Entry, Macro, Step, HIDDEN_MODS, LAYERS, MAX_PAUSE, MODS, NOT_MODS, OPTIONS, OVERRIDE_ON, OVERRIDE_USUAL, REPEAT_MODS, REPEAT_ON, REPEAT_OPTIONS};
use glove_keyboard::legend::Piece;

use super::*;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Mode {
    #[default]
    Keys,
    Macros,
    Entries(Kind),
    Lights,
    Settings,
    Test,
}

/// What a line of a macro does (the order of the popup).
const WRITE: usize = 0;
const TAP: usize = 1;
const DOWN: usize = 2;
const UP: usize = 3;
const WAIT: usize = 4;

/// A line of a macro while it is edited.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Line {
    pub what: usize,
    /// The text, or the milliseconds.
    pub text: String,
    pub code: Code,
    /// Something this program does not know: it can only be taken out.
    raw: Option<Step>,
}

impl Line {
    pub fn new(what: usize) -> Self {
        Self { what, text: if what == WAIT { "500".into() } else { String::new() }, code: NONE, raw: None }
    }

    fn of(p: Piece) -> Self {
        let mut l = Line::new(WRITE);
        match p {
            Piece::Text(t) => l.text = t,
            Piece::Step(Step::Tap(c)) => (l.what, l.code) = (TAP, c),
            Piece::Step(Step::Down(c)) => (l.what, l.code) = (DOWN, c),
            Piece::Step(Step::Up(c)) => (l.what, l.code) = (UP, c),
            Piece::Step(Step::Pause(ms)) => (l.what, l.text) = (WAIT, ms.to_string()),
            Piece::Step(s) => l.raw = Some(s),
        }
        l
    }

    fn steps(&self, legends: &Legends, state: &State) -> Result<Vec<Step>, String> {
        if let Some(s) = &self.raw {
            return Ok(vec![s.clone()]);
        }
        if self.what == WRITE {
            return legends.type_out(&self.text).map_err(|c| tr!("nenhuma tecla do layout em uso escreve “{}”", c));
        }
        if self.what == WAIT {
            return match self.text.trim().parse::<u16>() {
                Ok(ms) if ms <= MAX_PAUSE => Ok(vec![Step::Pause(ms)]),
                _ => Err(tr!("a espera vai de 0 a {} milissegundos", MAX_PAUSE)),
            };
        }
        if self.code == NONE || self.code.encode(state.proto()).is_none() {
            return Err(tr!("falta escolher a tecla").into());
        }
        Ok(vec![match self.what {
            DOWN => Step::Down(self.code),
            UP => Step::Up(self.code),
            _ => Step::Tap(self.code),
        }])
    }
}

/// The macros being edited: they only go to the keyboard when asked, all together, because
/// it has to be unlocked for that.
pub(super) struct Draft {
    uid: u64,
    layout: (String, String),
    /// The ones in the keyboard, as they were read.
    base: Vec<Macro>,
    saved: Vec<Vec<Line>>,
    pub lines: Vec<Vec<Line>>,
}

impl Draft {
    pub fn changed(&self, i: usize) -> bool {
        self.lines[i] != self.saved[i]
    }

    pub fn dirty(&self) -> bool {
        self.lines != self.saved
    }

    /// The macros to write; or the first one that cannot be, and why.
    pub fn macros(&self, legends: &Legends, state: &State) -> Result<Vec<Macro>, String> {
        let mut out = Vec::new();
        for (i, lines) in self.lines.iter().enumerate() {
            // One not touched goes back byte by byte.
            if !self.changed(i) {
                out.push(self.base[i].clone());
                continue;
            }
            let mut m = Macro::new();
            for l in lines {
                m.extend(l.steps(legends, state).map_err(|e| tr!("Macro M{}: {}.", i, e))?);
            }
            out.push(m);
        }
        Ok(out)
    }
}

fn used(m: &[Macro], state: &State) -> Option<usize> {
    encode_all(m, state.proto()).map(|b| b.len())
}

/// The text of a code in a list.
fn short(l: &Legends, c: Code) -> String {
    let t = l.label(c);
    let main = if t.main == "␣" { tr!("Espaço").to_string() } else { t.main };
    match (&c, t.hold.is_empty()) {
        (Code::Mods { .. }, _) if !t.shift.is_empty() => format!("{}+{main}", t.shift),
        (_, true) => main,
        _ => format!("{main}/{}", t.hold),
    }
}

const MOD_NAMES: [&str; 4] = ["Ctrl", "Shift", "Alt", "Super"];

fn mods_text(m: u16) -> String {
    (0..4).filter(|i| m & 0x11 << i != 0).map(|i| MOD_NAMES[i]).collect::<Vec<_>>().join("+")
}

fn summary(l: &Legends, e: &Entry) -> String {
    if e.is_empty() {
        return "—".into();
    }
    let s = |c: &Code| if *c == NONE { "—".to_string() } else { short(l, *c) };
    let some = |c: &[Code], sep: &str| c.iter().filter(|c| **c != NONE).map(&s).collect::<Vec<_>>().join(sep);
    match e.kind {
        Kind::Dance => some(&e.codes, " · "),
        Kind::Combo => format!("{} → {}", some(&e.codes[..4], " + "), s(&e.codes[4])),
        Kind::Override | Kind::Repeat => {
            let m = mods_text(e.numbers[if e.kind == Kind::Override { MODS } else { REPEAT_MODS }]);
            format!("{m}{}{} → {}", if m.is_empty() { "" } else { "+" }, s(&e.codes[0]), s(&e.codes[1]))
        }
    }
}

/// A place for a key, with its name above.
fn place(ui: &mut Ui, legends: &Legends, x: f32, y: f32, name: &str, code: Code, selected: bool) -> bool {
    let t = ui.fonts.ellipsize(name, 11.0, false, 104.0);
    ui.fonts.draw(ui.c, &t, x, y + 11.0, 11.0, false, ui.theme.text_dim);
    let r = Rect::new(x, y + 17.0, 64.0, 44.0);
    let look = if selected { Look::Selected } else { Look::Plain };
    let clicked = cap(ui, r, Turn::default(), &legends.label(code), look, 0.95, false);
    ui.tooltip(r, &describe(code));
    clicked
}

/// Small keys that turn on and off, one for each bit.
fn bits(ui: &mut Ui, x: f32, y: f32, name: &str, labels: &[String], value: &mut u16) -> bool {
    let room = 150.0;
    let t = ui.fonts.ellipsize(name, 12.0, false, room - 8.0);
    ui.fonts.draw(ui.c, &t, x, y + 16.0, 12.0, false, ui.theme.text);
    ui.tooltip_if_cut(Rect::new(x, y, room, 24.0), name, 12.0, false, room - 8.0);
    let w = 56.0;
    let mut changed = false;
    for (i, l) in labels.iter().enumerate() {
        let on = *value & 1 << i != 0;
        let r = Rect::new(x + room + i as f32 * w, y, w - 3.0, 24.0);
        if cap(ui, r, Turn::default(), &Label { main: l.clone(), ..Default::default() }, if on { Look::Selected } else { Look::Plain }, 0.8, false) {
            *value ^= 1 << i;
            changed = true;
        }
    }
    changed
}

/// The four of the left and the four of the right.
fn mod_labels() -> Vec<String> {
    (0..8).map(|i| if i < 4 { MOD_NAMES[i].to_string() } else { tr!("{} dir.", MOD_NAMES[i - 4]) }).collect()
}

impl Keyboards {
    pub(super) fn modes(state: &State) -> Vec<(Mode, &'static str)> {
        let mut v = vec![(Mode::Keys, tr!("Teclas"))];
        if !state.macros.is_empty() {
            v.push((Mode::Macros, tr!("Macros")));
        }
        let names = [tr!("Toques"), tr!("Combinações"), tr!("Substituições"), tr!("Repetição")];
        v.extend(KINDS.into_iter().zip(names).filter(|(k, _)| !state.entries(*k).is_empty()).map(|(k, n)| (Mode::Entries(k), n)));
        v.extend(firmware::pages(state));
        v
    }

    /// Goes to a page; the place chosen in the other one is forgotten.
    pub(super) fn go(&mut self, mode: Mode) {
        if self.mode != mode {
            // The test only goes on where it is seen.
            if self.mode == Mode::Test {
                self.stop();
            }
            (self.mode, self.field, self.form_scroll) = (mode, None, 0.0);
            self.typing = None;
            self.status = None;
        }
    }

    pub(super) fn at(&mut self) -> &mut usize {
        &mut self.at[match self.mode {
            Mode::Entries(k) => k.index(),
            Mode::Settings => 5,
            _ => 4,
        }]
    }

    /// The code in the place chosen, whatever the page.
    pub(super) fn chosen(&mut self, state: &State) -> Option<Code> {
        if self.mode == Mode::Keys {
            return self.selected.and_then(|p| state.code(self.layer, p));
        }
        let (field, at) = (self.field?, *self.at());
        match self.mode {
            Mode::Entries(k) => state.entries(k).get(at)?.codes.get(field).copied(),
            _ => self.draft.as_ref()?.lines.get(at)?.get(field).map(|l| l.code),
        }
    }

    /// Puts a code in the place chosen.
    pub(super) fn put(&mut self, state: &State, code: Code) {
        let at = *self.at();
        match (self.mode, self.field, self.selected) {
            (Mode::Keys, _, Some(part)) => self.send(vec![Change::Key { layer: self.layer, part, code }], Why::Edit),
            (Mode::Entries(k), Some(f), _) => {
                let Some(mut e) = state.entries(k).get(at).cloned() else { return };
                if e.is_empty() {
                    // A new one starts the usual way.
                    match k {
                        Kind::Dance if e.numbers[0] == 0 => e.numbers[0] = 200,
                        Kind::Override if e.numbers[LAYERS] == 0 => (e.numbers[LAYERS], e.numbers[OPTIONS]) = (0xFFFF, OVERRIDE_ON | OVERRIDE_USUAL),
                        Kind::Repeat if e.numbers[REPEAT_OPTIONS] == 0 => e.numbers[REPEAT_OPTIONS] = REPEAT_ON,
                        _ => {}
                    }
                }
                e.codes[f] = code;
                self.send(vec![Change::Entry { index: at as u8, entry: e }], Why::Edit);
            }
            (Mode::Macros, Some(f), _) => {
                if let Some(l) = self.draft.as_mut().and_then(|d| d.lines.get_mut(at)).and_then(|m| m.get_mut(f)) {
                    l.code = code;
                }
            }
            _ => self.status = Some((if self.mode == Mode::Keys { tr!("Escolha primeiro uma tecla no desenho do teclado.") } else { tr!("Escolha primeiro o lugar que a tecla deve ocupar.") }.into(), false)),
        }
    }

    /// The draft follows the keyboard and the layout, but keeps what was being edited.
    pub(super) fn follow(&mut self, state: &State) {
        let Some((layout, legends)) = &self.legends else { return };
        if self.draft.as_ref().is_some_and(|d| d.uid == state.uid && d.base == state.macros && d.layout == *layout) {
            return;
        }
        let saved: Vec<Vec<Line>> = state.macros.iter().map(|m| legends.read_back(m).into_iter().map(Line::of).collect()).collect();
        let mut lines = saved.clone();
        if let Some(old) = self.draft.take().filter(|d| d.uid == state.uid && d.lines.len() == lines.len()) {
            for (i, l) in lines.iter_mut().enumerate() {
                if old.changed(i) {
                    *l = old.lines[i].clone();
                }
            }
        }
        self.draft = Some(Draft { uid: state.uid, layout: layout.clone(), base: state.macros.clone(), saved, lines });
    }

    pub(super) fn entry_list(&mut self, ui: &mut Ui, r: Rect, rows: &[String]) {
        let mut sel = Some(*self.at());
        ui.area(r, |ui| {
            ui.list(&mut sel, rows, r.w, r.h);
        });
        if let Some(i) = sel.filter(|i| *i != *self.at()) {
            *self.at() = i;
            (self.field, self.form_scroll) = (None, 0.0);
            self.status = None;
            ui.drop_focus();
            ui.redraw = true;
        }
    }

    pub(super) fn entry_page(&mut self, ui: &mut Ui, state: &State, kind: Kind, r: Rect) {
        let legends = self.legends();
        let all = state.entries(kind);
        *self.at() = (*self.at()).min(all.len().saturating_sub(1));
        let rows: Vec<String> = all.iter().enumerate().map(|(i, e)| if kind == Kind::Dance { format!("TD{i}  {}", summary(&legends, e)) } else { format!("{}  {}", i + 1, summary(&legends, e)) }).collect();
        self.entry_list(ui, Rect::new(r.x, r.y, 250.0, r.h), &rows);
        let i = *self.at();
        let Some(old) = all.get(i) else { return };
        let mut e = old.clone();
        let form = Rect::new(r.x + 270.0, r.y, r.w - 270.0, r.h);
        let mut scroll = self.form_scroll;
        let field = self.field;
        let mut pick = None;
        let content = match kind {
            Kind::Override => 330.0,
            Kind::Repeat => 220.0,
            _ => 170.0,
        };
        ui.push_id(&format!("{kind:?}{i}"), |ui| {
            ui.scroll_view(form, &mut scroll, content, |ui| {
                let (x, y) = ui.cursor();
                let names: &[&str] = match kind {
                    Kind::Dance => &[tr!("Um toque"), tr!("Segurar"), tr!("Dois toques"), tr!("Tocar e segurar")],
                    Kind::Combo => &[tr!("Tecla 1"), tr!("Tecla 2"), tr!("Tecla 3"), tr!("Tecla 4"), tr!("Resultado")],
                    Kind::Override => &[tr!("Esta tecla"), tr!("vira")],
                    Kind::Repeat => &[tr!("Depois desta"), tr!("faz esta")],
                };
                for (f, n) in names.iter().enumerate() {
                    if place(ui, &legends, x + f as f32 * 112.0, y, n, e.codes[f], field == Some(f)) {
                        pick = Some(f);
                    }
                }
                if !old.is_empty() {
                    ui.area(Rect::new(x + form.w - 110.0, y + 26.0, 90.0, 28.0), |ui| {
                        if ui.small_button(tr!("Esvaziar")) {
                            e = Entry::empty(kind);
                        }
                    });
                }
                let y = y + 76.0;
                let area = |h: f32| Rect::new(x, y + h, form.w - 20.0, 30.0);
                match kind {
                    Kind::Dance => {
                        ui.area(area(0.0), |ui| {
                            ui.form_row(tr!("Tempo para decidir"), 150.0, |ui| {
                                let mut ms = vec![0u16, 100, 125, 150, 175, 200, 225, 250, 300, 350, 400, 500, 700, 1000];
                                if !ms.contains(&e.numbers[0]) {
                                    ms.push(e.numbers[0]);
                                    ms.sort();
                                }
                                let mut n = ms.iter().position(|m| *m == e.numbers[0]).unwrap_or(0);
                                let names: Vec<String> = ms.iter().map(|m| if *m == 0 { tr!("O do teclado").to_string() } else { format!("{m} ms") }).collect();
                                if ui.popup(&mut n, &names, 150.0) {
                                    e.numbers[0] = ms[n];
                                }
                            });
                        });
                        ui.area(area(34.0), |ui| ui.small_wrapped(&tr!("Para usar, ponha TD{} numa tecla: está no grupo “Macros e Toques”, na página Teclas.", i)));
                    }
                    Kind::Combo => ui.area(area(0.0), |ui| ui.small_wrapped(tr!("Apertar as teclas juntas faz o resultado. Escolha as mesmas teclas que estão no desenho; de duas a quatro."))),
                    Kind::Override => {
                        let mods = mod_labels();
                        bits(ui, x, y, tr!("Quando segurar"), &mods, &mut e.numbers[MODS]);
                        bits(ui, x, y + 28.0, tr!("Menos com"), &mods, &mut e.numbers[NOT_MODS]);
                        bits(ui, x, y + 56.0, tr!("Esconder estes"), &mods, &mut e.numbers[HIDDEN_MODS]);
                        let layers: Vec<String> = (0..state.layers.min(16)).map(|l| l.to_string()).collect();
                        bits(ui, x, y + 84.0, tr!("Nas camadas"), &layers, &mut e.numbers[LAYERS]);
                        checks(ui, Rect::new(x, y + 118.0, form.w - 20.0, 130.0), &mut e.numbers[OPTIONS], &[
                            (7, tr!("Ligada")),
                            (0, tr!("Começa ao apertar a tecla")),
                            (1, tr!("Começa ao apertar o modificador")),
                            (2, tr!("Começa ao soltar um de “Menos com”")),
                            (3, tr!("Basta um dos modificadores")),
                            (4, tr!("Não voltar à tecla original no fim")),
                            (5, tr!("Continuar ao apertar outra tecla")),
                        ]);
                    }
                    Kind::Repeat => {
                        bits(ui, x, y, tr!("Com"), &mod_labels(), &mut e.numbers[REPEAT_MODS]);
                        checks(ui, Rect::new(x, y + 34.0, form.w - 20.0, 70.0), &mut e.numbers[REPEAT_OPTIONS], &[
                            (3, tr!("Ligada")),
                            (0, tr!("Usar também depois das outras teclas")),
                            (1, tr!("Vale nos dois sentidos")),
                            (2, tr!("Tanto faz o lado do modificador")),
                        ]);
                    }
                }
            });
        });
        self.form_scroll = scroll;
        if pick.is_some() {
            self.field = if self.field == pick { None } else { pick };
            self.status = None;
            ui.redraw = true;
        }
        if e != *old {
            self.status = None;
            self.send(vec![Change::Entry { index: i as u8, entry: e }], Why::Edit);
            ui.redraw = true;
        }
    }

    pub(super) fn macro_page(&mut self, ui: &mut Ui, state: &State, r: Rect) {
        self.follow(state);
        let legends = self.legends();
        let Some(d) = &self.draft else { return };
        let rows: Vec<String> = d
            .lines
            .iter()
            .enumerate()
            .map(|(i, m)| {
                let parts: Vec<String> = m
                    .iter()
                    .map(|l| match l.what {
                        _ if l.raw.is_some() => "?".into(),
                        WRITE => format!("“{}”", l.text),
                        WAIT => format!("{} ms", l.text),
                        DOWN => format!("↓{}", short(&legends, l.code)),
                        UP => format!("↑{}", short(&legends, l.code)),
                        _ => short(&legends, l.code),
                    })
                    .collect();
                format!("M{i}{}  {}", if d.changed(i) { " •" } else { "" }, if parts.is_empty() { "—".into() } else { parts.join(" ") })
            })
            .collect();
        let bytes = d.macros(&legends, state).ok().and_then(|m| used(&m, state));
        *self.at() = (*self.at()).min(rows.len() - 1);
        self.entry_list(ui, Rect::new(r.x, r.y, 250.0, r.h), &rows);
        let at = *self.at();
        let (x, w) = (r.x + 270.0, r.w - 270.0);
        let mut field = self.field;
        let mut scroll = self.form_scroll;
        let Some(lines) = self.draft.as_mut().map(|d| &mut d.lines[at]) else { return };
        // What was asked of a line: where it goes, or out.
        let mut order: Option<(usize, i32)> = None;
        let kinds = [tr!("Escrever"), tr!("Tocar a tecla"), tr!("Apertar a tecla"), tr!("Soltar a tecla"), tr!("Esperar (ms)")].map(String::from);
        let view = Rect::new(x, r.y, w, r.h - 36.0);
        let content = lines.len() as f32 * 36.0;
        if lines.is_empty() {
            ui.area(view, |ui| ui.small_wrapped(&tr!("Macro vazia. Acrescente abaixo o que ela faz, na ordem. Para usá-la, ponha M{} numa tecla: está no grupo “Macros e Toques”, na página Teclas.", at)));
        }
        ui.push_id(&format!("macro{at}"), |ui| {
            ui.scroll_view(view, &mut scroll, content, |ui| {
                let (x, y) = ui.cursor();
                for (i, l) in lines.iter_mut().enumerate() {
                    let y = y + i as f32 * 36.0;
                    ui.push_id(&i.to_string(), |ui| {
                        if l.raw.is_some() {
                            ui.area(Rect::new(x, y + 6.0, w - 130.0, 26.0), |ui| ui.small(tr!("Um trecho que o Glove não conhece: fica como está.")));
                        } else {
                            ui.area(Rect::new(x, y + 2.0, 160.0, 28.0), |ui| {
                                let was = l.what;
                                if ui.popup(&mut l.what, &kinds, 150.0) && (was == WAIT || l.what == WAIT) {
                                    l.text = Line::new(l.what).text;
                                }
                            });
                            let vx = x + 162.0;
                            match l.what {
                                WRITE => {
                                    ui.text_field_in(Rect::new(vx, y + 3.0, w - 162.0 - 112.0, 24.0), &mut l.text, false);
                                }
                                WAIT => {
                                    ui.text_field_in(Rect::new(vx, y + 3.0, 80.0, 24.0), &mut l.text, false);
                                }
                                _ => {
                                    let kr = Rect::new(vx, y + 1.0, 76.0, 29.0);
                                    let look = if field == Some(i) { Look::Selected } else { Look::Plain };
                                    let mut label = legends.label(l.code);
                                    if l.code == NONE {
                                        label.main = tr!("escolha").into();
                                    }
                                    if cap(ui, kr, Turn::default(), &label, look, 0.8, false) {
                                        field = if field == Some(i) { None } else { Some(i) };
                                    }
                                }
                            }
                        }
                        for (n, (t, by, tip)) in [("↑", -1, tr!("Subir")), ("↓", 1, tr!("Descer")), ("×", 0, tr!("Tirar"))].into_iter().enumerate() {
                            let b = Rect::new(x + w - 104.0 + n as f32 * 29.0, y + 2.0, 26.0, 26.0);
                            if cap(ui, b, Turn::default(), &Label { main: t.into(), ..Default::default() }, Look::Plain, 0.8, false) {
                                order = Some((i, by));
                            }
                            ui.tooltip(b, tip);
                        }
                    });
                }
            });
        });
        if let Some((i, by)) = order {
            let to = i as i32 + by;
            if by == 0 {
                lines.remove(i);
            } else if to >= 0 && (to as usize) < lines.len() {
                lines.swap(i, to as usize);
            }
            field = None;
            ui.drop_focus();
            ui.redraw = true;
        }
        let add = [tr!("+ Texto"), tr!("+ Tecla"), tr!("+ Espera")];
        let aw = ui.segmented_text_width(&add);
        if let Some(n) = ui.segmented_text_in(Rect::new(x, r.y + r.h - glove_ui::SEGMENT_H, aw, glove_ui::SEGMENT_H), &add, &[true; 3]) {
            lines.push(Line::new([WRITE, TAP, WAIT][n]));
            field = (n == 1).then(|| lines.len() - 1);
            scroll = f32::MAX;
            ui.redraw = true;
        }
        if field != self.field {
            ui.redraw = true;
        }
        (self.field, self.form_scroll) = (field, scroll);
        let text = match bytes {
            Some(n) => tr!("{} de {} bytes usados", n, state.macro_size),
            None => tr!("{} bytes no teclado", state.macro_size),
        };
        let tw = ui.fonts.measure(&text, 11.0, false);
        let over = bytes.is_some_and(|n| n > state.macro_size);
        ui.fonts.draw(ui.c, &text, r.x + r.w - tw, r.y + r.h - 8.0, 11.0, over, if over { ui.theme.text } else { ui.theme.text_dim });
    }

    /// The buttons and the text at the bottom of the macros.
    pub(super) fn macro_footer(&mut self, state: &State) -> (String, bool, bool) {
        let legends = self.legends();
        let Some(d) = self.draft.as_ref().filter(|d| d.dirty()) else {
            return (tr!("Mude a macro e clique em “Gravar Macros”: o teclado pede para segurar duas teclas e só então guarda.").into(), false, false);
        };
        match d.macros(&legends, state) {
            Err(e) => (e, true, false),
            Ok(m) => match used(&m, state) {
                Some(n) if n <= state.macro_size => (tr!("As macros com • ainda não foram gravadas no teclado.").into(), false, true),
                Some(n) => (tr!("As macros não cabem no teclado: {} de {} bytes.", n, state.macro_size), true, false),
                None => (tr!("O teclado não aceita uma das macros.").into(), true, false),
            },
        }
    }

    pub(super) fn write_macros(&mut self, state: &State) {
        let legends = self.legends();
        if let Some(Ok(m)) = self.draft.as_ref().map(|d| d.macros(&legends, state)) {
            self.status = None;
            self.send(vec![Change::Macros(m)], Why::Edit);
        }
    }

    /// While the keyboard waits for its keys to be held. The keys held type in this window
    /// too, so only the mouse counts here.
    pub(super) fn unlock_page(&mut self, ui: &mut Ui, r: Rect) {
        ui.drop_focus();
        let (left, total) = self.unlocking.unwrap_or_default();
        let done = if total == 0 { 0.0 } else { 1.0 - left as f32 / total as f32 };
        let mut cancel = false;
        ui.area(Rect::new(r.x + 20.0, r.y + 14.0, r.w - 40.0, r.h - 14.0), |ui| {
            ui.heading(tr!("Segure as teclas destacadas"));
            ui.paragraph(tr!("Segure-as juntas até a barra encher, uns 10 segundos. É a proteção do teclado: nenhum programa muda as macros sem você."));
            ui.space(6.0);
            ui.progress(Some(done), 360.0);
            ui.space(12.0);
            cancel = ui.button(tr!("Cancelar"));
        });
        if cancel && let Some(w) = &self.worker {
            w.cancel();
        }
    }
}

/// Check boxes in two columns, one for each bit.
fn checks(ui: &mut Ui, r: Rect, value: &mut u16, list: &[(u16, &str)]) {
    let half = list.len().div_ceil(2);
    for (i, (bit, name)) in list.iter().enumerate() {
        let (col, row) = ((i / half) as f32, (i % half) as f32);
        ui.area(Rect::new(r.x + col * r.w / 2.0, r.y + row * 28.0, r.w / 2.0 - 8.0, 26.0), |ui| {
            let mut on = *value & 1 << bit != 0;
            if ui.checkbox(&mut on, name) {
                *value ^= 1 << bit;
            }
        });
    }
}
