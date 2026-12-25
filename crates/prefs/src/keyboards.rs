//! Custom keyboards: the tab in Keyboard and the editor of what is kept inside the keyboard
//! (keys and layers). The keyboard itself is in `glove-keyboard`, in a thread of its own.

use std::collections::HashMap;
use std::os::fd::RawFd;
use std::path::PathBuf;
use std::sync::Arc;

use glove_config::tr;
use glove_keyboard::definition::Part;
use glove_keyboard::extras::{Kind, KINDS};
use glove_keyboard::keycodes::{self, key, Code, LayerOp, ALT, BELOW, CTRL, NONE, RIGHT, SHIFT, SUPER};
use glove_keyboard::legend::{Label, Legends};
use glove_keyboard::profile::{FileError, Profile, EXTENSION};
use glove_keyboard::protocol::{Change, State};
use glove_keyboard::transport::Device;
use glove_keyboard::worker::{Event, Worker};
use glove_keyboard::Error;
use glove_ui::paint::draw::{mix, rrect, solid, with_alpha, Turn};
use glove_ui::ui::Key as UiKey;
use glove_ui::{Choice, FileBrowser, Rect, Ui};

mod extras;
mod firmware;
mod flash;
use extras::{Draft, Mode};
use firmware::{Choosing, Testing, Typing};
use flash::Flasher;

/// Undo steps kept for each keyboard.
const UNDO: usize = 200;
/// The biggest side of a key, points.
const UNIT: f32 = 58.0;
/// A key of the palette.
const CELL: (f32, f32) = (54.0, 36.0);

struct Board {
    dev: Device,
    state: Result<State, Error>,
}

/// Why changes were sent, to know what to do when they are made.
#[derive(Clone, Copy, PartialEq)]
enum Why {
    Edit,
    Undo,
    Restore,
}

struct Sent {
    id: String,
    uid: u64,
    why: Why,
    changes: Vec<Change>,
    /// The ones that put back what was there, one for each.
    back: Vec<Change>,
    done: usize,
}

/// A file being restored: what it changes is shown before.
struct Preview {
    uid: u64,
    name: String,
    changes: HashMap<(u8, Part), Code>,
    all: Vec<Change>,
    skipped: usize,
    same_model: bool,
}

/// A restore that stopped in the middle.
struct Stopped {
    uid: u64,
    rest: Vec<Change>,
    back: Vec<Change>,
}

/// What a key of the palette becomes.
#[derive(Clone, Copy, PartialEq)]
enum Wrap {
    Plain,
    With(u8),
    HoldMods(u8),
    HoldLayer(u8),
}

#[derive(Default)]
pub struct Keyboards {
    worker: Option<Worker>,
    watched: bool,
    boards: Vec<Board>,
    current: Option<String>,
    want_open: bool,
    layer: u8,
    selected: Option<Part>,
    group: usize,
    search: String,
    scroll: f32,
    wrap: usize,
    undo: HashMap<u64, Vec<Vec<Change>>>,
    sent: Option<Sent>,
    preview: Option<Preview>,
    stopped: Option<Stopped>,
    /// The line at the bottom, and whether it is a problem.
    status: Option<(String, bool)>,
    legends: Option<((String, String), Arc<Legends>)>,
    mode: Mode,
    /// The entry open in each page: the kinds, the macros and the settings.
    at: [usize; 6],
    /// The place chosen in it.
    field: Option<usize>,
    form_scroll: f32,
    draft: Option<Draft>,
    /// The keyboard waits for its keys: how much is missing, of how much.
    unlocking: Option<(u8, u8)>,
    choosing: Choosing,
    /// Of the two colored lights, the one of the case.
    glow_open: bool,
    testing: Testing,
    typing: Option<Typing>,
    /// The keyboards in the writing mode.
    in_boot: usize,
    flash: Flasher,
    save: Option<FileBrowser>,
    open: Option<FileBrowser>,
}

fn data_folder() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).filter(|p| p.is_absolute());
    Some(base.or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join(".local/share")))?.join("glove/keyboards"))
}

fn error_text(e: &Error) -> String {
    match e {
        Error::NoAccess => tr!("O sistema não deixou abrir o teclado. Desconecte e conecte o cabo; se continuar, reinstale o pacote do Glove.").into(),
        Error::Gone => tr!("O teclado foi desconectado.").into(),
        Error::Timeout => tr!("O teclado não respondeu. Feche outros programas que o configurem e reconecte o cabo.").into(),
        Error::NotCompatible => tr!("Este teclado não aceita configuração pelo Glove.").into(),
        Error::Rejected => tr!("O teclado não aceitou a troca: ele continua com o que está no desenho.").into(),
        Error::Locked => tr!("O teclado continua bloqueado: a troca não foi feita.").into(),
        Error::Waiting => tr!("O teclado ficou esperando um desbloqueio que não terminou. Desconecte e conecte o cabo.").into(),
        Error::Cancelled => tr!("Nada foi gravado. Segure as teclas na próxima troca ou reconecte o cabo.").into(),
        Error::Invalid(why) => tr!("O teclado respondeu algo que o Glove não entendeu ({}).", why),
        Error::Io(why) => tr!("Falha ao falar com o teclado: {}", why),
    }
}

impl Keyboards {
    /// Starts looking for keyboards (the first time the pane is shown).
    pub fn start(&mut self, ui: &mut Ui) {
        if self.worker.is_none() && !self.watched {
            self.watched = true;
            if let Ok(w) = Worker::start(data_folder()) {
                ui.watch_fd(w.fd());
                self.worker = Some(w);
            }
        }
    }

    /// The descriptor of the thread has news. False: not a descriptor of this.
    pub fn ready(&mut self, fd: RawFd) -> bool {
        if self.worker.as_ref().map(Worker::fd) != Some(fd) {
            return false;
        }
        self.poll();
        true
    }

    /// Is there a keyboard to show? (One that cannot be configured does not count.)
    pub fn visible(&self) -> bool {
        // One in the writing mode has no name, but it can be recovered from here.
        self.boards.iter().any(shown) || self.in_boot > 0
    }

    pub fn take_open(&mut self) -> bool {
        std::mem::take(&mut self.want_open)
    }

    fn poll(&mut self) {
        let events = self.worker.as_ref().map(Worker::events).unwrap_or_default();
        for e in events {
            match e {
                Event::Found(dev, state) => {
                    if let (Ok(s), Some(st)) = (&state, &self.stopped)
                        && st.uid == s.uid
                    {
                        let done = st.back.len();
                        self.status = Some((tr!("O teclado voltou. A restauração parou em {} de {} mudanças.", done, done + st.rest.len()), true));
                    } else if state.is_ok() && self.current.as_ref() == Some(&dev.id) {
                        self.status = None;
                    }
                    self.boards.retain(|b| b.dev.id != dev.id);
                    self.boards.push(Board { dev, state });
                    self.boards.sort_by(|a, b| a.dev.id.cmp(&b.dev.id));
                    self.flash_compare();
                }
                Event::Lost(id) => {
                    self.boards.retain(|b| b.dev.id != id);
                    if self.sent.as_ref().is_some_and(|s| s.id == id) {
                        (self.sent, self.unlocking) = (None, None);
                    }
                    if self.testing.id == id {
                        (self.testing, self.unlocking) = (Testing::default(), None);
                    }
                    self.choosing = Choosing::default();
                }
                Event::Unlocking { id, left, total } => {
                    if self.sent.as_ref().is_some_and(|s| s.id == id) || (self.testing.live && self.testing.id == id) {
                        self.unlocking = Some((left, total));
                    }
                }
                Event::Pressed { id, keys } => {
                    if self.testing.id == id {
                        self.unlocking = None;
                        self.testing.pressed = keys.into_iter().map(|(row, col)| Part::Key { row, col }).collect();
                        // The matrix has places without a key.
                        let there: Vec<Part> = self.state().map(|s| s.definition.visible(s.options).map(|k| k.what).collect()).unwrap_or_default();
                        let new: Vec<Part> = self.testing.pressed.iter().filter(|p| there.contains(p)).copied().collect();
                        self.testing.seen.extend(new);
                    }
                }
                Event::Tested { id, state, error } => {
                    if let Some(b) = self.boards.iter_mut().find(|b| b.dev.id == id) {
                        b.state = Ok(state);
                    }
                    if self.testing.id == id {
                        self.unlocking = None;
                        self.testing.live = false;
                        self.testing.pressed.clear();
                        self.status = match error {
                            Some(Error::Cancelled) => Some((tr!("O teste não começou. Segure as teclas na próxima troca ou reconecte o cabo.").into(), true)),
                            e => e.map(|e| (error_text(&e), true)),
                        };
                    }
                }
                Event::Progress { id, done, total } => {
                    if let Some(s) = self.sent.as_mut().filter(|s| s.id == id) {
                        s.done = done;
                        self.status = Some((tr!("Gravando no teclado: {} de {}…", done, total), false));
                    }
                }
                Event::Applied { id, done, total, state, error } => self.applied(&id, done, total, state, error),
                Event::Copied { id, result } => self.flash.copied(&id, result),
                Event::Disks(n) => self.in_boot = n,
                Event::Flash(f) => self.flash_step(f),
                Event::BackupFailed(why) => self.status = Some((tr!("Não deu para guardar a cópia da configuração original: {}", why), true)),
            }
        }
        if self.board().is_none() {
            self.current = self.boards.iter().find(|b| shown(b)).map(|b| b.dev.id.clone());
            self.selected = None;
            self.preview = None;
        }
        let layers = self.state().map_or(1, |s| s.layers);
        self.layer = self.layer.min(layers - 1);
    }

    fn applied(&mut self, id: &str, done: usize, total: usize, state: State, error: Option<Error>) {
        if let Some(b) = self.boards.iter_mut().find(|b| b.dev.id == id) {
            b.state = Ok(state);
        }
        self.unlocking = None;
        let Some(mut s) = self.sent.take() else { return };
        // Other lights may have been chosen while these were kept.
        if error.is_some() || self.choosing.lights.is_some_and(|l| s.changes.contains(&Change::Lights(l))) {
            self.choosing = Choosing::default();
        }
        s.back.truncate(done);
        s.back.reverse();
        // The change that failed may have been made too: going back covers it.
        let gone = matches!(error, Some(Error::Gone | Error::Timeout | Error::Io(_)));
        if gone && s.why == Why::Restore {
            self.stopped = Some(Stopped { uid: s.uid, rest: s.changes.split_off(done), back: s.back.clone() });
        } else if !s.back.is_empty() && s.why != Why::Undo {
            let u = self.undo.entry(s.uid).or_default();
            u.push(s.back);
            if u.len() > UNDO {
                u.remove(0);
            }
        }
        self.status = match error {
            Some(e) if total > 1 => Some((format!("{} {}", tr!("{} de {} mudanças feitas.", done, total), error_text(&e)), true)),
            Some(e) => Some((error_text(&e), true)),
            None if s.why == Why::Restore => Some((tr!("Configuração restaurada: {} mudanças.", done), false)),
            None => None,
        };
    }

    fn board(&self) -> Option<&Board> {
        let id = self.current.as_ref()?;
        self.boards.iter().find(|b| &b.dev.id == id)
    }

    fn state(&self) -> Option<&State> {
        self.board()?.state.as_ref().ok()
    }

    fn send(&mut self, changes: Vec<Change>, why: Why) {
        if !self.idle() || changes.is_empty() {
            return;
        }
        let (Some(b), Some(w)) = (self.board(), &self.worker) else { return };
        let Ok(s) = &b.state else { return };
        let back = changes.iter().filter_map(|c| s.undo_of(c)).collect::<Vec<_>>();
        if back.len() != changes.len() {
            return;
        }
        let sent = Sent { id: b.dev.id.clone(), uid: s.uid, why, changes: changes.clone(), back, done: 0 };
        w.apply(&sent.id, changes);
        self.sent = Some(sent);
    }

    fn undo_last(&mut self) {
        if self.sent.is_some() {
            return;
        }
        let Some(uid) = self.state().map(|s| s.uid) else { return };
        if let Some(step) = self.undo.get_mut(&uid).and_then(Vec::pop) {
            // Goes to where it can be seen.
            match step.as_slice() {
                [Change::Key { layer, part, .. }] => {
                    self.go(Mode::Keys);
                    (self.layer, self.selected) = (*layer, Some(*part));
                }
                [Change::Entry { index, entry }] => {
                    self.go(Mode::Entries(entry.kind));
                    self.at[entry.kind.index()] = *index as usize;
                }
                [Change::Macros(_)] => self.go(Mode::Macros),
                [Change::Lights(_)] => self.go(Mode::Lights),
                [Change::Settings(_)] => self.go(Mode::Settings),
                _ => {}
            }
            self.send(step, Why::Undo);
        }
    }

    pub fn tab_height(&self) -> f32 {
        200.0 + self.boards.iter().filter(|b| shown(b)).count() as f32 * 64.0
    }

    /// The tab in Preferences ▸ Keyboard.
    pub fn tab(&mut self, ui: &mut Ui) {
        ui.paragraph(tr!("Mude o que cada tecla faz dentro do próprio teclado. As mudanças ficam guardadas nele e valem em qualquer computador."));
        ui.space(8.0);
        let mut open = None;
        for b in self.boards.iter().filter(|b| shown(b)) {
            ui.push_id(&b.dev.id, |ui| {
                ui.label_ex(name(&b.dev), 13.0, true, ui.theme.text);
                match &b.state {
                    Ok(s) => {
                        ui.horizontal(|ui| {
                            if ui.button(tr!("Configurar…")) {
                                open = Some(b.dev.id.clone());
                            }
                            ui.space(8.0);
                            ui.small(&tr!("{} teclas, {} camadas", s.definition.visible(s.options).count(), s.layers));
                        });
                    }
                    Err(e) => ui.small_wrapped(&error_text(e)),
                }
                ui.space(8.0);
            });
        }
        ui.space(6.0);
        ui.separator();
        ui.space(6.0);
        ui.label_ex(tr!("Avançado"), 13.0, true, ui.theme.text);
        if self.in_boot > 0 && !self.flash.busy() {
            ui.small_wrapped(tr!("Há um teclado no modo de gravação."));
        }
        ui.horizontal(|ui| {
            if ui.button(tr!("Gravar Firmware…")) {
                self.flash_open();
                ui.redraw = true;
            }
            ui.space(8.0);
            ui.small(tr!("Troca o programa dentro do teclado. Tem riscos."));
        });
        if open.is_some() {
            self.current = open;
            self.want_open = true;
            ui.redraw = true;
        }
    }

    /// The editor.
    pub fn window(&mut self, ui: &mut Ui, config: &glove_config::Keyboard) {
        let (w, h) = (ui.c.w, ui.c.h);
        ui.c.fill_rect(0.0, 0.0, w, h, &solid(ui.theme.body_a));
        let layout = (config.layout.clone(), config.variant.clone());
        if self.legends.as_ref().is_none_or(|l| l.0 != layout) {
            let l = Legends::new(&layout.0, &layout.1);
            self.legends = Some((layout, Arc::new(l)));
        }
        self.files(ui);
        let Some(state) = self.state().cloned() else {
            let text = match self.board().map(|b| &b.state) {
                Some(Err(e)) => error_text(e),
                _ => tr!("O teclado foi desconectado. Conecte-o de novo para continuar.").into(),
            };
            ui.area(Rect::new(40.0, h / 2.0 - 30.0, w - 80.0, 60.0), |ui| ui.paragraph(&text));
            return;
        };
        let modes = Self::modes(&state);
        if !modes.iter().any(|m| m.0 == self.mode) {
            self.go(Mode::Keys);
        }
        // Two lines of buttons when there is more than the keys.
        let top = if modes.len() > 1 { 84.0 } else { 56.0 };
        let body = (h - top - 52.0) * 0.5;
        let below = Rect::new(20.0, top + body + 10.0, w - 40.0, h - top - body - 10.0 - 52.0);
        let drawing = Rect::new(20.0, top, w - 40.0, body);
        if self.unlocking.is_some() {
            self.board_name(ui);
            self.drawing(ui, &state, drawing);
            self.unlock_page(ui, below);
            return;
        }
        // In a field, the keys are of the text.
        let testing = self.testing.live && self.mode == Mode::Test;
        let keys = if testing || ui.has_focus() { Vec::new() } else { ui.keys().to_vec() };
        for k in keys {
            match k.key {
                UiKey::Escape if self.preview.is_some() => self.preview = None,
                UiKey::Escape => (self.selected, self.field) = (None, None),
                _ if k.combo == "Ctrl+Z" => self.undo_last(),
                _ => {}
            }
        }
        self.header(ui, &state, &modes, w);
        let page = Rect::new(20.0, 52.0, w - 40.0, top + body - 52.0);
        // The pages that need no palette.
        let whole = Rect::new(20.0, 60.0, w - 40.0, h - 60.0 - 58.0);
        match self.mode {
            _ if self.preview.is_some() => self.drawing(ui, &state, drawing),
            Mode::Keys => self.drawing(ui, &state, drawing),
            Mode::Macros => self.macro_page(ui, &state, page),
            Mode::Entries(k) => self.entry_page(ui, &state, k, page),
            Mode::Lights => self.lights_page(ui, &state, whole),
            Mode::Settings => self.settings_page(ui, &state, whole),
            Mode::Test => self.test_page(ui, &state, whole),
        }
        if self.preview.is_some() {
            self.preview_bar(ui, &state, below);
        } else if matches!(self.mode, Mode::Keys | Mode::Macros | Mode::Entries(_)) {
            self.palette(ui, &state, below);
        }
        self.footer(ui, &state, Rect::new(20.0, h - 42.0, w - 40.0, 30.0));
    }

    fn legends(&self) -> Arc<Legends> {
        self.legends.as_ref().map(|l| l.1.clone()).unwrap_or_default()
    }

    fn files(&mut self, ui: &mut Ui) {
        if let Some(fb) = &mut self.save
            && let Some(c) = ui.file_sheet(fb)
        {
            self.save = None;
            if let (Choice::Picked(p), Some(b)) = (c, self.board())
                && let Ok(s) = &b.state
            {
                let p = if p.extension().is_some_and(|e| e == EXTENSION) { p } else { PathBuf::from(format!("{}.{EXTENSION}", p.display())) };
                self.status = Some(match Profile::of(s, name(&b.dev)).save(&p) {
                    Ok(()) => (tr!("Cópia da configuração salva em {}.", p.display()), false),
                    Err(e) => (tr!("Não deu para salvar: {}", e), true),
                });
            }
            ui.redraw = true;
        }
        if let Some(fb) = &mut self.open
            && let Some(c) = ui.file_sheet(fb)
        {
            self.open = None;
            if let Choice::Picked(p) = c {
                self.load(&p);
            }
            ui.redraw = true;
        }
    }

    fn load(&mut self, path: &std::path::Path) {
        let Some(s) = self.state() else { return };
        match Profile::load(path) {
            Ok(f) => {
                let plan = f.plan(s);
                if plan.changes.is_empty() && plan.skipped == 0 {
                    self.status = Some((tr!("O teclado já está como o arquivo.").into(), false));
                    return;
                }
                let changes = plan.changes.iter().filter_map(|c| if let Change::Key { layer, part, code } = c { Some(((*layer, *part), *code)) } else { None }).collect::<HashMap<_, _>>();
                // Opens on a layer that changes.
                let first = changes.keys().map(|k| k.0).min();
                self.preview = Some(Preview {
                    uid: s.uid,
                    name: path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
                    changes,
                    all: plan.changes,
                    skipped: plan.skipped,
                    same_model: f.same_model(s),
                });
                self.layer = first.unwrap_or(self.layer);
                self.selected = None;
                self.status = None;
            }
            Err(e) => {
                self.status = Some((
                    match e {
                        FileError::Io(why) => tr!("Não deu para abrir o arquivo: {}", why),
                        FileError::Format => tr!("Este arquivo não é uma configuração de teclado do Glove, ou está danificado.").into(),
                        FileError::Newer => tr!("Este arquivo é de uma versão mais nova do Glove.").into(),
                    },
                    true,
                ))
            }
        }
    }

    fn board_name(&mut self, ui: &mut Ui) {
        let shown_boards: Vec<(String, String)> = self.boards.iter().filter(|b| shown(b)).map(|b| (b.dev.id.clone(), name(&b.dev).to_string())).collect();
        if shown_boards.len() > 1 {
            let mut i = shown_boards.iter().position(|b| Some(&b.0) == self.current.as_ref()).unwrap_or(0);
            let names: Vec<String> = shown_boards.iter().map(|b| b.1.clone()).collect();
            ui.area(Rect::new(20.0, 14.0, 240.0, 26.0), |ui| {
                if ui.popup(&mut i, &names, 230.0) && self.sent.is_none() {
                    self.current = Some(shown_boards[i].0.clone());
                    (self.selected, self.preview, self.layer, self.status, self.field) = (None, None, 0, None, None);
                    ui.redraw = true;
                }
            });
        } else if let Some(b) = shown_boards.first() {
            let t = ui.fonts.ellipsize(&b.1, 13.0, true, 240.0);
            ui.fonts.draw(ui.c, &t, 20.0, 32.0, 13.0, true, ui.theme.text);
        }
    }

    fn header(&mut self, ui: &mut Ui, state: &State, modes: &[(Mode, &'static str)], w: f32) {
        self.board_name(ui);
        let mut y = 14.0;
        if modes.len() > 1 {
            // The restore shows what changes on the keys.
            let now = if self.preview.is_some() { Mode::Keys } else { self.mode };
            let names: Vec<&str> = modes.iter().map(|m| m.1).collect();
            ui.area(Rect::new(270.0, y, w - 290.0, 28.0), |ui| {
                if let Some(i) = ui.segmented_text(&names, modes.iter().position(|m| m.0 == now))
                    && self.preview.is_none()
                {
                    self.go(modes[i].0);
                    ui.drop_focus();
                    ui.redraw = true;
                }
            });
            if now != Mode::Keys {
                return;
            }
            y = 48.0;
        }
        let labels: Vec<String> = (0..state.layers).map(|l| if state.layers > 8 { l.to_string() } else { tr!("Camada {}", l) }).collect();
        let labels: Vec<&str> = labels.iter().map(String::as_str).collect();
        let x = if modes.len() > 1 { 20.0 } else { 270.0 };
        ui.area(Rect::new(x, y, w - x - 20.0, 28.0), |ui| {
            if let Some(l) = ui.segmented_text(&labels, Some(self.layer as usize)) {
                self.layer = l as u8;
                ui.redraw = true;
            }
        });
    }

    fn drawing(&mut self, ui: &mut Ui, state: &State, area: Rect) {
        let keys: Vec<_> = state.definition.visible(state.options).cloned().collect();
        let turn = |k: &glove_keyboard::definition::Key| Turn::new(k.r, k.rx, k.ry);
        let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for k in &keys {
            let (x, y, w, h) = turn(k).bounds(k.x, k.y, k.w, k.h);
            (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x + w), y1.max(y + h));
        }
        let u = (area.w / (x1 - x0)).min(area.h / (y1 - y0)).min(UNIT);
        let (ox, oy) = (area.x + (area.w - (x1 - x0) * u) / 2.0 - x0 * u, area.y + (area.h - (y1 - y0) * u) / 2.0 - y0 * u);
        let test = self.mode == Mode::Test && self.preview.is_none();
        let layer = if test { 0 } else { self.layer };
        for k in &keys {
            let r = Rect::new(ox + k.x * u + 1.5, oy + k.y * u + 1.5, k.w * u - 3.0, k.h * u - 3.0);
            let t = Turn::new(k.r, ox + k.rx * u, oy + k.ry * u);
            let new = self.preview.as_ref().and_then(|p| p.changes.get(&(layer, k.what))).copied();
            let Some(code) = new.or_else(|| state.code(layer, k.what)) else { continue };
            let label = self.legends.as_ref().map(|l| l.1.label(code)).unwrap_or_default();
            let unlock = self.unlocking.is_some();
            let look = if unlock {
                let hold = matches!(k.what, Part::Key { row, col } if state.unlock_keys.contains(&(row, col)));
                if hold { Look::Selected } else { Look::Faint }
            } else if test {
                if self.testing.pressed.contains(&k.what) {
                    Look::Selected
                } else if self.testing.seen.contains(&k.what) {
                    Look::Changed
                } else {
                    Look::Plain
                }
            } else if new.is_some() {
                Look::Changed
            } else if self.selected == Some(k.what) {
                Look::Selected
            } else if code == BELOW || code == NONE {
                Look::Faint
            } else {
                Look::Plain
            };
            let round = matches!(k.what, Part::Knob { .. });
            if cap(ui, r, t, &label, look, u / UNIT, round) && self.preview.is_none() && !unlock && !test {
                self.selected = (self.selected != Some(k.what)).then_some(k.what);
                self.status = None;
                ui.redraw = true;
            }
            let (bx, by, bw, bh) = t.bounds(r.x, r.y, r.w, r.h);
            ui.tooltip(Rect::new(bx, by, bw, bh), &describe(code));
        }
    }

    fn preview_bar(&mut self, ui: &mut Ui, state: &State, r: Rect) {
        let Some(p) = &self.preview else { return };
        let mut counts: Vec<(u8, usize)> = (0..state.layers).map(|l| (l, p.changes.keys().filter(|k| k.0 == l).count())).collect();
        counts.retain(|c| c.1 > 0);
        let by_layer = counts.iter().map(|(l, n)| tr!("camada {}: {}", l, n)).collect::<Vec<_>>().join(", ");
        let (mut go, mut cancel) = (false, false);
        ui.area(Rect::new(r.x + 20.0, r.y + 14.0, r.w - 40.0, r.h - 14.0), |ui| {
            ui.heading(&tr!("Restaurar “{}”?", p.name));
            ui.paragraph(&if by_layer.is_empty() {
                tr!("Nenhuma tecla muda.").to_string()
            } else {
                tr!("As teclas destacadas no desenho mudam ({}). As outras já estão como o arquivo.", by_layer)
            });
            if p.all.iter().any(|c| matches!(c, Change::Options(_))) {
                ui.paragraph(tr!("As opções de montagem também mudam."));
            }
            let mut others: Vec<String> = KINDS
                .into_iter()
                .zip([tr!("toques: {}"), tr!("combinações: {}"), tr!("substituições: {}"), tr!("repetições: {}")])
                .filter_map(|(k, name)| {
                    let n = p.all.iter().filter(|c| matches!(c, Change::Entry { entry, .. } if entry.kind == k)).count();
                    (n > 0).then(|| name.replace("{}", &n.to_string()))
                })
                .collect();
            if p.all.iter().any(|c| matches!(c, Change::Lights(_))) {
                others.push(tr!("as luzes").into());
            }
            if let Some(n) = p.all.iter().find_map(|c| if let Change::Settings(v) = c { Some(v.len()) } else { None }) {
                others.push(tr!("ajustes: {}", n));
            }
            if !others.is_empty() {
                ui.paragraph(&tr!("Também mudam: {}.", others.join(", ")));
            }
            if p.all.iter().any(|c| matches!(c, Change::Macros(_))) {
                ui.paragraph(tr!("As macros também mudam: o teclado vai pedir para segurar duas teclas."));
            }
            if !p.same_model {
                ui.paragraph(tr!("Atenção: este arquivo é de outro teclado. As teclas podem ficar fora de lugar."));
            }
            if p.skipped > 0 {
                ui.paragraph(&tr!("{} itens do arquivo não existem neste teclado e ficam de fora.", p.skipped));
            }
            ui.space(8.0);
            ui.horizontal(|ui| {
                cancel = ui.button(tr!("Cancelar"));
                if !p.all.is_empty() {
                    go = ui.default_button(tr!("Restaurar"));
                }
            });
        });
        if go || cancel {
            let p = self.preview.take();
            if let Some(p) = p.filter(|p| go && p.uid == state.uid) {
                self.send(p.all, Why::Restore);
            }
            ui.redraw = true;
        }
    }

    fn palette(&mut self, ui: &mut Ui, state: &State, r: Rect) {
        let groups = [tr!("Letras"), tr!("Edição e F1–F24"), tr!("Numérico"), tr!("Modificadores"), tr!("Camadas"), tr!("Mídia e Mouse"), tr!("Outras")];
        let mut tabs = groups.to_vec();
        let multi = state.macros.len() + state.entries(Kind::Dance).len() > 0;
        if multi {
            tabs.push(tr!("Macros e Toques"));
        }
        // How this keyboard was put together (keys split or not…): only where it can be chosen.
        if !state.definition.choices.is_empty() {
            tabs.push(tr!("Montagem"));
        }
        self.group = self.group.min(tabs.len() - 1);
        ui.area(Rect::new(r.x, r.y, r.w, 28.0), |ui| {
            if let Some(g) = ui.segmented_text(&tabs, self.search.is_empty().then_some(self.group)) {
                self.group = g;
                self.search.clear();
                self.scroll = 0.0;
                ui.redraw = true;
            }
        });
        if self.group == groups.len() + multi as usize && self.search.is_empty() {
            self.assembly(ui, state, Rect::new(r.x, r.y + 38.0, r.w, r.h - 38.0));
            return;
        }
        let wraps = wraps(state.layers);
        self.wrap = self.wrap.min(wraps.len() - 1);
        ui.area(Rect::new(r.x, r.y + 34.0, r.w - 210.0, 28.0), |ui| {
            ui.form_row(tr!("Usar a tecla escolhida"), 150.0, |ui| {
                let names: Vec<String> = wraps.iter().map(|w| w.1.clone()).collect();
                ui.popup(&mut self.wrap, &names, 260.0);
            });
        });
        if ui.search_field_in(Rect::new(r.x + r.w - 200.0, r.y + 35.0, 200.0, 24.0), &mut self.search, tr!("Buscar tecla")) {
            self.scroll = 0.0;
        }
        let legends = self.legends();
        let own = |g: usize| if g == groups.len() { multiple(state) } else { group(g, state.layers) };
        let proto = state.proto();
        let q = self.search.trim().to_lowercase();
        let codes: Vec<Code> = if q.is_empty() {
            let mut v = own(self.group);
            if self.group == 0 && matches!(self.mode, Mode::Entries(_)) {
                // To empty the place.
                v.push(NONE);
            }
            v
        } else {
            let mut v: Vec<Code> = (0..=groups.len()).flat_map(own).chain(keycodes::all()).filter(|c| *c != keycodes::BOOTLOADER && macro_number(*c).is_none_or(|n| n < state.macros.len())).collect();
            let mut seen = std::collections::HashSet::new();
            v.retain(|c| seen.insert(*c));
            let score = |c: &Code| {
                let l = legends.label(*c);
                let (main, name) = (l.main.to_lowercase(), c.name().to_lowercase().replace('_', " "));
                if main == q || l.shift == q { Some(0) } else if main.starts_with(&q) { Some(1) } else if name.contains(&q) { Some(2) } else { None }
            };
            let mut found: Vec<(i32, Code)> = v.into_iter().filter_map(|c| Some((score(&c)?, c))).collect();
            found.sort_by_key(|f| f.0);
            found.truncate(120);
            found.into_iter().map(|f| f.1).collect()
        };
        let wrap = wraps[self.wrap].0;
        let codes: Vec<Code> = codes.into_iter().map(|c| wrapped(c, wrap)).filter(|c| c.encode(proto).is_some()).collect();
        let view = Rect::new(r.x, r.y + 70.0, r.w, r.h - 70.0);
        let cols = (((view.w - 16.0) / CELL.0) as usize).max(1);
        let content = codes.len().div_ceil(cols) as f32 * CELL.1;
        let now = self.chosen(state);
        let mut picked = None;
        let mut scroll = self.scroll;
        ui.scroll_view(view, &mut scroll, content, |ui| {
            let (x, y) = ui.cursor();
            for (i, c) in codes.iter().enumerate() {
                let cell = Rect::new(x + (i % cols) as f32 * CELL.0, y + (i / cols) as f32 * CELL.1, CELL.0 - 3.0, CELL.1 - 3.0);
                if !ui.visible(cell) {
                    continue;
                }
                let mut l = legends.label(*c);
                if *c == NONE {
                    l.main = tr!("Nada").into();
                }
                if cap(ui, cell, Turn::default(), &l, if now == Some(*c) { Look::Selected } else { Look::Plain }, 0.86, false) {
                    picked = Some(*c);
                }
                ui.tooltip(cell, &describe(*c));
            }
        });
        self.scroll = scroll;
        if codes.is_empty() {
            ui.area(view, |ui| ui.small(tr!("Nenhuma tecla encontrada.")));
        }
        if let Some(code) = picked {
            if now != Some(code) {
                self.status = None;
                self.put(state, code);
            }
            ui.redraw = true;
        }
    }

    /// The choices of assembly the keyboard has: the drawing follows them.
    fn assembly(&mut self, ui: &mut Ui, state: &State, r: Rect) {
        let d = &state.definition;
        let mut chosen = d.split_options(state.options);
        let mut changed = false;
        let mut scroll = self.scroll;
        ui.scroll_view(r, &mut scroll, d.choices.len() as f32 * 34.0 + 10.0, |ui| {
            for (i, c) in d.choices.iter().enumerate() {
                ui.push_id(&i.to_string(), |ui| {
                    if c.options.is_empty() {
                        let mut on = chosen[i] != 0;
                        if ui.checkbox(&mut on, &c.name) {
                            (chosen[i], changed) = (on as _, true);
                        }
                    } else {
                        ui.form_row(&c.name, 220.0, |ui| {
                            let mut n = chosen[i] as usize;
                            if ui.popup(&mut n, &c.options, 260.0) {
                                (chosen[i], changed) = (n as _, true);
                            }
                        });
                    }
                });
            }
        });
        self.scroll = scroll;
        if changed {
            self.selected = None;
            self.status = None;
            self.send(vec![Change::Options(d.join_options(&chosen))], Why::Edit);
            ui.redraw = true;
        }
    }

    fn footer(&mut self, ui: &mut Ui, state: &State, r: Rect) {
        let stopped = self.stopped.as_ref().is_some_and(|s| s.uid == state.uid);
        let can_undo = self.undo.get(&state.uid).is_some_and(|u| !u.is_empty());
        let macros = self.mode == Mode::Macros && self.preview.is_none() && !stopped;
        let draft = macros.then(|| self.macro_footer(state));
        let labels: Vec<&str> = if macros {
            vec![tr!("Desfazer"), tr!("Descartar"), tr!("Gravar Macros")]
        } else if stopped { vec![tr!("Continuar"), tr!("Voltar ao que era")] } else { vec![tr!("Desfazer"), tr!("Salvar Cópia…"), tr!("Restaurar Cópia…")] };
        let bw = ui.segmented_text_width(&labels);
        let idle = self.idle() && self.preview.is_none();
        let dirty = self.draft.as_ref().is_some_and(Draft::dirty);
        let on: Vec<bool> = if macros {
            vec![idle && can_undo && !dirty, idle && dirty, idle && draft.as_ref().is_some_and(|d| d.2)]
        } else if stopped { vec![idle; 2] } else { vec![idle && can_undo, idle, idle] };
        let hint = match self.selected {
            _ if self.preview.is_some() => "",
            _ if self.mode == Mode::Lights => tr!("O que você escolhe aparece na hora e fica gravado ao soltar o mouse."),
            _ if self.mode == Mode::Settings => tr!("As trocas já ficam gravadas no teclado."),
            _ if self.mode == Mode::Test => "",
            _ if self.mode != Mode::Keys => match self.field {
                Some(_) => tr!("Clique embaixo na tecla que deve ficar neste lugar: a troca já fica gravada no teclado."),
                None => tr!("Clique num lugar e escolha a tecla embaixo. As trocas já ficam gravadas no teclado."),
            },
            Some(_) => tr!("Clique na tecla que deve ficar neste lugar: a troca já fica gravada no teclado."),
            None => tr!("Clique numa tecla do desenho para trocá-la. As trocas já ficam gravadas no teclado."),
        };
        let (text, bad) = self.status.as_ref().map_or(draft.as_ref().map_or((hint, false), |d| (d.0.as_str(), d.1)), |s| (s.0.as_str(), s.1));
        let room = r.w - bw - 20.0;
        let t = ui.fonts.ellipsize(text, 12.0, bad, room);
        ui.fonts.draw(ui.c, &t, r.x, r.y + 19.0, 12.0, bad, if bad { ui.theme.text } else { ui.theme.text_dim });
        ui.tooltip_if_cut(Rect::new(r.x, r.y, room, r.h), text, 12.0, bad, room);
        let Some(i) = ui.segmented_text_in(Rect::new(r.x + r.w - bw, r.y + 2.0, bw, glove_ui::SEGMENT_H), &labels, &on) else { return };
        if macros {
            match i {
                0 => self.undo_last(),
                1 => (self.draft, self.field, self.status) = (None, None, None),
                _ => self.write_macros(state),
            }
            ui.redraw = true;
            return;
        }
        match (stopped, i) {
            (true, i) => {
                if let Some(s) = self.stopped.take() {
                    // Only what is not that way already.
                    let list = if i == 0 { s.rest } else { s.back };
                    let list: Vec<Change> = list.into_iter().filter(|c| state.undo_of(c).is_some_and(|now| now != *c)).collect();
                    self.status = list.is_empty().then(|| (tr!("O teclado já está assim.").into(), false));
                    self.send(list, if i == 0 { Why::Restore } else { Why::Undo });
                }
            }
            (false, 0) => self.undo_last(),
            (false, 1) => {
                let n = self.board().map(|b| name(&b.dev).to_string()).unwrap_or_default();
                self.save = Some(FileBrowser::save(None, &format!("{}.{EXTENSION}", n.replace('/', "-"))));
            }
            _ => self.open = Some(FileBrowser::open(data_folder().filter(|d| d.is_dir()), &[EXTENSION])),
        }
        ui.redraw = true;
    }
}

fn shown(b: &Board) -> bool {
    !matches!(b.state, Err(Error::NotCompatible))
}

fn name(d: &Device) -> &str {
    if d.name.is_empty() { tr!("Teclado sem nome") } else { &d.name }
}

/// What a key does in words, for the ones a short text does not explain; else its name.
fn describe(c: Code) -> String {
    let say = match c {
        NONE => tr!("Não faz nada").to_string(),
        BELOW => tr!("Usa a tecla da camada de baixo").to_string(),
        Code::Layer(LayerOp::Hold, l) => tr!("Camada {} enquanto segurar", l),
        Code::Layer(LayerOp::Toggle, l) => tr!("Liga e desliga a camada {}", l),
        Code::Layer(LayerOp::To, l) => tr!("Vai para a camada {} e fica nela", l),
        Code::Layer(LayerOp::OneShot, l) => tr!("Camada {} só para a próxima tecla", l),
        Code::Layer(LayerOp::TapToggle, l) => tr!("Camada {} enquanto segurar; tocando várias vezes, fica ligada", l),
        Code::Layer(LayerOp::Default, l) => tr!("Camada {} como a principal até desligar o teclado", l),
        Code::Layer(LayerOp::KeptDefault, l) => tr!("Camada {} como a principal, guardada no teclado", l),
        Code::OneShotMod(_) => tr!("O modificador vale só para a próxima tecla").to_string(),
        Code::TapDance(n) => tr!("Toque múltiplo TD{}: o que faz está na página Toques", n),
        c if macro_number(c).is_some() => tr!("Executa a macro M{}", macro_number(c).unwrap_or(0)),
        Code::Raw(_) => tr!("Código que o Glove não conhece: fica como está").to_string(),
        _ => return c.name(),
    };
    format!("{say} — {}", c.name())
}

#[derive(Clone, Copy, PartialEq)]
enum Look {
    Plain,
    /// Nothing of its own in this layer.
    Faint,
    Selected,
    /// The file being restored changes it.
    Changed,
}

/// A key: the shape, the texts and the click.
fn cap(ui: &mut Ui, r: Rect, t: Turn, l: &Label, look: Look, k: f32, round: bool) -> bool {
    let a = ui.hit_turned(r, t);
    let th = ui.theme;
    let (accent, text) = (th.accent, th.text);
    let mut fill = match look {
        Look::Selected => accent,
        Look::Changed => mix(th.control_bg, accent, 0.35),
        Look::Plain => th.control_bg,
        Look::Faint => mix(th.control_bg, th.body_a, 0.6),
    };
    if a.hover {
        fill = mix(fill, text, if a.down { 0.18 } else { 0.08 });
    }
    let border = if matches!(look, Look::Selected | Look::Changed) { accent } else { th.control_border };
    let rad = if round { r.w.min(r.h) / 2.0 } else { 5.0 * k.max(0.7) };
    // The colors are the ones of the theme already.
    glove_ui::paint::draw::true_colors(ui.c, |c| {
        c.fill(t.path(rrect(r.x, r.y, r.w, r.h, rad)), &solid(fill));
        c.stroke(t.path(rrect(r.x + 0.5, r.y + 0.5, r.w - 1.0, r.h - 1.0, rad)), &solid(border), 1.0);
    });
    let light = fill.red() * 0.3 + fill.green() * 0.59 + fill.blue() * 0.11 > 0.55;
    let ink = if light { glove_ui::paint::draw::rgba(20, 20, 22, 255) } else { glove_ui::paint::Color::WHITE };
    let ink = if look == Look::Faint { with_alpha(ink, 0.45) } else { ink };
    let small = with_alpha(ink, ink.alpha() * 0.75);
    let fonts = ui.fonts;
    // The size that fits, down to what can still be read; then it is cut.
    let mut line = |s: &str, y: f32, px: f32, color| {
        if s.is_empty() {
            return;
        }
        let room = r.w - 6.0 * k;
        let px = (px * (room / fonts.measure(s, px, false)).min(1.0)).max(7.0);
        let s = fonts.ellipsize(s, px, false, room);
        let x = r.x + (r.w - fonts.measure(&s, px, false)) / 2.0;
        glove_ui::paint::draw::true_colors(ui.c, |c| fonts.draw_turned(c, &s, x, y, px, false, color, t));
    };
    let mid = r.y + r.h / 2.0;
    let big = if l.main.chars().count() == 1 { 16.0 } else { 12.5 } * k;
    match (l.shift.is_empty(), l.hold.is_empty()) {
        (true, true) => line(&l.main, mid + big * 0.36, big, ink),
        (false, true) => {
            line(&l.shift, mid - 3.0 * k, 11.0 * k, small);
            line(&l.main, mid + 13.0 * k, 13.0 * k, ink);
        }
        (true, false) => {
            line(&l.main, mid + 1.0 * k, big.min(14.0 * k), ink);
            line(&l.hold, mid + 14.0 * k, 9.5 * k, small);
        }
        (false, false) => {
            line(&format!("{} {}", l.main, l.shift), mid + 1.0 * k, 12.0 * k, ink);
            line(&l.hold, mid + 14.0 * k, 9.5 * k, small);
        }
    }
    a.clicked
}

/// The ways of using a key of the palette.
fn wraps(layers: u8) -> Vec<(Wrap, String)> {
    let mods = [(CTRL, "Ctrl"), (SHIFT, "Shift"), (ALT, "Alt"), (SUPER, "Super"), (ALT | RIGHT, "AltGr"), (CTRL | SHIFT, "Ctrl+Shift"), (CTRL | ALT, "Ctrl+Alt"), (SUPER | SHIFT, "Super+Shift")];
    let mut v = vec![(Wrap::Plain, tr!("Sozinha").to_string())];
    v.extend(mods.iter().map(|m| (Wrap::With(m.0), tr!("Junto com {}", m.1))));
    v.extend(mods.iter().map(|m| (Wrap::HoldMods(m.0), tr!("Ao segurar, {}", m.1))));
    v.extend((1..layers.min(16)).map(|l| (Wrap::HoldLayer(l), tr!("Ao segurar, camada {}", l))));
    v
}

/// Only an ordinary key (one byte) can go with modifiers or have another use when held.
fn wrapped(c: Code, w: Wrap) -> Code {
    let Code::Named(v @ 4..=0xFF) = c else { return c };
    let key = v as u8;
    match w {
        Wrap::Plain => c,
        Wrap::With(mods) => Code::Mods { mods, key },
        Wrap::HoldMods(mods) => Code::ModTap { mods, key },
        Wrap::HoldLayer(layer) => Code::LayerTap { layer, key },
    }
}

fn macro_number(c: Code) -> Option<usize> {
    match c {
        Code::Named(v @ 0x7700..=0x777F) => Some(v as usize - 0x7700),
        _ => None,
    }
}

/// The macros and the tap dances this keyboard has.
fn multiple(state: &State) -> Vec<Code> {
    let macros = (0..state.macros.len().min(128) as u16).map(|n| Code::Named(0x7700 + n));
    macros.chain((0..state.entries(Kind::Dance).len()).map(|n| Code::TapDance(n as u8))).collect()
}

fn group(g: usize, layers: u8) -> Vec<Code> {
    let list = |s: &str| s.split_whitespace().map(key).collect::<Vec<_>>();
    match g {
        0 => {
            let mut v: Vec<Code> = (b'A'..=b'Z').map(|c| key(&format!("KC_{}", c as char))).collect();
            v.extend((1..=9).chain([0]).map(|n| key(&format!("KC_{n}"))));
            v.extend(list(
                "KC_GRAVE KC_MINUS KC_EQUAL KC_LEFT_BRACKET KC_RIGHT_BRACKET KC_BACKSLASH KC_SEMICOLON KC_QUOTE KC_COMMA KC_DOT KC_SLASH \
                 KC_NONUS_BACKSLASH KC_INTERNATIONAL_1 KC_SPACE KC_ENTER KC_TAB KC_BACKSPACE KC_ESCAPE",
            ));
            v
        }
        1 => {
            let mut v = list(
                "KC_LEFT KC_DOWN KC_UP KC_RIGHT KC_HOME KC_END KC_PAGE_UP KC_PAGE_DOWN KC_INSERT KC_DELETE KC_BACKSPACE KC_ENTER KC_TAB KC_ESCAPE \
                 KC_CAPS_LOCK KC_PRINT_SCREEN KC_SCROLL_LOCK KC_PAUSE KC_APPLICATION",
            );
            v.extend((1..=24).map(|n| key(&format!("KC_F{n}"))));
            v
        }
        2 => {
            let mut v = list("KC_NUM_LOCK KC_KP_SLASH KC_KP_ASTERISK KC_KP_MINUS KC_KP_PLUS KC_KP_ENTER KC_KP_DOT KC_KP_COMMA KC_KP_EQUAL");
            v.extend((0..=9).map(|n| key(&format!("KC_KP_{n}"))));
            v
        }
        3 => {
            let mut v = list("KC_LEFT_CTRL KC_LEFT_SHIFT KC_LEFT_ALT KC_LEFT_GUI KC_RIGHT_CTRL KC_RIGHT_SHIFT KC_RIGHT_ALT KC_RIGHT_GUI");
            v.extend([CTRL, SHIFT, ALT, SUPER, ALT | RIGHT, CTRL | SHIFT, CTRL | ALT].map(Code::OneShotMod));
            v.extend(list(
                "QK_CAPS_WORD_TOGGLE QK_GRAVE_ESCAPE QK_SPACE_CADET_LEFT_SHIFT_PARENTHESIS_OPEN QK_SPACE_CADET_RIGHT_SHIFT_PARENTHESIS_CLOSE \
                 QK_SPACE_CADET_RIGHT_SHIFT_ENTER",
            ));
            v
        }
        4 => {
            let mut v = vec![BELOW, NONE];
            for op in [LayerOp::Hold, LayerOp::Toggle, LayerOp::To, LayerOp::OneShot, LayerOp::TapToggle, LayerOp::Default] {
                v.extend((0..layers).filter(|l| *l > 0 || matches!(op, LayerOp::To | LayerOp::Default)).map(|l| Code::Layer(op, l)));
            }
            v
        }
        5 => list(
            "KC_AUDIO_MUTE KC_AUDIO_VOL_DOWN KC_AUDIO_VOL_UP KC_MEDIA_PREV_TRACK KC_MEDIA_PLAY_PAUSE KC_MEDIA_NEXT_TRACK KC_MEDIA_STOP \
             KC_BRIGHTNESS_DOWN KC_BRIGHTNESS_UP KC_CALCULATOR KC_MAIL KC_MY_COMPUTER KC_WWW_HOME KC_WWW_SEARCH KC_WWW_BACK KC_WWW_FORWARD \
             KC_WWW_REFRESH KC_SYSTEM_SLEEP KC_SYSTEM_POWER QK_MOUSE_CURSOR_LEFT QK_MOUSE_CURSOR_DOWN QK_MOUSE_CURSOR_UP QK_MOUSE_CURSOR_RIGHT \
             QK_MOUSE_BUTTON_1 QK_MOUSE_BUTTON_2 QK_MOUSE_BUTTON_3 QK_MOUSE_BUTTON_4 QK_MOUSE_BUTTON_5 QK_MOUSE_WHEEL_UP QK_MOUSE_WHEEL_DOWN \
             QK_MOUSE_WHEEL_LEFT QK_MOUSE_WHEEL_RIGHT",
        ),
        _ => list(
            "KC_NO KC_TRANSPARENT QK_REPEAT_KEY QK_ALT_REPEAT_KEY QK_LAYER_LOCK KC_HELP KC_UNDO KC_CUT KC_COPY KC_PASTE KC_FIND KC_INTERNATIONAL_3 \
             QK_BACKLIGHT_TOGGLE QK_BACKLIGHT_DOWN QK_BACKLIGHT_UP QK_BACKLIGHT_STEP QK_UNDERGLOW_TOGGLE QK_UNDERGLOW_MODE_PREVIOUS \
             QK_UNDERGLOW_MODE_NEXT QK_UNDERGLOW_HUE_DOWN QK_UNDERGLOW_HUE_UP QK_UNDERGLOW_SATURATION_DOWN QK_UNDERGLOW_SATURATION_UP \
             QK_UNDERGLOW_VALUE_DOWN QK_UNDERGLOW_VALUE_UP QK_UNDERGLOW_SPEED_DOWN QK_UNDERGLOW_SPEED_UP",
        ),
    }
}

#[cfg(test)]
mod tests;
